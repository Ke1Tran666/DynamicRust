use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use windows::core::{h, implement, s, w, PCWSTR};
use windows::ApplicationModel::{Package, StartupTask, StartupTaskState};
use windows::Win32::Foundation::{
    CloseHandle, FreeLibrary, BOOL, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP,
    DRAGDROP_S_USEDEFAULTCURSORS, FILETIME, GENERIC_READ, HANDLE, HMODULE, HWND, LPARAM, RECT,
    S_OK, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::Media::Audio::{
    eCapture, eMultimedia, AudioSessionStateActive, IAudioSessionManager2, IMMDeviceEnumerator,
    MMDeviceEnumerator,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, IDataObject, CLSCTX_ALL,
    COINIT_MULTITHREADED,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Ole::{
    DoDragDrop, IDropSource, IDropSource_Impl, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::ProcessStatus::EnumProcesses;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegEnumKeyExW, RegNotifyChangeKeyValue, RegOpenKeyExW,
    RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_NOTIFY,
    KEY_READ, KEY_SET_VALUE, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME, REG_QWORD,
    REG_SZ, REG_VALUE_TYPE,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};
use windows::Win32::System::Threading::{
    CreateEventW, GetSystemTimes, OpenProcess, QueryFullProcessImageNameW, SetEvent,
    WaitForMultipleObjects, INFINITE, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::{SHCreateDataObject, SHParseDisplayName, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowRect,
    GetWindowTextW, IsIconic, IsWindowVisible, PostMessageW, GWL_STYLE, SW_SHOWNORMAL, WS_CAPTION,
    WS_THICKFRAME,
};

#[derive(Debug, Clone, PartialEq)]
pub struct GpuStat {
    pub name: String,
    pub util_percent: u8,
    pub mem_used_gb: f32,
    pub mem_total_gb: f32,
    pub temp_c: Option<u8>,
    #[allow(dead_code)]
    pub is_dedicated: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemStats {
    pub has_battery: bool,
    pub battery_percent: u8,
    pub is_charging: bool,
    pub cpu_percent: u8,
    pub ram_percent: u8,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub gpus: Vec<GpuStat>,
    pub net_rx_bps: u64,
    pub net_tx_bps: u64,
    pub camera_active: bool,
    pub mic_active: bool,
}

impl Default for SystemStats {
    fn default() -> Self {
        Self {
            has_battery: false,
            battery_percent: 100,
            is_charging: true,
            cpu_percent: 0,
            ram_percent: 0,
            ram_used_gb: 0.0,
            ram_total_gb: 0.0,
            gpus: Vec::new(),
            net_rx_bps: 0,
            net_tx_bps: 0,
            camera_active: false,
            mic_active: false,
        }
    }
}

/// Safe Send+Sync wrapper around a Win32 auto-reset Event handle for zero-overhead thread wakeups.
struct WakeEvent(isize);

impl WakeEvent {
    fn new() -> Option<Self> {
        unsafe { CreateEventW(None, false, false, None).ok().map(|h| Self(h.0 as isize)) }
    }

    fn signal(&self) {
        if self.0 != 0 {
            unsafe {
                let _ = SetEvent(HANDLE(self.0 as *mut _));
            }
        }
    }

    fn raw(&self) -> HANDLE {
        HANDLE(self.0 as *mut _)
    }
}

impl Drop for WakeEvent {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                let _ = CloseHandle(HANDLE(self.0 as *mut _));
            }
            self.0 = 0;
        }
    }
}

pub struct SystemController {
    pub latest: Arc<Mutex<SystemStats>>,
    wake_event: Arc<WakeEvent>,
    pub active_flag: Arc<AtomicBool>,
    pub battery_flag: Arc<AtomicBool>,
    pub privacy_flag: Arc<AtomicBool>,
}

impl SystemController {
    pub fn trigger_refresh(&self) {
        self.wake_event.signal();
    }
}

#[derive(Default)]
struct CpuSampler {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    initialized: bool,
}

impl CpuSampler {
    fn sample_percent(&mut self) -> u8 {
        fn ft_to_u64(ft: FILETIME) -> u64 {
            ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
        }
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        unsafe {
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_err() {
                return 0;
            }
        }
        let i = ft_to_u64(idle);
        let k = ft_to_u64(kernel);
        let u = ft_to_u64(user);

        if !self.initialized {
            self.prev_idle = i;
            self.prev_kernel = k;
            self.prev_user = u;
            self.initialized = true;
            return 0;
        }

        let d_idle = i.saturating_sub(self.prev_idle);
        let d_kernel = k.saturating_sub(self.prev_kernel);
        let d_user = u.saturating_sub(self.prev_user);
        self.prev_idle = i;
        self.prev_kernel = k;
        self.prev_user = u;

        let total = d_kernel.saturating_add(d_user);
        if total == 0 {
            return 0;
        }
        let busy = total.saturating_sub(d_idle);
        (((busy as f64 / total as f64) * 100.0).round().clamp(0.0, 100.0)) as u8
    }
}

fn read_memory() -> (u8, f32, f32) {
    unsafe {
        let mut mem = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if GlobalMemoryStatusEx(&mut mem).is_ok() && mem.ullTotalPhys > 0 {
            let gb = 1024.0 * 1024.0 * 1024.0;
            let total_gb = ((mem.ullTotalPhys as f64 / gb) * 10.0).round() as f32 / 10.0;
            let used_bytes = mem.ullTotalPhys.saturating_sub(mem.ullAvailPhys);
            let used_gb = ((used_bytes as f64 / gb) * 10.0).round() as f32 / 10.0;
            let pct = mem.dwMemoryLoad.min(100) as u8;
            return (pct, used_gb, total_gb);
        }
    }
    (0, 0.0, 0.0)
}

pub fn read_power() -> (bool, u8, bool) {
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe {
        if GetSystemPowerStatus(&mut status).is_ok() {
            let no_battery = (status.BatteryFlag & 128) != 0 || status.BatteryLifePercent == 255;
            let has_battery = !no_battery;
            let percent = if has_battery {
                status.BatteryLifePercent.min(100)
            } else {
                100
            };
            let is_charging = status.ACLineStatus == 1;
            return (has_battery, percent, is_charging);
        }
    }
    (false, 100, true)
}

fn read_reg_u64(hkey: HKEY, name: PCWSTR) -> Option<u64> {
    unsafe {
        let mut ty = REG_VALUE_TYPE::default();
        let mut val: u64 = 0;
        let mut size = std::mem::size_of::<u64>() as u32;
        if RegQueryValueExW(
            hkey,
            name,
            None,
            Some(&mut ty),
            Some(&mut val as *mut u64 as *mut u8),
            Some(&mut size),
        )
        .is_ok()
            && ty == REG_QWORD
        {
            Some(val)
        } else {
            None
        }
    }
}

fn collect_running_exe_paths() -> Vec<String> {
    let mut pids = [0u32; 1024];
    let mut bytes_returned = 0u32;
    unsafe {
        if EnumProcesses(
            pids.as_mut_ptr(),
            (pids.len() * std::mem::size_of::<u32>()) as u32,
            &mut bytes_returned,
        )
        .is_err()
        {
            return Vec::new();
        }
    }
    let count = (bytes_returned as usize / std::mem::size_of::<u32>()).min(pids.len());
    let mut paths = Vec::with_capacity(count);
    let mut buf = [0u16; 520];
    for &pid in &pids[..count] {
        if pid == 0 {
            continue;
        }
        unsafe {
            if let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                let mut len = buf.len() as u32;
                if QueryFullProcessImageNameW(
                    handle,
                    PROCESS_NAME_WIN32,
                    windows::core::PWSTR(buf.as_mut_ptr()),
                    &mut len,
                )
                .is_ok()
                    && len > 0
                {
                    paths.push(String::from_utf16_lossy(&buf[..len as usize]).to_ascii_lowercase());
                }
                let _ = CloseHandle(handle);
            }
        }
    }
    paths
}

