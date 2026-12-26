#[cfg(windows)]
pub fn set_efficiency_mode(eco: bool) {
    use std::collections::HashMap;
    use std::sync::Mutex;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::ProcessStatus::K32EmptyWorkingSet;
    use windows::Win32::System::Threading::{
        GetPriorityClass, OpenProcess, ProcessPowerThrottling, SetPriorityClass,
        SetProcessInformation, IDLE_PRIORITY_CLASS, PROCESS_CREATION_FLAGS,
        PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        PROCESS_POWER_THROTTLING_STATE, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SET_INFORMATION, PROCESS_SET_QUOTA,
    };

    static SAVED_PRIORITY: Mutex<Option<HashMap<u32, u32>>> = Mutex::new(None);

    let root = std::process::id();
    let mut pids = vec![root];
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return;
        };
        let mut entries = Vec::new();
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                entries.push((entry.th32ProcessID, entry.th32ParentProcessID));
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        let mut i = 0;
        while i < pids.len() {
            let parent = pids[i];
            pids.extend(entries.iter().filter(|e| e.1 == parent && e.0 != parent).map(|e| e.0));
            i += 1;
        }
    }

    let Ok(mut saved_guard) = SAVED_PRIORITY.lock() else {
        return;
    };
    let saved = saved_guard.get_or_insert_with(HashMap::new);
    if eco {
        let active_pids: std::collections::HashSet<u32> = pids.iter().copied().collect();
        saved.retain(|pid, _| active_pids.contains(pid));
    }
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: if eco { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
    };
    for pid in pids {
        let access = PROCESS_SET_INFORMATION | PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION;
        let Ok(handle) = (unsafe { OpenProcess(access, false, pid) }) else {
            continue;
        };
        unsafe {
            let _ = SetProcessInformation(
                handle,
                ProcessPowerThrottling,
                &state as *const _ as *const std::ffi::c_void,
                std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
            );
            if eco {
                let prev = GetPriorityClass(handle);
                if prev != 0 && prev != IDLE_PRIORITY_CLASS.0 {
                    saved.insert(pid, prev);
                }
                let _ = SetPriorityClass(handle, IDLE_PRIORITY_CLASS);
                let _ = K32EmptyWorkingSet(handle);
            } else if let Some(prev) = saved.remove(&pid) {
                let _ = SetPriorityClass(handle, PROCESS_CREATION_FLAGS(prev));
            }
            let _ = CloseHandle(handle);
        }
    }
    if !eco {
        saved.clear();
    }
}

#[cfg(not(windows))]
pub fn set_efficiency_mode(_eco: bool) {}

/// Measures total memory (PSS on Linux, Working Set on Windows) across the Ixo
/// main process and all Chromium/CEF child processes. Pure Rust, zero shell calls.
#[cfg(target_os = "linux")]
pub fn process_tree_memory_bytes() -> u64 {
    use std::collections::HashMap;
    use std::fs;

    let root = std::process::id();
    let mut children_map: HashMap<u32, Vec<u32>> = HashMap::new();
    if let Ok(entries) = fs::read_dir("/proc") {
        for entry in entries.flatten() {
            let Some(pid) = entry
                .file_name()
                .to_str()
                .and_then(|s| s.parse::<u32>().ok())
            else {
                continue;
            };
            let stat_path = entry.path().join("stat");
            if let Ok(stat) = fs::read_to_string(stat_path) {
                if let Some(rparen) = stat.rfind(')') {
                    let after = &stat[rparen + 2..];
                    // Fields after ') ': state(0), ppid(1)
                    if let Some(ppid) = after
                        .split_whitespace()
                        .nth(1)
                        .and_then(|s| s.parse::<u32>().ok())
                    {
                        children_map.entry(ppid).or_default().push(pid);
                    }
                }
            }
        }
    }

    let mut pids = vec![root];
    let mut i = 0;
    while i < pids.len() {
        let p = pids[i];
        if let Some(kids) = children_map.get(&p) {
            for &k in kids {
                if k != p && !pids.contains(&k) {
                    pids.push(k);
                }
            }
        }
        i += 1;
    }

    let mut total_kb: u64 = 0;
    for pid in pids {
        let smaps = format!("/proc/{pid}/smaps_rollup");
        if let Ok(txt) = fs::read_to_string(&smaps) {
            if let Some(kb) = linux_footprint_kb(&txt) {
                total_kb = total_kb.saturating_add(kb);
                continue;
            }
        }
        let status = format!("/proc/{pid}/status");
        if let Ok(txt) = fs::read_to_string(&status) {
            if let Some(kb) = txt.lines().find_map(|l| {
                l.strip_prefix("VmRSS:")
                    .and_then(|v| v.split_whitespace().next())
                    .and_then(|n| n.parse::<u64>().ok())
            }) {
                total_kb = total_kb.saturating_add(kb);
            }
        }
    }
    total_kb.saturating_mul(1024)
}

#[cfg(windows)]
#[repr(C)]
#[derive(Default)]
struct ProcessMemoryCountersEx2 {
    cb: u32,
    page_fault_count: u32,
    peak_working_set_size: usize,
    working_set_size: usize,
    quota_peak_paged_pool_usage: usize,
    quota_paged_pool_usage: usize,
    quota_peak_non_paged_pool_usage: usize,
    quota_non_paged_pool_usage: usize,
    pagefile_usage: usize,
    peak_pagefile_usage: usize,
    private_usage: usize,
    private_working_set_size: usize,
    shared_commit_usage: u64,
}

/// Reads true Private Working Set (matching Windows Task Manager's Memory column without
/// double-counting shared `libcef.dll` across subprocesses), falling back cleanly on
/// older Windows builds that predate `PROCESS_MEMORY_COUNTERS_EX2`.
#[cfg(windows)]
unsafe fn read_windows_pid_private_ws(handle: windows::Win32::Foundation::HANDLE) -> u64 {
    use windows::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };

    let mut pmc2 = ProcessMemoryCountersEx2 {
        cb: std::mem::size_of::<ProcessMemoryCountersEx2>() as u32,
        ..Default::default()
    };
    if K32GetProcessMemoryInfo(
        handle,
        &mut pmc2 as *mut ProcessMemoryCountersEx2 as *mut PROCESS_MEMORY_COUNTERS,
        std::mem::size_of::<ProcessMemoryCountersEx2>() as u32,
    )
    .as_bool()
        && pmc2.private_working_set_size > 0
    {
        return pmc2.private_working_set_size as u64;
    }

    let mut pmcx = PROCESS_MEMORY_COUNTERS_EX {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    if K32GetProcessMemoryInfo(
        handle,
        &mut pmcx as *mut PROCESS_MEMORY_COUNTERS_EX as *mut PROCESS_MEMORY_COUNTERS,
        std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
    )
    .as_bool()
    {
        if pmcx.PrivateUsage > 0 && pmcx.WorkingSetSize > 0 {
            return pmcx.PrivateUsage.min(pmcx.WorkingSetSize) as u64;
        }
        return pmcx.WorkingSetSize as u64;
    }
    0
}

#[cfg(windows)]
pub fn process_tree_memory_bytes() -> u64 {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

    let (tree, _) = windows_descendant_tree();
    let mut total: u64 = 0;
    for (pid, _, _) in tree {
        unsafe {
            if let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                total = total.saturating_add(read_windows_pid_private_ws(handle));
                let _ = CloseHandle(handle);
            }
        }
    }
    total
}

