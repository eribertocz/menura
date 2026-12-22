//! The peak resident set size of a process (R11): `VmHWM` of `/proc/self/status` (Linux).

use crate::error::BenchmarkError;

/// The peak resident set size of this process, in bytes.
///
/// # Errors
///
/// [`BenchmarkError::Io`] when `/proc/self/status` cannot be read or has no `VmHWM` line.
pub fn peak_resident_bytes() -> Result<u64, BenchmarkError> {
    let status = std::fs::read_to_string("/proc/self/status")
        .map_err(|error| BenchmarkError::Io(format!("cannot read /proc/self/status: {error}")))?;
    vm_hwm_bytes(&status)
        .ok_or_else(|| BenchmarkError::Io("no VmHWM line in /proc/self/status".to_owned()))
}

/// The `VmHWM` value of a `/proc/<pid>/status` text, in bytes.
///
/// # Example
///
/// ```
/// use menura_benchmarks::vm_hwm_bytes;
///
/// assert_eq!(vm_hwm_bytes("Name:\tx\nVmHWM:\t    2048 kB\n"), Some(2_097_152));
/// assert_eq!(vm_hwm_bytes("Name:\tx\n"), None);
/// ```
#[must_use]
pub fn vm_hwm_bytes(status: &str) -> Option<u64> {
    let line = status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))?;
    let mut words = line.split_whitespace();
    let value: u64 = words.next()?.parse().ok()?;
    match words.next() {
        Some("kB") => value.checked_mul(1024),
        _ => None,
    }
}
