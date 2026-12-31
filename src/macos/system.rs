use std::ffi::c_void;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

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

pub struct SystemController {
    pub latest: Arc<Mutex<SystemStats>>,
    wake_tx: Sender<()>,
    pub active_flag: Arc<AtomicBool>,
    pub battery_flag: Arc<AtomicBool>,
    pub privacy_flag: Arc<AtomicBool>,
}

impl SystemController {
    pub fn trigger_refresh(&self) {
        let _ = self.wake_tx.send(());
    }
}

const HOST_CPU_LOAD_INFO: i32 = 3;
const HOST_VM_INFO64: i32 = 4;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct HostCpuLoadInfo {
    cpu_ticks: [u32; 4],
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct VmStatistics64 {
    free_count: u32,
    active_count: u32,
    inactive_count: u32,
    wire_count: u32,
    zero_fill_count: u64,
    reactivations: u64,
    pageins: u64,
    pageouts: u64,
    faults: u64,
    cow_faults: u64,
    lookups: u64,
    hits: u64,
    purges: u64,
    purgeable_count: u32,
    speculative_count: u32,
    decompressions: u64,
    compressions: u64,
    swapins: u64,
    swapouts: u64,
    compressor_page_count: u32,
    throttled_count: u32,
    external_page_count: u32,
    internal_page_count: u32,
    total_uncompressed_pages_in_compressor: u64,
}

extern "C" {
    fn mach_host_self() -> u32;
    fn host_statistics64(
        host_priv: u32,
        flavor: i32,
        host_info_out: *mut i32,
        host_info_out_cnt: *mut u32,
    ) -> i32;
}

#[derive(Default)]
struct CpuSampler {
    prev_total: u64,
    prev_idle: u64,
    initialized: bool,
}

impl CpuSampler {
    fn sample(&mut self) -> u8 {
        let mut info = HostCpuLoadInfo::default();
        let mut count = (std::mem::size_of::<HostCpuLoadInfo>() / std::mem::size_of::<u32>()) as u32;
        let kr = unsafe {
            host_statistics64(
                mach_host_self(),
                HOST_CPU_LOAD_INFO,
                (&mut info as *mut HostCpuLoadInfo).cast(),
                &mut count,
            )
        };
        if kr != 0 {
            return 0;
        }
        let user = info.cpu_ticks[0] as u64;
        let sys = info.cpu_ticks[1] as u64;
        let idle = info.cpu_ticks[2] as u64;
        let nice = info.cpu_ticks[3] as u64;
        let total = user + sys + idle + nice;
        if !self.initialized {
            self.prev_total = total;
            self.prev_idle = idle;
            self.initialized = true;
            return 0;
        }
        let d_total = total.saturating_sub(self.prev_total);
        let d_idle = idle.saturating_sub(self.prev_idle);
        self.prev_total = total;
        self.prev_idle = idle;
        if d_total == 0 {
            return 0;
        }
        let busy = d_total.saturating_sub(d_idle);
        ((busy * 100) / d_total).min(100) as u8
    }
}

pub fn read_total_memory_bytes() -> u64 {
    let mut mem: u64 = 0;
    let mut size = std::mem::size_of::<u64>();
    let name = c"hw.memsize";
    let rc = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            (&mut mem as *mut u64).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    if rc == 0 {
        mem
    } else {
        16 * 1024 * 1024 * 1024
    }
}

pub fn read_memory() -> (u8, f32, f32) {
    let total_bytes = read_total_memory_bytes();
    if total_bytes == 0 {
        return (0, 0.0, 0.0);
    }
    let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(4096) as u64;
    let mut vm = VmStatistics64::default();
    let mut count = (std::mem::size_of::<VmStatistics64>() / std::mem::size_of::<u32>()) as u32;
    let kr = unsafe {
        host_statistics64(
            mach_host_self(),
            HOST_VM_INFO64,
            (&mut vm as *mut VmStatistics64).cast(),
            &mut count,
        )
    };
    if kr != 0 {
        let total_gb = total_bytes as f32 / (1024.0 * 1024.0 * 1024.0);
        return (0, 0.0, (total_gb * 10.0).round() / 10.0);
    }
    // macOS Activity Monitor "Memory Used" ≈ internal (app) + wired + compressed pages
    let used_pages = (vm.internal_page_count as u64)
        .saturating_add(vm.wire_count as u64)
        .saturating_add(vm.compressor_page_count as u64);
    let used_bytes = used_pages.saturating_mul(page_size).min(total_bytes);
    let pct = ((used_bytes as f64 / total_bytes as f64) * 100.0)
        .round()
        .clamp(0.0, 100.0) as u8;
    let used_gb = used_bytes as f32 / (1024.0 * 1024.0 * 1024.0);
    let total_gb = total_bytes as f32 / (1024.0 * 1024.0 * 1024.0);
    (
        pct,
        (used_gb * 10.0).round() / 10.0,
        (total_gb * 10.0).round() / 10.0,
    )
}

fn parse_pmset_battery(output: &str) -> (bool, u8, bool) {
    for line in output.lines() {
        if !line.contains("InternalBattery") {
            continue;
        }
        let low = line.to_lowercase();
        let charging = !low.contains("discharging")
            && (low.contains("charging;")
                || low.contains("charged;")
                || low.contains("finishing charge")
                || low.contains("ac attached"));
        for tok in line.split_whitespace() {
            let clean = tok.trim_end_matches(';');
            if let Some(num) = clean.strip_suffix('%') {
                if let Ok(pct) = num.parse::<u8>() {
                    return (true, pct.min(100), charging);
                }
            }
        }
    }
    (false, 100, true)
}

pub fn read_power() -> (bool, u8, bool) {
    let Ok(out) = Command::new("/usr/bin/pmset").args(["-g", "batt"]).output() else {
        return (false, 100, true);
    };
    if !out.status.success() {
        return (false, 100, true);
    }
    parse_pmset_battery(&String::from_utf8_lossy(&out.stdout))
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AudioObjectPropertyAddress {
    selector: u32,
    scope: u32,
    element: u32,
}

#[link(name = "CoreAudio", kind = "framework")]
extern "C" {
    fn AudioObjectGetPropertyDataSize(
        in_object_id: u32,
        in_address: *const AudioObjectPropertyAddress,
        in_qualifier_data_size: u32,
        in_qualifier_data: *const c_void,
        out_data_size: *mut u32,
    ) -> i32;

    fn AudioObjectGetPropertyData(
        in_object_id: u32,
        in_address: *const AudioObjectPropertyAddress,
        in_qualifier_data_size: u32,
        in_qualifier_data: *const c_void,
        io_data_size: *mut u32,
        out_data: *mut c_void,
    ) -> i32;
}

#[link(name = "CoreMediaIO", kind = "framework")]
extern "C" {
    fn CMIOObjectGetPropertyDataSize(
        object_id: u32,
        address: *const AudioObjectPropertyAddress,
        qualifier_data_size: u32,
        qualifier_data: *const c_void,
        data_size: *mut u32,
    ) -> i32;

    fn CMIOObjectGetPropertyData(
        object_id: u32,
        address: *const AudioObjectPropertyAddress,
        qualifier_data_size: u32,
        qualifier_data: *const c_void,
        data_size: u32,
        data_used: *mut u32,
        data: *mut c_void,
    ) -> i32;
}

fn is_mic_active() -> bool {
    let addr = AudioObjectPropertyAddress {
        selector: u32::from_be_bytes(*b"dev#"),
        scope: u32::from_be_bytes(*b"glob"),
        element: 0,
    };
    let mut size: u32 = 0;
    if unsafe { AudioObjectGetPropertyDataSize(1, &addr, 0, std::ptr::null(), &mut size) } != 0
        || size == 0
    {
        return false;
    }
    let mut ids = vec![0u32; (size as usize) / std::mem::size_of::<u32>()];
    if unsafe {
        AudioObjectGetPropertyData(1, &addr, 0, std::ptr::null(), &mut size, ids.as_mut_ptr().cast())
    } != 0
    {
        return false;
    }
    let in_streams = AudioObjectPropertyAddress {
        selector: u32::from_be_bytes(*b"stm#"),
        scope: u32::from_be_bytes(*b"inpt"),
        element: 0,
    };
    let running_addr = AudioObjectPropertyAddress {
        selector: u32::from_be_bytes(*b"gone"),
        scope: u32::from_be_bytes(*b"glob"),
        element: 0,
    };
    for id in ids {
        let mut s_sz: u32 = 0;
        if unsafe { AudioObjectGetPropertyDataSize(id, &in_streams, 0, std::ptr::null(), &mut s_sz) }
            != 0
            || s_sz == 0
        {
            continue;
        }
        let mut running: u32 = 0;
        let mut r_sz = std::mem::size_of::<u32>() as u32;
        if unsafe {
            AudioObjectGetPropertyData(
                id,
                &running_addr,
                0,
                std::ptr::null(),
                &mut r_sz,
                (&mut running as *mut u32).cast(),
            )
        } == 0
            && running != 0
        {
            return true;
        }
    }
    false
}

fn is_camera_active() -> bool {
    let addr = AudioObjectPropertyAddress {
        selector: u32::from_be_bytes(*b"dev#"),
        scope: u32::from_be_bytes(*b"glob"),
        element: 0,
    };
    let mut size: u32 = 0;
    if unsafe { CMIOObjectGetPropertyDataSize(1, &addr, 0, std::ptr::null(), &mut size) } != 0
        || size == 0
    {
        return false;
    }
    let mut ids = vec![0u32; (size as usize) / std::mem::size_of::<u32>()];
    let mut used: u32 = 0;
    if unsafe {
        CMIOObjectGetPropertyData(
            1,
            &addr,
            0,
            std::ptr::null(),
            size,
            &mut used,
            ids.as_mut_ptr().cast(),
        )
    } != 0
    {
        return false;
    }
    let running_addr = AudioObjectPropertyAddress {
        selector: u32::from_be_bytes(*b"gone"),
        scope: u32::from_be_bytes(*b"glob"),
        element: 0,
    };
    for id in ids {
        let mut running: u32 = 0;
        let mut r_used: u32 = 0;
        if unsafe {
            CMIOObjectGetPropertyData(
                id,
                &running_addr,
                0,
                std::ptr::null(),
                std::mem::size_of::<u32>() as u32,
                &mut r_used,
                (&mut running as *mut u32).cast(),
            )
        } == 0
            && running != 0
        {
            return true;
        }
    }
    false
}

fn launch_agent_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(
        PathBuf::from(home)
            .join("Library")
            .join("LaunchAgents")
            .join("com.andrewqng.rustamic.plist"),
    )
}

pub fn is_start_with_windows() -> bool {
    launch_agent_path().map(|p| p.exists()).unwrap_or(false)
}

pub fn set_start_with_windows(enable: bool) -> Result<(), String> {
    let path = launch_agent_path().ok_or_else(|| "HOME not set".to_string())?;
    if !enable {
        let _ = fs::remove_file(path);
        return Ok(());
    }
    let exe = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .to_string_lossy()
        .to_string();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>com.andrewqng.rustamic</string>
    <key>ProgramArguments</key>
    <array>
        <string>{exe}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
</dict>
</plist>
"#
    );
    fs::write(path, plist).map_err(|e| e.to_string())
}