/// Fast zero-OpenProcess check for a visible Windows Camera UWP window (`ApplicationFrameWindow`).
fn is_windows_camera_window_visible() -> bool {
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let found = &mut *(lparam.0 as *mut bool);
        if *found || !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut cls = [0u16; 48];
        let clen = GetClassNameW(hwnd, &mut cls);
        if clen <= 0 {
            return BOOL(1);
        }
        const UWP_CLS: [u16; 22] = [
            b'A' as u16, b'p' as u16, b'p' as u16, b'l' as u16, b'i' as u16, b'c' as u16,
            b'a' as u16, b't' as u16, b'i' as u16, b'o' as u16, b'n' as u16, b'F' as u16,
            b'r' as u16, b'a' as u16, b'm' as u16, b'e' as u16, b'W' as u16, b'i' as u16,
            b'n' as u16, b'd' as u16, b'o' as u16, b'w' as u16,
        ];
        if cls[..clen as usize] != UWP_CLS {
            return BOOL(1);
        }
        let mut cloaked: i32 = 0;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut i32 as *mut c_void,
            std::mem::size_of::<i32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return BOOL(1);
        }
        let mut title_buf = [0u16; 64];
        let tlen = GetWindowTextW(hwnd, &mut title_buf);
        if tlen > 0 {
            let title = String::from_utf16_lossy(&title_buf[..tlen as usize]);
            if title.eq_ignore_ascii_case("Camera") || title == "Máy ảnh" || title == "相机" {
                *found = true;
                return BOOL(0);
            }
        }
        BOOL(1)
    }
    let mut found = false;
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut found as *mut _ as isize));
    }
    found
}

fn scan_consent_key_active(
    parent: HKEY,
    depth: u8,
    running_exes: &mut Option<Vec<String>>,
) -> bool {
    if depth > 2 {
        return false;
    }
    unsafe {
        let mut idx = 0u32;
        let mut name_buf = [0u16; 256];
        loop {
            let mut name_len = name_buf.len() as u32;
            if RegEnumKeyExW(
                parent,
                idx,
                windows::core::PWSTR(name_buf.as_mut_ptr()),
                &mut name_len,
                None,
                windows::core::PWSTR::null(),
                None,
                None,
            )
            .is_err()
            {
                break;
            }
            idx += 1;
            if name_len == 0 {
                continue;
            }
            let n = (name_len as usize).min(name_buf.len() - 1);
            name_buf[n] = 0;

            let mut sub_key = HKEY::default();
            if RegOpenKeyExW(
                parent,
                PCWSTR(name_buf.as_ptr()),
                0,
                KEY_READ,
                &mut sub_key,
            )
            .is_ok()
            {
                let start = read_reg_u64(sub_key, w!("LastUsedTimeStart")).unwrap_or(0);
                // Missing LastUsedTimeStop on a newly started session means STILL ACTIVE (0)!
                let stop = read_reg_u64(sub_key, w!("LastUsedTimeStop")).unwrap_or(0);
                let mut active = start > 0 && stop == 0;

                // Lazily enumerate running processes ONLY when a NonPackaged key reports active!
                if active && depth == 1 {
                    let sub_name = String::from_utf16_lossy(&name_buf[..n]);
                    let decoded_path = sub_name.replace('#', "\\").to_ascii_lowercase();
                    let exes = running_exes.get_or_insert_with(collect_running_exe_paths);
                    active = exes.iter().any(|p| p == &decoded_path);
                }

                if !active && depth == 0 && n == 11 {
                    let sub_name = String::from_utf16_lossy(&name_buf[..n]);
                    if sub_name.eq_ignore_ascii_case("NonPackaged") {
                        active = scan_consent_key_active(sub_key, depth + 1, running_exes);
                    }
                }
                let _ = RegCloseKey(sub_key);
                if active {
                    return true;
                }
            }
        }
    }
    false
}

/// Checks Windows CapabilityAccessManager registry across BOTH HKCU and HKLM!
fn is_capability_in_use(path: PCWSTR, running_exes: &mut Option<Vec<String>>) -> bool {
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(root, path, 0, KEY_READ, &mut hkey).is_ok() {
                let active = scan_consent_key_active(hkey, 0, running_exes);
                let _ = RegCloseKey(hkey);
                if active {
                    return true;
                }
            }
        }
    }
    false
}

/// Real-time WASAPI CoreAudio capture session probe reusing a persistent `IMMDeviceEnumerator`
/// (ZERO per-poll `CoCreateInstance` COM churn!).
fn is_mic_session_active_coreaudio(enumerator: &Option<IMMDeviceEnumerator>) -> bool {
    let Some(enumerator) = enumerator else {
        return false;
    };
    unsafe {
        let Ok(device) = enumerator.GetDefaultAudioEndpoint(eCapture, eMultimedia) else {
            return false;
        };
        let Ok(mgr): Result<IAudioSessionManager2, _> = device.Activate(CLSCTX_ALL, None) else {
            return false;
        };
        let Ok(sessions) = mgr.GetSessionEnumerator() else {
            return false;
        };
        let count = sessions.GetCount().unwrap_or(0);
        for i in 0..count {
            if let Ok(ctrl) = sessions.GetSession(i) {
                if ctrl.GetState().ok() == Some(AudioSessionStateActive) {
                    return true;
                }
            }
        }
    }
    false
}

