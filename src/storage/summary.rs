//! Run statistics and exported graphs share the same workload timeline.
use std::collections::{BTreeMap, HashMap};

use crate::model::{MetricSnapshot, RunStats};

#[derive(Default)]
struct Rates {
    publish: f64,
    receive: f64,
    connect: f64,
    error: f64,
}

impl Rates {
    fn change(&mut self, sample: &MetricSnapshot, sign: f64) {
        self.publish += sign * sample.publish_rate;
        self.receive += sign * sample.receive_rate;
        self.connect += sign * sample.connect_rate;
        self.error += sign * sample.error_rate;
    }

    fn update_peaks(&self, stats: &mut RunStats) {
        stats.max_publish_rate = stats.max_publish_rate.max(self.publish);
        stats.max_receive_rate = stats.max_receive_rate.max(self.receive);
        stats.max_connect_rate = stats.max_connect_rate.max(self.connect);
        stats.max_error_rate = stats.max_error_rate.max(self.error);
    }
}

#[derive(Default)]
struct Tick<'a> {
    rates: Rates,
    connected_delta: i128,
    peak_connected_delta: i128,
    latencies: Vec<(&'a MetricSnapshot, u64)>,
}

// Rates describe the interval preceding a sample. Sweep its start and end
// changes so parallel windows overlap but completed stages stop contributing.
// Connections are point observations. Latency samples belong to the ending tick.
fn timeline(snapshots: &[MetricSnapshot]) -> (BTreeMap<u64, Tick<'_>>, RunStats) {
    let mut ticks = BTreeMap::<u64, Tick>::new();
    let mut stats = RunStats {
        sample_count: snapshots.len() as u64,
        ..RunStats::default()
    };
    let Some(first) = snapshots.first() else {
        return (ticks, stats);
    };
    let mut latest = HashMap::<_, (&MetricSnapshot, u64)>::new();
    for s in snapshots {
        let id = s.run_workload_id.as_deref();
        let (previous, offset) = match latest.get(&id) {
            Some(&(prev, offset)) => (Some(prev), offset),
            None => {
                // Old runs restarted elapsed_ms per stage. Use the initial wall
                // time when this reset exceeds a historical sampling interval.
                let wall_ms = (s.ts - first.ts).num_milliseconds().max(0) as u64;
                let gap = wall_ms
                    .saturating_add(first.elapsed_ms)
                    .saturating_sub(s.elapsed_ms);
                (
                    None,
                    if s.elapsed_ms < 250 && gap >= 250 {
                        gap
                    } else {
                        0
                    },
                )
            }
        };
        latest.insert(id, (s, offset));
        let start = offset.saturating_add(previous.map_or(0, |p| p.elapsed_ms));
        let end = offset.saturating_add(s.elapsed_ms);
        let tick = ticks.entry(end).or_default();
        tick.connected_delta +=
            i128::from(s.connected) - i128::from(previous.map_or(0, |p| p.connected));
        // The last active sample and the post-shutdown sample can share a
        // millisecond, particularly for runs shorter than one sample interval.
        tick.peak_connected_delta = tick.peak_connected_delta.max(tick.connected_delta);
        let count = s
            .latency_count
            .saturating_sub(previous.map_or(0, |p| p.latency_count));
        if count > 0 {
            tick.latencies.push((s, count));
        }
        if end > start {
            tick.rates.change(s, -1.0);
            ticks.entry(start).or_default().rates.change(s, 1.0);
        }
    }

    let mut active = Rates::default();
    let mut connected = 0_i128;
    let mut connects = 0.0;
    for (&end, tick) in &mut ticks {
        let peak = connected + tick.peak_connected_delta;
        stats.max_connected = stats.max_connected.max(peak.max(0) as u64);
        connected += tick.connected_delta;
        // Retain the rates for the interval ending now, before applying changes.
        let delta = std::mem::replace(&mut tick.rates, active);
        tick.rates.update_peaks(&mut stats);
        connects += tick.rates.connect * (end - stats.duration_ms) as f64 / 1000.0;
        stats.duration_ms = end;
        active = Rates {
            publish: tick.rates.publish + delta.publish,
            receive: tick.rates.receive + delta.receive,
            connect: tick.rates.connect + delta.connect,
            error: tick.rates.error + delta.error,
        };
    }
    for (s, _) in latest.into_values() {
        stats.total_published = stats.total_published.saturating_add(s.published);
        stats.total_received = stats.total_received.saturating_add(s.received);
        stats.total_errors = stats.total_errors.saturating_add(s.errors);
    }
    let seconds = stats.duration_ms.max(1) as f64 / 1000.0;
    stats.avg_publish_rate = stats.total_published as f64 / seconds;
    stats.avg_receive_rate = stats.total_received as f64 / seconds;
    stats.avg_error_rate = stats.total_errors as f64 / seconds;
    stats.avg_connect_rate = connects / seconds;
    (ticks, stats)
}

