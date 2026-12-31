use std::collections::HashSet;
use std::ffi::CString;
use std::fs;
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicI16, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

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

struct WakeEventFd(libc::c_int);

impl WakeEventFd {
    fn new() -> Self {
        let fd = unsafe { libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC) };
        Self(fd)
    }

    fn signal(&self) {
        if self.0 >= 0 {
            let v: u64 = 1;
            unsafe {
                let _ = libc::write(self.0, (&v as *const u64).cast(), 8);
            }
        }
    }

    fn drain(&self) {
        if self.0 >= 0 {
            let mut v: u64 = 0;
            unsafe {
                while libc::read(self.0, (&mut v as *mut u64).cast(), 8) == 8 {}
            }
        }
    }
}

impl Drop for WakeEventFd {
    fn drop(&mut self) {
        if self.0 >= 0 {
            unsafe {
                libc::close(self.0);
            }
        }
    }
}

pub struct SystemController {
    pub latest: Arc<Mutex<SystemStats>>,
    #[allow(dead_code)]
    pub latest_brightness: Arc<AtomicI16>,
    wake_fd: Arc<WakeEventFd>,
    pub active_flag: Arc<AtomicBool>,
    pub battery_flag: Arc<AtomicBool>,
    pub privacy_flag: Arc<AtomicBool>,
}

impl SystemController {
    pub fn trigger_refresh(&self) {
        self.wake_fd.signal();
    }
}

fn read_small_file<const N: usize>(path: &std::path::Path, buf: &mut [u8; N]) -> Option<usize> {
    let mut f = fs::File::open(path).ok()?;
    f.read(buf).ok()
}

#[derive(Default)]
struct CpuSampler {
    prev_total: u64,
    prev_idle: u64,
    initialized: bool,
}

impl CpuSampler {
    fn sample(&mut self) -> u8 {
        let mut buf = [0u8; 256];
        let Some(n) = read_small_file(std::path::Path::new("/proc/stat"), &mut buf) else {
            return 0;
        };
        let Ok(content) = std::str::from_utf8(&buf[..n]) else {
            return 0;
        };
        let Some(first) = content.lines().next() else {
            return 0;
        };
        let mut parts = first.split_whitespace();
        if parts.next() != Some("cpu") {
            return 0;
        }
        let mut vals = [0u64; 10];
        let mut count = 0usize;
        for p in parts {
            if count >= vals.len() {
                break;
            }
            if let Ok(v) = p.parse::<u64>() {
                vals[count] = v;
                count += 1;
            }
        }
        if count < 4 {
            return 0;
        }
        let idle = vals[3].saturating_add(if count > 4 { vals[4] } else { 0 });
        let total: u64 = vals[..count].iter().copied().sum();
        if !self.initialized {
            self.prev_total = total;
            self.prev_idle = idle;
            self.initialized = true;
            return 0;
        }
        let dt = total.saturating_sub(self.prev_total);
        let di = idle.saturating_sub(self.prev_idle);
        self.prev_total = total;
        self.prev_idle = idle;
        if dt == 0 {
            return 0;
        }
        let busy = dt.saturating_sub(di);
        ((busy * 100) / dt).min(100) as u8
    }
}

fn read_memory() -> (u8, f32, f32) {
    let (total_gb, used_gb) = crate::perf::read_system_memory_gb();
    let pct = if total_gb > 0.01 {
        ((used_gb / total_gb) * 100.0).round().clamp(0.0, 100.0) as u8
    } else {
        0
    };
    (pct, used_gb, total_gb)
}

pub fn read_power() -> (bool, u8, bool) {
    let Ok(entries) = fs::read_dir("/sys/class/power_supply") else {
        return (false, 100, true);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let kind = fs::read_to_string(path.join("type")).unwrap_or_default();
        if kind.trim() != "Battery" {
            continue;
        }
        let cap: u8 = fs::read_to_string(path.join("capacity"))
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(100)
            .min(100);
        let status = fs::read_to_string(path.join("status")).unwrap_or_default();
        let st = status.trim();
        let charging = st.eq_ignore_ascii_case("Charging") || st.eq_ignore_ascii_case("Full");
        return (true, cap, charging);
    }
    (false, 100, true)
}

