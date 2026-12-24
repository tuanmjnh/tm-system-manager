use std::collections::VecDeque;

pub const DEFAULT_SAMPLE_CAPACITY: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResourceSample {
    pub cpu_percent: f32,
    pub memory_mb: f32,
    pub total_memory_mb: f32,
    pub memory_percent: f32,
}

#[derive(Debug, Clone, Copy)]
struct CpuTimes {
    idle: u64,
    kernel: u64,
    user: u64,
}

/// Rolling telemetry for Overview & Resource Center.
/// On Windows uses `GetSystemTimes` and `GlobalMemoryStatusEx` (read-only, no subprocess).
#[derive(Debug)]
pub struct ResourceMonitor {
    samples: VecDeque<ResourceSample>,
    capacity: usize,
    prev_cpu: Option<CpuTimes>,
    cores: usize,
}

impl ResourceMonitor {
    pub fn new(capacity: usize) -> Self {
        Self {
            samples: VecDeque::new(),
            capacity: capacity.max(4),
            prev_cpu: read_cpu_times(),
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
        let cpu_percent = match (self.prev_cpu, read_cpu_times()) {
            (Some(prev), Some(curr)) => {
                self.prev_cpu = Some(curr);
                compute_cpu_percent(prev, curr)
            }
            (None, Some(curr)) => {
                self.prev_cpu = Some(curr);
                0.0
            }
            _ => 0.0,
        };
        let (memory_mb, total_memory_mb, memory_percent) = read_memory_status();
        let sample = ResourceSample {
            cpu_percent: (cpu_percent * 10.0).round() / 10.0,
            memory_mb: (memory_mb * 10.0).round() / 10.0,
            total_memory_mb: (total_memory_mb * 10.0).round() / 10.0,
            memory_percent: (memory_percent * 10.0).round() / 10.0,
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

fn compute_cpu_percent(prev: CpuTimes, curr: CpuTimes) -> f32 {
    let idle_delta = curr.idle.saturating_sub(prev.idle);
    let kernel_delta = curr.kernel.saturating_sub(prev.kernel);
    let user_delta = curr.user.saturating_sub(prev.user);
    // On Windows, kernel time includes idle time.
    let total = kernel_delta.saturating_add(user_delta);
    if total == 0 {
        return 0.0;
    }
    let busy = total.saturating_sub(idle_delta);
    ((busy as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32
}

#[cfg(target_os = "windows")]
fn read_cpu_times() -> Option<CpuTimes> {
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct FileTime {
        low: u32,
        high: u32,
    }
    impl FileTime {
        fn to_u64(self) -> u64 {
            ((self.high as u64) << 32) | (self.low as u64)
        }
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemTimes(
            idle_time: *mut FileTime,
            kernel_time: *mut FileTime,
            user_time: *mut FileTime,
        ) -> i32;
    }
    let mut idle = FileTime { low: 0, high: 0 };
    let mut kernel = FileTime { low: 0, high: 0 };
    let mut user = FileTime { low: 0, high: 0 };
    let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
    if ok != 0 {
        Some(CpuTimes {
            idle: idle.to_u64(),
            kernel: kernel.to_u64(),
            user: user.to_u64(),
        })
    } else {
        None
    }
}

#[cfg(not(target_os = "windows"))]
fn read_cpu_times() -> Option<CpuTimes> {
    None
}

#[cfg(target_os = "windows")]
fn read_memory_status() -> (f32, f32, f32) {
    #[repr(C)]
    struct MemoryStatusEx {
        dw_length: u32,
        dw_memory_load: u32,
        ull_total_phys: u64,
        ull_avail_phys: u64,
        ull_total_page_file: u64,
        ull_avail_page_file: u64,
        ull_total_virtual: u64,
        ull_avail_virtual: u64,
        ull_avail_extended_virtual: u64,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
    }
    let mut status = MemoryStatusEx {
        dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
        dw_memory_load: 0,
        ull_total_phys: 0,
        ull_avail_phys: 0,
        ull_total_page_file: 0,
        ull_avail_page_file: 0,
        ull_total_virtual: 0,
        ull_avail_virtual: 0,
        ull_avail_extended_virtual: 0,
    };
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    if ok == 0 || status.ull_total_phys == 0 {
        return (0.0, 0.0, 0.0);
    }
    let used_bytes = status.ull_total_phys.saturating_sub(status.ull_avail_phys);
    let mb = 1024.0 * 1024.0;
    let used_mb = used_bytes as f64 / mb;
    let total_mb = status.ull_total_phys as f64 / mb;
    let pct = (used_bytes as f64 / status.ull_total_phys as f64) * 100.0;
    (used_mb as f32, total_mb as f32, pct as f32)
}

#[cfg(not(target_os = "windows"))]
fn read_memory_status() -> (f32, f32, f32) {
    (0.0, 0.0, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_stay_bounded_and_in_range() {
        let mut monitor = ResourceMonitor::new(8);
        for _ in 0..12 {
            let sample = monitor.collect_sample();
            assert!((0.0..=100.0).contains(&sample.cpu_percent));
            assert!((0.0..=100.0).contains(&sample.memory_percent));
            assert!(sample.total_memory_mb >= sample.memory_mb);
        }
        assert_eq!(monitor.samples().len(), 8);
        assert_eq!(monitor.capacity(), 8);
    }

    #[test]
    fn compute_cpu_percent_matches_delta() {
        let prev = CpuTimes {
            idle: 100,
            kernel: 200,
            user: 100,
        };
        let curr = CpuTimes {
            idle: 150,
            kernel: 300,
            user: 200,
        };
        // total delta = (100 kernel + 100 user) = 200; idle delta = 50; busy = 150 => 75%
        let pct = compute_cpu_percent(prev, curr);
        assert!((pct - 75.0).abs() < 0.01);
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