fn summarize_latency<'a>(
    stats: &mut RunStats,
    windows: impl Iterator<Item = (&'a MetricSnapshot, u64)>,
) {
    let mut histogram = BTreeMap::<u64, u64>::new();
    let mut latency_windows = 0;
    let mut latency_sum_ms = 0.0;
    for (s, count) in windows {
        latency_sum_ms += s.latency_avg_ms * count as f64;
        stats.latency_count = stats.latency_count.saturating_add(count);
        if latency_windows == 0 || s.latency_min_ms < stats.latency_min_ms {
            stats.latency_min_ms = s.latency_min_ms;
        }
        latency_windows += 1;
        stats.latency_max_ms = stats.latency_max_ms.max(s.latency_max_ms);
        // Preserve exact percentiles for a single window and the previous
        // peak-window fallback for historical recordings without histograms.
        stats.latency_p50_ms = stats.latency_p50_ms.max(s.latency_p50_ms);
        stats.latency_p90_ms = stats.latency_p90_ms.max(s.latency_p90_ms);
        stats.latency_p95_ms = stats.latency_p95_ms.max(s.latency_p95_ms);
        stats.latency_p99_ms = stats.latency_p99_ms.max(s.latency_p99_ms);
        stats.latency_p999_ms = stats.latency_p999_ms.max(s.latency_p999_ms);
        for bucket in &s.latency_histogram {
            let total = histogram.entry(bucket.upper_bound_us).or_default();
            *total = total.saturating_add(bucket.count);
        }
    }
    if stats.latency_count > 0 {
        stats.latency_avg_ms = latency_sum_ms / stats.latency_count as f64;
    }
    if latency_windows > 1
        && histogram.values().copied().fold(0u64, u64::saturating_add) == stats.latency_count
    {
        // Histogram bounds estimate the quantiles. No latency can exceed
        // the actual maximum observed across these samples.
        let percentile = |fraction: f64| {
            let rank = (stats.latency_count as f64 * fraction).ceil() as u64;
            let mut cumulative = 0u64;
            for (&upper_us, &count) in &histogram {
                cumulative = cumulative.saturating_add(count);
                if cumulative >= rank {
                    return (upper_us as f64 / 1000.0).min(stats.latency_max_ms);
                }
            }
            stats.latency_max_ms
        };
        stats.latency_p50_ms = percentile(0.50);
        stats.latency_p90_ms = percentile(0.90);
        stats.latency_p95_ms = percentile(0.95);
        stats.latency_p99_ms = percentile(0.99);
        stats.latency_p999_ms = percentile(0.999);
    }
}

pub(super) fn summarize_snapshots(snapshots: &[MetricSnapshot]) -> RunStats {
    let (ticks, mut stats) = timeline(snapshots);
    summarize_latency(
        &mut stats,
        ticks.into_values().flat_map(|tick| tick.latencies),
    );
    stats
}