#[allow(dead_code)]
pub fn read_laptop_brightness() -> Option<u8> {
    None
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

fn extract_ioreg_u64(text: &str, key: &str) -> Option<u64> {
    let pat = format!("\"{key}\"=");
    let pos = text.find(&pat)?;
    let rest = text[pos + pat.len()..].trim_start();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<u64>().ok()
}

fn extract_ioreg_quoted_str(text: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\"");
    let pos = text.find(&pat)?;
    let after = text[pos + pat.len()..].trim_start();
    let after_eq = after.strip_prefix('=')?.trim_start();
    let inner = after_eq.strip_prefix('"')?;
    let end = inner.find('"')?;
    Some(inner[..end].to_string())
}

fn parse_ioreg_ioaccelerator(raw: &str, system_ram_gb: f32) -> Vec<GpuStat> {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let mut gpus = Vec::new();
    let mut blocks: Vec<&str> = Vec::new();
    let mut starts: Vec<usize> = Vec::new();
    for (idx, line) in raw.match_indices("+-o ") {
        if line == "+-o " {
            starts.push(idx);
        }
    }
    for i in 0..starts.len() {
        let s = starts[i];
        let e = if i + 1 < starts.len() {
            starts[i + 1]
        } else {
            raw.len()
        };
        blocks.push(&raw[s..e]);
    }
    if blocks.is_empty() && !raw.trim().is_empty() {
        blocks.push(raw);
    }

    for blk in blocks {
        if !blk.contains("PerformanceStatistics") && !blk.contains("IOClass") {
            continue;
        }
        let raw_name = extract_ioreg_quoted_str(blk, "model")
            .or_else(|| extract_ioreg_quoted_str(blk, "IOClass"))
            .unwrap_or_else(|| format!("GPU {}", gpus.len()));
        let name = clean_gpu_name(&raw_name);
        if name.is_empty() {
            continue;
        }
        let util = extract_ioreg_u64(blk, "Device Utilization %")
            .or_else(|| extract_ioreg_u64(blk, "Renderer Utilization %"))
            .unwrap_or(0)
            .min(100) as u8;
        let vram_used_b = extract_ioreg_u64(blk, "vramUsedBytes")
            .or_else(|| extract_ioreg_u64(blk, "In use system memory"))
            .or_else(|| extract_ioreg_u64(blk, "Alloc system memory"))
            .unwrap_or(0);
        let vram_total_b = extract_ioreg_u64(blk, "vramTotalBytes")
            .or_else(|| extract_ioreg_u64(blk, "VRAM,totalMB").map(|mb| mb * 1024 * 1024))
            .unwrap_or(0);
        let is_dedicated = vram_total_b >= 512 * 1024 * 1024;
        let mem_used_gb = (vram_used_b as f64 / GB) as f32;
        let mem_total_gb = if vram_total_b > 0 {
            (vram_total_b as f64 / GB) as f32
        } else {
            system_ram_gb
        };
        let temp_c = extract_ioreg_u64(blk, "Temperature(C)")
            .filter(|&c| (1..=130).contains(&c))
            .map(|c| c as u8);
        gpus.push(GpuStat {
            name,
            util_percent: util,
            mem_used_gb: if mem_total_gb > 0.05 {
                mem_used_gb.min(mem_total_gb)
            } else {
                mem_used_gb
            },
            mem_total_gb,
            temp_c,
            is_dedicated,
        });
    }
    gpus
}

