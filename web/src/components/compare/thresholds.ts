const defaults = { p95: 10, p99: 10, rate: 10, error: 0.05 };
type Threshold = keyof typeof defaults;

export function readThreshold(key: Threshold) {
  const value = localStorage.getItem('velamq.threshold.' + key);
  if (value === null || !value.trim() || !Number.isFinite(Number(value))) return defaults[key];
  return Number(value) >= (key === 'error' ? 0 : 1) ? Number(value) : defaults[key];
}