struct MicStatusCache {
    paths: Vec<PathBuf>,
    last_scan: Option<Instant>,
}

impl MicStatusCache {
    fn new() -> Self {
        Self {
            paths: Vec::new(),
            last_scan: None,
        }
    }

    fn is_active(&mut self) -> bool {
        let need_scan = self
            .last_scan
            .map(|t| t.elapsed() >= Duration::from_secs(60))
            .unwrap_or(true);
        if need_scan {
            self.paths.clear();
            if let Ok(cards) = fs::read_dir("/proc/asound") {
                for card in cards.flatten() {
                    let name = card.file_name();
                    if !name.to_string_lossy().starts_with("card") {
                        continue;
                    }
                    if let Ok(pcms) = fs::read_dir(card.path()) {
                        for pcm in pcms.flatten() {
                            let pname = pcm.file_name();
                            let pstr = pname.to_string_lossy();
                            if pstr.starts_with("pcm") && pstr.ends_with('c') {
                                let status_path = pcm.path().join("sub0").join("status");
                                if status_path.exists() {
                                    self.paths.push(status_path);
                                }
                            }
                        }
                    }
                }
            }
            self.last_scan = Some(Instant::now());
        }
        let mut buf = [0u8; 64];
        for path in &self.paths {
            if let Some(n) = read_small_file(path, &mut buf) {
                if let Ok(st) = std::str::from_utf8(&buf[..n]) {
                    if st.contains("RUNNING") {
                        return true;
                    }
                }
            }
        }
        false
    }
}

fn has_video_devices() -> bool {
    fs::read_dir("/sys/class/video4linux")
        .ok()
        .and_then(|mut it| it.next())
        .is_some()
}