pub(crate) fn chart_samples(snapshots: &[MetricSnapshot]) -> Vec<RunStats> {
    let (ticks, totals) = timeline(snapshots);
    // Coalesce nearly simultaneous worker ticks and preserve short peaks.
    // Roughly one group per horizontal pixel also bounds PDF rendering costs.
    let resolution_ms = totals
        .duration_ms
        .div_ceil(1000)
        .max((totals.duration_ms / 4).clamp(1, 50));
    let mut ticks = ticks.into_iter().peekable();
    let mut points = Vec::new();
    while let Some((start, tick)) = ticks.next() {
        let mut point = RunStats {
            duration_ms: start,
            ..RunStats::default()
        };
        tick.rates.update_peaks(&mut point);
        let mut samples = tick.latencies;
        while let Some((ms, tick)) = ticks.next_if(|(end, _)| end - start < resolution_ms) {
            point.duration_ms = ms;
            tick.rates.update_peaks(&mut point);
            samples.extend(tick.latencies);
        }
        summarize_latency(&mut point, samples.into_iter());
        points.push(point);
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::sampler::{CounterSample, WorkloadSampler};
    use tokio::time::Instant;

    fn sample(id: &str, ms: u64, sent: u64, rate: f64) -> MetricSnapshot {
        let now = Instant::now();
        let mut s = WorkloadSampler::new("run", id).snapshot(
            now,
            &mut CounterSample::default(),
            &mut Instant::now(),
        );
        s.elapsed_ms = ms;
        s.published = sent;
        s.publish_rate = rate;
        s
    }

    #[test]
    fn short_run_keeps_its_last_active_sample_before_shutdown() {
        let mut active = sample("a", 25, 1, 40.0);
        active.connected = 1;
        let samples = [sample("a", 0, 0, 0.0), active, sample("a", 25, 1, 0.0)];
        let stats = summarize_snapshots(&samples);
        assert_eq!(stats.max_connected, 1);
        assert_eq!(stats.total_published, 1);
        assert_eq!(chart_samples(&samples)[1].max_publish_rate, 40.0);
    }

    #[test]
    fn totals_use_each_workloads_last_sample_and_peak_sums_only_overlapping_rates() {
        let mut first = sample("a", 500, 4, 8.0);
        first.connected = 2;
        let mut second = sample("b", 750, 3, 4.0);
        second.connected = 3;
        second.received = 2;
        second.errors = 1;
        let samples = [
            first,
            second,
            sample("a", 1000, 7, 6.0),
            sample("c", 1000, 0, 0.0),
            sample("c", 2000, 11, 11.0),
        ];
        let stats = summarize_snapshots(&samples);
        let points = chart_samples(&samples);
        assert_eq!(
            points
                .iter()
                .map(|p| p.max_publish_rate)
                .collect::<Vec<_>>(),
            [0.0, 12.0, 10.0, 6.0, 11.0]
        );
        assert_eq!(stats.total_published, 21);
        assert_eq!(stats.total_received, 2);
        assert_eq!(stats.total_errors, 1);
        assert_eq!(stats.max_connected, 5);
        assert_eq!(stats.max_publish_rate, 12.0);
        assert_eq!(stats.avg_publish_rate, 10.5);
    }

    #[test]
    fn legacy_sequential_workloads_are_aligned_to_run_time() {
        let a = sample("a", 0, 0, 0.0);
        let mut b = sample("b", 0, 0, 0.0);
        b.ts = a.ts + chrono::Duration::seconds(1);
        let stats =
            summarize_snapshots(&[a, sample("a", 1000, 5, 5.0), b, sample("b", 1000, 7, 7.0)]);
        assert_eq!(stats.duration_ms, 2000);
        assert_eq!(stats.max_publish_rate, 7.0);
        assert_eq!(stats.avg_publish_rate, 6.0);
    }

    #[test]
    fn latency_uses_window_deltas_per_workload_and_merged_histograms() {
        let mut a = sample("a", 1000, 19, 19.0);
        a.latency_count = 19;
        a.latency_avg_ms = 1.0;
        a.latency_min_ms = 1.0;
        a.latency_max_ms = 1.0;
        a.latency_histogram.push(crate::model::LatencyBucket {
            upper_bound_us: 1024,
            count: 19,
        });
        let mut b = sample("b", 1000, 1, 1.0);
        b.latency_count = 1;
        b.latency_avg_ms = 11.0;
        b.latency_min_ms = 11.0;
        b.latency_max_ms = 11.0;
        b.latency_histogram.push(crate::model::LatencyBucket {
            upper_bound_us: 16384,
            count: 1,
        });
        let mut end = sample("a", 1100, 19, 0.0);
        end.latency_count = 19;
        let samples = [a, b, end];
        let stats = summarize_snapshots(&samples);
        let points = chart_samples(&samples);
        assert_eq!(points[1].latency_avg_ms, 1.5);
        assert_eq!(points[1].latency_p95_ms, 1.024);
        assert_eq!(stats.latency_count, 20);
        assert_eq!(stats.latency_avg_ms, 1.5);
        assert_eq!(stats.latency_p95_ms, 1.024);
        assert_eq!(stats.latency_p99_ms, 11.0);
    }
}
