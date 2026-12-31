use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VolumeState {
    pub level: u32,
    pub muted: bool,
}

impl Default for VolumeState {
    fn default() -> Self {
        Self {
            level: 50,
            muted: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub is_headphone: bool,
    pub is_bluetooth: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppAudioSession {
    pub id: String,
    pub name: String,
    pub volume: u32,
    pub muted: bool,
    pub is_active: bool,
}

pub const SUPPORTS_APP_VOLUME: bool = true;

#[allow(dead_code)]
pub struct AudioSpectrum;

#[allow(dead_code)]
impl AudioSpectrum {
    pub fn start() -> Self {
        Self
    }
    pub fn set_active(&self, _want: bool) {}
    pub fn read(&self) -> ([f32; 5], f32) {
        ([0.0; 5], 0.0)
    }
}

fn parse_pactl_percent(output: &str) -> Option<u32> {
    for tok in output.split_whitespace() {
        if let Some(num) = tok.strip_suffix('%') {
            if let Ok(v) = num.parse::<u32>() {
                return Some(v.min(100));
            }
        }
    }
    None
}

fn get_volume_pactl() -> Option<VolumeState> {
    let vol_out = Command::new("pactl")
        .args(["get-sink-volume", "@DEFAULT_SINK@"])
        .output()
        .ok()?;
    if !vol_out.status.success() {
        return None;
    }
    let level = parse_pactl_percent(&String::from_utf8_lossy(&vol_out.stdout))?;
    let mute_out = Command::new("pactl")
        .args(["get-sink-mute", "@DEFAULT_SINK@"])
        .output()
        .ok();
    let muted = mute_out
        .map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains("yes"))
        .unwrap_or(false);
    Some(VolumeState { level, muted })
}

fn get_volume_wpctl() -> Option<VolumeState> {
    let out = Command::new("wpctl")
        .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout);
    let muted = s.contains("[MUTED]");
    let val = s
        .split_whitespace()
        .nth(1)
        .and_then(|v| v.parse::<f32>().ok())?;
    Some(VolumeState {
        level: (val * 100.0).round().clamp(0.0, 100.0) as u32,
        muted,
    })
}

pub fn get_volume() -> Result<VolumeState, String> {
    get_volume_pactl()
        .or_else(get_volume_wpctl)
        .ok_or_else(|| "No PipeWire/PulseAudio control found".to_string())
}

pub fn set_volume(level: u32) -> Result<VolumeState, String> {
    set_volume_inner(level, true)
}

fn set_volume_inner(level: u32, unmute: bool) -> Result<VolumeState, String> {
    let lvl = level.min(100);
    let ok_pactl = Command::new("pactl")
        .args(["set-sink-volume", "@DEFAULT_SINK@", &format!("{lvl}%")])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok_pactl {
        if unmute {
            let _ = Command::new("pactl")
                .args(["set-sink-mute", "@DEFAULT_SINK@", "0"])
                .status();
        }
        return Ok(VolumeState {
            level: lvl,
            muted: false,
        });
    }
    let ok_wpctl = Command::new("wpctl")
        .args([
            "set-volume",
            "@DEFAULT_AUDIO_SINK@",
            &format!("{:.2}", lvl as f32 / 100.0),
        ])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok_wpctl {
        if unmute {
            let _ = Command::new("wpctl")
                .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "0"])
                .status();
        }
        return Ok(VolumeState {
            level: lvl,
            muted: false,
        });
    }
    Err("Failed to set volume".to_string())
}

#[allow(dead_code)]
pub fn adjust_volume(delta: i32) -> Result<VolumeState, String> {
    let cur = get_volume().unwrap_or_default();
    let next = (cur.level as i32 + delta).clamp(0, 100) as u32;
    set_volume(next)
}