fn is_camera_active() -> bool {
    // O(1) fast path: if uvcvideo kernel module reports 0 open references, no USB/webcam is active!
    let mut rbuf = [0u8; 16];
    if let Some(n) = read_small_file(std::path::Path::new("/sys/module/uvcvideo/refcnt"), &mut rbuf)
    {
        if let Ok(s) = std::str::from_utf8(&rbuf[..n]) {
            if s.trim() == "0" {
                return false;
            }
        }
    }
    if !has_video_devices() {
        return false;
    }
    let my_uid = unsafe { libc::geteuid() };
    let Ok(procs) = fs::read_dir("/proc") else {
        return false;
    };
    for proc_entry in procs.flatten() {
        let fname = proc_entry.file_name();
        if !fname
            .to_string_lossy()
            .bytes()
            .all(|b| b.is_ascii_digit())
        {
            continue;
        }
        let path = proc_entry.path();
        if let Ok(meta) = fs::metadata(&path) {
            if meta.uid() != my_uid {
                continue;
            }
        } else {
            continue;
        }
        if let Ok(fds) = fs::read_dir(path.join("fd")) {
            for fd in fds.flatten() {
                if let Ok(target) = fs::read_link(fd.path()) {
                    if target.to_string_lossy().starts_with("/dev/video") {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn autostart_desktop_path() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .map(|h| PathBuf::from(h).join(".config"))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("autostart").join("rustamic.desktop")
}

pub fn is_start_with_windows() -> bool {
    autostart_desktop_path().is_file()
}

pub fn set_start_with_windows(enable: bool) -> bool {
    let path = autostart_desktop_path();
    if !enable {
        let _ = fs::remove_file(path);
        return true;
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    if let Some(parent) = path.parent() {
        if fs::create_dir_all(parent).is_err() {
            return false;
        }
    }
    let content = format!(
        "[Desktop Entry]\nType=Application\nName=OrbiBar\nComment=Native Rust Liquid Glass Floating Bar\nExec=\"{}\"\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
        exe.display()
    );
    fs::write(path, content).is_ok()
}

fn find_backlight_paths() -> Option<(PathBuf, u64)> {
    let entries = fs::read_dir("/sys/class/backlight").ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        let max_b: u64 = fs::read_to_string(p.join("max_brightness"))
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0);
        if max_b == 0 {
            continue;
        }
        let cur_path = p.join("brightness");
        if cur_path.exists() {
            return Some((cur_path, max_b));
        }
    }
    None
}

fn read_brightness_from(path: &std::path::Path, max_b: u64) -> Option<u8> {
    let mut buf = [0u8; 32];
    let n = read_small_file(path, &mut buf)?;
    let cur_b: u64 = std::str::from_utf8(&buf[..n]).ok()?.trim().parse().ok()?;
    Some(((cur_b * 100 + max_b / 2) / max_b).min(100) as u8)
}

#[allow(dead_code)]
pub fn read_laptop_brightness() -> Option<u8> {
    let (path, max_b) = find_backlight_paths()?;
    read_brightness_from(&path, max_b)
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

fn parse_nvidia_smi_csv(raw: &str) -> Vec<GpuStat> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let cols: Vec<&str> = line.split(',').map(str::trim).collect();
        if cols.len() < 4 {
            continue;
        }
        let name = clean_gpu_name(cols[0]);
        if name.is_empty() {
            continue;
        }
        let util = cols[1].parse::<f32>().unwrap_or(0.0).round().clamp(0.0, 100.0) as u8;
        let used_mb = cols[2].parse::<f32>().unwrap_or(0.0).max(0.0);
        let total_mb = cols[3].parse::<f32>().unwrap_or(0.0).max(0.0);
        let temp_c = cols
            .get(4)
            .and_then(|s| s.parse::<f32>().ok())
            .filter(|&t| (1.0..=130.0).contains(&t))
            .map(|t| t.round() as u8);
        let mem_used_gb = used_mb / 1024.0;
        let mem_total_gb = total_mb / 1024.0;
        out.push(GpuStat {
            name,
            util_percent: util,
            mem_used_gb: mem_used_gb.min(mem_total_gb.max(mem_used_gb)),
            mem_total_gb,
            temp_c,
            is_dedicated: total_mb >= 512.0,
        });
    }
    out
}

fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn read_u64_file(path: &Path) -> Option<u64> {
    read_trimmed(path)?.parse::<u64>().ok()
}

fn sample_gpus() -> Vec<GpuStat> {
    let mut gpus = Vec::new();
    let mut has_nvidia = false;

    // 1. NVIDIA GPUs via nvidia-smi (exact live utilization, VRAM & temperature)
    if let Ok(out) = Command::new("nvidia-smi")
        .args([
            "--query-gpu=name,utilization.gpu,memory.used,memory.total,temperature.gpu",
            "--format=csv,noheader,nounits",
        ])
        .output()
    {
        if out.status.success() {
            let parsed = parse_nvidia_smi_csv(&String::from_utf8_lossy(&out.stdout));
            if !parsed.is_empty() {
                has_nvidia = true;
                gpus.extend(parsed);
            }
        }
    }

    // 2. AMD & Intel GPUs via Linux DRM sysfs (/sys/class/drm/card*) — 0 subprocesses!
    let Ok(entries) = fs::read_dir("/sys/class/drm") else {
        return gpus;
    };
    let mut card_paths: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|s| {
                    s.starts_with("card")
                        && !s.contains('-')
                        && s[4..].chars().all(|c| c.is_ascii_digit())
                })
        })
        .collect();
    card_paths.sort();

    let mut seen_pci: HashSet<String> = HashSet::new();
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;

    for card in card_paths {
        let dev = card.join("device");
        let Some(vendor) = read_trimmed(&dev.join("vendor")).map(|v| v.to_lowercase()) else {
            continue;
        };
        if vendor == "0x10de" && has_nvidia {
            continue;
        }
        let pci_key = fs::canonicalize(&dev)
            .ok()
            .and_then(|p| p.to_str().map(str::to_string))
            .unwrap_or_else(|| card.to_string_lossy().to_string());
        if !seen_pci.insert(pci_key) {
            continue;
        }

        let prod_name = read_trimmed(&dev.join("product_name"))
            .filter(|s| !s.is_empty())
            .map(|s| clean_gpu_name(&s));

        if vendor == "0x1002" {
            // AMD (amdgpu): direct kernel busy % + VRAM bytes
            let util = read_u64_file(&dev.join("gpu_busy_percent"))
                .unwrap_or(0)
                .min(100) as u8;
            let vram_used = read_u64_file(&dev.join("mem_info_vram_used")).unwrap_or(0);
            let vram_total = read_u64_file(&dev.join("mem_info_vram_total")).unwrap_or(0);
            let gtt_used = read_u64_file(&dev.join("mem_info_gtt_used")).unwrap_or(0);
            let gtt_total = read_u64_file(&dev.join("mem_info_gtt_total")).unwrap_or(0);
            let is_dedicated = vram_total >= 512 * 1024 * 1024;
            let (used_b, total_b) = if is_dedicated || gtt_total == 0 {
                (vram_used, vram_total)
            } else {
                (gtt_used.max(vram_used), gtt_total)
            };
            let temp_c = fs::read_dir(dev.join("hwmon")).ok().and_then(|rd| {
                rd.flatten().find_map(|e| {
                    read_u64_file(&e.path().join("temp1_input"))
                        .map(|mc| mc / 1000)
                        .filter(|&c| (1..=130).contains(&c))
                        .map(|c| c as u8)
                })
            });
            gpus.push(GpuStat {
                name: prod_name.unwrap_or_else(|| "AMD Radeon Graphics".to_string()),
                util_percent: util,
                mem_used_gb: (used_b as f64 / GB) as f32,
                mem_total_gb: (total_b as f64 / GB) as f32,
                temp_c,
                is_dedicated,
            });
        } else if vendor == "0x8086" {
            // Intel (i915 / xe): frequency-based activity estimate + local VRAM if discrete Arc
            let cur_mhz = read_u64_file(&card.join("gt_act_freq_mhz"))
                .or_else(|| read_u64_file(&card.join("gt_cur_freq_mhz")))
                .or_else(|| read_u64_file(&card.join("gt/gt0/rps_act_freq_mhz")))
                .or_else(|| read_u64_file(&card.join("gt/gt0/rps_cur_freq_mhz")))
                .unwrap_or(0);
            let min_mhz = read_u64_file(&card.join("gt_min_freq_mhz"))
                .or_else(|| read_u64_file(&card.join("gt/gt0/rps_min_freq_mhz")))
                .unwrap_or(0);
            let max_mhz = read_u64_file(&card.join("gt_max_freq_mhz"))
                .or_else(|| read_u64_file(&card.join("gt/gt0/rps_max_freq_mhz")))
                .unwrap_or(0);
            let util = if max_mhz > min_mhz && cur_mhz > min_mhz {
                (((cur_mhz - min_mhz) * 100) / (max_mhz - min_mhz)).min(100) as u8
            } else {
                0
            };
            let vram_total = read_u64_file(&dev.join("lmem_total_bytes")).unwrap_or(0);
            let vram_used = read_u64_file(&dev.join("lmem_avail_bytes"))
                .map(|avail| vram_total.saturating_sub(avail))
                .unwrap_or(0);
            gpus.push(GpuStat {
                name: prod_name.unwrap_or_else(|| "Intel Graphics".to_string()),
                util_percent: util,
                mem_used_gb: (vram_used as f64 / GB) as f32,
                mem_total_gb: (vram_total as f64 / GB) as f32,
                temp_c: None,
                is_dedicated: vram_total >= 512 * 1024 * 1024,
            });
        } else if vendor == "0x10de" {
            gpus.push(GpuStat {
                name: prod_name.unwrap_or_else(|| "NVIDIA GPU".to_string()),
                util_percent: 0,
                mem_used_gb: 0.0,
                mem_total_gb: 0.0,
                temp_c: None,
                is_dedicated: true,
            });
        }
    }

    gpus
}