fn sample_gpus(system_ram_gb: f32) -> Vec<GpuStat> {
    let Ok(out) = Command::new("/usr/sbin/ioreg")
        .args(["-r", "-d", "1", "-w", "0", "-c", "IOAccelerator"])
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    parse_ioreg_ioaccelerator(&String::from_utf8_lossy(&out.stdout), system_ram_gb)
}

fn parse_macos_netstat_ibn_totals(raw: &str) -> (u64, u64) {
    let mut rx_total = 0u64;
    let mut tx_total = 0u64;
    for line in raw.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 10 {
            continue;
        }
        let iface = cols[0];
        if iface.starts_with("lo") || !cols[2].starts_with("<Link#") {
            continue;
        }
        rx_total = rx_total.saturating_add(cols[6].parse::<u64>().unwrap_or(0));
        tx_total = tx_total.saturating_add(cols[9].parse::<u64>().unwrap_or(0));
    }
    (rx_total, tx_total)
}

#[derive(Default)]
struct NetSampler {
    prev: Option<(u64, u64, std::time::Instant)>,
}

impl NetSampler {
    fn sample(&mut self) -> (u64, u64) {
        let Ok(out) = Command::new("/usr/sbin/netstat").args(["-ibn"]).output() else {
            return (0, 0);
        };
        if !out.status.success() {
            return (0, 0);
        }
        let (rx, tx) = parse_macos_netstat_ibn_totals(&String::from_utf8_lossy(&out.stdout));
        let now = std::time::Instant::now();
        let rates = if let Some((prx, ptx, prev_at)) = self.prev {
            let secs = now.duration_since(prev_at).as_secs_f64();
            if secs >= 0.2 {
                (
                    (rx.saturating_sub(prx) as f64 / secs).round() as u64,
                    (tx.saturating_sub(ptx) as f64 / secs).round() as u64,
                )
            } else {
                (0, 0)
            }
        } else {
            (0, 0)
        };
        self.prev = Some((rx, tx, now));
        rates
    }
}