const WEBCAM_KEY: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\webcam");
const MIC_KEY: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone");

fn read_privacy_dots(enumerator: &Option<IMMDeviceEnumerator>) -> (bool, bool) {
    let mut running_exes: Option<Vec<String>> = None;
    let cam = is_capability_in_use(WEBCAM_KEY, &mut running_exes)
        || is_windows_camera_window_visible();
    let mic = is_capability_in_use(MIC_KEY, &mut running_exes)
        || is_mic_session_active_coreaudio(enumerator);
    (cam, mic)
}

/// Kernel event-driven watcher for Camera & Microphone CapabilityAccessManager registry keys.
/// Wakes the thread in <1ms with 0.00% idle CPU whenever any app activates/deactivates Cam or Mic!
struct ConsentRegWatcher {
    keys: Vec<HKEY>,
    event: HANDLE,
}

impl ConsentRegWatcher {
    fn new() -> Option<Self> {
        unsafe {
            let event = CreateEventW(None, false, false, None).ok()?;
            let mut keys = Vec::with_capacity(4);
            for (root, path) in [
                (HKEY_CURRENT_USER, WEBCAM_KEY),
                (HKEY_CURRENT_USER, MIC_KEY),
                (HKEY_LOCAL_MACHINE, WEBCAM_KEY),
                (HKEY_LOCAL_MACHINE, MIC_KEY),
            ] {
                let mut hkey = HKEY::default();
                if RegOpenKeyExW(root, path, 0, KEY_NOTIFY | KEY_READ, &mut hkey).is_ok() {
                    keys.push(hkey);
                }
            }
            if keys.is_empty() {
                let _ = CloseHandle(event);
                return None;
            }
            let w = Self { keys, event };
            w.rearm();
            Some(w)
        }
    }

    fn rearm(&self) {
        let filter = REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET;
        for &hkey in &self.keys {
            unsafe {
                let _ = RegNotifyChangeKeyValue(hkey, true, filter, self.event, true);
            }
        }
    }

    fn event_handle(&self) -> HANDLE {
        self.event
    }
}

impl Drop for ConsentRegWatcher {
    fn drop(&mut self) {
        unsafe {
            for hkey in self.keys.drain(..) {
                let _ = RegCloseKey(hkey);
            }
            let _ = CloseHandle(self.event);
        }
    }
}

fn wide_eq_ascii(wide: &[u16], ascii: &str) -> bool {
    let b = ascii.as_bytes();
    if wide.len() != b.len() {
        return false;
    }
    wide.iter()
        .zip(b.iter())
        .all(|(&w, &c)| w == c as u16)
}

/// Detects whether a fullscreen game or video is currently covering the monitor where the Island lives.
/// Zero heap allocations!
pub fn is_fullscreen_app_active(self_hwnd: HWND) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || fg == self_hwnd {
            return false;
        }
        if !IsWindowVisible(fg).as_bool() || IsIconic(fg).as_bool() {
            return false;
        }

        // Ignore desktop, taskbar & shell host windows (0 heap allocs!)
        let mut cls_buf = [0u16; 64];
        let cls_len = GetClassNameW(fg, &mut cls_buf);
        if cls_len > 0 {
            let cls = &cls_buf[..cls_len as usize];
            if wide_eq_ascii(cls, "Progman")
                || wide_eq_ascii(cls, "WorkerW")
                || wide_eq_ascii(cls, "Shell_TrayWnd")
                || wide_eq_ascii(cls, "Shell_SecondaryTrayWnd")
                || wide_eq_ascii(cls, "NotifyIconOverflowWindow")
                || wide_eq_ascii(cls, "TaskListThumbnailWnd")
                || wide_eq_ascii(cls, "Windows.UI.Core.CoreWindow")
            {
                return false;
            }
        }

        // Ignore cloaked UWP background windows
        let mut cloaked: i32 = 0;
        if DwmGetWindowAttribute(
            fg,
            DWMWA_CLOAKED,
            &mut cloaked as *mut i32 as *mut c_void,
            std::mem::size_of::<i32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return false;
        }

        // Only hide if the fullscreen app is on the SAME monitor as Rustamic
        let self_mon = MonitorFromWindow(self_hwnd, MONITOR_DEFAULTTONEAREST);
        let fg_mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        if self_mon != fg_mon {
            return false;
        }

        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(fg_mon, &mut mi).as_bool() {
            return false;
        }

        let mut rc = RECT::default();
        if DwmGetWindowAttribute(
            fg,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut rc as *mut RECT as *mut c_void,
            std::mem::size_of::<RECT>() as u32,
        )
        .is_err()
            && GetWindowRect(fg, &mut rc).is_err()
        {
            return false;
        }

        let mon = mi.rcMonitor;
        let covers_mon = rc.left <= mon.left + 2
            && rc.top <= mon.top + 2
            && rc.right >= mon.right - 2
            && rc.bottom >= mon.bottom - 2;
        if !covers_mon {
            return false;
        }

        let work = mi.rcWork;
        let has_visible_taskbar = work.left != mon.left
            || work.top != mon.top
            || work.right != mon.right
            || work.bottom != mon.bottom;
        if has_visible_taskbar {
            // Covering the taskbar area cleanly means true fullscreen (game / browser video / VLC)
            return true;
        }

        // If user has auto-hide taskbar enabled, distinguish true fullscreen from normal maximized window
        let style = GetWindowLongW(fg, GWL_STYLE) as u32;
        (style & WS_CAPTION.0) == 0 || (style & WS_THICKFRAME.0) == 0
    }
}

const RUN_KEY_PATH: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE_NAME: PCWSTR = w!("OrbiBar");
const LEGACY_RUN_VALUE_NAME: PCWSTR = w!("Rustamic");

/// Returns `true` when running inside an MSIX / Microsoft Store package identity.
pub fn is_msix_packaged() -> bool {
    Package::Current().is_ok()
}

fn query_msix_startup_enabled() -> Option<bool> {
    std::thread::spawn(|| unsafe {
        let init_ok = RoInitialize(RO_INIT_MULTITHREADED).is_ok();
        let res = StartupTask::GetAsync(h!("OrbiBarStartup"))
            .and_then(|op| op.get())
            .and_then(|task| task.State())
            .map(|state| {
                matches!(
                    state,
                    StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy
                )
            })
            .ok();
        if init_ok {
            RoUninitialize();
        }
        res
    })
    .join()
    .ok()
    .flatten()
}

