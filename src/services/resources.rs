use std::collections::VecDeque;

pub const DEFAULT_SAMPLE_CAPACITY: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResourceSample {
    pub cpu_percent: f32,
    pub memory_mb: f32,
}

/// Rolling telemetry for the Resource Center. Values are deterministic demo
/// samples; swap `collect_sample` for real process/system probes later.
#[derive(Debug)]
pub struct ResourceMonitor {
    samples: VecDeque<ResourceSample>,
    capacity: usize,
    tick: u64,
    cores: usize,
}

impl ResourceMonitor {
    pub fn new(capacity: usize) -> Self {
        Self {
            samples: VecDeque::new(),
            capacity: capacity.max(4),
            tick: 0,
            cores: std::thread::available_parallelism()
                .map(|value| value.get())
                .unwrap_or(1),
        }
    }

    pub fn with_default_capacity() -> Self {
        Self::new(DEFAULT_SAMPLE_CAPACITY)
    }

    pub fn cores(&self) -> usize {
        self.cores
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn samples(&self) -> &VecDeque<ResourceSample> {
        &self.samples
    }

    pub fn latest(&self) -> Option<ResourceSample> {
        self.samples.back().copied()
    }

    pub fn collect_sample(&mut self) -> ResourceSample {
        self.tick = self.tick.wrapping_add(1);
        let t = self.tick as f32;
        let cpu_percent =
            (22.0 + 11.0 * (t * 0.55).sin() + 5.0 * (t * 1.7).sin()).clamp(1.0, 100.0);
        let memory_mb =
            (168.0 + 22.0 * (t * 0.22).sin() + 7.0 * (t * 0.7).cos()).clamp(16.0, 4096.0);
        let sample = ResourceSample {
            cpu_percent: (cpu_percent * 10.0).round() / 10.0,
            memory_mb: (memory_mb * 10.0).round() / 10.0,
        };
        if self.samples.len() >= self.capacity {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
        sample
    }

    pub fn average_cpu(&self) -> f32 {
        self.average(|sample| sample.cpu_percent)
    }

    pub fn peak_cpu(&self) -> f32 {
        self.peak(|sample| sample.cpu_percent)
    }

    pub fn average_memory(&self) -> f32 {
        self.average(|sample| sample.memory_mb)
    }

    pub fn peak_memory(&self) -> f32 {
        self.peak(|sample| sample.memory_mb)
    }

    fn average(&self, field: impl Fn(&ResourceSample) -> f32) -> f32 {
        if self.samples.is_empty() {
            return 0.0;
        }
        let sum: f32 = self.samples.iter().map(field).sum();
        sum / self.samples.len() as f32
    }

    fn peak(&self, field: impl Fn(&ResourceSample) -> f32) -> f32 {
        self.samples.iter().map(field).fold(0.0_f32, f32::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_stay_bounded_and_in_range() {
        let mut monitor = ResourceMonitor::new(8);
        for _ in 0..100 {
            let sample = monitor.collect_sample();
            assert!((0.0..=100.0).contains(&sample.cpu_percent));
            assert!(sample.memory_mb >= 16.0);
        }
        assert_eq!(monitor.samples().len(), 8);
        assert_eq!(monitor.capacity(), 8);
    }

    #[test]
    fn rolling_statistics_match_samples() {
        let mut monitor = ResourceMonitor::with_default_capacity();
        assert_eq!(monitor.latest(), None);
        assert_eq!(monitor.average_cpu(), 0.0);
        let first = monitor.collect_sample();
        let second = monitor.collect_sample();
        assert_eq!(monitor.latest(), Some(second));
        assert_eq!(
            monitor.peak_cpu(),
            first.cpu_percent.max(second.cpu_percent)
        );
        let expected_average = (first.cpu_percent + second.cpu_percent) / 2.0;
        assert!((monitor.average_cpu() - expected_average).abs() < 0.001);
        assert!(monitor.cores() >= 1);
    }

    #[test]
    fn capacity_has_a_safe_minimum() {
        let monitor = ResourceMonitor::new(0);
        assert_eq!(monitor.capacity(), 4);
    }
}
