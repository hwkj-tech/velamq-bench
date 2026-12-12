# VelaMQ Bench

[简体中文](README.md) | [English](README.en.md) | [使用手册](https://www.velamq.com/#docs/velamq-bench/overview) | [下载 v0.4.0](https://github.com/hwkj-tech/velamq-bench/releases/tag/v0.4.0)

VelaMQ Bench 是一款单机多协议压测工具。浏览器负责编排场景和查看报告，Rust 服务在本机发出流量并把数据保存到 SQLite。直接启动服务就能试跑内置的 HTTP 示例。

**从 0.3.0 升级**　0.4.0 使用单机执行器，已移除远程 Agent、节点管理和分布式调度。请先停止旧服务并备份完整数据目录，再使用副本验证场景和运行记录。

## 功能

- HTTP/HTTPS 支持 GET、POST、PUT、PATCH、DELETE、HEAD 和 OPTIONS，可设置请求头、请求体、超时和预期状态码。
- 原生 WebSocket 支持 WS/WSS 长连接、握手请求头和文本消息往返。
- MQTT 3.1.1 和 5.0 支持连接、发布和订阅，可选 TCP、TLS、WebSocket 和安全 WebSocket。
- MQTT 支持用户名密码、自定义 CA、mTLS、ALPN、遗嘱消息、MQTT 5 CONNECT 用户属性、会话和流控设置，可自动或手工分配网卡。
- 可在同一场景中串行或并行运行不同协议，预览平稳、爬坡、阶梯、浸泡和尖峰五种负载曲线。
- 实时查看连接数、吞吐、错误、延迟分位数和热力图，选择 2–4 次历史运行与基线对比。
- 提供 PDF、SVG、CSV 报告和 ZIP、JSON 数据包，支持中英文和浅色、深色主题。

## 安装包

GitHub Release 每个平台只生成一个 `velamq-bench-<version>-<platform>` 服务包，包含：

- `velamq-bench`：Web 服务和压测执行器。
- `velamq-connbench`：轻量命令行连接压测工具。
- `web/dist`：预构建 Web 控制台。
- README、CHANGELOG 和 API 文档。

支持 Linux x86_64/aarch64 musl、macOS x86_64/Apple Silicon 和 Windows x86_64。

## 快速启动

### Linux / macOS

请将示例中的文件名和目录名换成实际下载的名称。

```bash
tar -xzf velamq-bench-v0.4.0-linux-x86_64-musl.tar.gz
cd velamq-bench-v0.4.0-linux-x86_64-musl
export VELAMQ_BIND=127.0.0.1:8088
export VELAMQ_DATA_DIR="$PWD/data"
./velamq-bench
```

### Windows PowerShell

```powershell
Expand-Archive .\velamq-bench-v0.4.0-windows-x86_64.zip
cd .\velamq-bench-v0.4.0-windows-x86_64
$env:VELAMQ_BIND = '127.0.0.1:8088'
$env:VELAMQ_DATA_DIR = "$PWD\data"
.\velamq-bench.exe
```

浏览器打开 `http://127.0.0.1:8088`。

## 环境变量

| 环境变量 | 默认值 | 说明 |
| --- | --- | --- |
| `VELAMQ_BIND` | `127.0.0.1:8088` | Web/API 监听地址 |
| `VELAMQ_DATA_DIR` | 可执行文件旁的 `data` | SQLite 数据目录 |
| `VELAMQ_WEB_ROOT` | 自动检测 | 自定义 Web 根目录，目录下需有 `dist/index.html` |

如需从其他机器访问控制台，将 `VELAMQ_BIND` 设置为 `0.0.0.0:8088`，并在前面部署 HTTPS 反向代理和访问控制。压测流量仍由运行 `velamq-bench` 的本机发出。

## 使用流程

### 1. 试跑 HTTP

打开「压测工作台」，保留默认的 GET 请求，点击「开始压测」。默认目标是本机的 `/api/v2/health`，10 个并发用户共享总速率，前 30 秒从每秒 10 次请求升至 100 次，共运行 60 秒。可随时停止。示例用于验证流程，评估业务性能时请换成获准测试的服务。

HTTP 默认以 2xx 为成功，也可以在高级设置中指定状态码。客户端读取完整响应，不跟随重定向。发送 JSON 时请设置 `Content-Type: application/json`。

### 2. 切换协议

- **WebSocket** 需要能回复消息的服务。把示例地址 `ws://127.0.0.1:9001/echo` 换成实际地址。每个用户复用连接，发送一条文本后等到下一条文本或二进制回复。首次往返包含握手时间，不校验回复内容。
- **MQTT** 可直接填写 Broker，或在「设置」中保存并测试含认证、证书和会话信息的连接。使用 MQTT over WebSocket 时仍选 MQTT，再设置传输方式和路径。发布和订阅需使用匹配的主题及不同的客户端 ID。
- **MQTT 消息** 可选定长字节、JSON 模板或递增计数器。要测量发布到接收的延迟，使用带时间戳且至少 40 字节的定长消息。暂不支持 CSV 文件回放。

### 3. 编排场景

可把当前配置保存为场景，也可以从「场景管理」或「模板库」开始。阶段依次执行，每个阶段可选择串行或并行。每次只运行一个本机任务，任务内可混合不同协议。总速率由同一负载内的客户端共享，每客户端速率则独立计算。实际吞吐还取决于可用并发数和响应时间。

### 4. 分析与导出

运行详情可按负载查看曲线、错误和配置。HTTP 和 WebSocket 统计请求往返延迟，MQTT 统计可识别时间戳的消息延迟。曲线显示各采样窗口的分位数，报告通过合并直方图估算整次运行的分位数。旧记录若缺少直方图则使用窗口分位数的最大值。

「运行记录」支持基线对比，「设置」中的偏好可调整回归阈值。可导出 PDF、SVG、CSV 或 ZIP 数据包，在「设置」中导入 ZIP 或 JSON。**请使用测试凭据**。请求头、查询参数、正文和 Broker 凭据可能保存在本地数据库与导出包中，分享前请检查。

## 本地构建

要求 Rust stable、Node.js 22+ 和 npm：

```bash
cd web
npm ci
npm run build
cd ..
cargo build --release --bins
```

启动：

```bash
VELAMQ_WEB_ROOT="$PWD/web" cargo run --release --bin velamq-bench
```

验证：

```bash
cargo test --all-targets --locked
cargo build --locked --bin velamq-bench
python3 scripts/smoke.py
cd web
npm run lint
npm run lint:i18n
npm run lint:a11y
npm run build
```

## 自动发布

创建与 `Cargo.toml` 版本一致的 Tag 即可触发 GitHub Actions：

```bash
git tag v0.4.0
git push origin v0.4.0
```

Release workflow 会为 Linux musl、macOS 和 Windows 构建单机服务包，生成 `SHA256SUMS` 并发布到 GitHub Releases。

API 参见 [docs/api.md](docs/api.md)。