fn parse_proc_net_dev_totals(raw: &str) -> (u64, u64) {
    let mut rx_total = 0u64;
    let mut tx_total = 0u64;
    for line in raw.lines().skip(2) {
        let Some((iface, rest)) = line.split_once(':') else {
            continue;
        };
        let iface = iface.trim();
        if iface == "lo" || iface.is_empty() {
            continue;
        }
        let cols: Vec<&str> = rest.split_whitespace().collect();
        if cols.len() >= 9 {
            rx_total = rx_total.saturating_add(cols[0].parse::<u64>().unwrap_or(0));
            tx_total = tx_total.saturating_add(cols[8].parse::<u64>().unwrap_or(0));
        }
    }
    (rx_total, tx_total)
}

#[derive(Default)]
struct NetSampler {
    prev: Option<(u64, u64, Instant)>,
}

impl NetSampler {
    fn sample(&mut self) -> (u64, u64) {
        let Ok(raw) = fs::read_to_string("/proc/net/dev") else {
            return (0, 0);
        };
        let (rx, tx) = parse_proc_net_dev_totals(&raw);
        let now = Instant::now();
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
    for bin in [
        "gnome-system-monitor",
        "plasma-systemmonitor",
        "xfce4-taskmanager",
        "mate-system-monitor",
    ] {
        if Command::new(bin).spawn().is_ok() {
            return;
        }
    }
}

pub fn open_file_path(path: &str) {
    if !path.trim().is_empty() {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

#[allow(dead_code)]
pub fn start_file_drag_out(_path: &str) -> bool {
    false
}

pub fn start_system_monitor(
    wake_ui: Arc<dyn Fn() + Send + Sync>,
    wake_brightness: Arc<dyn Fn(u8) + Send + Sync>,
    initial_sys_stats: bool,
    initial_battery: bool,
    initial_privacy: bool,
) -> SystemController {
    let latest = Arc::new(Mutex::new(SystemStats::default()));
    let backlight_info = find_backlight_paths();
    let init_bright = backlight_info
        .as_ref()
        .and_then(|(p, m)| read_brightness_from(p, *m))
        .map(|b| b as i16)
        .unwrap_or(-1);
    let latest_brightness = Arc::new(AtomicI16::new(init_bright));
    let active_flag = Arc::new(AtomicBool::new(initial_sys_stats));
    let battery_flag = Arc::new(AtomicBool::new(initial_battery));
    let privacy_flag = Arc::new(AtomicBool::new(initial_privacy));
    let wake_fd = Arc::new(WakeEventFd::new());

    let latest_bg = latest.clone();
    let bright_bg = latest_brightness.clone();
    let active_bg = active_flag.clone();
    let battery_bg = battery_flag.clone();
    let privacy_bg = privacy_flag.clone();
    let wake_bg = wake_fd.clone();

    let _ = std::thread::Builder::new()
        .name("sys-monitor".to_string())
        .stack_size(256 * 1024)
        .spawn(move || {
            let mut cpu = CpuSampler::default();
            let mut net = NetSampler::default();
            let mut mic_cache = MicStatusCache::new();
            let mut last_bright = init_bright;
            let mut prev_want_sys = false;

            // Event-driven inotify watcher on /sys/class/backlight/*/brightness (<2ms latency, 0% idle CPU!)
            let inotify_fd = if let Some((ref bl_path, _)) = backlight_info {
                let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
                if fd >= 0 {
                    if let Ok(cpath) = CString::new(bl_path.as_os_str().as_bytes()) {
                        let wd = unsafe {
                            libc::inotify_add_watch(
                                fd,
                                cpath.as_ptr(),
                                libc::IN_MODIFY | libc::IN_CLOSE_WRITE,
                            )
                        };
                        if wd >= 0 {
                            fd
                        } else {
                            unsafe { libc::close(fd) };
                            -1
                        }
                    } else {
                        unsafe { libc::close(fd) };
                        -1
                    }
                } else {
                    -1
                }
            } else {
                -1
            };

            let mut inotify_buf = [0u8; 256];
            loop {
                let want_sys = active_bg.load(Ordering::Relaxed);
                let want_bat = battery_bg.load(Ordering::Relaxed);
                let want_priv = privacy_bg.load(Ordering::Relaxed);

                if !want_sys && prev_want_sys {
                    cpu = CpuSampler::default();
                    net = NetSampler::default();
                }
                prev_want_sys = want_sys;

                if let Some((ref bl_path, max_b)) = backlight_info {
                    if let Some(b) = read_brightness_from(bl_path, max_b) {
                        let bi = b as i16;
                        if bi != last_bright {
                            last_bright = bi;
                            bright_bg.store(bi, Ordering::Relaxed);
                            wake_brightness(b);
                        }
                    }
                }

                if want_sys || want_bat || want_priv {
                    let (has_battery, battery_percent, is_charging) = if want_bat {
                        read_power()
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
                        let gpus = sample_gpus();
                        let (rx, tx) = net.sample();
                        (c, rp, ru, rt, gpus, rx, tx)
                    } else {
                        (0, 0, 0.0, 0.0, Vec::new(), 0, 0)
                    };
                    let (camera_active, mic_active) = if want_priv {
                        (is_camera_active(), mic_cache.is_active())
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
                }

                let timeout_ms: i32 = if want_sys {
                    2_000
                } else if want_priv {
                    4_000
                } else if want_bat {
                    20_000
                } else if backlight_info.is_some() && inotify_fd < 0 {
                    2_000
                } else {
                    -1
                };

                let mut fds = [
                    libc::pollfd {
                        fd: wake_bg.0,
                        events: libc::POLLIN,
                        revents: 0,
                    },
                    libc::pollfd {
                        fd: inotify_fd,
                        events: libc::POLLIN,
                        revents: 0,
                    },
                ];
                let nfds: libc::nfds_t = if inotify_fd >= 0 { 2 } else { 1 };
                let ret = unsafe { libc::poll(fds.as_mut_ptr(), nfds, timeout_ms) };
                if ret < 0 {
                    std::thread::sleep(Duration::from_millis(200));
                    continue;
                }
                if (fds[0].revents & libc::POLLIN) != 0 {
                    wake_bg.drain();
                }
                if inotify_fd >= 0 && (fds[1].revents & libc::POLLIN) != 0 {
                    unsafe {
                        while libc::read(inotify_fd, inotify_buf.as_mut_ptr().cast(), inotify_buf.len()) > 0 {}
                    }
                }
            }
        });

    SystemController {
        latest,
        latest_brightness,
        wake_fd,
        active_flag,
        battery_flag,
        privacy_flag,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nvidia_smi_multi_gpu_csv() {
        let sample = "NVIDIA GeForce RTX 4070, 34, 2048, 12288\nNVIDIA GeForce RTX 3060, 12, 512, 8192\n";
        let gpus = parse_nvidia_smi_csv(sample);
        assert_eq!(gpus.len(), 2);
        assert_eq!(gpus[0].name, "NVIDIA GeForce RTX 4070");
        assert_eq!(gpus[0].util_percent, 34);
        assert!((gpus[0].mem_used_gb - 2.0).abs() < 0.01);
        assert!((gpus[0].mem_total_gb - 12.0).abs() < 0.01);
        assert_eq!(gpus[1].util_percent, 12);
    }
}
