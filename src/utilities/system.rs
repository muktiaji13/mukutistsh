use sysinfo::{MemoryRefreshKind, ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System};

use crate::runtime::resolver::resolve_runtime;
use crate::script::block::Language;

#[derive(Debug, Clone)]
pub struct RuntimeStatus {
    pub language: Language,
    pub path: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SystemInfo {
    pub os: String,
    pub arch: String,
    pub family: String,
    pub cpu_cores: usize,
    pub total_memory_bytes: u64,
    pub used_memory_bytes: u64,
    pub is_termux: bool,
    pub runtimes: Vec<RuntimeStatus>,
}

#[derive(Debug, Clone)]
pub struct ProcessEntry {
    pub pid: u32,
    pub name: String,
    pub memory_bytes: u64,
    pub cpu_usage: f32,
}

pub fn collect_system_info() -> SystemInfo {
    let cpu_cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);

    let sys = System::new_with_specifics(
        RefreshKind::new().with_memory(MemoryRefreshKind::everything()),
    );

    let is_termux = std::env::var_os("TERMUX_VERSION").is_some()
        || std::env::var("PREFIX")
            .map(|p| p.contains("com.termux"))
            .unwrap_or(false);

    let runtimes = Language::ALL
        .iter()
        .map(|&lang| {
            let path = resolve_runtime(lang)
                .ok()
                .map(|r| r.executable.display().to_string());
            RuntimeStatus {
                language: lang,
                path,
            }
        })
        .collect();

    SystemInfo {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        family: std::env::consts::FAMILY.to_string(),
        cpu_cores,
        total_memory_bytes: sys.total_memory(),
        used_memory_bytes: sys.used_memory(),
        is_termux,
        runtimes,
    }
}

pub fn collect_processes(limit: usize, filter: Option<&str>) -> Vec<ProcessEntry> {
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        ProcessRefreshKind::new().with_memory().with_cpu(),
    );

    let needle = filter.map(|f| f.to_ascii_lowercase());
    let mut entries: Vec<ProcessEntry> = sys
        .processes()
        .iter()
        .filter_map(|(pid, proc_info)| {
            let name = proc_info.name().to_string_lossy().into_owned();
            if let Some(ref q) = needle {
                if !name.to_ascii_lowercase().contains(q) {
                    return None;
                }
            }
            Some(ProcessEntry {
                pid: pid.as_u32(),
                name,
                memory_bytes: proc_info.memory(),
                cpu_usage: proc_info.cpu_usage(),
            })
        })
        .collect();

    entries.sort_by_key(|a| std::cmp::Reverse(a.memory_bytes));
    entries.truncate(limit.max(1));
    entries
}
