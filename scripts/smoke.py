"""Run after cargo build --bin velamq-bench, or pass the binary as argv[1].

This test uses only Python's standard library, loopback sockets and a
temporary SQLite directory. The fixtures support only the frames used here.
"""

import base64
import csv
import hashlib
import json
import os
import socket
import subprocess
import sys
import tempfile
import time
from contextlib import contextmanager, suppress
from http.client import HTTPConnection
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from socketserver import StreamRequestHandler, ThreadingTCPServer
from threading import Event, Thread


HOST = "127.0.0.1"
BODY = "bench-测试"


class Echo(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def handle(self):
        # A deadline can close a connection while the fixture writes its reply.
        with suppress(ConnectionResetError, BrokenPipeError):
            super().handle()

    def log_message(self, *args):
        pass

    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("Content-Length", "0")))
        if self.headers.get("X-Bench") != "smoke" or body != BODY.encode():
            return self.send_error(400)
        self.server.seen.append(self.path)
        if self.path in ("/wait", "/timeout"):
            if self.path == "/wait":
                self.server.waiting.set()
            # Block until the load generator cancels its in-flight request.
            with suppress(ConnectionResetError):
                self.rfile.read(1)
            if self.path == "/wait":
                self.server.cancelled.set()
            self.close_connection = True
            return
        self.send_response(201 if self.path == "/create" else 409)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.path != "/echo" or self.headers.get("X-Bench") != "smoke":
            return self.send_error(400)
        key = self.headers["Sec-WebSocket-Key"] + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
        accept = base64.b64encode(hashlib.sha1(key.encode()).digest()).decode()
        self.send_response(101)
        self.send_header("Connection", "Upgrade")
        self.send_header("Upgrade", "websocket")
        self.send_header("Sec-WebSocket-Accept", accept)
        self.end_headers()
        self.close_connection = True
        self.server.seen.append("upgrade")
        while header := self.rfile.read(2):
            opcode, length = header
            if opcode == 0x88 or not 0x80 <= length < 0xFE:
                return
            mask = self.rfile.read(4)
            raw = self.rfile.read(length & 127)
            frame = bytes(value ^ mask[i % 4] for i, value in enumerate(raw))
            if opcode == 0x8A:
                self.server.seen.append("pong")
            elif opcode == 0x81 and frame == BODY.encode():
                self.server.seen.append("text")
                self.wfile.write(b"\x89\x00\x81" + bytes([len(frame)]) + frame)


class MQTT(StreamRequestHandler):
    """Accept MQTT 3.1.1 publishers and answer MQTT 5 subscriptions at QoS 0."""

    def handle(self):
        with suppress(ConnectionResetError, BrokenPipeError):
            self.read_packets()

    def read_packets(self):
        while packet := self.rfile.read(1):
            length = 0
            for shift in range(0, 28, 7):
                byte = self.rfile.read(1)[0]
                length |= (byte & 127) << shift
                if byte < 128:
                    break
            data = self.rfile.read(length)
            if packet == b"\x10" and data.startswith(b"\x00\x04MQTT"):
                self.v5 = data[6] == 5
                self.wfile.write(b"\x20\x03\0\0\0" if self.v5 else b"\x20\x02\0\0")
            elif packet == b"\x82" and self.v5:
                # Acknowledge the subscription, then deliver a timestamped sample.
                self.wfile.write(b"\x90\x04" + data[:2] + b"\0\0")
                frame = b"\0\x07smoke/1\0velamq-ts-ns=" + str(time.time_ns()).encode() + b";ok"
                self.wfile.write(bytes([0x30, len(frame)]) + frame)
            elif packet == b"\x30":
                topic_length = int.from_bytes(data[:2], "big")
                self.server.seen.append(data[2:2 + topic_length])
            else:
                return


@contextmanager
def serve(server):
    with server:
        server.seen = []
        Thread(target=server.serve_forever, args=(0.05,), daemon=True).start()
        try:
            yield server
        finally:
            server.shutdown()