#[cfg(target_os = "macos")]
pub fn process_tree_memory_bytes() -> u64 {
    let empty = std::collections::HashMap::new();
    let (_, total_mem, _, _) = snapshot_os_processes(&empty);
    total_mem
}

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
pub fn process_tree_memory_bytes() -> u64 {
    0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessRole {
    BrowserMain,
    Gpu,
    NetworkService,
    AudioService,
    StorageService,
    Utility,
    Renderer,
    Zygote,
    Subprocess,
}

#[derive(Debug, Clone)]
pub struct OsProcessInfo {
    pub pid: u32,
    pub ppid: u32,
    pub role: ProcessRole,
    pub name: String,
    pub detail: String,
    pub mem_bytes: u64,
    pub cpu_percent: f32,
    pub can_kill: bool,
}

#[derive(Debug, Clone)]
pub struct TaskManagerSnapshot {
    pub processes: Vec<OsProcessInfo>,
    pub cdp_targets: Vec<crate::engine::cdp_mem::CdpTargetInfo>,
    pub tab_pids: std::collections::HashMap<u64, u32>,
    pub total_mem_bytes: u64,
    pub total_cpu_percent: f32,
    pub captured_at: std::time::Instant,
}

/// Process-wide counts and protected hosts aggregated across all open `IxoDaemon` windows
/// so Task Manager, the Memory & Eco popover, and sleeping-tab ServiceWorker cleanup always
/// see the entire multi-window browser state.
#[derive(Debug, Clone, Default)]
pub struct GlobalWindowStats {
    pub window_count: usize,
    pub awake_tabs: usize,
    pub sleeping_tabs: usize,
    pub live_panels: usize,
    pub protected_worker_hosts: std::collections::HashSet<String>,
}

static GLOBAL_WINDOW_STATS: std::sync::OnceLock<std::sync::Mutex<GlobalWindowStats>> =
    std::sync::OnceLock::new();

pub fn set_global_window_stats(stats: GlobalWindowStats) {
    if let Ok(mut guard) = GLOBAL_WINDOW_STATS
        .get_or_init(|| std::sync::Mutex::new(GlobalWindowStats::default()))
        .lock()
    {
        *guard = stats;
    }
}

pub fn global_window_stats_snapshot() -> GlobalWindowStats {
    GLOBAL_WINDOW_STATS
        .get()
        .and_then(|m| m.lock().ok())
        .map(|g| g.clone())
        .unwrap_or_default()
}

fn logical_cpu_count() -> f64 {
    std::thread::available_parallelism()
        .map(|n| n.get() as f64)
        .unwrap_or(1.0)
        .max(1.0)
}

pub(crate) fn classify_chromium_process(
    pid: u32,
    root_pid: u32,
    args: &[String],
    cdp_role: Option<&str>,
    exe_fallback: &str,
) -> (ProcessRole, String, String) {
    if pid == root_pid {
        return (
            ProcessRole::BrowserMain,
            "Ixo Browser Core".to_string(),
            "Main UI, Tabs & CEF Controller".to_string(),
        );
    }

    let mut proc_type: Option<&str> = None;
    let mut utility_sub: Option<&str> = None;
    let mut is_extension = false;
    for arg in args {
        if let Some(v) = arg.strip_prefix("--type=") {
            proc_type = Some(v);
        } else if let Some(v) = arg.strip_prefix("--utility-sub-type=") {
            utility_sub = Some(v);
        } else if arg == "--extension-process" {
            is_extension = true;
        }
    }

    if let Some(ty) = proc_type {
        match ty {
            "gpu-process" => {
                return (
                    ProcessRole::Gpu,
                    "GPU Process".to_string(),
                    "Graphics, Compositor & Video Decode".to_string(),
                );
            }
            "renderer" => {
                if is_extension {
                    return (
                        ProcessRole::Renderer,
                        "Extension Process".to_string(),
                        "Sandboxed Extension Renderer".to_string(),
                    );
                }
                return (
                    ProcessRole::Renderer,
                    "Renderer Process".to_string(),
                    "Web Content (Blink / V8)".to_string(),
                );
            }
            "utility" => {
                if let Some(sub) = utility_sub {
                    if sub.contains("NetworkService") {
                        return (
                            ProcessRole::NetworkService,
                            "Network Service".to_string(),
                            "HTTP, TLS, DNS & Content Shield".to_string(),
                        );
                    }
                    if sub.contains("AudioService") {
                        return (
                            ProcessRole::AudioService,
                            "Audio Service".to_string(),
                            "Web Audio & Media Output".to_string(),
                        );
                    }
                    if sub.contains("StorageService") {
                        return (
                            ProcessRole::StorageService,
                            "Storage Service".to_string(),
                            "IndexedDB, Cache & Site Storage".to_string(),
                        );
                    }
                    if sub.contains("VideoCapture") {
                        return (
                            ProcessRole::Utility,
                            "Video Capture Service".to_string(),
                            "Camera & Screen Capture".to_string(),
                        );
                    }
                    if sub.contains("CdmService") || sub.contains("MediaFoundation") {
                        return (
                            ProcessRole::Utility,
                            "Media / DRM Service".to_string(),
                            "Content Decryption Module".to_string(),
                        );
                    }
                    if sub.contains("DataDecoder") {
                        return (
                            ProcessRole::Utility,
                            "Data Decoder Service".to_string(),
                            "Sandboxed Image & JSON Decoder".to_string(),
                        );
                    }
                    let short = sub.rsplit('.').next().unwrap_or(sub);
                    return (
                        ProcessRole::Utility,
                        format!("Utility · {short}"),
                        sub.to_string(),
                    );
                }
                return (
                    ProcessRole::Utility,
                    "Utility Service".to_string(),
                    "Sandboxed Chromium Service".to_string(),
                );
            }
            "zygote" => {
                // On Linux, CEF forks GPU, Renderer, and Utility processes from --type=zygote,
                // so /proc/<pid>/cmdline keeps "--type=zygote" even after becoming a Renderer or
                // GPU process. Always let Chromium's authoritative CDP role override "zygote".
                let cdp_has_specific_role = cdp_role
                    .map(|r| !r.is_empty() && !r.eq_ignore_ascii_case("zygote"))
                    .unwrap_or(false);
                if !cdp_has_specific_role {
                    return (
                        ProcessRole::Zygote,
                        "Chromium Zygote".to_string(),
                        "Sandboxed Process Spawner".to_string(),
                    );
                }
            }
            "broker" | "ppapi" => {
                return (
                    ProcessRole::Utility,
                    "Broker / Helper Process".to_string(),
                    format!("Chromium {ty}"),
                );
            }
            other => {
                return (
                    ProcessRole::Subprocess,
                    format!("Chromium ({other})"),
                    other.to_string(),
                );
            }
        }
    }

    if let Some(role) = cdp_role {
        let lower = role.to_ascii_lowercase();
        if lower.contains("networkservice") {
            return (
                ProcessRole::NetworkService,
                "Network Service".to_string(),
                "HTTP, TLS, DNS & Content Shield".to_string(),
            );
        }
        if lower.contains("audioservice") {
            return (
                ProcessRole::AudioService,
                "Audio Service".to_string(),
                "Web Audio & Media Output".to_string(),
            );
        }
        if lower.contains("storageservice") {
            return (
                ProcessRole::StorageService,
                "Storage Service".to_string(),
                "IndexedDB, Cache & Site Storage".to_string(),
            );
        }
        if lower.contains("videocapture") {
            return (
                ProcessRole::Utility,
                "Video Capture Service".to_string(),
                "Camera & Screen Capture".to_string(),
            );
        }
        if lower.contains("cdmservice") || lower.contains("mediafoundation") {
            return (
                ProcessRole::Utility,
                "Media / DRM Service".to_string(),
                "Content Decryption Module".to_string(),
            );
        }
        if lower.contains("datadecoder") {
            return (
                ProcessRole::Utility,
                "Data Decoder Service".to_string(),
                "Sandboxed Image & JSON Decoder".to_string(),
            );
        }
        match lower.as_str() {
            "browser" => {
                return (
                    ProcessRole::BrowserMain,
                    "Ixo Browser Core".to_string(),
                    "Main UI, Tabs & CEF Controller".to_string(),
                );
            }
            "gpu" | "gpu-process" => {
                return (
                    ProcessRole::Gpu,
                    "GPU Process".to_string(),
                    "Graphics, Compositor & Video Decode".to_string(),
                );
            }
            "renderer" => {
                return (
                    ProcessRole::Renderer,
                    "Renderer Process".to_string(),
                    "Web Content (Blink / V8)".to_string(),
                );
            }
            "utility" => {
                return (
                    ProcessRole::Utility,
                    "Utility Service".to_string(),
                    "Network / Audio / Storage Service".to_string(),
                );
            }
            "zygote" => {
                return (
                    ProcessRole::Zygote,
                    "Chromium Zygote".to_string(),
                    "Sandboxed Process Spawner".to_string(),
                );
            }
            other if !other.is_empty() => {
                if other.contains("mojom.") {
                    let short = role.rsplit('.').next().unwrap_or(role);
                    return (
                        ProcessRole::Utility,
                        format!("Utility · {short}"),
                        role.to_string(),
                    );
                }
                return (
                    ProcessRole::Subprocess,
                    format!("Chromium ({other})"),
                    exe_fallback.to_string(),
                );
            }
            _ => {}
        }
    }

    let detail = if exe_fallback.is_empty() {
        "Child Subprocess".to_string()
    } else {
        exe_fallback.to_string()
    };
    (ProcessRole::Subprocess, "Chromium Subprocess".to_string(), detail)
}

#[cfg(any(target_os = "linux", windows))]
fn cpu_samples_map(
) -> &'static std::sync::Mutex<std::collections::HashMap<u32, (u64, std::time::Instant)>> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};

    static PREV_SAMPLES: OnceLock<Mutex<HashMap<u32, (u64, std::time::Instant)>>> = OnceLock::new();
    PREV_SAMPLES.get_or_init(|| Mutex::new(HashMap::new()))
}