pub fn toggle_mute() -> Result<VolumeState, String> {
    let ok_pactl = Command::new("pactl")
        .args(["set-sink-mute", "@DEFAULT_SINK@", "toggle"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok_pactl {
        let _ = Command::new("wpctl")
            .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
            .status();
    }
    get_volume()
}

pub fn list_output_devices() -> Vec<AudioDevice> {
    let default_sink = Command::new("pactl")
        .args(["get-default-sink"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();

    let Ok(out) = Command::new("pactl").args(["list", "sinks"]).output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut devices = Vec::new();
    let mut cur_id = String::new();
    let mut cur_desc = String::new();
    let mut cur_bt_prop = false;

    let flush = |id: &mut String, desc: &mut String, bt_prop: &mut bool, out_vec: &mut Vec<AudioDevice>| {
        if id.is_empty() {
            *bt_prop = false;
            return;
        }
        let name = if desc.is_empty() {
            id.clone()
        } else {
            desc.clone()
        };
        let low = name.to_lowercase();
        let id_low = id.to_ascii_lowercase();
        let is_bluetooth = *bt_prop
            || id_low.contains("bluez")
            || low.contains("bluetooth")
            || low.contains("bluez")
            || low.contains("airpod")
            || low.contains("buds")
            || low.contains("a2dp");
        let is_headphone = is_bluetooth
            || low.contains("headphone")
            || low.contains("headset")
            || low.contains("earbud")
            || low.contains("usb audio");
        out_vec.push(AudioDevice {
            is_default: *id == default_sink,
            id: std::mem::take(id),
            name,
            is_headphone,
            is_bluetooth,
        });
        desc.clear();
        *bt_prop = false;
    };

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Sink #") {
            flush(&mut cur_id, &mut cur_desc, &mut cur_bt_prop, &mut devices);
        } else if let Some(rest) = trimmed.strip_prefix("Name:") {
            cur_id = rest.trim().to_string();
        } else if let Some(rest) = trimmed.strip_prefix("Description:") {
            cur_desc = rest.trim().to_string();
        } else if trimmed.contains("device.bus = \"bluetooth\"")
            || trimmed.starts_with("api.bluez5.")
        {
            cur_bt_prop = true;
        }
    }
    flush(&mut cur_id, &mut cur_desc, &mut cur_bt_prop, &mut devices);
    devices
}

pub fn set_default_output_device(device_id: &str) -> bool {
    Command::new("pactl")
        .args(["set-default-sink", device_id])
        .status()
        .is_ok_and(|s| s.success())
}

fn parse_pactl_quoted(line: &str) -> Option<String> {
    let eq = line.find('=')?;
    let val = line[eq + 1..].trim();
    let trimmed = val.trim_matches('"').trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn parse_pactl_sink_inputs(raw: &str) -> Vec<AppAudioSession> {
    struct RawInput {
        idx: String,
        name: String,
        binary: String,
        volume: u32,
        muted: bool,
        corked: bool,
    }
    let mut items: Vec<RawInput> = Vec::new();
    let mut cur: Option<RawInput> = None;

    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Sink Input #") {
            if let Some(prev) = cur.take() {
                items.push(prev);
            }
            cur = Some(RawInput {
                idx: rest.trim().to_string(),
                name: String::new(),
                binary: String::new(),
                volume: 100,
                muted: false,
                corked: false,
            });
            continue;
        }
        let Some(entry) = cur.as_mut() else {
            continue;
        };
        if let Some(rest) = trimmed.strip_prefix("Mute:") {
            entry.muted = rest.trim().eq_ignore_ascii_case("yes");
        } else if let Some(rest) = trimmed.strip_prefix("Corked:") {
            entry.corked = rest.trim().eq_ignore_ascii_case("yes");
        } else if trimmed.starts_with("Volume:") {
            if let Some(pct) = parse_pactl_percent(trimmed) {
                entry.volume = pct;
            }
        } else if trimmed.starts_with("application.name") {
            if let Some(v) = parse_pactl_quoted(trimmed) {
                entry.name = v;
            }
        } else if trimmed.starts_with("application.process.binary") {
            if let Some(v) = parse_pactl_quoted(trimmed) {
                entry.binary = v;
            }
        }
    }
    if let Some(last) = cur.take() {
        items.push(last);
    }

    let mut grouped: HashMap<String, AppAudioSession> = HashMap::new();
    for item in items {
        if item.idx.is_empty() {
            continue;
        }
        let display = if !item.name.is_empty() {
            item.name
        } else if !item.binary.is_empty() {
            item.binary
        } else {
            format!("Stream #{}", item.idx)
        };
        let key = display.to_ascii_lowercase();
        let is_active = !item.corked;
        grouped
            .entry(key)
            .and_modify(|existing| {
                existing.id.push(',');
                existing.id.push_str(&item.idx);
                if is_active && !existing.is_active {
                    existing.is_active = true;
                    existing.volume = item.volume;
                } else if is_active == existing.is_active {
                    existing.volume = existing.volume.max(item.volume);
                }
                existing.muted = existing.muted && item.muted;
            })
            .or_insert(AppAudioSession {
                id: item.idx,
                name: display,
                volume: item.volume,
                muted: item.muted,
                is_active,
            });
    }

    let mut list: Vec<AppAudioSession> = grouped.into_values().collect();
    list.sort_by(|a, b| {
        b.is_active
            .cmp(&a.is_active)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    list
}

pub fn list_app_audio_sessions() -> Vec<AppAudioSession> {
    let Ok(out) = Command::new("pactl").args(["list", "sink-inputs"]).output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    parse_pactl_sink_inputs(&String::from_utf8_lossy(&out.stdout))
}

pub fn set_app_audio_volume(ids_csv: &str, level: u32) -> bool {
    let lvl = level.min(100);
    let pct = format!("{lvl}%");
    let mut ok = false;
    for raw_id in ids_csv.split(',') {
        let id = raw_id.trim();
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if Command::new("pactl")
            .args(["set-sink-input-volume", id, &pct])
            .status()
            .is_ok_and(|s| s.success())
        {
            if lvl > 0 {
                let _ = Command::new("pactl")
                    .args(["set-sink-input-mute", id, "0"])
                    .status();
            }
            ok = true;
        }
    }
    ok
}

pub fn set_app_audio_mute(ids_csv: &str, muted: bool) -> bool {
    let flag = if muted { "1" } else { "0" };
    let mut ok = false;
    for raw_id in ids_csv.split(',') {
        let id = raw_id.trim();
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if Command::new("pactl")
            .args(["set-sink-input-mute", id, flag])
            .status()
            .is_ok_and(|s| s.success())
        {
            ok = true;
        }
    }
    ok
}

pub enum AudioCmd {
    SetVolume(u32),
    ToggleMute,
    RefreshDevices,
    SetDefaultDevice(String),
    RefreshAppSessions,
    SetAppVolume(String, u32),
    SetAppMute(String, bool),
}

pub struct AudioCommander {
    tx: std::sync::mpsc::Sender<AudioCmd>,
}

impl AudioCommander {
    pub fn start(
        wake_volume: Arc<dyn Fn(bool) + Send + Sync>,
        wake_devices: Arc<dyn Fn() + Send + Sync>,
        wake_app_sessions: Arc<dyn Fn() + Send + Sync>,
        volume_latest: Arc<Mutex<VolumeState>>,
        devices_latest: Arc<Mutex<Vec<AudioDevice>>>,
        app_sessions_latest: Arc<Mutex<Vec<AppAudioSession>>>,
    ) -> Self {
        let (tx, rx) = std::sync::mpsc::channel::<AudioCmd>();
        let _ = std::thread::Builder::new()
            .name("audio-cmd".to_string())
            .stack_size(256 * 1024)
            .spawn(move || {
                while let Ok(first) = rx.recv() {
                    let mut last_vol: Option<u32> = None;
                    let mut toggle = false;
                    let mut refresh_devs = false;
                    let mut set_dev: Option<String> = None;
                    let mut refresh_apps = false;
                    let mut app_vols: HashMap<String, u32> = HashMap::new();
                    let mut app_mutes: HashMap<String, bool> = HashMap::new();

                    let mut fold = |c: AudioCmd| match c {
                        AudioCmd::SetVolume(v) => last_vol = Some(v),
                        AudioCmd::ToggleMute => toggle = !toggle,
                        AudioCmd::RefreshDevices => refresh_devs = true,
                        AudioCmd::SetDefaultDevice(id) => set_dev = Some(id),
                        AudioCmd::RefreshAppSessions => refresh_apps = true,
                        AudioCmd::SetAppVolume(id, lvl) => {
                            app_vols.insert(id, lvl);
                        }
                        AudioCmd::SetAppMute(id, m) => {
                            app_mutes.insert(id, m);
                        }
                    };
                    fold(first);
                    while let Ok(more) = rx.try_recv() {
                        fold(more);
                    }

                    if let Some(id) = set_dev {
                        if set_default_output_device(&id) {
                            refresh_devs = true;
                            if let Ok(v) = get_volume() {
                                if let Ok(mut g) = volume_latest.lock() {
                                    *g = v;
                                }
                                wake_volume(true);
                            }
                        }
                    }
                    if let Some(lvl) = last_vol {
                        let was_muted = volume_latest.lock().map(|g| g.muted).unwrap_or(true);
                        if let Ok(v) = set_volume_inner(lvl, was_muted) {
                            if let Ok(mut g) = volume_latest.lock() {
                                *g = v;
                            }
                            wake_volume(true);
                        }
                    }
                    if toggle {
                        if let Ok(v) = toggle_mute() {
                            if let Ok(mut g) = volume_latest.lock() {
                                *g = v;
                            }
                            wake_volume(true);
                        }
                    }
                    if refresh_devs {
                        let devs = list_output_devices();
                        if let Ok(mut g) = devices_latest.lock() {
                            *g = devs;
                        }
                        wake_devices();
                    }
                    for (id, lvl) in app_vols {
                        let _ = set_app_audio_volume(&id, lvl);
                    }
                    for (id, m) in app_mutes {
                        let _ = set_app_audio_mute(&id, m);
                    }
                    if refresh_apps {
                        let apps = list_app_audio_sessions();
                        if let Ok(mut g) = app_sessions_latest.lock() {
                            *g = apps;
                        }
                        wake_app_sessions();
                    }
                }
            });
        Self { tx }
    }

    pub fn send(&self, cmd: AudioCmd) {
        let _ = self.tx.send(cmd);
    }
}

/// Event-driven PipeWire/PulseAudio monitor using `pactl subscribe` (0% idle CPU!).
pub fn start_volume_monitor(
    wake_volume: Arc<dyn Fn(bool) + Send + Sync>,
    wake_devices: Arc<dyn Fn() + Send + Sync>,
    volume_latest: Arc<Mutex<VolumeState>>,
    devices_latest: Arc<Mutex<Vec<AudioDevice>>>,
) {
    let _ = std::thread::Builder::new()
        .name("audio-linux".to_string())
        .stack_size(256 * 1024)
        .spawn(move || {
            let sync_vol = |silent: bool| {
                if let Ok(v) = get_volume() {
                    let mut changed = false;
                    if let Ok(mut g) = volume_latest.lock() {
                        if *g != v {
                            *g = v;
                            changed = true;
                        }
                    }
                    if changed {
                        wake_volume(silent);
                    }
                }
            };
            let sync_devs = || {
                let devs = list_output_devices();
                let mut d_changed = false;
                if let Ok(mut g) = devices_latest.lock() {
                    if *g != devs {
                        *g = devs;
                        d_changed = true;
                    }
                }
                if d_changed {
                    wake_devices();
                }
            };

            sync_vol(true);
            sync_devs();

            let mut last_vol_sync = std::time::Instant::now() - Duration::from_secs(1);
            loop {
                let child = Command::new("pactl")
                    .arg("subscribe")
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn();

                match child {
                    Ok(mut proc_child) => {
                        if let Some(stdout) = proc_child.stdout.take() {
                            let reader = BufReader::new(stdout);
                            for line in reader.lines().map_while(Result::ok) {
                                let low = line.to_ascii_lowercase();
                                if low.contains("sink-input") {
                                    continue;
                                }
                                let is_server = low.contains("server");
                                let is_sink = low.contains(" on sink ");
                                let is_card = low.contains(" on card ");
                                let is_topology = is_server
                                    || ((is_sink || is_card)
                                        && (low.contains("'new'") || low.contains("'remove'")));
                                if (is_sink || is_server)
                                    && last_vol_sync.elapsed() >= Duration::from_millis(45)
                                {
                                    last_vol_sync = std::time::Instant::now();
                                    sync_vol(false);
                                }
                                if is_topology {
                                    sync_devs();
                                }
                            }
                        }
                        let _ = proc_child.wait();
                    }
                    Err(_) => {
                        std::thread::sleep(Duration::from_secs(4));
                        sync_vol(true);
                        sync_devs();
                    }
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_pactl_volume_output() {
        let sample = "Volume: front-left: 42598 /  65% / -11.24 dB,   front-right: 42598 /  65% / -11.24 dB";
        assert_eq!(parse_pactl_percent(sample), Some(65));
        assert_eq!(parse_pactl_percent("Volume: mono: 98304 / 150%"), Some(100));
    }

    #[test]
    fn parses_pactl_sink_inputs_and_groups_by_app() {
        let sample = "\
Sink Input #42
\tCorked: no
\tMute: no
\tVolume: front-left: 52428 /  80% / -5.81 dB
\tProperties:
\t\tapplication.name = \"Google Chrome\"
\t\tapplication.process.binary = \"chrome\"

Sink Input #45
\tCorked: yes
\tMute: yes
\tVolume: front-left: 32768 /  50% / -18.06 dB
\tProperties:
\t\tapplication.name = \"Google Chrome\"
\t\tapplication.process.binary = \"chrome\"

Sink Input #50
\tCorked: no
\tMute: yes
\tVolume: front-left: 65536 / 100% / 0.00 dB
\tProperties:
\t\tapplication.name = \"Spotify\"
";
        let apps = parse_pactl_sink_inputs(sample);
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].name, "Google Chrome");
        assert_eq!(apps[0].id, "42,45");
        assert_eq!(apps[0].volume, 80);
        assert!(!apps[0].muted);
        assert!(apps[0].is_active);
        assert_eq!(apps[1].name, "Spotify");
        assert_eq!(apps[1].volume, 100);
        assert!(apps[1].muted);
    }
}