@contextmanager
def bench(binary):
    with socket.socket() as sock:
        sock.bind((HOST, 0))
        port = sock.getsockname()[1]

    def api(path, data=None, expected=None):
        conn = HTTPConnection(HOST, port, timeout=10)
        try:
            body = json.dumps(data).encode() if data is not None else None
            conn.request("POST" if body else "GET", "/api/v2/" + path, body,
                         {"Content-Type": "application/json"})
            response = conn.getresponse()
            if response.headers.get_content_type() == "text/event-stream":
                return response.readline().strip(), response.readline().strip()
            raw = response.read()
            ok = response.status == expected if expected else 200 <= response.status < 300
            assert ok, (path, response.status, raw[:500])
            return json.loads(raw) if response.headers.get_content_type() == "application/json" else raw
        finally:
            conn.close()

    with tempfile.TemporaryDirectory() as temp:
        env = dict(os.environ, VELAMQ_BIND=f"{HOST}:{port}", VELAMQ_DATA_DIR=temp,
                   NO_PROXY=HOST, no_proxy=HOST)
        with subprocess.Popen([binary], env=env) as proc:
            try:
                for _ in range(200):
                    if proc.poll() is not None:
                        raise RuntimeError(f"Server exited with status {proc.returncode}")
                    try:
                        api("runtime/state")
                        break
                    except ConnectionRefusedError:
                        time.sleep(0.05)
                else:
                    raise TimeoutError("Server failed to start")
                yield api
            finally:
                proc.terminate()


def finish(api, run_path, expected):
    for _ in range(160):
        run = api(run_path)
        if run["status"] not in ("pending", "running"):
            assert run["status"] == expected, run
            return run
        time.sleep(0.05)
    raise TimeoutError(api("runtime/state"))