#[cfg(any(target_os = "linux", windows))]
fn update_cpu_percent(pid: u32, cur_ticks: u64, ticks_per_sec: f64, now: std::time::Instant) -> f32 {
    let Ok(mut guard) = cpu_samples_map().lock() else {
        return 0.0;
    };
    let prev = guard.insert(pid, (cur_ticks, now));
    let Some((prev_ticks, prev_at)) = prev else {
        return 0.0;
    };
    let dt = now.duration_since(prev_at).as_secs_f64();
    if dt < 0.05 || ticks_per_sec <= 0.0 {
        return 0.0;
    }
    let cpu_secs = cur_ticks.saturating_sub(prev_ticks) as f64 / ticks_per_sec;
    ((cpu_secs / dt) / logical_cpu_count() * 100.0).clamp(0.0, 100.0) as f32
}

#[cfg(any(target_os = "linux", windows))]
fn prune_cpu_samples(alive: &std::collections::HashSet<u32>) {
    if let Ok(mut guard) = cpu_samples_map().lock() {
        guard.retain(|pid, _| alive.contains(pid));
        if guard.capacity() > 64 && guard.len().saturating_mul(4) < guard.capacity() {
            guard.shrink_to_fit();
        }
    }
}

#[cfg(target_os = "linux")]
fn linux_descendant_tree() -> (Vec<(u32, u32, u64)>, std::collections::HashSet<u32>) {
    use std::collections::{HashMap, HashSet};
    use std::fs;

    let root = std::process::id();
    let mut children_map: HashMap<u32, Vec<u32>> = HashMap::new();
    let mut stat_info: HashMap<u32, (u32, u64)> = HashMap::new();

    if let Ok(entries) = fs::read_dir("/proc") {
        for entry in entries.flatten() {
            let Some(pid) = entry
                .file_name()
                .to_str()
                .and_then(|s| s.parse::<u32>().ok())
            else {
                continue;
            };
            let stat_path = entry.path().join("stat");
            if let Ok(stat) = fs::read_to_string(stat_path) {
                if let Some(rparen) = stat.rfind(')') {
                    let after = &stat[rparen + 2..];
                    let fields: Vec<&str> = after.split_whitespace().collect();
                    // Fields after ') ': state(0), ppid(1), ..., utime(11), stime(12)
                    if let Some(ppid) = fields.get(1).and_then(|s| s.parse::<u32>().ok()) {
                        let utime = fields.get(11).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
                        let stime = fields.get(12).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
                        children_map.entry(ppid).or_default().push(pid);
                        stat_info.insert(pid, (ppid, utime.saturating_add(stime)));
                    }
                }
            }
        }
    }

    let mut pids = vec![root];
    let mut seen = HashSet::new();
    seen.insert(root);
    let mut i = 0;
    while i < pids.len() {
        let p = pids[i];
        if let Some(kids) = children_map.get(&p) {
            for &k in kids {
                if k != p && seen.insert(k) {
                    pids.push(k);
                }
            }
        }
        i += 1;
    }

    let list = pids
        .into_iter()
        .map(|pid| {
            let (ppid, ticks) = stat_info.get(&pid).copied().unwrap_or((0, 0));
            (pid, ppid, ticks)
        })
        .collect();
    (list, seen)
}

/// Finds the real host OS PID of a sandboxed Linux renderer child process (running inside
/// Chromium's `CLONE_NEWPID` namespace where `getpid() == 1`) by matching its temporary
/// unique `prctl(PR_SET_NAME)` tag in `/proc/<pid>/comm`.
#[cfg(target_os = "linux")]
pub(crate) fn find_linux_descendant_pid_by_comm(tag: &str) -> Option<u32> {
    if tag.is_empty() {
        return None;
    }
    let root = std::process::id();
    let (tree, _) = linux_descendant_tree();
    for (pid, _, _) in tree {
        if pid == root {
            continue;
        }
        if let Ok(comm) = std::fs::read_to_string(format!("/proc/{pid}/comm")) {
            if comm.trim() == tag {
                return Some(pid);
            }
        }
    }
    None
}

/// A process's own memory from `/proc/<pid>/smaps_rollup`, in kB: its anonymous memory (heap,
/// page buffers, JS heaps) plus its share of shared memory, the same thing Windows reports as a
/// private working set and Chrome's task manager as the memory footprint. Plain PSS also counts
/// each process's share of mapped program files such as `libcef.so`, which are read-only code
/// the kernel can drop and reload at any time; on Linux that made Ixo look several times larger
/// than on Windows. Kernels older than 5.8 have no `Pss_Anon`, so they keep PSS.
#[cfg(target_os = "linux")]
fn linux_footprint_kb(smaps_rollup: &str) -> Option<u64> {
    let field = |name: &str| {
        smaps_rollup.lines().find_map(|l| {
            l.strip_prefix(name)
                .and_then(|v| v.split_whitespace().next())
                .and_then(|n| n.parse::<u64>().ok())
        })
    };
    match field("Pss_Anon:") {
        Some(anon) => Some(anon.saturating_add(field("Pss_Shmem:").unwrap_or(0))),
        None => field("Pss:"),
    }
}

#[cfg(target_os = "linux")]
fn read_linux_pid_mem_bytes(pid: u32) -> u64 {
    use std::fs;
    let smaps = format!("/proc/{pid}/smaps_rollup");
    if let Ok(txt) = fs::read_to_string(&smaps) {
        if let Some(kb) = linux_footprint_kb(&txt) {
            return kb.saturating_mul(1024);
        }
    }
    let status = format!("/proc/{pid}/status");
    if let Ok(txt) = fs::read_to_string(&status) {
        if let Some(kb) = txt.lines().find_map(|l| {
            l.strip_prefix("VmRSS:")
                .and_then(|v| v.split_whitespace().next())
                .and_then(|n| n.parse::<u64>().ok())
        }) {
            return kb.saturating_mul(1024);
        }
    }
    0
}