pub fn open_system_monitor() {
    let _ = Command::new("/usr/bin/open")
        .args(["-a", "Activity Monitor"])
        .spawn();
}

pub fn open_file_path(path: &str) {
    if !path.trim().is_empty() {
        let _ = Command::new("/usr/bin/open").arg(path).spawn();
    }
}

#[allow(dead_code)]
pub fn start_file_drag_out(_path: &str) -> bool {
    false
}

pub fn start_system_monitor(
    wake_ui: Arc<dyn Fn() + Send + Sync>,
    initial_sys_stats: bool,
    initial_battery: bool,
    initial_privacy: bool,
) -> SystemController {
    let latest = Arc::new(Mutex::new(SystemStats::default()));
    let active_flag = Arc::new(AtomicBool::new(initial_sys_stats));
    let battery_flag = Arc::new(AtomicBool::new(initial_battery));
    let privacy_flag = Arc::new(AtomicBool::new(initial_privacy));
    let (wake_tx, wake_rx) = mpsc::channel::<()>();

    let latest_bg = latest.clone();
    let active_bg = active_flag.clone();
    let battery_bg = battery_flag.clone();
    let privacy_bg = privacy_flag.clone();

    let _ = std::thread::Builder::new()
        .name("sys-monitor-macos".to_string())
        .stack_size(256 * 1024)
        .spawn(move || {
            let mut cpu = CpuSampler::default();
            let mut net = NetSampler::default();
            let mut last_bat_at: Option<std::time::Instant> = None;
            let mut cached_power = (false, 100u8, true);
            let mut prev_want_sys = false;
            loop {
                let want_sys = active_bg.load(Ordering::Relaxed);
                let want_bat = battery_bg.load(Ordering::Relaxed);
                let want_priv = privacy_bg.load(Ordering::Relaxed);

                if !want_sys && prev_want_sys {
                    cpu = CpuSampler::default();
                    net = NetSampler::default();
                }
                prev_want_sys = want_sys;

                if !want_sys && !want_bat && !want_priv {
                    if wake_rx.recv().is_err() {
                        break;
                    }
                    continue;
                }

                let (has_battery, battery_percent, is_charging) = if want_bat {
                    let due = last_bat_at
                        .map(|t| t.elapsed() >= Duration::from_secs(30))
                        .unwrap_or(true);
                    if due {
                        cached_power = read_power();
                        last_bat_at = Some(std::time::Instant::now());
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
                    let c = cpu.sample();
                    let (rp, ru, rt) = read_memory();
                    let gpus = sample_gpus(rt);
                    let (rx, tx) = net.sample();
                    (c, rp, ru, rt, gpus, rx, tx)
                } else {
                    (0, 0, 0.0, 0.0, Vec::new(), 0, 0)
                };
                let (camera_active, mic_active) = if want_priv {
                    (is_camera_active(), is_mic_active())
                } else {
                    (false, false)
                };

                let next = SystemStats {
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

                let mut changed = false;
                if let Ok(mut g) = latest_bg.lock() {
                    if *g != next {
                        *g = next;
                        changed = true;
                    }
                }
                if changed {
                    wake_ui();
                }

                let sleep_secs = if want_sys {
                    2
                } else if want_priv {
                    3
                } else {
                    15
                };
                match wake_rx.recv_timeout(Duration::from_secs(sleep_secs)) {
                    Ok(()) => {}
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        });

    SystemController {
        latest,
        wake_tx,
        active_flag,
        battery_flag,
        privacy_flag,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_pmset_battery_sample() {
        let sample = "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=123456)\t84%; discharging; 5:21 remaining present: true\n";
        assert_eq!(parse_pmset_battery(sample), (true, 84, false));

        let charging = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=123456)\t92%; charging; 0:18 remaining present: true\n";
        assert_eq!(parse_pmset_battery(charging), (true, 92, true));
    }

    #[test]
    fn parses_macos_ioreg_ioaccelerator_gpu() {
        let sample = r#"
+-o AGXAcceleratorG15G  <class AGXAcceleratorG15G, id 0x100000501>
  {
    "IOClass" = "AGXAcceleratorG15G"
    "model" = "Apple M3 Pro"
    "PerformanceStatistics" = {"Device Utilization %"=42,"In use system memory"=2147483648,"Alloc system memory"=3221225472}
  }
"#;
        let gpus = parse_ioreg_ioaccelerator(sample, 18.0);
        assert_eq!(gpus.len(), 1);
        assert_eq!(gpus[0].name, "Apple M3 Pro");
        assert_eq!(gpus[0].util_percent, 42);
        assert!((gpus[0].mem_used_gb - 2.0).abs() < 0.01);
        assert!((gpus[0].mem_total_gb - 18.0).abs() < 0.01);
    }
}
