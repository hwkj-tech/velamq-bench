ALTER TABLE metric_snapshots ADD COLUMN latency_window_count INTEGER NOT NULL DEFAULT 0;
ALTER TABLE metric_snapshots ADD COLUMN latency_window_sum_us INTEGER NOT NULL DEFAULT 0;
ALTER TABLE metric_snapshots ADD COLUMN latency_histogram_json TEXT NOT NULL DEFAULT '[]';