def exercise(api, echo, broker):
    address = f"{HOST}:{echo.server_port}"
    profile = api("broker-profiles", {"host": HOST, "port": broker.server_address[1]})
    subscriber = api("broker-profiles", {"host": HOST, "port": broker.server_address[1],
                                         "mqtt_version": "v5_0"})
    assert api(f"broker-profiles/{profile['id']}/test-connection", {})["ok"]

    def workload(name, kind="http", path="/create", expected=None):
        item = {
            "id": name, "name": name, "kind": kind, "clients": 2, "sample_interval_ms": 250,
            "load": {"total_duration_ms": 2000, "message_rate_scope": "cluster_total",
                     "message_shape": {"shape": "flat", "rate": 8}},
        }
        if kind in ("pub", "sub"):
            item["broker_profile_id"] = (profile if kind == "pub" else subscriber)["id"]
            item["topics"] = {"topic_template": "smoke/{i}" if kind == "pub" else "smoke/1"}
        else:
            ws = kind == "websocket"
            item["request"] = {
                "url": f"{'ws' if ws else 'http'}://{address}{path}",
                "method": "GET" if ws else "POST", "headers": {"X-Bench": "smoke"},
                "body": BODY, "expected_status": expected, "timeout_ms": 1000,
            }
        return item

    items = [workload("create"), workload("conflict", path="/conflict", expected=409),
             workload("error", path="/error"), workload("ws", "websocket", "/echo"),
             workload("mqtt", "pub"), workload("mqtt5", "sub")]
    scenario = api("scenarios", {"name": "Loopback", "stages": [{"parallel": {"workloads": items}}]})
    run_id = api(f"scenarios/{scenario['id']}/run", {})["run_id"]
    path = f"runs/{run_id}"
    run = finish(api, path, "completed")
    assert run["scenario_id"] == scenario["id"]
    assert len(run["workloads"]) == len(items)
    last = {}
    for w in run["workloads"]:
        name = w["workload_id"]
        config = json.loads(w["config_snapshot_json"])
        assert config["kind"] == w["kind"] == next(i["kind"] for i in items if i["id"] == name)
        samples = api(f"{path}/snapshots?run_workload_id={w['id']}")
        assert len(samples) > 2 and all(s["run_workload_id"] == w["id"] for s in samples)
        assert max(s["connected"] for s in samples) == 2, samples
        s = last[name] = samples[-1]
        assert s["connected"] == 0, s
        if name != "mqtt5":
            assert 2 <= s["published"] <= 19, s
        if name == "error":
            assert s["received"] == 0 and s["errors"] > 0, s
        else:
            assert s["errors"] == 0, s
            if name != "mqtt":
                assert s["received"] > 0 and s["latency_count"] > 0, s
                assert any(window["latency_histogram"] for window in samples), samples
        print(name, "sent", s["published"], "received", s["received"], "errors", s["errors"])
    assert set(broker.seen) == {b"smoke/1", b"smoke/2"}, broker.seen
    assert echo.seen.count("upgrade") == 2 and "pong" in echo.seen, echo.seen
    assert echo.seen.count("text") >= last["ws"]["received"]
    assert {"/create", "/conflict", "/error"}.issubset(echo.seen)

    report = api(f"{path}/report")
    assert report["run"]["mode"] == "mixed"
    stats = report["stats"]
    event, data = api(f"{path}/events?limit=1")
    assert event == b"event: workload_metric" and data.startswith(b"data: ")
    assert json.loads(data[6:])["snapshot"]["run_id"] == run_id
    for field in ("published", "received", "errors"):
        assert stats["total_" + field] == sum(s[field] for s in last.values()), stats
    assert stats["latency_count"] == sum(s["latency_count"] for s in last.values()), stats
    assert stats["max_connected"] == 2 * len(items) and stats["latency_p95_ms"] > 0, stats
    rows = list(csv.DictReader(api(f"{path}/report.csv").decode().splitlines()))
    assert all(None not in row and None not in row.values() for row in rows)
    assert {row["run_workload_id"] for row in rows if row["row_type"] == "snapshot"} == {
        w["id"] for w in run["workloads"]
    }
    assert b"<svg" in api(f"{path}/report.svg")
    assert api(f"{path}/report.pdf").startswith(b"%PDF")
    bundle = api("bundles/export", {"run_ids": [run_id], "include_snapshots": True})
    counts = api("bundles/import", {"conflict": "rename", "bundle": bundle})
    assert counts["runs"] == 1 and counts["snapshots"] == stats["sample_count"], counts
    print("Reports and bundle round trip passed")

    slow = workload("timeout", path="/timeout")
    slow["request"]["timeout_ms"] = 50
    slow["load"]["total_duration_ms"] = 600
    recover = workload("recover")
    recover["load"].update(total_duration_ms=700, message_rate_scope="per_client")
    path = "runs/" + api("runs", {"stages": [{"sequential": {"workloads": [slow, recover]}}]})["run_id"]
    run = finish(api, path, "completed")
    assert run["scenario_id"] is None
    stats = api(f"{path}/report")["stats"]
    assert stats["duration_ms"] >= 1250 and stats["max_connected"] == 2, stats
    assert stats["total_errors"] >= 2 and stats["total_received"] >= 8, stats
    print("Sequential timeout, recovery and per-client rate passed")

    waiting = workload("cancel", path="/wait")
    waiting["request"]["timeout_ms"] = 15000
    waiting["load"]["total_duration_ms"] = 30000
    pending = {"stages": [{"sequential": {"workloads": [waiting]}}]}
    path = "runs/" + api("runs", pending)["run_id"]
    assert echo.waiting.wait(3), "No HTTP request reached the blocking endpoint"
    api("runs", pending, expected=400)
    api(f"{path}/stop", {})
    finish(api, path, "stopped")
    assert echo.cancelled.wait(1), "In-flight request still open after stop"
    waiting["request"]["url"] = f"ws://{address}/echo"
    api("scenarios", pending, expected=400)
    print("Concurrent run rejection, cancellation and URL validation passed")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run without -O so test assertions are active.")
    binary = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("target/debug/velamq-bench")
    with serve(ThreadingHTTPServer((HOST, 0), Echo)) as http, \
            serve(ThreadingTCPServer((HOST, 0), MQTT)) as mqtt, bench(binary) as client:
        http.waiting, http.cancelled = Event(), Event()
        exercise(client, http, mqtt)
