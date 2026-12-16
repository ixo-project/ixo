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
            if let Some(kb) = txt.lines().find_map(|l| {
                l.strip_prefix("Pss:")
                    .and_then(|v| v.split_whitespace().next())
                    .and_then(|n| n.parse::<u64>().ok())
            }) {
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
pub fn process_tree_memory_bytes() -> u64 {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

    let root = std::process::id();
    let mut pids = vec![root];
    unsafe {
        if let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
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
                for &(pid, ppid) in &entries {
                    if ppid == parent && pid != parent && !pids.contains(&pid) {
                        pids.push(pid);
                    }
                }
                i += 1;
            }
        }
    }

    let mut total: u64 = 0;
    for pid in pids {
        unsafe {
            if let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                let mut pmc = PROCESS_MEMORY_COUNTERS::default();
                if K32GetProcessMemoryInfo(
                    handle,
                    &mut pmc,
                    std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                )
                .as_bool()
                {
                    total = total.saturating_add(pmc.WorkingSetSize as u64);
                }
                let _ = CloseHandle(handle);
            }
        }
    }
    total
}

#[cfg(not(any(target_os = "linux", windows)))]
pub fn process_tree_memory_bytes() -> u64 {
    0
}