#[cfg(target_os = "linux")]
fn snapshot_os_processes(
    cdp_roles: &std::collections::HashMap<u32, String>,
) -> (Vec<OsProcessInfo>, u64, f32, std::collections::HashSet<u32>) {
    use std::collections::HashSet;
    use std::fs;

    let root = std::process::id();
    let now = std::time::Instant::now();
    let clk_tck = unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(1) as f64;
    let (tree, alive) = linux_descendant_tree();
    prune_cpu_samples(&alive);

    let mut out = Vec::with_capacity(tree.len());
    let mut sw_pids = HashSet::new();
    let mut total_mem: u64 = 0;
    let mut total_cpu: f32 = 0.0;

    for (pid, ppid, ticks) in tree {
        let mem_bytes = read_linux_pid_mem_bytes(pid);
        let cpu_percent = update_cpu_percent(pid, ticks, clk_tck, now);
        let args: Vec<String> = fs::read(format!("/proc/{pid}/cmdline"))
            .map(|bytes| {
                bytes
                    .split(|&b| b == 0)
                    .filter(|s| !s.is_empty())
                    .map(|s| String::from_utf8_lossy(s).into_owned())
                    .collect()
            })
            .unwrap_or_default();
        let exe_fallback = args
            .first()
            .and_then(|p| std::path::Path::new(p).file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("ixo");
        let cdp_ty = cdp_roles.get(&pid).map(|s| s.as_str());
        let (mut role, mut name, mut detail) =
            classify_chromium_process(pid, root, &args, cdp_ty, exe_fallback);
        // On Linux, forked zygote children retain "--type=zygote" in /proc/<pid>/cmdline,
        // and Chromium reports both page renderers and ServiceWorker renderers as "renderer"
        // in CDP `SystemInfo.getProcessInfo`. Inspect kernel thread names for BOTH Zygote
        // and Renderer processes so ServiceWorker processes (which ALSO spawn a `Compositor`
        // thread alongside `ServiceWorker t`) are accurately detected.
        if role == ProcessRole::Zygote || role == ProcessRole::Renderer {
            let mut has_gpu = false;
            let mut has_compositor = false;
            let mut has_sw = false;
            let mut has_child_io = false;
            if let Ok(tasks) = fs::read_dir(format!("/proc/{pid}/task")) {
                for t in tasks.flatten() {
                    if let Ok(comm) = fs::read_to_string(t.path().join("comm")) {
                        let c = comm.trim();
                        if c == "GpuWatchdog" || c.starts_with("VizCompositor") || c.ends_with(":gdrv0") {
                            has_gpu = true;
                        } else if c == "Compositor" {
                            has_compositor = true;
                        } else if c.starts_with("ServiceWorker") {
                            has_sw = true;
                        } else if c == "Chrome_ChildIOT" {
                            has_child_io = true;
                        }
                    }
                }
            }
            if has_sw {
                sw_pids.insert(pid);
            }
            if role == ProcessRole::Zygote {
                if has_gpu {
                    role = ProcessRole::Gpu;
                    name = "GPU Process".to_string();
                    detail = "Graphics, Compositor & Video Decode".to_string();
                } else if has_compositor || has_sw {
                    role = ProcessRole::Renderer;
                    name = if has_sw && !has_compositor {
                        "Service Worker Process".to_string()
                    } else {
                        "Renderer Process".to_string()
                    };
                    detail = "Web Content (Blink / V8)".to_string();
                } else if has_child_io {
                    role = ProcessRole::Utility;
                    name = "Utility / Storage Service".to_string();
                    detail = "Sandboxed Chromium Service".to_string();
                } else if let Ok(st) = fs::read_to_string(format!("/proc/{pid}/status")) {
                    let vmsize_kb = st
                        .lines()
                        .find_map(|l| {
                            l.strip_prefix("VmSize:")
                                .and_then(|v| v.split_whitespace().next())
                                .and_then(|n| n.parse::<u64>().ok())
                        })
                        .unwrap_or(0);
                    if vmsize_kb >= 256 * 1024 * 1024 {
                        role = ProcessRole::Renderer;
                        name = "Renderer Process".to_string();
                        detail = "Web Content (Blink / V8)".to_string();
                    }
                }
            }
        }

        total_mem = total_mem.saturating_add(mem_bytes);
        total_cpu += cpu_percent;
        out.push(OsProcessInfo {
            pid,
            ppid,
            role,
            name,
            detail,
            mem_bytes,
            cpu_percent,
            can_kill: pid != root,
        });
    }

    (out, total_mem, total_cpu.clamp(0.0, 100.0), sw_pids)
}

#[cfg(windows)]
fn windows_descendant_tree() -> (Vec<(u32, u32, String)>, std::collections::HashSet<u32>) {
    use std::collections::HashSet;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    let root = std::process::id();
    let mut entries: Vec<(u32, u32, String)> = Vec::new();
    unsafe {
        if let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            let mut entry = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            if Process32FirstW(snap, &mut entry).is_ok() {
                loop {
                    let nul = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let exe = String::from_utf16_lossy(&entry.szExeFile[..nul]);
                    entries.push((entry.th32ProcessID, entry.th32ParentProcessID, exe));
                    if Process32NextW(snap, &mut entry).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
        }
    }

    let root_exe = entries
        .iter()
        .find(|e| e.0 == root)
        .map(|e| e.2.clone())
        .unwrap_or_else(|| "ixo.exe".to_string());
    let root_ppid = entries.iter().find(|e| e.0 == root).map(|e| e.1).unwrap_or(0);

    let mut list = vec![(root, root_ppid, root_exe)];
    let mut seen = HashSet::new();
    seen.insert(root);
    let mut i = 0;
    while i < list.len() {
        let parent = list[i].0;
        for (pid, ppid, exe) in &entries {
            if *ppid == parent && *pid != parent && seen.insert(*pid) {
                list.push((*pid, *ppid, exe.clone()));
            }
        }
        i += 1;
    }
    (list, seen)
}

#[cfg(windows)]
fn snapshot_os_processes(
    cdp_roles: &std::collections::HashMap<u32, String>,
) -> (Vec<OsProcessInfo>, u64, f32, std::collections::HashSet<u32>) {
    use windows::Win32::Foundation::{CloseHandle, FILETIME};
    use windows::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    let root = std::process::id();
    let now = std::time::Instant::now();
    let (tree, alive) = windows_descendant_tree();
    prune_cpu_samples(&alive);
    let mut out = Vec::with_capacity(tree.len());
    let mut total_mem: u64 = 0;
    let mut total_cpu: f32 = 0.0;

    let ft_to_u64 = |ft: FILETIME| -> u64 {
        ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
    };

    for (pid, ppid, exe) in tree {
        let mut mem_bytes: u64 = 0;
        let mut cpu_percent: f32 = 0.0;
        unsafe {
            if let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                mem_bytes = read_windows_pid_private_ws(handle);
                let mut creation = FILETIME::default();
                let mut exit = FILETIME::default();
                let mut kernel = FILETIME::default();
                let mut user = FILETIME::default();
                if GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user).is_ok()
                {
                    let ticks_100ns = ft_to_u64(kernel).saturating_add(ft_to_u64(user));
                    cpu_percent = update_cpu_percent(pid, ticks_100ns, 10_000_000.0, now);
                }
                let _ = CloseHandle(handle);
            }
        }
        let cdp_ty = cdp_roles.get(&pid).map(|s| s.as_str());
        let (role, name, detail) = classify_chromium_process(pid, root, &[], cdp_ty, &exe);
        total_mem = total_mem.saturating_add(mem_bytes);
        total_cpu += cpu_percent;
        out.push(OsProcessInfo {
            pid,
            ppid,
            role,
            name,
            detail,
            mem_bytes,
            cpu_percent,
            can_kill: pid != root,
        });
    }

    (
        out,
        total_mem,
        total_cpu.clamp(0.0, 100.0),
        std::collections::HashSet::new(),
    )
}

#[cfg(target_os = "macos")]
fn macos_descendant_tree() -> (
    Vec<(u32, u32, f32, u64, Vec<String>)>,
    std::collections::HashSet<u32>,
) {
    use std::collections::{HashMap, HashSet};
    use std::process::Command;

    let root = std::process::id();
    let Ok(output) = Command::new("ps")
        .args(["-axo", "pid=,ppid=,pcpu=,rss=,args="])
        .output()
    else {
        return (Vec::new(), HashSet::new());
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    let mut rows: HashMap<u32, (u32, f32, u64, Vec<String>)> = HashMap::new();

    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(pid) = parts.next().and_then(|s| s.parse::<u32>().ok()) else {
            continue;
        };
        let Some(ppid) = parts.next().and_then(|s| s.parse::<u32>().ok()) else {
            continue;
        };
        let pcpu = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
        let rss_kb = parts.next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
        let args: Vec<String> = parts.map(|s| s.to_string()).collect();
        children.entry(ppid).or_default().push(pid);
        rows.insert(pid, (ppid, pcpu, rss_kb.saturating_mul(1024), args));
    }

    let mut pids = vec![root];
    let mut seen = HashSet::new();
    seen.insert(root);
    let mut i = 0;
    while i < pids.len() {
        let p = pids[i];
        if let Some(kids) = children.get(&p) {
            for &k in kids {
                if k != p && seen.insert(k) {
                    pids.push(k);
                }
            }
        }
        i += 1;
    }

    let list = pids
        .into_iter()
        .filter_map(|pid| {
            rows.remove(&pid)
                .map(|(ppid, pcpu, mem, args)| (pid, ppid, pcpu, mem, args))
        })
        .collect();
    (list, seen)
}