fn set_msix_startup_enabled(enable: bool) -> bool {
    std::thread::spawn(move || unsafe {
        let init_ok = RoInitialize(RO_INIT_MULTITHREADED).is_ok();
        let ok = StartupTask::GetAsync(h!("OrbiBarStartup"))
            .and_then(|op| op.get())
            .map(|task| {
                if enable {
                    task.RequestEnableAsync()
                        .and_then(|op| op.get())
                        .map(|state| {
                            matches!(
                                state,
                                StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy
                            )
                        })
                        .unwrap_or(false)
                } else {
                    task.Disable().is_ok()
                }
            })
            .unwrap_or(false);
        if init_ok {
            RoUninitialize();
        }
        ok
    })
    .join()
    .unwrap_or(false)
}

pub fn is_start_with_windows() -> bool {
    if is_msix_packaged() {
        return query_msix_startup_enabled().unwrap_or(false);
    }
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY_PATH, 0, KEY_READ, &mut hkey).is_err() {
            return false;
        }
        let exists = RegQueryValueExW(hkey, RUN_VALUE_NAME, None, None, None, None).is_ok()
            || RegQueryValueExW(hkey, LEGACY_RUN_VALUE_NAME, None, None, None, None).is_ok();
        let _ = RegCloseKey(hkey);
        exists
    }
}

pub fn set_start_with_windows(enable: bool) -> bool {
    if is_msix_packaged() {
        return set_msix_startup_enabled(enable);
    }
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY_PATH, 0, KEY_SET_VALUE, &mut hkey).is_err() {
            return false;
        }
        let ok = if enable {
            if let Ok(exe) = std::env::current_exe() {
                let raw_path = exe.to_string_lossy();
                if raw_path.is_empty() || raw_path.contains('"') || raw_path.contains('\0') {
                    false
                } else {
                    let cmd = format!("\"{raw_path}\"");
                    let mut wide: Vec<u16> = cmd.encode_utf16().collect();
                    wide.push(0);
                    let bytes = std::slice::from_raw_parts(
                        wide.as_ptr() as *const u8,
                        wide.len() * std::mem::size_of::<u16>(),
                    );
                    let _ = RegDeleteValueW(hkey, LEGACY_RUN_VALUE_NAME);
                    RegSetValueExW(hkey, RUN_VALUE_NAME, 0, REG_SZ, Some(bytes)).is_ok()
                }
            } else {
                false
            }
        } else {
            let _ = RegDeleteValueW(hkey, RUN_VALUE_NAME);
            let _ = RegDeleteValueW(hkey, LEGACY_RUN_VALUE_NAME);
            true
        };
        let _ = RegCloseKey(hkey);
        ok
    }
}

