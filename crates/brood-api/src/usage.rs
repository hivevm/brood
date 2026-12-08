//! What a Workspace uses: the engine's count at one moment, and, read by the Brood Server from the
//! container's cgroup, its peaks and its limit of CPUs (API-workspace-usage). `brood stats` and
//! the API's usage endpoints both read it here.

use brood_client::Connection;
use brood_core::workspace::{self, Workspace};
use brood_core::{Backend, CoreError, Usage};

/// The cgroup of the container, as its own namespace shows it (cgroup v2).
const CGROUP: &str = "/sys/fs/cgroup";

/// What the container's cgroup counts since it started, and its limit of CPUs. A file the kernel
/// does not offer, under cgroup v1 or an older kernel, leaves its value `None`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Peaks {
    /// The most memory in use at once, in bytes (`memory.peak`).
    pub memory: Option<u64>,
    /// The most processes and threads at once (`pids.peak`).
    pub pids: Option<u64>,
    /// The CPU time used, in seconds (`usage_usec` of `cpu.stat`).
    pub cpu_seconds: Option<f64>,
    /// The CPUs the container may use, where `cpu.max` limits them.
    pub cpu_limit: Option<f64>,
    /// What the Brood Server itself uses in the container, by the process id of its Handshake.
    pub server: Option<ProcessUsage>,
}

/// Reads the peaks of the container that `connection` reaches, through its Brood Server.
///
/// The files are read only where the Brood Server's cgroup is the root of its namespace, `0::/`:
/// in a container that shares the host's cgroup namespace, `/sys/fs/cgroup` is the host's, and its
/// `cpu.stat` would count the whole host.
pub async fn peaks(connection: &mut Connection) -> Peaks {
    let pid = connection.hello().pid;
    let mut read = async |path: String| {
        connection
            .read_file_up_to(&path, 64 * 1024)
            .await
            .ok()
            .flatten()
            .and_then(|bytes| String::from_utf8(bytes).ok())
    };
    let status = read(format!("/proc/{pid}/status")).await;
    let stat = read(format!("/proc/{pid}/stat")).await;
    let ticks = rustix::param::clock_ticks_per_second() as f64;
    let server = status
        .zip(stat)
        .map(|(status, stat)| process_of(pid, &status, &stat, ticks));
    let mut peaks = Peaks {
        server,
        ..Peaks::default()
    };
    let own = read(format!("/proc/{pid}/cgroup")).await;
    if !own.as_deref().is_some_and(is_namespace_root) {
        return peaks;
    }
    let number = |text: Option<String>| text.and_then(|t| t.trim().parse::<u64>().ok());
    peaks.memory = number(read(format!("{CGROUP}/memory.peak")).await);
    peaks.pids = number(read(format!("{CGROUP}/pids.peak")).await);
    peaks.cpu_seconds = read(format!("{CGROUP}/cpu.stat")).await.and_then(|stat| {
        stat.lines()
            .find_map(|l| l.strip_prefix("usage_usec "))
            .and_then(|v| v.trim().parse::<u64>().ok())
            .map(|usec| usec as f64 / 1e6)
    });
    peaks.cpu_limit = read(format!("{CGROUP}/cpu.max"))
        .await
        .and_then(|max| cpu_limit_of(&max));
    peaks
}

/// Whether `/proc/<pid>/cgroup` names the process's cgroup as the root of a cgroup v2 namespace.
fn is_namespace_root(cgroup: &str) -> bool {
    cgroup.lines().any(|line| line.trim_end() == "0::/")
}

/// The CPUs `cpu.max` allows, `<quota> <period>`; `None` where its quota is `max`.
fn cpu_limit_of(max: &str) -> Option<f64> {
    let mut parts = max.split_whitespace();
    let quota = parts.next()?.parse::<f64>().ok()?;
    let period = parts.next()?.parse::<f64>().ok().filter(|p| *p > 0.0)?;
    Some(quota / period)
}

/// Every running Workspace with what the engine counts it uses now, read at once. A Workspace
/// whose count failed carries the engine's error.
pub async fn of_all<B: Backend>(
    backend: &B,
) -> Result<Vec<(Workspace, Result<Usage, CoreError>)>, CoreError> {
    let running: Vec<Workspace> = workspace::list(backend)
        .await?
        .into_iter()
        .filter(|w| w.state == "running")
        .collect();
    let counts =
        futures_util::future::join_all(running.iter().map(|w| backend.usage(&w.container))).await;
    Ok(running.into_iter().zip(counts).collect())
}