#[cfg(target_os = "macos")]
fn snapshot_os_processes(
    cdp_roles: &std::collections::HashMap<u32, String>,
) -> (Vec<OsProcessInfo>, u64, f32, std::collections::HashSet<u32>) {
    let root = std::process::id();
    let cores = logical_cpu_count() as f32;
    let (tree, _) = macos_descendant_tree();
    let mut out = Vec::with_capacity(tree.len());
    let mut total_mem: u64 = 0;
    let mut total_cpu: f32 = 0.0;

    for (pid, ppid, pcpu, mem_bytes, args) in tree {
        let cpu_percent = (pcpu / cores).clamp(0.0, 100.0);
        let exe_fallback = args
            .first()
            .and_then(|p| std::path::Path::new(p).file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("ixo");
        let cdp_ty = cdp_roles.get(&pid).map(|s| s.as_str());
        let (role, name, detail) =
            classify_chromium_process(pid, root, &args, cdp_ty, exe_fallback);
        total_mem = total_mem.saturating_add(mem_bytes);
        total_cpu += cpu_percent;
        out.push(OsProcessInfo {
            pid,
            ppid,
            role,
            name,
            detail,
            mem_bytes,
            cpu_percent,
            can_kill: pid != root,
        });
    }

    (
        out,
        total_mem,
        total_cpu.clamp(0.0, 100.0),
        std::collections::HashSet::new(),
    )
}

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
fn snapshot_os_processes(
    _cdp_roles: &std::collections::HashMap<u32, String>,
) -> (Vec<OsProcessInfo>, u64, f32, std::collections::HashSet<u32>) {
    (Vec::new(), 0, 0.0, std::collections::HashSet::new())
}

/// Gently releases clean/unreferenced working-set pages on Windows or malloc arena pages on
/// Linux without suspending tabs, WebSockets, or background notifications.
pub fn trim_os_working_sets() {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::ProcessStatus::K32EmptyWorkingSet;
        use windows::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
        };
        let (tree, _) = windows_descendant_tree();
        for (pid, _, _) in tree {
            unsafe {
                if let Ok(handle) = OpenProcess(
                    PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION,
                    false,
                    pid,
                ) {
                    let _ = K32EmptyWorkingSet(handle);
                    let _ = CloseHandle(handle);
                }
            }
        }
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        extern "C" {
            fn malloc_trim(pad: usize) -> std::os::raw::c_int;
        }
        unsafe {
            let _ = malloc_trim(0);
        }
    }
}

/// Like `trim_os_working_sets`, and on Linux with swap or zram also pushes cold pages of Ixo
/// out to swap. Only for when Ixo is in the background: pages pushed out while the user is
/// working have to come back from swap right away, which made Ixo sluggish (Fedora uses zram
/// by default), most of all right after startup.
pub fn trim_os_working_sets_in_background() {
    trim_os_working_sets();
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    linux_reclaim_idle_pages();
}

#[cfg(target_os = "linux")]
fn linux_has_active_swap() -> bool {
    std::fs::read_to_string("/proc/swaps")
        .map(|txt| txt.lines().skip(1).any(|l| !l.trim().is_empty()))
        .unwrap_or(false)
}

#[cfg(target_os = "linux")]
fn is_reclaimable_cgroup_scope_path(cgroup_rel: &str) -> bool {
    let trimmed = cgroup_rel.trim().trim_end_matches('/');
    let Some(leaf) = trimmed.rsplit('/').next() else {
        return false;
    };
    let lower = leaf.to_ascii_lowercase();
    if lower.is_empty() || lower.starts_with("session-") {
        return false;
    }
    lower.ends_with(".scope") || lower.ends_with(".service")
}

#[cfg(target_os = "linux")]
fn cgroup_procs_owned_by(procs_txt: &str, own_pids: &std::collections::HashSet<u32>) -> bool {
    let mut saw_any = false;
    for line in procs_txt.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(pid) = trimmed.parse::<u32>() else {
            return false;
        };
        if !own_pids.contains(&pid) {
            return false;
        }
        saw_any = true;
    }
    saw_any
}

#[cfg(target_os = "linux")]
fn linux_reclaim_idle_pages() {
    if !linux_has_active_swap() {
        return;
    }
    // Prefer cgroup v2 memory.reclaim ONLY when Ixo exclusively owns its systemd scope/service
    // (every PID in cgroup.procs belongs to Ixo's process tree; handles desktop-assigned names
    // like `app-org.chromium.Chromium-<pid>.scope` while strictly rejecting shared terminal,
    // IDE, or desktop `session-*.scope` cgroups).
    if let Ok(cg) = std::fs::read_to_string("/proc/self/cgroup") {
        if let Some(rel) = cg.lines().find_map(|l| l.strip_prefix("0::")) {
            let rel = rel.trim();
            if is_reclaimable_cgroup_scope_path(rel) {
                let procs_path = format!("/sys/fs/cgroup{rel}/cgroup.procs");
                let (_, own_pids) = linux_descendant_tree();
                if let Ok(procs_txt) = std::fs::read_to_string(&procs_path) {
                    if cgroup_procs_owned_by(&procs_txt, &own_pids) {
                        let reclaim_path = format!("/sys/fs/cgroup{rel}/memory.reclaim");
                        if let Ok(mut f) =
                            std::fs::OpenOptions::new().write(true).open(&reclaim_path)
                        {
                            use std::io::Write;
                            let footprint = process_tree_memory_bytes();
                            let target = (footprint / 2).clamp(32 * 1024 * 1024, 256 * 1024 * 1024);
                            let _ = write!(f, "{target}");
                            return;
                        }
                    }
                }
            }
        }
    }
    // Fallback when launched from a shared terminal/IDE scope: gently hint the kernel to
    // page out cold private anonymous mappings of this process only (never touches other apps).
    if let Ok(maps) = std::fs::read_to_string("/proc/self/maps") {
        for line in maps.lines() {
            let mut parts = line.split_whitespace();
            let Some(range) = parts.next() else { continue };
            let Some(perms) = parts.next() else { continue };
            let _offset = parts.next();
            let _dev = parts.next();
            let Some(inode) = parts.next() else { continue };
            let pathname = parts.next().unwrap_or("");
            if perms != "rw-p" || inode != "0" {
                continue;
            }
            if !pathname.is_empty() && pathname != "[heap]" {
                continue;
            }
            let Some((start_hex, end_hex)) = range.split_once('-') else {
                continue;
            };
            let (Ok(start), Ok(end)) = (
                usize::from_str_radix(start_hex, 16),
                usize::from_str_radix(end_hex, 16),
            ) else {
                continue;
            };
            let len = end.saturating_sub(start);
            if len < 64 * 1024 || len > 256 * 1024 * 1024 {
                continue;
            }
            unsafe {
                let _ = libc::madvise(start as *mut libc::c_void, len, libc::MADV_PAGEOUT);
            }
        }
    }
}

