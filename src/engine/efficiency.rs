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
