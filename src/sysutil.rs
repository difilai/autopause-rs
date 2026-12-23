use windows::Win32::System::Threading::{
    GetCurrentProcess, SetPriorityClass, SetProcessInformation, SetProcessWorkingSetSize,
    BELOW_NORMAL_PRIORITY_CLASS, PROCESS_POWER_THROTTLING_STATE, ProcessPowerThrottling,
};

/// Низкий приоритет и режим энергосбережения (EcoQoS) — чтобы не мешать играм и работе.
pub fn lower_priority() {
    unsafe {
        let process = GetCurrentProcess();
        let _ = SetPriorityClass(process, BELOW_NORMAL_PRIORITY_CLASS);
        let state = PROCESS_POWER_THROTTLING_STATE {
            Version: 1,
            ControlMask: 1,
            StateMask: 1,
        };
        let _ = SetProcessInformation(
            process,
            ProcessPowerThrottling,
            &state as *const _ as *const core::ffi::c_void,
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        );
    }
}

/// Сброс рабочего набора: память возвращается системе, когда программа ничего не делает.
pub fn trim_memory() {
    unsafe {
        let process = GetCurrentProcess();
        let _ = SetProcessWorkingSetSize(process, usize::MAX, usize::MAX);
    }
}