/// Enriches every `ProcessRole::Renderer` OS process with exact ownership derived from:
/// 1. Native CEF IPC (`RENDERER_PID_MAP`: exact `tab_id -> (pid, host, is_devtools)`)
/// 2. Linux `ServiceWorker` kernel thread scan (`sw_pids`) + active CDP `service_worker` targets
/// 3. Chrome Extension names (`ExtensionStore`) and cross-origin OOPIF iframe CDP targets
pub(crate) fn enrich_renderer_process_labels(
    processes: &mut [OsProcessInfo],
    pid_owners: &std::collections::HashMap<u32, Vec<(u64, String, bool)>>,
    cdp_targets: &[crate::engine::cdp_mem::CdpTargetInfo],
    sw_pids: &std::collections::HashSet<u32>,
    ext_names_by_id: &std::collections::HashMap<String, String>,
) {
    use std::collections::HashSet;

    let mut owned_hosts: HashSet<String> = HashSet::new();
    for owners in pid_owners.values() {
        for (_, h, is_dt) in owners {
            if !is_dt && !h.is_empty() {
                owned_hosts.insert(h.clone());
            }
        }
    }

    let mut sw_hosts: Vec<String> = Vec::new();
    let mut sw_ext_names: Vec<String> = Vec::new();
    let mut unowned_iframe_hosts: Vec<String> = Vec::new();
    for t in cdp_targets {
        match t.kind.as_str() {
            "service_worker" | "shared_worker" => {
                if let Some(rest) = t.url.strip_prefix("chrome-extension://") {
                    let ext_id = rest.split('/').next().unwrap_or("");
                    let label = ext_names_by_id
                        .get(ext_id)
                        .cloned()
                        .unwrap_or_else(|| ext_id.to_string());
                    if !label.is_empty() && !sw_ext_names.contains(&label) {
                        sw_ext_names.push(label);
                    }
                } else if let Some(host) = crate::filter::extract_host_lower(&t.url) {
                    if !sw_hosts.contains(&host) {
                        sw_hosts.push(host);
                    }
                }
            }
            "iframe" => {
                if let Some(host) = crate::filter::extract_host_lower(&t.url) {
                    if !owned_hosts.contains(&host) && !unowned_iframe_hosts.contains(&host) {
                        unowned_iframe_hosts.push(host);
                    }
                }
            }
            _ => {}
        }
    }

    let unowned_non_sw_renderers = processes
        .iter()
        .filter(|p| {
            p.role == ProcessRole::Renderer
                && !pid_owners.contains_key(&p.pid)
                && !sw_pids.contains(&p.pid)
                && p.name != "Extension Process"
        })
        .count();

    for proc in processes.iter_mut() {
        if proc.role != ProcessRole::Renderer {
            continue;
        }
        if let Some(owners) = pid_owners.get(&proc.pid) {
            if !owners.is_empty() {
                let all_devtools = owners.iter().all(|(_, _, is_dt)| *is_dt);
                if all_devtools {
                    proc.name = "DevTools Process".to_string();
                    proc.detail = "Built-in Chromium DevTools Inspector".to_string();
                    continue;
                }
                let mut hosts: Vec<String> = Vec::new();
                for (_, host, is_dt) in owners {
                    if !*is_dt && !host.is_empty() && !hosts.contains(host) {
                        hosts.push(host.clone());
                    }
                }
                if hosts.is_empty() {
                    proc.name = "Renderer · Loading…".to_string();
                    proc.detail = "Web Content (Blink / V8)".to_string();
                } else if hosts.len() == 1 {
                    proc.name = format!("Renderer · {}", hosts[0]);
                    if owners.len() > 1 {
                        proc.detail = format!(
                            "Web Content · {} views sharing site process",
                            owners.len()
                        );
                    } else if sw_pids.contains(&proc.pid) {
                        proc.detail =
                            format!("Web Content + Service Worker · {}", hosts[0]);
                    } else {
                        proc.detail = format!("Web Content · {} (Blink / V8)", hosts[0]);
                    }
                } else {
                    proc.name = format!("Renderer · {} (+{})", hosts[0], hosts.len() - 1);
                    proc.detail = format!("Shared Renderer · {}", hosts.join(", "));
                }
                continue;
            }
        }

        if proc.name == "Extension Process" {
            if sw_ext_names.len() == 1 {
                proc.name = format!("Extension · {}", sw_ext_names[0]);
                proc.detail = "Sandboxed Chrome Extension".to_string();
            } else if !sw_ext_names.is_empty() {
                proc.detail = format!("Extensions · {}", sw_ext_names.join(", "));
            }
            continue;
        }

        if sw_pids.contains(&proc.pid) {
            if sw_hosts.len() == 1 && sw_ext_names.is_empty() {
                proc.name = format!("Service Worker · {}", sw_hosts[0]);
                proc.detail = "Background Service Worker (Blink / V8)".to_string();
            } else if sw_ext_names.len() == 1 && sw_hosts.is_empty() {
                proc.name = format!("Extension · {}", sw_ext_names[0]);
                proc.detail = "Extension Service Worker".to_string();
            } else {
                proc.name = "Service Worker Process".to_string();
                let mut all_labels = sw_hosts.clone();
                all_labels.extend(sw_ext_names.iter().cloned());
                if !all_labels.is_empty() {
                    proc.detail = format!("Active Service Workers · {}", all_labels.join(", "));
                } else {
                    proc.detail = "Background Service Worker (Blink / V8)".to_string();
                }
            }
            continue;
        }

        if !unowned_iframe_hosts.is_empty() {
            if unowned_non_sw_renderers == 1 && unowned_iframe_hosts.len() == 1 {
                proc.name = format!("Renderer · {} (Subframe)", unowned_iframe_hosts[0]);
                proc.detail = "Cross-Origin Subframe (OOPIF)".to_string();
            } else {
                proc.name = "Background Renderer".to_string();
                proc.detail = format!("Subframes / Unassigned · {}", unowned_iframe_hosts.join(", "));
            }
        } else {
            proc.name = "Background Renderer (Unassigned)".to_string();
            proc.detail = "Idle, Speculative, or Detached Renderer".to_string();
        }
    }
}

/// Captures a 100% real snapshot of all OS processes in Ixo's process tree and all live
/// Chromium CDP targets (pages, subframes, workers, service workers).
pub fn snapshot_task_manager(cdp_port: u16) -> TaskManagerSnapshot {
    let (cdp_targets, cdp_roles) = crate::engine::cdp_mem::fetch_task_manager_cdp(cdp_port);
    let (mut processes, total_mem_bytes, total_cpu_percent, sw_pids) =
        snapshot_os_processes(&cdp_roles);
    let pid_owners = crate::engine::pid_owners_snapshot();
    let tab_pids: std::collections::HashMap<u64, u32> = crate::engine::renderer_pid_snapshot()
        .into_iter()
        .map(|(tid, (pid, _))| (tid, pid))
        .collect();
    let ext_names_by_id: std::collections::HashMap<String, String> =
        crate::browser::extensions::ExtensionStore::snapshot()
            .into_iter()
            .map(|e| (e.id, e.name))
            .collect();
    enrich_renderer_process_labels(
        &mut processes,
        &pid_owners,
        &cdp_targets,
        &sw_pids,
        &ext_names_by_id,
    );
    TaskManagerSnapshot {
        processes,
        cdp_targets,
        tab_pids,
        total_mem_bytes,
        total_cpu_percent,
        captured_at: std::time::Instant::now(),
    }
}