/// The JSON of what a Workspace uses, as docs/API.md describes it: the engine's count, and the
/// peaks where they were read.
pub fn json(usage: &Usage, peaks: Option<&Peaks>) -> serde_json::Value {
    let mut value = serde_json::json!({
        "cpuPercent": usage.cpu_percent,
        "memory": usage.memory,
        "memoryLimit": usage.memory_limit,
        "pids": usage.pids,
        "netRx": usage.net_rx,
        "netTx": usage.net_tx,
        "blockRead": usage.block_read,
        "blockWrite": usage.block_write,
    });
    if let Some(peaks) = peaks {
        value["memoryPeak"] = peaks.memory.into();
        value["pidsPeak"] = peaks.pids.into();
        value["cpuSeconds"] = peaks.cpu_seconds.into();
        value["cpuLimit"] = peaks.cpu_limit.into();
        value["server"] = peaks.server.as_ref().map(process_json).into();
    }
    value
}

/// What a process of Brood on the host uses, read from `/proc`: `brood serve` or the daemon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProcessUsage {
    pub pid: u32,
    /// The resident memory, in bytes (`VmRSS`).
    pub memory: Option<u64>,
    /// The most resident memory since it started, in bytes (`VmHWM`).
    pub memory_peak: Option<u64>,
    /// The CPU time used, in seconds, in user and kernel mode.
    pub cpu_seconds: Option<f64>,
}

/// What the process `pid` uses, where `/proc` shows it; `None` where no such process runs.
pub fn process(pid: u32) -> Option<ProcessUsage> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let ticks = rustix::param::clock_ticks_per_second() as f64;
    Some(process_of(pid, &status, &stat, ticks))
}

fn process_of(pid: u32, status: &str, stat: &str, ticks: f64) -> ProcessUsage {
    let kib = |key: &str| {
        status.lines().find_map(|l| {
            let rest = l.strip_prefix(key)?.trim_start_matches(':').trim();
            rest.strip_suffix("kB")?
                .trim()
                .parse::<u64>()
                .ok()
                .map(|k| k * 1024)
        })
    };
    // The fields after the command's closing parenthesis; utime and stime are the 14th and 15th
    // of the line, the 12th and 13th after it.
    let cpu_seconds = stat.rsplit_once(')').and_then(|(_, rest)| {
        let fields: Vec<&str> = rest.split_whitespace().collect();
        let utime = fields.get(11)?.parse::<u64>().ok()?;
        let stime = fields.get(12)?.parse::<u64>().ok()?;
        (ticks > 0.0).then(|| (utime + stime) as f64 / ticks)
    });
    ProcessUsage {
        pid,
        memory: kib("VmRSS"),
        memory_peak: kib("VmHWM"),
        cpu_seconds,
    }
}

/// The JSON of what a process of Brood uses, as docs/API.md describes it.
pub fn process_json(usage: &ProcessUsage) -> serde_json::Value {
    serde_json::json!({
        "pid": usage.pid,
        "memory": usage.memory,
        "memoryPeak": usage.memory_peak,
        "cpuSeconds": usage.cpu_seconds,
    })
}

#[cfg(test)]
mod tests {
    //! Verifies: API-workspace-usage G-29
    use super::*;

    #[test]
    fn the_limit_of_cpus_is_its_quota_over_its_period() {
        assert_eq!(cpu_limit_of("150000 100000\n"), Some(1.5));
        assert_eq!(cpu_limit_of("max 100000\n"), None);
        assert_eq!(cpu_limit_of(""), None);
    }

    #[test]
    fn the_cgroup_is_read_only_at_the_root_of_its_own_namespace() {
        assert!(is_namespace_root("0::/\n"));
        // The host's namespace names the container's scope; cgroup v1 names each controller.
        assert!(!is_namespace_root("0::/system.slice/docker-1234.scope\n"));
        assert!(!is_namespace_root("12:memory:/docker/1234\n"));
    }

    #[test]
    fn a_process_is_read_from_its_status_and_its_stat() {
        let status = "Name:\tbrood\nVmHWM:\t   2048 kB\nVmRSS:\t   1024 kB\n";
        // A command with a space and a parenthesis, then the fields: utime 150, stime 50.
        let stat = "42 (brood (x) y) S 1 42 42 0 -1 4194560 0 0 0 0 150 50 0 0 20 0 1 0";
        let usage = process_of(42, status, stat, 100.0);
        assert_eq!(usage.memory, Some(1 << 20));
        assert_eq!(usage.memory_peak, Some(2 << 20));
        assert_eq!(usage.cpu_seconds, Some(2.0));
        // This test's own process is found.
        assert!(process(std::process::id()).and_then(|p| p.memory).is_some());
    }
}