/// Queries the internal laptop LCD panel brightness (`0..=100%`) directly via `\\.\LCD`
/// `IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS` (`<0.05 ms`, zero WMI/COM overhead).
/// Returns `None` on desktop PCs without an internal laptop panel.
pub fn read_laptop_brightness() -> Option<u8> {
    const IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS: u32 = 0x0023_0498;
    #[repr(C)]
    #[derive(Default)]
    struct DisplayBrightness {
        display_policy: u8,
        ac_brightness: u8,
        dc_brightness: u8,
    }
    unsafe {
        let handle = CreateFileW(
            w!("\\\\.\\LCD"),
            GENERIC_READ.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
        .ok()?;
        let mut db = DisplayBrightness::default();
        let mut bytes_ret: u32 = 0;
        let ok = DeviceIoControl(
            handle,
            IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS,
            None,
            0,
            Some((&mut db as *mut DisplayBrightness).cast()),
            std::mem::size_of::<DisplayBrightness>() as u32,
            Some(&mut bytes_ret),
            None,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok || bytes_ret < 3 {
            return None;
        }
        // display_policy bit 1 = AC, bit 2 = DC
        let val = if (db.display_policy & 0x02) != 0 && (db.display_policy & 0x01) == 0 {
            db.dc_brightness
        } else {
            db.ac_brightness
        };
        Some(val.min(100))
    }
}

/// Opens a file or folder path using the default Windows Shell handler.
pub fn open_file_path(path: &str) {
    if path.trim().is_empty() {
        return;
    }
    let mut wide: Vec<u16> = path.encode_utf16().collect();
    wide.push(0);
    unsafe {
        let _ = ShellExecuteW(
            HWND::default(),
            w!("open"),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

#[implement(IDropSource)]
struct ShelfDropSource;

impl IDropSource_Impl for ShelfDropSource_Impl {
    fn QueryContinueDrag(
        &self,
        fescape_pressed: BOOL,
        grf_key_state: MODIFIERKEYS_FLAGS,
    ) -> windows::core::HRESULT {
        if fescape_pressed.as_bool() {
            return DRAGDROP_S_CANCEL;
        }
        if (grf_key_state.0 & MK_LBUTTON.0) == 0 {
            return DRAGDROP_S_DROP;
        }
        S_OK
    }

    fn GiveFeedback(&self, _dw_effect: DROPEFFECT) -> windows::core::HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

/// Initiates a native Windows Shell OLE drag-and-drop operation for a pinned file so users can
/// drag files out of the Island File Shelf straight into Discord, Zalo, Chrome, or Explorer.
pub fn start_file_drag_out(path: &str) -> bool {
    if path.trim().is_empty() || !std::path::Path::new(path).exists() {
        return false;
    }
    let mut wide: Vec<u16> = path.encode_utf16().collect();
    wide.push(0);
    unsafe {
        let mut pidl = std::ptr::null_mut();
        if SHParseDisplayName(PCWSTR(wide.as_ptr()), None, &mut pidl, 0, None).is_err()
            || pidl.is_null()
        {
            return false;
        }
        let pidl_const = pidl as *const _;
        let data_obj: Result<IDataObject, _> = SHCreateDataObject(None, Some(&[pidl_const]), None);
        CoTaskMemFree(Some(pidl.cast()));
        let Ok(obj) = data_obj else {
            return false;
        };
        let src: IDropSource = ShelfDropSource.into();
        let mut effect = DROPEFFECT(0);
        let hr = DoDragDrop(&obj, &src, DROPEFFECT_COPY | DROPEFFECT_LINK, &mut effect);
        hr == DRAGDROP_S_DROP || hr == S_OK
    }
}

struct GpuAdapterInfo {
    luid: u64,
    name: String,
    dedicated_total_gb: f32,
    shared_total_gb: f32,
    is_dedicated: bool,
}

fn clean_gpu_name(raw: &str) -> String {
    let cleaned = raw
        .replace("(R)", "")
        .replace("(TM)", "")
        .replace("®", "")
        .replace("™", "");
    let mut out = String::with_capacity(cleaned.len());
    let mut prev_sp = false;
    for ch in cleaned.trim().chars() {
        if ch.is_whitespace() {
            if !prev_sp {
                out.push(' ');
                prev_sp = true;
            }
        } else {
            out.push(ch);
            prev_sp = false;
        }
    }
    out
}

fn enumerate_hardware_gpus() -> Vec<GpuAdapterInfo> {
    let mut out = Vec::new();
    let mut seen_luids = Vec::new();
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else {
            return out;
        };
        let mut idx = 0u32;
        while let Ok(adapter) = factory.EnumAdapters1(idx) {
            idx += 1;
            let Ok(desc) = adapter.GetDesc1() else {
                continue;
            };
            if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
                continue;
            }
            let luid = ((desc.AdapterLuid.HighPart as u32 as u64) << 32)
                | (desc.AdapterLuid.LowPart as u64);
            if seen_luids.contains(&luid) {
                continue;
            }
            seen_luids.push(luid);

            let end = desc
                .Description
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(desc.Description.len());
            let raw_name = String::from_utf16_lossy(&desc.Description[..end]);
            let name = clean_gpu_name(&raw_name);
            let ded_bytes = desc.DedicatedVideoMemory as f64;
            let shr_bytes = desc.SharedSystemMemory as f64;
            let is_dedicated = desc.DedicatedVideoMemory >= 512 * 1024 * 1024;
            out.push(GpuAdapterInfo {
                luid,
                name: if name.is_empty() {
                    format!("GPU {}", out.len())
                } else {
                    name
                },
                dedicated_total_gb: (ded_bytes / (1024.0 * 1024.0 * 1024.0)) as f32,
                shared_total_gb: (shr_bytes / (1024.0 * 1024.0 * 1024.0)) as f32,
                is_dedicated,
            });
        }
    }
    out
}

/// Parses `luid_0xHHHHHHHH_0xLLLLLLLL` from a Windows PDH GPU counter instance name.
fn parse_pdh_gpu_luid(instance: &str) -> Option<u64> {
    let pos = instance.find("luid_0x")?;
    let rest = &instance[pos + 7..];
    let sep = rest.find("_0x")?;
    let high = u32::from_str_radix(&rest[..sep], 16).ok()?;
    let low_part = &rest[sep + 3..];
    let low_hex: String = low_part
        .chars()
        .take_while(|c| c.is_ascii_hexdigit())
        .collect();
    let low = u32::from_str_radix(&low_hex, 16).ok()?;
    Some(((high as u64) << 32) | (low as u64))
}

#[repr(C)]
#[derive(Copy, Clone)]
union PdhFmtCounterValueU {
    long_value: i32,
    double_value: f64,
    large_value: i64,
    ptr_value: *const c_void,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct PdhFmtCounterValue {
    c_status: u32,
    _pad: u32,
    value: PdhFmtCounterValueU,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct PdhFmtCounterValueItemW {
    sz_name: *const u16,
    fmt_value: PdhFmtCounterValue,
}

type FnPdhOpenQueryW = unsafe extern "system" fn(*const u16, usize, *mut isize) -> u32;
type FnPdhAddEnglishCounterW =
    unsafe extern "system" fn(isize, *const u16, usize, *mut isize) -> u32;
type FnPdhCollectQueryData = unsafe extern "system" fn(isize) -> u32;
type FnPdhGetFormattedCounterArrayW = unsafe extern "system" fn(
    isize,
    u32,
    *mut u32,
    *mut u32,
    *mut PdhFmtCounterValueItemW,
) -> u32;
type FnPdhCloseQuery = unsafe extern "system" fn(isize) -> u32;

const PDH_FMT_DOUBLE: u32 = 0x0000_0200;
const PDH_MORE_DATA: u32 = 0x8000_07D2;

struct PdhApi {
    module: HMODULE,
    open_query: FnPdhOpenQueryW,
    add_english_counter: FnPdhAddEnglishCounterW,
    collect: FnPdhCollectQueryData,
    get_array: FnPdhGetFormattedCounterArrayW,
    close_query: FnPdhCloseQuery,
}

impl PdhApi {
    fn load() -> Option<Self> {
        unsafe {
            let module = LoadLibraryW(w!("pdh.dll")).ok()?;
            let open_query = GetProcAddress(module, s!("PdhOpenQueryW"))?;
            let add_english_counter = GetProcAddress(module, s!("PdhAddEnglishCounterW"))?;
            let collect = GetProcAddress(module, s!("PdhCollectQueryData"))?;
            let get_array = GetProcAddress(module, s!("PdhGetFormattedCounterArrayW"))?;
            let close_query = GetProcAddress(module, s!("PdhCloseQuery"))?;
            type FarProc = unsafe extern "system" fn() -> isize;
            Some(Self {
                module,
                open_query: std::mem::transmute::<FarProc, FnPdhOpenQueryW>(open_query),
                add_english_counter: std::mem::transmute::<FarProc, FnPdhAddEnglishCounterW>(
                    add_english_counter,
                ),
                collect: std::mem::transmute::<FarProc, FnPdhCollectQueryData>(collect),
                get_array: std::mem::transmute::<FarProc, FnPdhGetFormattedCounterArrayW>(get_array),
                close_query: std::mem::transmute::<FarProc, FnPdhCloseQuery>(close_query),
            })
        }
    }
}

impl Drop for PdhApi {
    fn drop(&mut self) {
        unsafe {
            let _ = FreeLibrary(self.module);
        }
    }
}

type FnNvmlInit = unsafe extern "C" fn() -> i32;
type FnNvmlShutdown = unsafe extern "C" fn() -> i32;
type FnNvmlDeviceGetCount = unsafe extern "C" fn(*mut u32) -> i32;
type FnNvmlDeviceGetHandleByIndex = unsafe extern "C" fn(u32, *mut *mut c_void) -> i32;
type FnNvmlDeviceGetName = unsafe extern "C" fn(*mut c_void, *mut u8, u32) -> i32;
type FnNvmlDeviceGetTemperature = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;

/// Zero-subprocess optional NVIDIA Management Library (`nvml.dll`) reader for live GPU temperature.
struct NvmlApi {
    module: HMODULE,
    shutdown: FnNvmlShutdown,
    get_count: FnNvmlDeviceGetCount,
    get_handle: FnNvmlDeviceGetHandleByIndex,
    get_name: FnNvmlDeviceGetName,
    get_temp: FnNvmlDeviceGetTemperature,
}

impl NvmlApi {
    fn load() -> Option<Self> {
        unsafe {
            let module = LoadLibraryW(w!("nvml.dll")).ok()?;
            let init_p = GetProcAddress(module, s!("nvmlInit_v2"))?;
            let shut_p = GetProcAddress(module, s!("nvmlShutdown"))?;
            let cnt_p = GetProcAddress(module, s!("nvmlDeviceGetCount_v2"))?;
            let hnd_p = GetProcAddress(module, s!("nvmlDeviceGetHandleByIndex_v2"))?;
            let name_p = GetProcAddress(module, s!("nvmlDeviceGetName"))?;
            let temp_p = GetProcAddress(module, s!("nvmlDeviceGetTemperature"))?;
            type FarProc = unsafe extern "system" fn() -> isize;
            let init = std::mem::transmute::<FarProc, FnNvmlInit>(init_p);
            if init() != 0 {
                let _ = FreeLibrary(module);
                return None;
            }
            Some(Self {
                module,
                shutdown: std::mem::transmute::<FarProc, FnNvmlShutdown>(shut_p),
                get_count: std::mem::transmute::<FarProc, FnNvmlDeviceGetCount>(cnt_p),
                get_handle: std::mem::transmute::<FarProc, FnNvmlDeviceGetHandleByIndex>(hnd_p),
                get_name: std::mem::transmute::<FarProc, FnNvmlDeviceGetName>(name_p),
                get_temp: std::mem::transmute::<FarProc, FnNvmlDeviceGetTemperature>(temp_p),
            })
        }
    }

    fn sample_temps(&self) -> Vec<(String, u8)> {
        let mut out = Vec::new();
        unsafe {
            let mut count: u32 = 0;
            if (self.get_count)(&mut count) != 0 {
                return out;
            }
            for i in 0..count.min(8) {
                let mut dev: *mut c_void = std::ptr::null_mut();
                if (self.get_handle)(i, &mut dev) != 0 || dev.is_null() {
                    continue;
                }
                let mut temp: u32 = 0;
                if (self.get_temp)(dev, 0, &mut temp) != 0 || temp == 0 || temp > 130 {
                    continue;
                }
                let mut name_buf = [0u8; 96];
                let name = if (self.get_name)(dev, name_buf.as_mut_ptr(), name_buf.len() as u32) == 0
                {
                    let end = name_buf.iter().position(|&b| b == 0).unwrap_or(name_buf.len());
                    clean_gpu_name(&String::from_utf8_lossy(&name_buf[..end]))
                } else {
                    String::new()
                };
                out.push((name, temp as u8));
            }
        }
        out
    }
}

impl Drop for NvmlApi {
    fn drop(&mut self) {
        unsafe {
            let _ = (self.shutdown)();
            let _ = FreeLibrary(self.module);
        }
    }
}

pub fn open_system_monitor() {
    unsafe {
        let _ = ShellExecuteW(
            HWND::default(),
            w!("open"),
            w!("taskmgr.exe"),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

/// Multi-GPU + Network live telemetry sampler using DXGI (all physical adapters) + `pdh.dll`
/// (`\GPU Engine(*)`, `\GPU Adapter Memory(*)`, `\Network Interface(*)\Bytes Received/Sent/sec`)
/// + optional `nvml.dll` GPU temperatures, with zero subprocesses!
struct GpuSampler {
    adapters: Vec<GpuAdapterInfo>,
    pdh: Option<PdhApi>,
    nvml: Option<NvmlApi>,
    query: isize,
    util_counter: isize,
    ded_counter: isize,
    shr_counter: isize,
    net_rx_counter: isize,
    net_tx_counter: isize,
    seeded: bool,
    buf: Vec<u8>,
}

impl GpuSampler {
    fn new() -> Self {
        let adapters = enumerate_hardware_gpus();
        let has_nvidia = adapters
            .iter()
            .any(|a| a.name.to_ascii_lowercase().contains("nvidia"));
        let nvml = if has_nvidia { NvmlApi::load() } else { None };
        let mut s = Self {
            adapters,
            pdh: None,
            nvml,
            query: 0,
            util_counter: 0,
            ded_counter: 0,
            shr_counter: 0,
            net_rx_counter: 0,
            net_tx_counter: 0,
            seeded: false,
            buf: Vec::new(),
        };
        if let Some(pdh) = PdhApi::load() {
            unsafe {
                let mut query: isize = 0;
                if (pdh.open_query)(std::ptr::null(), 0, &mut query) == 0 && query != 0 {
                    let mut util_c: isize = 0;
                    let mut ded_c: isize = 0;
                    let mut shr_c: isize = 0;
                    let mut rx_c: isize = 0;
                    let mut tx_c: isize = 0;
                    if !s.adapters.is_empty() {
                        let _ = (pdh.add_english_counter)(
                            query,
                            w!(r"\GPU Engine(*)\Utilization Percentage").as_ptr(),
                            0,
                            &mut util_c,
                        );
                        let _ = (pdh.add_english_counter)(
                            query,
                            w!(r"\GPU Adapter Memory(*)\Dedicated Usage").as_ptr(),
                            0,
                            &mut ded_c,
                        );
                        let _ = (pdh.add_english_counter)(
                            query,
                            w!(r"\GPU Adapter Memory(*)\Shared Usage").as_ptr(),
                            0,
                            &mut shr_c,
                        );
                    }
                    let _ = (pdh.add_english_counter)(
                        query,
                        w!(r"\Network Interface(*)\Bytes Received/sec").as_ptr(),
                        0,
                        &mut rx_c,
                    );
                    let _ = (pdh.add_english_counter)(
                        query,
                        w!(r"\Network Interface(*)\Bytes Sent/sec").as_ptr(),
                        0,
                        &mut tx_c,
                    );
                    let _ = (pdh.collect)(query);
                    s.query = query;
                    s.util_counter = util_c;
                    s.ded_counter = ded_c;
                    s.shr_counter = shr_c;
                    s.net_rx_counter = rx_c;
                    s.net_tx_counter = tx_c;
                    s.pdh = Some(pdh);
                }
            }
        }
        s
    }

    fn read_counter_array(&mut self, counter: isize) -> Vec<(String, f64)> {
        let mut results = Vec::new();
        let Some(ref pdh) = self.pdh else {
            return results;
        };
        if counter == 0 {
            return results;
        }
        unsafe {
            let mut buf_size: u32 = 0;
            let mut item_count: u32 = 0;
            let st = (pdh.get_array)(
                counter,
                PDH_FMT_DOUBLE,
                &mut buf_size,
                &mut item_count,
                std::ptr::null_mut(),
            );
            if st != PDH_MORE_DATA || buf_size == 0 {
                return results;
            }
            let needed = buf_size as usize;
            if self.buf.len() < needed {
                self.buf.resize(needed, 0);
            }
            let mut actual_size = self.buf.len() as u32;
            let mut actual_count: u32 = 0;
            let ptr = self.buf.as_mut_ptr() as *mut PdhFmtCounterValueItemW;
            if (pdh.get_array)(
                counter,
                PDH_FMT_DOUBLE,
                &mut actual_size,
                &mut actual_count,
                ptr,
            ) != 0
            {
                return results;
            }
            let count = (actual_count as usize)
                .min(self.buf.len() / std::mem::size_of::<PdhFmtCounterValueItemW>());
            for i in 0..count {
                let item = *ptr.add(i);
                if item.fmt_value.c_status != 0 || item.sz_name.is_null() {
                    continue;
                }
                let mut len = 0usize;
                while len < 512 && *item.sz_name.add(len) != 0 {
                    len += 1;
                }
                let name = String::from_utf16_lossy(std::slice::from_raw_parts(item.sz_name, len));
                let val = item.fmt_value.value.double_value;
                if val.is_finite() && val >= 0.0 {
                    results.push((name, val));
                }
            }
        }
        results
    }

    fn sample(&mut self) -> (Vec<GpuStat>, u64, u64) {
        if let Some(ref pdh) = self.pdh {
            if self.query != 0 {
                unsafe {
                    let _ = (pdh.collect)(self.query);
                }
            }
        }

        let mut net_rx = 0.0f64;
        let mut net_tx = 0.0f64;
        if self.seeded {
            for (inst, val) in self.read_counter_array(self.net_rx_counter) {
                let low = inst.to_ascii_lowercase();
                if !low.contains("loopback") && !low.contains("isatap") {
                    net_rx += val;
                }
            }
            for (inst, val) in self.read_counter_array(self.net_tx_counter) {
                let low = inst.to_ascii_lowercase();
                if !low.contains("loopback") && !low.contains("isatap") {
                    net_tx += val;
                }
            }
        }

        if self.adapters.is_empty() {
            self.seeded = true;
            return (Vec::new(), net_rx.round().max(0.0) as u64, net_tx.round().max(0.0) as u64);
        }

        // Sum utilization across all processes per (LUID, engine), then take MAX across engines per GPU
        // (exact same aggregation Windows Task Manager uses!).
        let mut engine_sums: HashMap<(u64, String), f64> = HashMap::new();
        let mut gpu_util: HashMap<u64, f64> = HashMap::new();
        if self.seeded {
            for (inst, val) in self.read_counter_array(self.util_counter) {
                if let Some(luid) = parse_pdh_gpu_luid(&inst) {
                    let eng_key = inst
                        .find("_phys_")
                        .map(|p| inst[p..].to_string())
                        .unwrap_or_else(|| inst.clone());
                    *engine_sums.entry((luid, eng_key)).or_insert(0.0) += val;
                }
            }
            for ((luid, _), sum) in engine_sums {
                let entry = gpu_util.entry(luid).or_insert(0.0);
                if sum > *entry {
                    *entry = sum;
                }
            }
        }
        self.seeded = true;

        let mut ded_used: HashMap<u64, f64> = HashMap::new();
        for (inst, val) in self.read_counter_array(self.ded_counter) {
            if let Some(luid) = parse_pdh_gpu_luid(&inst) {
                *ded_used.entry(luid).or_insert(0.0) += val;
            }
        }
        let mut shr_used: HashMap<u64, f64> = HashMap::new();
        for (inst, val) in self.read_counter_array(self.shr_counter) {
            if let Some(luid) = parse_pdh_gpu_luid(&inst) {
                *shr_used.entry(luid).or_insert(0.0) += val;
            }
        }

        let nv_temps = self
            .nvml
            .as_ref()
            .map(NvmlApi::sample_temps)
            .unwrap_or_default();
        let mut nv_idx = 0usize;

        const GB: f64 = 1024.0 * 1024.0 * 1024.0;
        let gpus = self
            .adapters
            .iter()
            .map(|a| {
                let util = gpu_util
                    .get(&a.luid)
                    .copied()
                    .unwrap_or(0.0)
                    .round()
                    .clamp(0.0, 100.0) as u8;
                let ded_gb = (ded_used.get(&a.luid).copied().unwrap_or(0.0) / GB) as f32;
                let shr_gb = (shr_used.get(&a.luid).copied().unwrap_or(0.0) / GB) as f32;
                let (mem_used_gb, mem_total_gb) = if a.is_dedicated {
                    (ded_gb.min(a.dedicated_total_gb), a.dedicated_total_gb)
                } else {
                    let used = if shr_gb > 0.01 { shr_gb } else { ded_gb };
                    (used.min(a.shared_total_gb), a.shared_total_gb)
                };
                let temp_c = if a.name.to_ascii_lowercase().contains("nvidia") {
                    let low = a.name.to_ascii_lowercase();
                    let by_name = nv_temps
                        .iter()
                        .find(|(n, _)| !n.is_empty() && n.to_ascii_lowercase() == low)
                        .map(|(_, t)| *t);
                    let t = by_name.or_else(|| nv_temps.get(nv_idx).map(|(_, t)| *t));
                    nv_idx += 1;
                    t
                } else {
                    None
                };
                GpuStat {
                    name: a.name.clone(),
                    util_percent: util,
                    mem_used_gb,
                    mem_total_gb,
                    temp_c,
                    is_dedicated: a.is_dedicated,
                }
            })
            .collect();
        (
            gpus,
            net_rx.round().max(0.0) as u64,
            net_tx.round().max(0.0) as u64,
        )
    }
}

impl Drop for GpuSampler {
    fn drop(&mut self) {
        if let Some(ref pdh) = self.pdh {
            if self.query != 0 {
                unsafe {
                    let _ = (pdh.close_query)(self.query);
                }
            }
        }
    }
}

pub fn start_system_monitor(
    hwnd_raw: isize,
    msg_id: u32,
    initially_sys_stats: bool,
    initially_battery: bool,
    initially_privacy: bool,
) -> SystemController {
    let latest = Arc::new(Mutex::new(SystemStats::default()));
    let wake_event = Arc::new(WakeEvent::new().expect("CreateEventW failed"));
    let active_flag = Arc::new(AtomicBool::new(initially_sys_stats));
    let battery_flag = Arc::new(AtomicBool::new(initially_battery));
    let privacy_flag = Arc::new(AtomicBool::new(initially_privacy));

    let latest_ref = latest.clone();
    let wake_ref = wake_event.clone();
    let active_ref = active_flag.clone();
    let battery_ref = battery_flag.clone();
    let privacy_ref = privacy_flag.clone();

    let _ = std::thread::Builder::new()
        .name("sys-monitor".to_string())
        .stack_size(256 * 1024)
        .spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            let mut sampler = CpuSampler::default();
            let mut gpu_sampler: Option<GpuSampler> = None;
            let mut audio_enum: Option<IMMDeviceEnumerator> = None;
            let mut audio_enum_tried = false;
            let mut reg_watcher: Option<ConsentRegWatcher> = None;
            let mut last: Option<SystemStats> = None;
            let mut last_priv_at: Option<std::time::Instant> = None;
            let mut last_bat_at: Option<std::time::Instant> = None;
            let mut cached_power = (false, 100u8, true);
            let mut cached_priv = (false, false);
            let mut prev_want_sys = false;
            let mut force_priv = true;
            let mut force_bat = true;

            loop {
                let want_sys = active_ref.load(Ordering::Relaxed);
                let want_bat = battery_ref.load(Ordering::Relaxed);
                let want_priv = privacy_ref.load(Ordering::Relaxed);

                if !want_sys && prev_want_sys {
                    sampler = CpuSampler::default();
                    gpu_sampler = None;
                }
                prev_want_sys = want_sys;

                if want_priv {
                    if !audio_enum_tried {
                        audio_enum_tried = true;
                        audio_enum = unsafe {
                            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()
                        };
                    }
                    if reg_watcher.is_none() {
                        reg_watcher = ConsentRegWatcher::new();
                        force_priv = true;
                    }
                } else {
                    reg_watcher = None;
                    cached_priv = (false, false);
                    last_priv_at = None;
                }

                if want_sys || want_bat || want_priv {
                    let now = std::time::Instant::now();
                    let (has_battery, battery_percent, is_charging) = if want_bat || want_sys {
                        let bat_due = force_bat
                            || last_bat_at
                                .map(|t| now.duration_since(t) >= std::time::Duration::from_secs(30))
                                .unwrap_or(true);
                        if bat_due {
                            cached_power = read_power();
                            last_bat_at = Some(now);
                            force_bat = false;
                        }
                        cached_power
                    } else {
                        (false, 100, true)
                    };
                    let (
                        cpu_percent,
                        ram_percent,
                        ram_used_gb,
                        ram_total_gb,
                        gpus,
                        net_rx_bps,
                        net_tx_bps,
                    ) = if want_sys {
                        let cpu = sampler.sample_percent();
                        let (rp, ru, rt) = read_memory();
                        if gpu_sampler.is_none() {
                            gpu_sampler = Some(GpuSampler::new());
                        }
                        let (gpus, rx, tx) = gpu_sampler
                            .as_mut()
                            .map(|g| g.sample())
                            .unwrap_or_else(|| (Vec::new(), 0, 0));
                        (cpu, rp, ru, rt, gpus, rx, tx)
                    } else {
                        (0, 0, 0.0, 0.0, Vec::new(), 0, 0)
                    };
                    let (camera_active, mic_active) = if want_priv {
                        let priv_interval = if reg_watcher.is_some() { 15 } else { 3 };
                        let priv_due = force_priv
                            || last_priv_at
                                .map(|t| {
                                    now.duration_since(t)
                                        >= std::time::Duration::from_secs(priv_interval)
                                })
                                .unwrap_or(true);
                        if priv_due {
                            cached_priv = read_privacy_dots(&audio_enum);
                            last_priv_at = Some(now);
                            force_priv = false;
                        }
                        cached_priv
                    } else {
                        (false, false)
                    };

                    let stats = SystemStats {
                        has_battery,
                        battery_percent,
                        is_charging,
                        cpu_percent,
                        ram_percent,
                        ram_used_gb,
                        ram_total_gb,
                        gpus,
                        net_rx_bps,
                        net_tx_bps,
                        camera_active,
                        mic_active,
                    };
                    if last.as_ref() != Some(&stats) {
                        last = Some(stats.clone());
                        if let Ok(mut g) = latest_ref.lock() {
                            *g = stats;
                        }
                        unsafe {
                            let _ = PostMessageW(
                                HWND(hwnd_raw as *mut _),
                                msg_id,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    }
                }

                // Event-driven kernel wait!
                let wait_ms: u32 = if want_sys {
                    1_400
                } else if want_priv {
                    if reg_watcher.is_some() { 15_000 } else { 3_000 }
                } else if want_bat {
                    60_000
                } else {
                    INFINITE
                };

                unsafe {
                    if let Some(ref watcher) = reg_watcher {
                        let handles = [wake_ref.raw(), watcher.event_handle()];
                        let res = WaitForMultipleObjects(&handles, false, wait_ms);
                        if res.0 == 0 {
                            force_bat = true;
                            force_priv = true;
                        } else if res.0 == 1 {
                            watcher.rearm();
                            force_priv = true;
                        }
                    } else {
                        let handles = [wake_ref.raw()];
                        let res = WaitForMultipleObjects(&handles, false, wait_ms);
                        if res.0 == 0 {
                            force_bat = true;
                            force_priv = true;
                        }
                    }
                }
            }
        });

    SystemController {
        latest,
        wake_event,
        active_flag,
        battery_flag,
        privacy_flag,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pdh_gpu_luid_and_cleans_gpu_name() {
        assert_eq!(
            parse_pdh_gpu_luid("pid_1234_luid_0x00000000_0x00012A4B_phys_0_eng_0_engtype_3D"),
            Some(0x0001_2A4B)
        );
        assert_eq!(
            parse_pdh_gpu_luid("luid_0x00000001_0x0000ABCD_phys_0"),
            Some(0x0000_0001_0000_ABCD)
        );
        assert_eq!(parse_pdh_gpu_luid("invalid_instance"), None);
        assert_eq!(
            clean_gpu_name("Intel(R) Iris(R) Xe Graphics (TM)"),
            "Intel Iris Xe Graphics"
        );
    }
}