/// Safely terminates a real child OS process belonging to this Ixo instance.
/// Strictly refuses to terminate the main browser process or any PID outside Ixo's process tree.
pub fn terminate_child_process(pid: u32) -> Result<(), String> {
    let root = std::process::id();
    if pid == 0 || pid == root {
        return Err("Cannot terminate the main Ixo browser process.".to_string());
    }

    #[cfg(target_os = "linux")]
    let is_descendant = linux_descendant_tree().1.contains(&pid);
    #[cfg(windows)]
    let is_descendant = windows_descendant_tree().1.contains(&pid);
    #[cfg(target_os = "macos")]
    let is_descendant = macos_descendant_tree().1.contains(&pid);
    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
    let is_descendant = false;

    if !is_descendant {
        return Err(format!("PID {pid} is not an active Ixo child process."));
    }

    #[cfg(unix)]
    {
        let rc = unsafe { libc::kill(pid as libc::pid_t, libc::SIGTERM) };
        if rc == 0 {
            Ok(())
        } else {
            Err(format!(
                "Failed to terminate PID {pid}: {}",
                std::io::Error::last_os_error()
            ))
        }
    }

    #[cfg(windows)]
    {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
        unsafe {
            let handle = OpenProcess(PROCESS_TERMINATE, false, pid)
                .map_err(|e| format!("Failed to open PID {pid}: {e}"))?;
            let res = TerminateProcess(handle, 1)
                .map_err(|e| format!("Failed to terminate PID {pid}: {e}"));
            let _ = CloseHandle(handle);
            res
        }
    }

    #[cfg(not(any(unix, windows)))]
    {
        Err("Process termination unsupported on this platform.".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_footprint_leaves_out_program_files() {
        let modern = "Rss: 358452 kB\nPss: 235697 kB\nPss_Anon: 112436 kB\nPss_File: 120708 kB\nPss_Shmem: 2553 kB\n";
        assert_eq!(linux_footprint_kb(modern), Some(112436 + 2553));
        let old_kernel = "Rss: 358452 kB\nPss: 235697 kB\n";
        assert_eq!(linux_footprint_kb(old_kernel), Some(235697));
        assert_eq!(linux_footprint_kb(""), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn cgroup_ownership_accepts_dedicated_chromium_scope_and_rejects_session_scope() {
        use std::collections::HashSet;

        assert!(is_reclaimable_cgroup_scope_path(
            "/user.slice/user-1000.slice/user@1000.service/app.slice/app-ixo-12345.scope"
        ));
        assert!(is_reclaimable_cgroup_scope_path(
            "/user.slice/user-1000.slice/user@1000.service/app.slice/app-org.chromium.Chromium-29755.scope"
        ));
        assert!(is_reclaimable_cgroup_scope_path(
            "/user.slice/user-1000.slice/user@1000.service/app.slice/ixo.service"
        ));
        assert!(!is_reclaimable_cgroup_scope_path(
            "/user.slice/user-1000.slice/session-2.scope"
        ));
        assert!(!is_reclaimable_cgroup_scope_path("/"));

        let own: HashSet<u32> = [29755, 29945].into_iter().collect();
        assert!(cgroup_procs_owned_by("29755\n29945\n", &own));
        // Shared IDE/terminal scope containing any foreign PID must be rejected.
        assert!(!cgroup_procs_owned_by("108431\n29755\n29945\n", &own));
        assert!(!cgroup_procs_owned_by("", &own));
    }

    #[test]
    fn classify_chromium_cmdline_identifies_roles() {
        let (role, name, _) = classify_chromium_process(
            200,
            100,
            &["ixo".into(), "--type=gpu-process".into()],
            None,
            "ixo",
        );
        assert_eq!(role, ProcessRole::Gpu);
        assert_eq!(name, "GPU Process");

        let (role, name, _) = classify_chromium_process(
            201,
            100,
            &[
                "ixo".into(),
                "--type=utility".into(),
                "--utility-sub-type=network.mojom.NetworkService".into(),
            ],
            None,
            "ixo",
        );
        assert_eq!(role, ProcessRole::NetworkService);
        assert_eq!(name, "Network Service");

        let (role, name, _) = classify_chromium_process(
            202,
            100,
            &["ixo".into(), "--type=renderer".into()],
            None,
            "ixo",
        );
        assert_eq!(role, ProcessRole::Renderer);
        assert_eq!(name, "Renderer Process");

        let (role, name, _) = classify_chromium_process(100, 100, &[], None, "ixo");
        assert_eq!(role, ProcessRole::BrowserMain);
        assert_eq!(name, "Ixo Browser Core");

        // Windows/CDP fallback when cmdline args are empty
        let (role, name, _) =
            classify_chromium_process(300, 100, &[], Some("GPU"), "ixo.exe");
        assert_eq!(role, ProcessRole::Gpu);
        assert_eq!(name, "GPU Process");

        // Linux forked zygote children retain --type=zygote in /proc/<pid>/cmdline;
        // Chromium's CDP role must override "zygote" so GPU/Renderers show their true role.
        let (role, name, _) = classify_chromium_process(
            401,
            100,
            &["ixo".into(), "--type=zygote".into()],
            Some("renderer"),
            "ixo",
        );
        assert_eq!(role, ProcessRole::Renderer);
        assert_eq!(name, "Renderer Process");

        let (role, name, _) = classify_chromium_process(
            402,
            100,
            &["ixo".into(), "--type=zygote".into()],
            Some("GPU"),
            "ixo",
        );
        assert_eq!(role, ProcessRole::Gpu);
        assert_eq!(name, "GPU Process");

        let (role, name, _) = classify_chromium_process(
            403,
            100,
            &["ixo".into(), "--type=zygote".into()],
            Some("storage.mojom.StorageService"),
            "ixo",
        );
        assert_eq!(role, ProcessRole::StorageService);
        assert_eq!(name, "Storage Service");
    }

    #[test]
    fn terminate_child_process_refuses_self_and_non_descendant() {
        let self_pid = std::process::id();
        assert!(terminate_child_process(self_pid).is_err());
        assert!(terminate_child_process(0).is_err());
        assert!(terminate_child_process(1).is_err());
    }

    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn prune_cpu_samples_evicts_dead_pids_and_keeps_active_pids() {
        use std::collections::HashSet;
        let now = std::time::Instant::now();
        let live_pid = 999_991u32;
        let dead_pid = 999_992u32;
        {
            let mut guard = cpu_samples_map().lock().unwrap();
            guard.insert(live_pid, (10, now));
            guard.insert(dead_pid, (20, now));
        }
        let mut active = HashSet::new();
        active.insert(live_pid);
        prune_cpu_samples(&active);
        let guard = cpu_samples_map().lock().unwrap();
        assert!(guard.contains_key(&live_pid));
        assert!(!guard.contains_key(&dead_pid));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_snapshot_includes_current_process_with_real_memory() {
        let snap = snapshot_task_manager(0);
        let self_pid = std::process::id();
        let main = snap.processes.iter().find(|p| p.pid == self_pid);
        assert!(main.is_some(), "snapshot must include current process");
        let main = main.unwrap();
        assert_eq!(main.role, ProcessRole::BrowserMain);
        assert!(!main.can_kill);
        assert!(main.mem_bytes > 0, "real memory should be non-zero");
        assert!(snap.total_mem_bytes >= main.mem_bytes);
    }
}

/// Installed physical memory in MiB, or `None` when it cannot be read.
pub fn total_physical_memory_mb() -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        let txt = std::fs::read_to_string("/proc/meminfo").ok()?;
        let kb = txt.lines().find_map(|l| {
            l.strip_prefix("MemTotal:")
                .and_then(|v| v.split_whitespace().next())
                .and_then(|n| n.parse::<u64>().ok())
        })?;
        Some(kb / 1024)
    }
    #[cfg(target_os = "macos")]
    {
        let mut bytes: u64 = 0;
        let mut len = std::mem::size_of::<u64>();
        let rc = unsafe {
            libc::sysctlbyname(
                b"hw.memsize\0".as_ptr() as *const libc::c_char,
                &mut bytes as *mut u64 as *mut libc::c_void,
                &mut len,
                std::ptr::null_mut(),
                0,
            )
        };
        (rc == 0 && bytes > 0).then(|| bytes / (1024 * 1024))
    }
    #[cfg(windows)]
    {
        #[repr(C)]
        struct MemoryStatusEx {
            length: u32,
            memory_load: u32,
            total_phys: u64,
            avail_phys: u64,
            total_page_file: u64,
            avail_page_file: u64,
            total_virtual: u64,
            avail_virtual: u64,
            avail_extended_virtual: u64,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
        }
        let mut status = MemoryStatusEx {
            length: std::mem::size_of::<MemoryStatusEx>() as u32,
            memory_load: 0,
            total_phys: 0,
            avail_phys: 0,
            total_page_file: 0,
            avail_page_file: 0,
            total_virtual: 0,
            avail_virtual: 0,
            avail_extended_virtual: 0,
        };
        let ok = unsafe { GlobalMemoryStatusEx(&mut status) } != 0;
        (ok && status.total_phys > 0).then(|| status.total_phys / (1024 * 1024))
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        None
    }
}

/// Renderer process ceiling (`--renderer-process-limit`).
///
/// Hardcoding this to 1–2 while `max_active_tabs` (default 3) plus exempt tabs
/// (`never_hibernate_hosts`, playing audio, pinned) keep 3–5 sites awake forces transient
/// heavy tabs (Google Docs, video sites, GitHub) into the same OS renderer process as
/// long-lived tabs like WhatsApp Web or YouTube. When the transient tabs hibernate, the
/// shared OS process cannot exit and retains fragmented V8/PartitionAlloc/glibc memory
/// indefinitely. Scaling above `max_active_tabs` lets each site run in its own isolated
/// process (with `--process-per-site` still sharing same-site tabs) so hibernation truly
/// terminates the OS process and returns 100% of its RAM.
pub fn renderer_process_limit(eco: bool, max_active_tabs: usize, total_ram_mb: Option<u64>) -> u32 {
    if eco {
        return max_active_tabs.saturating_add(2).clamp(4, 6) as u32;
    }
    match total_ram_mb {
        Some(ram) if ram < 6 * 1024 => max_active_tabs.saturating_add(2).clamp(4, 6) as u32,
        Some(ram) if ram < 12 * 1024 => max_active_tabs.saturating_add(3).clamp(6, 8) as u32,
        Some(_) => max_active_tabs.saturating_add(4).clamp(6, 10) as u32,
        None => max_active_tabs.saturating_add(3).clamp(6, 8) as u32,
    }
}

/// V8 old-space cap (`--max-old-space-size`, MiB) per V8 isolate in renderer processes.
///
/// Normal Mode stays at 640 MB on >=12 GB systems so heavy web apps (WhatsApp Web, Figma,
/// Google Docs, Canva) never GC-stutter or OOM, while Eco Mode tightens to 320 / 384 MB.
pub fn renderer_js_heap_limit_mb(eco: bool, total_ram_mb: Option<u64>) -> u32 {
    match (eco, total_ram_mb) {
        (_, None) => 512,
        (true, Some(ram)) if ram < 6 * 1024 => 320,
        (true, Some(_)) => 384,
        (false, Some(ram)) if ram < 6 * 1024 => 448,
        (false, Some(ram)) if ram < 12 * 1024 => 512,
        (false, Some(_)) => 640,
    }
}

/// V8 young-generation semi-space cap (`--max-semi-space-size`, MiB) per isolate.
///
/// Cuts per-isolate nursery footprint in multi-worker SPAs (e.g. WhatsApp Web runs 10+
/// DedicatedWorkers, each with its own V8 isolate).
pub fn renderer_semi_space_limit_mb(eco: bool) -> u32 {
    if eco {
        4
    } else {
        8
    }
}

/// GPU tile memory budget (`force-gpu-mem-available-mb`). Balances smooth scrolling on
/// HiDPI displays against keeping the GPU process lean on Compatibility/OSR setups.
pub fn gpu_memory_budget_mb(eco: bool, total_ram_mb: Option<u64>) -> u32 {
    match (eco, total_ram_mb) {
        (true, _) => 64,
        (false, None) => 128,
        (false, Some(ram)) if ram < 6 * 1024 => 96,
        (false, Some(ram)) if ram < 12 * 1024 => 128,
        (false, Some(_)) => 192,
    }
}

/// Caps Chromium's discardable GPU texture/glyph cache (`--force-gpu-mem-discardable-limit-mb`)
/// so GPU shared memory stops ratcheting upward indefinitely across tab switches.
pub fn gpu_discardable_limit_mb(eco: bool, total_ram_mb: Option<u64>) -> u32 {
    match (eco, total_ram_mb) {
        (true, _) => 48,
        (false, Some(ram)) if ram >= 12 * 1024 => 96,
        (false, _) => 64,
    }
}

/// Caps Skia's GPU/CPU resource cache (`--skia-resource-cache-limit-mb`).
pub fn skia_resource_cache_limit_mb(eco: bool) -> u32 {
    if eco {
        32
    } else {
        64
    }
}

/// Caps Blink's decoded image bitmap cache (`--max-decoded-image-size-mb`) so image-heavy
/// chat apps, feeds, and manga/media pages drop off-screen decoded bitmaps promptly.
pub fn decoded_image_cache_limit_mb(eco: bool) -> u32 {
    if eco {
        32
    } else {
        64
    }
}

#[cfg(test)]
mod heap_limit_tests {
    use super::*;

    #[test]
    fn renderer_process_limit_scales_above_active_tabs_without_co_locating_all_sites() {
        assert_eq!(renderer_process_limit(false, 3, Some(4 * 1024)), 5);
        assert_eq!(renderer_process_limit(false, 3, Some(8 * 1024)), 6);
        assert_eq!(renderer_process_limit(false, 3, Some(16 * 1024)), 7);
        assert_eq!(renderer_process_limit(false, 8, Some(24 * 1024)), 10);
        assert_eq!(renderer_process_limit(true, 3, Some(16 * 1024)), 5);
        assert_eq!(renderer_process_limit(true, 1, Some(4 * 1024)), 4);
        assert_eq!(renderer_process_limit(false, 3, None), 6);
    }

    #[test]
    fn heap_limit_and_semi_space_stay_balanced_across_ram_tiers() {
        assert_eq!(renderer_js_heap_limit_mb(false, Some(4 * 1024)), 448);
        assert_eq!(renderer_js_heap_limit_mb(false, Some(8 * 1024)), 512);
        assert_eq!(renderer_js_heap_limit_mb(false, Some(16 * 1024)), 640);
        assert_eq!(renderer_js_heap_limit_mb(true, Some(4 * 1024)), 320);
        assert_eq!(renderer_js_heap_limit_mb(true, Some(16 * 1024)), 384);
        assert_eq!(renderer_js_heap_limit_mb(false, None), 512);
        assert_eq!(renderer_semi_space_limit_mb(false), 8);
        assert_eq!(renderer_semi_space_limit_mb(true), 4);
        assert!(total_physical_memory_mb().unwrap_or(1) > 0);
    }

    #[test]
    fn gpu_and_cache_budgets_scale_with_ram_and_eco() {
        assert_eq!(gpu_memory_budget_mb(true, Some(32 * 1024)), 64);
        assert_eq!(gpu_memory_budget_mb(false, Some(4 * 1024)), 96);
        assert_eq!(gpu_memory_budget_mb(false, Some(8 * 1024)), 128);
        assert_eq!(gpu_memory_budget_mb(false, Some(16 * 1024)), 192);
        assert_eq!(gpu_memory_budget_mb(false, None), 128);

        assert_eq!(gpu_discardable_limit_mb(true, Some(16 * 1024)), 48);
        assert_eq!(gpu_discardable_limit_mb(false, Some(8 * 1024)), 64);
        assert_eq!(gpu_discardable_limit_mb(false, Some(16 * 1024)), 96);
        assert_eq!(gpu_discardable_limit_mb(false, None), 64);

        assert_eq!(skia_resource_cache_limit_mb(true), 32);
        assert_eq!(skia_resource_cache_limit_mb(false), 64);
        assert_eq!(decoded_image_cache_limit_mb(true), 32);
        assert_eq!(decoded_image_cache_limit_mb(false), 64);
    }

    #[test]
    fn renderer_process_label_enrichment_identifies_tabs_devtools_sws_and_subframes() {
        use std::collections::{HashMap, HashSet};

        let mut procs = vec![
            OsProcessInfo {
                pid: 1001,
                ppid: 1000,
                role: ProcessRole::Renderer,
                name: "Renderer Process".into(),
                detail: "Web Content (Blink / V8)".into(),
                mem_bytes: 300_000_000,
                cpu_percent: 1.0,
                can_kill: true,
            },
            OsProcessInfo {
                pid: 1002,
                ppid: 1000,
                role: ProcessRole::Renderer,
                name: "Renderer Process".into(),
                detail: "Web Content (Blink / V8)".into(),
                mem_bytes: 120_000_000,
                cpu_percent: 0.2,
                can_kill: true,
            },
            OsProcessInfo {
                pid: 1003,
                ppid: 1000,
                role: ProcessRole::Renderer,
                name: "Renderer Process".into(),
                detail: "Web Content (Blink / V8)".into(),
                mem_bytes: 80_000_000,
                cpu_percent: 0.0,
                can_kill: true,
            },
            OsProcessInfo {
                pid: 1004,
                ppid: 1000,
                role: ProcessRole::Renderer,
                name: "Renderer Process".into(),
                detail: "Web Content (Blink / V8)".into(),
                mem_bytes: 40_000_000,
                cpu_percent: 0.0,
                can_kill: true,
            },
        ];

        let mut owners: HashMap<u32, Vec<(u64, String, bool)>> = HashMap::new();
        owners.insert(1001, vec![(1, "web.whatsapp.com".into(), false)]);
        owners.insert(1003, vec![(99, "devtools".into(), true)]);

        let targets = vec![
            crate::engine::cdp_mem::CdpTargetInfo {
                id: "sw1".into(),
                kind: "service_worker".into(),
                title: String::new(),
                url: "https://web.whatsapp.com/sw.js".into(),
                parent_id: None,
                js_heap_bytes: 0,
            },
            crate::engine::cdp_mem::CdpTargetInfo {
                id: "if1".into(),
                kind: "iframe".into(),
                title: String::new(),
                url: "https://accounts.google.com/rotate".into(),
                parent_id: None,
                js_heap_bytes: 0,
            },
        ];
        let mut sw_pids = HashSet::new();
        sw_pids.insert(1002);

        enrich_renderer_process_labels(&mut procs, &owners, &targets, &sw_pids, &HashMap::new());
        assert_eq!(procs[0].name, "Renderer · web.whatsapp.com");
        assert_eq!(procs[1].name, "Service Worker · web.whatsapp.com");
        assert_eq!(procs[2].name, "DevTools Process");
        assert_eq!(procs[3].name, "Renderer · accounts.google.com (Subframe)");
    }
}

static TREE_MEM_LATEST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static TREE_MEM_IN_FLIGHT: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Measures the browser's process-tree memory on a worker thread instead of the UI thread.
/// Walking `/proc` + `smaps_rollup` (Linux) or a ToolHelp snapshot (Windows) takes several
/// milliseconds on slow laptops, which used to cost a dropped frame every few seconds.
/// At most one measurement runs at a time; read the result with
/// `latest_process_tree_memory_bytes`.
pub fn request_process_tree_memory_refresh() {
    use std::sync::atomic::Ordering;
    if TREE_MEM_IN_FLIGHT.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("ixo-mem-sample".into())
        .spawn(|| {
            let bytes = process_tree_memory_bytes();
            TREE_MEM_LATEST.store(bytes, Ordering::Release);
            TREE_MEM_IN_FLIGHT.store(false, Ordering::Release);
        });
    if spawned.is_err() {
        TREE_MEM_IN_FLIGHT.store(false, Ordering::Release);
    }
}

/// Most recent background measurement (0 until the first one finishes).
pub fn latest_process_tree_memory_bytes() -> u64 {
    TREE_MEM_LATEST.load(std::sync::atomic::Ordering::Acquire)
}
