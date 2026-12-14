#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

pub type VpnCountrySummary = (String, String, usize);
pub type VpnDirectory = (Vec<VpnServer>, Vec<VpnCountrySummary>);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VpnServer {
    pub hostname: String,
    pub ip: String,
    pub country_code: String,
    pub country_name: String,
    pub ping_ms: u32,
    pub speed_mbps: u32,
    pub score: u64,
    #[allow(dead_code)]
    pub ovpn_b64: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VpnStatus {
    #[default]
    Disconnected,
    Connecting,
    Connected,
    Disconnecting,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SteamCheckStatus {
    #[default]
    Unknown,
    Checking,
    /// Both Steam Store (`store.steampowered.com`) and Workshop (`steamcommunity.com/workshop/`) are reachable.
    Ready,
    /// Store is reachable, but Workshop (`steamcommunity.com`) is still blocked on this IP.
    PartialStore,
    /// Neither Store nor Workshop could be reached on this IP.
    Blocked,
}

#[derive(Debug, Clone, Default)]
pub struct VpnSnapshot {
    pub status: VpnStatus,
    pub active_mode_auto: bool,
    pub active_server: Option<VpnServer>,
    pub active_protocol: String,
    pub public_ip: String,
    pub public_country: String,
    pub status_detail: String,
    pub steam_status: SteamCheckStatus,
    pub loading_servers: bool,
    pub servers: Vec<VpnServer>,
    /// `(country_code, country_name, server_count)` sorted by best relay score.
    pub countries: Vec<VpnCountrySummary>,
}

#[derive(Debug, Clone)]
pub enum VpnCommand {
    Refresh,
    ConnectAuto,
    ConnectServer(VpnServer),
    CheckSteam,
    Disconnect,
}

pub struct VpnController {
    pub latest: Arc<Mutex<VpnSnapshot>>,
    pub cmd_tx: Sender<VpnCommand>,
}

impl VpnController {
    pub fn send(&self, cmd: VpnCommand) {
        let _ = self.cmd_tx.send(cmd);
    }
}

/// Parses VPNGate's official CSV feed (`https://www.vpngate.net/api/iphone/`) into clean,
/// deduplicated, score-ranked relay servers (up to 8 best relays per country).
pub fn parse_vpngate_csv(raw: &str) -> VpnDirectory {
    let mut by_ip: HashMap<String, VpnServer> = HashMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('*') || trimmed.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = trimmed.split(',').collect();
        if cols.len() < 8 {
            continue;
        }
        let hostname = cols[0].trim().to_string();
        let ip = cols[1].trim().to_string();
        if !is_valid_ipv4(&ip) {
            continue;
        }
        let score = cols[2].trim().parse::<u64>().unwrap_or(0);
        let ping_ms = cols[3].trim().parse::<u32>().unwrap_or(999);
        let speed_bps = cols[4].trim().parse::<u64>().unwrap_or(0);
        let speed_mbps = (speed_bps / 1_000_000) as u32;
        let country_name = cols[5].trim().to_string();
        let country_code = cols[6].trim().to_uppercase();
        if country_code.len() != 2 || !country_code.chars().all(|c| c.is_ascii_alphabetic()) {
            continue;
        }
        let ovpn_b64 = cols.get(14).map(|s| s.trim().to_string()).unwrap_or_default();

        let candidate = VpnServer {
            hostname,
            ip: ip.clone(),
            country_code,
            country_name,
            ping_ms,
            speed_mbps,
            score,
            ovpn_b64,
        };
        let replace = by_ip
            .get(&ip)
            .map(|prev| candidate.score > prev.score)
            .unwrap_or(true);
        if replace {
            by_ip.insert(ip, candidate);
        }
    }

    let mut all: Vec<VpnServer> = by_ip.into_values().collect();
    all.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| b.speed_mbps.cmp(&a.speed_mbps))
            .then_with(|| a.ping_ms.cmp(&b.ping_ms))
    });

    // Keep up to 8 fastest relays per country to stay ultra-lightweight in RAM
    let mut per_country_count: HashMap<String, usize> = HashMap::new();
    let mut country_meta: HashMap<String, (String, u64, usize)> = HashMap::new();
    let mut filtered = Vec::with_capacity(all.len().min(160));
    for srv in all {
        let c = per_country_count
            .entry(srv.country_code.clone())
            .or_insert(0);
        if *c >= 8 {
            continue;
        }
        *c += 1;
        let entry = country_meta
            .entry(srv.country_code.clone())
            .or_insert_with(|| (srv.country_name.clone(), srv.score, 0));
        entry.1 = entry.1.max(srv.score);
        entry.2 += 1;
        filtered.push(srv);
    }

    let mut countries: Vec<(String, String, u64, usize)> = country_meta
        .into_iter()
        .map(|(code, (name, best_score, cnt))| (code, name, best_score, cnt))
        .collect();
    countries.sort_by(|a, b| {
        b.2.cmp(&a.2)
            .then_with(|| b.3.cmp(&a.3))
            .then_with(|| a.0.cmp(&b.0))
    });

    let country_list = countries
        .into_iter()
        .map(|(code, name, _, cnt)| (code, name, cnt))
        .collect();
    (filtered, country_list)
}

/// Countries excluded from AUTO selection because Steam Store / Workshop is frequently
/// ISP-blocked or geo-restricted there (users can still select them manually if desired).
fn is_auto_excluded_country(cc: &str) -> bool {
    matches!(cc, "VN" | "CN" | "RU" | "BY" | "IR" | "KP" | "TM")
}

/// Low-latency, Steam-friendly hubs preferred for Vietnam & SEA users in AUTO mode.
fn steam_friendly_region_bonus(cc: &str) -> u64 {
    match cc {
        "SG" => 4_500,
        "JP" => 4_000,
        "KR" => 3_200,
        "TW" | "HK" => 3_000,
        "TH" | "MY" => 2_200,
        "US" | "AU" => 1_200,
        _ => 0,
    }
}

/// Picks up to `limit` fastest low-latency Steam-friendly candidates for standalone Auto mode,
/// automatically excluding censored/Steam-blocked regions (VN/CN/RU/etc.).
pub fn rank_auto_candidates(servers: &[VpnServer], limit: usize) -> Vec<VpnServer> {
    let mut list: Vec<VpnServer> = servers
        .iter()
        .filter(|s| !is_auto_excluded_country(&s.country_code))
        .cloned()
        .collect();
    if list.is_empty() {
        list = servers.to_vec();
    }
    list.sort_by(|a, b| {
        let a_good_ping = a.ping_ms.clamp(1, 999) as u64;
        let b_good_ping = b.ping_ms.clamp(1, 999) as u64;
        let a_sstp_bonus = if a.hostname.is_empty() { 0 } else { 1_500 };
        let b_sstp_bonus = if b.hostname.is_empty() { 0 } else { 1_500 };
        let a_rank = (a.speed_mbps as u64 * 1000) / a_good_ping
            + (a.score / 5000)
            + steam_friendly_region_bonus(&a.country_code)
            + a_sstp_bonus;
        let b_rank = (b.speed_mbps as u64 * 1000) / b_good_ping
            + (b.score / 5000)
            + steam_friendly_region_bonus(&b.country_code)
            + b_sstp_bonus;
        b_rank.cmp(&a_rank).then_with(|| a.ping_ms.cmp(&b.ping_ms))
    });
    list.truncate(limit);
    list
}

/// Patches a Windows RAS phonebook (`rasphone.pbk`) section `[profile_name]` in-place so the
/// VPN forces full-tunnel routing (`IpPrioritizeRemote=1`, `DisableClassBasedDefaultRoute=1`),
/// highest routing/DNS metric (`IpInterfaceMetric=1` to beat ISP DNS in Windows SMHNR),
/// static clean public DNS (`1.1.1.1` / `8.8.8.8` + IPv6 Cloudflare/Google DNS), and disables
/// LAN file-sharing over public relays — requiring ZERO Administrator/UAC elevation!
pub fn patch_rasphone_pbk_content(content: &str, profile_name: &str) -> String {
    const OVERRIDES: &[(&str, &str)] = &[
        ("IpPrioritizeRemote", "1"),
        ("IpInterfaceMetric", "1"),
        ("IpNameAssign", "2"),
        ("IpDnsAddress", "1.1.1.1"),
        ("IpDns2Address", "8.8.8.8"),
        ("IpDnsFlags", "0"),
        ("IpDnsSuffix", ""),
        ("Ipv6PrioritizeRemote", "1"),
        ("Ipv6InterfaceMetric", "1"),
        ("Ipv6NameAssign", "2"),
        ("Ipv6DnsAddress", "2606:4700:4700::1111"),
        ("Ipv6Dns2Address", "2001:4860:4860::8888"),
        ("DisableClassBasedDefaultRoute", "1"),
        ("ShareMsFilePrint", "0"),
        ("BindMsNetClient", "0"),
    ];

    let target_header = format!("[{profile_name}]");
    let use_crlf = content.contains("\r\n");
    let eol = if use_crlf { "\r\n" } else { "\n" };

    let mut out_lines: Vec<String> = Vec::new();
    let mut in_target = false;
    let mut seen = [false; 15];

    let flush_missing = |out: &mut Vec<String>, seen_flags: &mut [bool; 15]| {
        for (i, (k, v)) in OVERRIDES.iter().enumerate() {
            if !seen_flags[i] {
                out.push(format!("{k}={v}"));
                seen_flags[i] = true;
            }
        }
    };

    for raw_line in content.lines() {
        let trimmed = raw_line.trim().trim_start_matches('\u{FEFF}');
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_target {
                flush_missing(&mut out_lines, &mut seen);
            }
            in_target = trimmed.eq_ignore_ascii_case(&target_header);
            if in_target {
                seen = [false; 15];
            }
            out_lines.push(raw_line.to_string());
            continue;
        }

        if in_target {
            // Insert any missing keys right before sub-blocks like NETCOMPONENTS= / MEDIA=
            if trimmed.starts_with("NETCOMPONENTS=") || trimmed.starts_with("MEDIA=") {
                flush_missing(&mut out_lines, &mut seen);
                out_lines.push(raw_line.to_string());
                continue;
            }
            if let Some((key, _)) = raw_line.split_once('=') {
                let k_trim = key.trim();
                if let Some(pos) = OVERRIDES
                    .iter()
                    .position(|(ok, _)| ok.eq_ignore_ascii_case(k_trim))
                {
                    seen[pos] = true;
                    out_lines.push(format!("{}={}", OVERRIDES[pos].0, OVERRIDES[pos].1));
                    continue;
                }
            }
        }
        out_lines.push(raw_line.to_string());
    }

    if in_target {
        flush_missing(&mut out_lines, &mut seen);
    }

    let mut joined = out_lines.join(eol);
    if content.ends_with('\n') {
        joined.push_str(eol);
    }
    joined
}

fn is_valid_ipv4(ip: &str) -> bool {
    let mut parts = ip.split('.');
    let mut count = 0;
    for p in &mut parts {
        if p.parse::<u8>().is_err() {
            return false;
        }
        count += 1;
    }
    count == 4
}

#[cfg(target_os = "windows")]
mod platform {
    use super::*;
    use std::ffi::c_void;
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use std::sync::mpsc;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
        WINHTTP_FLAG_REFRESH, WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS,
        WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    };
    use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const VPN_PROFILE_NAME: &str = "RustamicVPN";

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn http_get(
        host: &str,
        port: u16,
        path: &str,
        tls: bool,
        timeout_ms: i32,
    ) -> Result<String, String> {
        unsafe {
            let sess = WinHttpOpen(
                w!("RustamicVPN/1.7"),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            );
            if sess.is_null() {
                return Err("WinHttpOpen failed".to_string());
            }
            let _ = WinHttpSetTimeouts(sess, timeout_ms, timeout_ms, timeout_ms, timeout_ms);
            let wide_host = to_wide(host);
            let conn = WinHttpConnect(sess, PCWSTR(wide_host.as_ptr()), port, 0);
            if conn.is_null() {
                let _ = WinHttpCloseHandle(sess);
                return Err("WinHttpConnect failed".to_string());
            }
            let wide_path = to_wide(path);
            let flags = if tls {
                WINHTTP_FLAG_SECURE
            } else {
                WINHTTP_OPEN_REQUEST_FLAGS(0)
            };
            let req = WinHttpOpenRequest(
                conn,
                w!("GET"),
                PCWSTR(wide_path.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                flags,
            );
            if req.is_null() {
                let _ = WinHttpCloseHandle(conn);
                let _ = WinHttpCloseHandle(sess);
                return Err("WinHttpOpenRequest failed".to_string());
            }

            let ok = WinHttpSendRequest(req, None, None, 0, 0, 0).is_ok()
                && WinHttpReceiveResponse(req, std::ptr::null_mut()).is_ok();
            if !ok {
                let _ = WinHttpCloseHandle(req);
                let _ = WinHttpCloseHandle(conn);
                let _ = WinHttpCloseHandle(sess);
                return Err("HTTP request failed".to_string());
            }

            let mut status: u32 = 0;
            let mut status_len: u32 = std::mem::size_of::<u32>() as u32;
            let _ = WinHttpQueryHeaders(
                req,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut status as *mut u32 as *mut _),
                &mut status_len,
                std::ptr::null_mut(),
            );

            let mut out = Vec::with_capacity(4096);
            let mut buf = [0u8; 8192];
            loop {
                let mut avail = 0u32;
                if WinHttpQueryDataAvailable(req, &mut avail).is_err() || avail == 0 {
                    break;
                }
                let to_read = (avail as usize).min(buf.len()) as u32;
                let mut read = 0u32;
                if WinHttpReadData(req, buf.as_mut_ptr() as *mut c_void, to_read, &mut read).is_err()
                    || read == 0
                {
                    break;
                }
                out.extend_from_slice(&buf[..read as usize]);
                if out.len() > 8 * 1024 * 1024 {
                    break;
                }
            }

            let _ = WinHttpCloseHandle(req);
            let _ = WinHttpCloseHandle(conn);
            let _ = WinHttpCloseHandle(sess);

            if !(200..300).contains(&status) {
                return Err(format!("HTTP {status}"));
            }
            Ok(String::from_utf8_lossy(&out).into_owned())
        }
    }

    /// Probes whether `<hostname>.opengw.net:443` completes a Windows-trusted TLS handshake
    /// using Schannel (exact same certificate store as Windows SSTP!). Takes <=700ms and lets us
    /// skip untrusted/closed SSTP endpoints immediately without hanging 15-30s on `rasdial`.
    fn probe_sstp_tls_trusted(fqdn: &str) -> bool {
        unsafe {
            let sess = WinHttpOpen(
                w!("RustamicVPN/1.7"),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            );
            if sess.is_null() {
                return false;
            }
            let _ = WinHttpSetTimeouts(sess, 650, 650, 650, 650);
            let wide_host = to_wide(fqdn);
            let conn = WinHttpConnect(sess, PCWSTR(wide_host.as_ptr()), 443, 0);
            if conn.is_null() {
                let _ = WinHttpCloseHandle(sess);
                return false;
            }
            let req = WinHttpOpenRequest(
                conn,
                w!("HEAD"),
                w!("/"),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            );
            if req.is_null() {
                let _ = WinHttpCloseHandle(conn);
                let _ = WinHttpCloseHandle(sess);
                return false;
            }
            let ok = WinHttpSendRequest(req, None, None, 0, 0, 0).is_ok()
                && WinHttpReceiveResponse(req, std::ptr::null_mut()).is_ok();
            let _ = WinHttpCloseHandle(req);
            let _ = WinHttpCloseHandle(conn);
            let _ = WinHttpCloseHandle(sess);
            ok
        }
    }

    /// Fast HTTPS reachability check used to verify Steam Store (`store.steampowered.com`)
    /// and Steam Workshop (`steamcommunity.com/workshop/`) through the live VPN tunnel.
    fn probe_https_reachable(host: &str, path: &str, timeout_ms: i32) -> bool {
        unsafe {
            let sess = WinHttpOpen(
                w!("Mozilla/5.0 (Windows NT 10.0; Win64; x64) RustamicVPN/1.8"),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            );
            if sess.is_null() {
                return false;
            }
            let _ = WinHttpSetTimeouts(sess, timeout_ms, timeout_ms, timeout_ms, timeout_ms);
            let wide_host = to_wide(host);
            let conn = WinHttpConnect(sess, PCWSTR(wide_host.as_ptr()), 443, 0);
            if conn.is_null() {
                let _ = WinHttpCloseHandle(sess);
                return false;
            }
            let wide_path = to_wide(path);
            let req = WinHttpOpenRequest(
                conn,
                w!("HEAD"),
                PCWSTR(wide_path.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE | WINHTTP_FLAG_REFRESH,
            );
            if req.is_null() {
                let _ = WinHttpCloseHandle(conn);
                let _ = WinHttpCloseHandle(sess);
                return false;
            }
            let ok = WinHttpSendRequest(req, None, None, 0, 0, 0).is_ok()
                && WinHttpReceiveResponse(req, std::ptr::null_mut()).is_ok();
            let mut status: u32 = 0;
            let mut status_len: u32 = std::mem::size_of::<u32>() as u32;
            if ok {
                let _ = WinHttpQueryHeaders(
                    req,
                    WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                    PCWSTR::null(),
                    Some(&mut status as *mut u32 as *mut _),
                    &mut status_len,
                    std::ptr::null_mut(),
                );
            }
            let _ = WinHttpCloseHandle(req);
            let _ = WinHttpCloseHandle(conn);
            let _ = WinHttpCloseHandle(sess);
            ok && (200..400).contains(&status)
        }
    }

    /// Concurrently verifies BOTH Steam Store homepage and Steam Workshop through the active tunnel.
    fn probe_steam_access() -> SteamCheckStatus {
        let store_h = std::thread::spawn(|| {
            probe_https_reachable("store.steampowered.com", "/", 3200)
                || {
                    std::thread::sleep(std::time::Duration::from_millis(350));
                    probe_https_reachable("store.steampowered.com", "/", 3200)
                }
        });
        let workshop_h = std::thread::spawn(|| {
            probe_https_reachable("steamcommunity.com", "/workshop/", 3200)
                || {
                    std::thread::sleep(std::time::Duration::from_millis(350));
                    probe_https_reachable("steamcommunity.com", "/workshop/", 3200)
                }
        });
        let store_ok = store_h.join().unwrap_or(false);
        let workshop_ok = workshop_h.join().unwrap_or(false);
        match (store_ok, workshop_ok) {
            (true, true) => SteamCheckStatus::Ready,
            (true, false) => SteamCheckStatus::PartialStore,
            _ => SteamCheckStatus::Blocked,
        }
    }

    fn patch_user_rasphone_pbk() {
        let Ok(appdata) = std::env::var("APPDATA") else {
            return;
        };
        let pbk_path = std::path::PathBuf::from(appdata)
            .join("Microsoft")
            .join("Network")
            .join("Connections")
            .join("Pbk")
            .join("rasphone.pbk");
        if let Ok(raw) = std::fs::read_to_string(&pbk_path) {
            let patched = patch_rasphone_pbk_content(&raw, VPN_PROFILE_NAME);
            if patched != raw {
                let _ = std::fs::write(&pbk_path, patched);
            }
        }
    }

    fn run_hidden(program: &str, args: &[&str]) -> Result<(bool, String), String> {
        let out = Command::new(program)
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| e.to_string())?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        let combined = format!("{stdout}\n{stderr}").trim().to_string();
        Ok((out.status.success(), combined))
    }

    fn query_ras_connected() -> bool {
        if let Ok((_, txt)) = run_hidden("rasdial.exe", &[]) {
            return txt
                .to_lowercase()
                .contains(&VPN_PROFILE_NAME.to_lowercase());
        }
        false
    }

    fn fetch_public_ip() -> (String, String) {
        if let Ok(body) = http_get(
            "ip-api.com",
            80,
            "/json/?fields=status,countryCode,query",
            false,
            3500,
        ) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) {
                let ip = v
                    .get("query")
                    .and_then(|s| s.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let cc = v
                    .get("countryCode")
                    .and_then(|s| s.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_uppercase();
                if !ip.is_empty() {
                    return (ip, cc);
                }
            }
        }
        if let Ok(body) = http_get("api.ipify.org", 443, "/", true, 3500) {
            let ip = body.trim().to_string();
            if is_valid_ipv4(&ip) {
                return (ip, String::new());
            }
        }
        (String::new(), String::new())
    }

    fn fetch_vpngate_servers() -> Result<VpnDirectory, String> {
        let body = http_get("www.vpngate.net", 443, "/api/iphone/", true, 8000)
            .or_else(|_| http_get("www.vpngate.net", 80, "/api/iphone/", false, 8000))?;
        let parsed = parse_vpngate_csv(&body);
        if parsed.0.is_empty() {
            return Err("No VPN servers returned".to_string());
        }
        Ok(parsed)
    }

    fn sanitize_ps_arg(s: &str) -> String {
        s.chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
            .collect()
    }

    fn configure_and_dial_ras(server_addr: &str, tunnel_type: &str) -> Result<(), String> {
        let safe_addr = sanitize_ps_arg(server_addr);
        if safe_addr.is_empty() {
            return Err("Invalid server address".to_string());
        }
        let ps_cmd = if tunnel_type == "L2tp" {
            format!(
                "Remove-VpnConnection -Name '{VPN_PROFILE_NAME}' -Force -ErrorAction SilentlyContinue; \
                 Add-VpnConnection -Name '{VPN_PROFILE_NAME}' -ServerAddress '{safe_addr}' -TunnelType L2tp \
                 -L2tpPsk 'vpn' -AuthenticationMethod Pap,Chap,MSChapv2 -EncryptionLevel Optional \
                 -RememberCredential $true -Force | Out-Null"
            )
        } else {
            format!(
                "Remove-VpnConnection -Name '{VPN_PROFILE_NAME}' -Force -ErrorAction SilentlyContinue; \
                 Add-VpnConnection -Name '{VPN_PROFILE_NAME}' -ServerAddress '{safe_addr}' -TunnelType Sstp \
                 -AuthenticationMethod Pap,Chap,MSChapv2 -EncryptionLevel Optional \
                 -RememberCredential $true -Force | Out-Null"
            )
        };
        let (ok_cfg, out_cfg) = run_hidden(
            "powershell.exe",
            &[
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &ps_cmd,
            ],
        )?;
        if !ok_cfg {
            return Err(format!("Profile setup failed: {}", short_err(&out_cfg)));
        }

        // Enforce full-tunnel default gateway (IpPrioritizeRemote=1 -> SplitTunneling=False),
        // highest interface metric (1), and clean Cloudflare/Google DNS (1.1.1.1 / 8.8.8.8)
        // directly in user rasphone.pbk without requiring Admin/UAC elevation!
        // (Passing -SplitTunneling:$false to Add-VpnConnection fails with WIN32 5 Access Denied
        // when non-elevated, whereas patching rasphone.pbk works cleanly for all system apps.)
        patch_user_rasphone_pbk();

        let (ok_dial, out_dial) = run_hidden("rasdial.exe", &[VPN_PROFILE_NAME, "vpn", "vpn"])?;
        if ok_dial {
            // Brief settle for Windows route table (0.0.0.0/0 metric 1) + Dnscache binding
            std::thread::sleep(std::time::Duration::from_millis(750));
            let _ = run_hidden("ipconfig.exe", &["/flushdns"]);
            Ok(())
        } else {
            Err(short_err(&out_dial))
        }
    }

    fn short_err(raw: &str) -> String {
        for line in raw.lines() {
            let l = line.trim();
            if l.is_empty() {
                continue;
            }
            if l.contains("789") {
                return "Error 789 (L2TP NAT) — try next IP".to_string();
            }
            if l.contains("809") || l.contains("800") {
                return "Server busy/unreachable — try next IP".to_string();
            }
            if l.contains("691") {
                return "Auth rejected — try next IP".to_string();
            }
        }
        let first = raw
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("Connection failed")
            .trim();
        let mut s: String = first.chars().take(54).collect();
        if first.chars().count() > 54 {
            s.push_str("...");
        }
        s
    }

    /// Standalone Windows-native connect: checks if `<hostname>.opengw.net:443` has a
    /// Windows-trusted SSTP certificate first (works through any NAT/firewall without tweaks),
    /// then falls back cleanly to L2TP/IPsec (`PSK = vpn`) on the server IP!
    fn dial_server_standalone(srv: &VpnServer) -> Result<&'static str, String> {
        let mut last_err = String::new();
        if !srv.hostname.is_empty() {
            let fqdn = format!("{}.opengw.net", srv.hostname);
            if probe_sstp_tls_trusted(&fqdn) {
                match configure_and_dial_ras(&fqdn, "Sstp") {
                    Ok(()) => return Ok("SSTP"),
                    Err(e) => last_err = e,
                }
            }
        }
        match configure_and_dial_ras(&srv.ip, "L2tp") {
            Ok(()) => Ok("L2TP"),
            Err(e) => Err(if last_err.is_empty() { e } else { last_err }),
        }
    }

    fn disconnect_ras() {
        let _ = run_hidden("rasdial.exe", &[VPN_PROFILE_NAME, "/disconnect"]);
    }

    fn publish(latest: &Arc<Mutex<VpnSnapshot>>, hwnd_raw: isize, msg_id: u32, snap: &VpnSnapshot) {
        if let Ok(mut g) = latest.lock() {
            *g = snap.clone();
        }
        unsafe {
            let _ = PostMessageW(HWND(hwnd_raw as *mut _), msg_id, WPARAM(0), LPARAM(0));
        }
    }

    pub fn start_vpn_service(hwnd_raw: isize, msg_id: u32) -> VpnController {
        let latest = Arc::new(Mutex::new(VpnSnapshot::default()));
        let (cmd_tx, cmd_rx) = mpsc::channel::<VpnCommand>();
        let latest_bg = latest.clone();

        let _ = std::thread::Builder::new()
            .name("vpn-svc".to_string())
            .stack_size(512 * 1024)
            .spawn(move || {
                let mut snap = VpnSnapshot::default();

                // Block in kernel (0.00% CPU, 0 network requests) until user opens VPN page!
                while let Ok(cmd) = cmd_rx.recv() {
                    match cmd {
                        VpnCommand::Refresh => {
                            snap.loading_servers = true;
                            snap.status_detail.clear();
                            publish(&latest_bg, hwnd_raw, msg_id, &snap);

                            let ras_on = query_ras_connected();
                            if ras_on {
                                snap.status = VpnStatus::Connected;
                            } else if snap.status == VpnStatus::Connected {
                                snap.status = VpnStatus::Disconnected;
                                snap.active_server = None;
                                snap.active_protocol.clear();
                                snap.steam_status = SteamCheckStatus::Unknown;
                            }

                            let (ip, cc) = fetch_public_ip();
                            if !ip.is_empty() {
                                snap.public_ip = ip;
                                snap.public_country = cc;
                            }
                            if snap.status == VpnStatus::Connected {
                                snap.steam_status = probe_steam_access();
                            }

                            match fetch_vpngate_servers() {
                                Ok((servers, countries)) => {
                                    snap.servers = servers;
                                    snap.countries = countries;
                                }
                                Err(e) => {
                                    if snap.servers.is_empty() {
                                        snap.status_detail = e;
                                    }
                                }
                            }
                            snap.loading_servers = false;
                            publish(&latest_bg, hwnd_raw, msg_id, &snap);
                        }
                        VpnCommand::ConnectAuto => {
                            if snap.servers.is_empty() {
                                snap.status = VpnStatus::Connecting;
                                snap.active_mode_auto = true;
                                snap.steam_status = SteamCheckStatus::Unknown;
                                snap.status_detail = "Loading servers...".to_string();
                                publish(&latest_bg, hwnd_raw, msg_id, &snap);
                                if let Ok((servers, countries)) = fetch_vpngate_servers() {
                                    snap.servers = servers;
                                    snap.countries = countries;
                                }
                            }

                            let candidates = rank_auto_candidates(&snap.servers, 16);
                            if candidates.is_empty() {
                                snap.status = VpnStatus::Error;
                                snap.status_detail = "No VPN servers available".to_string();
                                publish(&latest_bg, hwnd_raw, msg_id, &snap);
                                continue;
                            }

                            snap.status = VpnStatus::Connecting;
                            snap.active_mode_auto = true;
                            snap.steam_status = SteamCheckStatus::Checking;
                            snap.status_detail = "Finding fastest Steam-ready route...".to_string();
                            publish(&latest_bg, hwnd_raw, msg_id, &snap);

                            disconnect_ras();

                            // Probe SSTP TLS trust concurrently on top candidates (~650ms total)
                            // so SSTP-ready NAT-friendly servers are tried first!
                            let mut probe_handles = Vec::with_capacity(candidates.len());
                            for srv in candidates {
                                probe_handles.push(std::thread::spawn(move || {
                                    let sstp_ok = !srv.hostname.is_empty()
                                        && probe_sstp_tls_trusted(&format!(
                                            "{}.opengw.net",
                                            srv.hostname
                                        ));
                                    (srv, sstp_ok)
                                }));
                            }
                            let mut probed: Vec<(VpnServer, bool)> = probe_handles
                                .into_iter()
                                .filter_map(|h| h.join().ok())
                                .collect();
                            probed.sort_by_key(|(_, ok)| !*ok);

                            let mut connected: Option<(VpnServer, &'static str, SteamCheckStatus)> =
                                None;
                            let mut last_err = String::new();
                            for (srv, sstp_ok) in probed.into_iter().take(6) {
                                snap.active_server = Some(srv.clone());
                                snap.status_detail =
                                    format!("Auto · {} ({})...", srv.country_code, srv.ip);
                                publish(&latest_bg, hwnd_raw, msg_id, &snap);

                                let res = if sstp_ok {
                                    let fqdn = format!("{}.opengw.net", srv.hostname);
                                    configure_and_dial_ras(&fqdn, "Sstp")
                                        .map(|_| "SSTP")
                                        .or_else(|_| {
                                            configure_and_dial_ras(&srv.ip, "L2tp").map(|_| "L2TP")
                                        })
                                } else {
                                    configure_and_dial_ras(&srv.ip, "L2tp").map(|_| "L2TP")
                                };
                                match res {
                                    Ok(proto) => {
                                        snap.status_detail = format!(
                                            "Verifying Steam Store & Workshop ({})...",
                                            srv.country_code
                                        );
                                        publish(&latest_bg, hwnd_raw, msg_id, &snap);
                                        let steam = probe_steam_access();
                                        if steam == SteamCheckStatus::Ready {
                                            connected = Some((srv, proto, steam));
                                            break;
                                        }
                                        // Relay connected via RAS but failed Steam/Workshop check —
                                        // drop it and automatically try the next clean relay!
                                        last_err = format!(
                                            "{} ({}) blocked Steam — trying next",
                                            srv.country_code, srv.ip
                                        );
                                        disconnect_ras();
                                    }
                                    Err(e) => {
                                        last_err = e;
                                    }
                                }
                            }

                            if let Some((srv, proto, steam)) = connected {
                                snap.status = VpnStatus::Connected;
                                snap.active_mode_auto = true;
                                snap.active_server = Some(srv.clone());
                                snap.active_protocol = proto.to_string();
                                snap.steam_status = steam;
                                snap.status_detail.clear();
                                let (ip, cc) = fetch_public_ip();
                                if !ip.is_empty() {
                                    snap.public_ip = ip;
                                    snap.public_country = cc;
                                } else {
                                    snap.public_ip = srv.ip.clone();
                                    snap.public_country = srv.country_code.clone();
                                }
                            } else {
                                snap.status = VpnStatus::Error;
                                snap.active_server = None;
                                snap.active_protocol.clear();
                                snap.steam_status = SteamCheckStatus::Blocked;
                                snap.status_detail = if last_err.is_empty() {
                                    "All auto relays busy — pick JP/SG/US".to_string()
                                } else {
                                    last_err
                                };
                            }
                            publish(&latest_bg, hwnd_raw, msg_id, &snap);
                        }
                        VpnCommand::ConnectServer(srv) => {
                            snap.status = VpnStatus::Connecting;
                            snap.active_mode_auto = false;
                            snap.active_server = Some(srv.clone());
                            snap.steam_status = SteamCheckStatus::Checking;
                            snap.status_detail = format!("{} · {}...", srv.country_code, srv.ip);
                            publish(&latest_bg, hwnd_raw, msg_id, &snap);

                            disconnect_ras();

                            match dial_server_standalone(&srv) {
                                Ok(proto) => {
                                    snap.status = VpnStatus::Connected;
                                    snap.active_mode_auto = false;
                                    snap.active_server = Some(srv.clone());
                                    snap.active_protocol = proto.to_string();
                                    snap.status_detail =
                                        "Verifying Steam Store & Workshop...".to_string();
                                    publish(&latest_bg, hwnd_raw, msg_id, &snap);

                                    let steam = probe_steam_access();
                                    snap.steam_status = steam;
                                    snap.status_detail.clear();
                                    let (ip, cc) = fetch_public_ip();
                                    if !ip.is_empty() {
                                        snap.public_ip = ip;
                                        snap.public_country = cc;
                                    } else {
                                        snap.public_ip = srv.ip.clone();
                                        snap.public_country = srv.country_code.clone();
                                    }
                                }
                                Err(e) => {
                                    snap.status = VpnStatus::Error;
                                    snap.active_protocol.clear();
                                    snap.steam_status = SteamCheckStatus::Unknown;
                                    snap.status_detail = e;
                                }
                            }
                            publish(&latest_bg, hwnd_raw, msg_id, &snap);
                        }
                        VpnCommand::CheckSteam => {
                            snap.steam_status = SteamCheckStatus::Checking;
                            publish(&latest_bg, hwnd_raw, msg_id, &snap);
                            snap.steam_status = probe_steam_access();
                            publish(&latest_bg, hwnd_raw, msg_id, &snap);
                        }
                        VpnCommand::Disconnect => {
                            snap.status = VpnStatus::Disconnecting;
                            snap.status_detail.clear();
                            publish(&latest_bg, hwnd_raw, msg_id, &snap);

                            disconnect_ras();
                            snap.active_server = None;
                            snap.active_protocol.clear();
                            snap.steam_status = SteamCheckStatus::Unknown;
                            snap.status = VpnStatus::Disconnected;
                            let (ip, cc) = fetch_public_ip();
                            if !ip.is_empty() {
                                snap.public_ip = ip;
                                snap.public_country = cc;
                            }
                            publish(&latest_bg, hwnd_raw, msg_id, &snap);
                        }
                    }
                }
            });

        VpnController { latest, cmd_tx }
    }
}

#[cfg(target_os = "windows")]
pub use platform::start_vpn_service;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_ranks_vpngate_csv_by_score_and_country() {
        let sample = "\
*vpn_servers
#HostName,IP,Score,Ping,Speed,CountryLong,CountryShort,NumVpnSessions,Uptime,TotalUsers,TotalTraffic,LogType,Operator,Message,OpenVPN_ConfigData_Base64
vpn111,219.100.37.141,1200000,32,145000000,Japan,JP,12,1000,50,100,2weeks,op,,YWJj
vpn222,219.100.37.200,900000,45,88000000,Japan,JP,8,1000,40,100,2weeks,op,,ZGVm
vpn333,198.51.100.42,1500000,60,210000000,United States,US,20,2000,80,200,2weeks,op,,Z2hp
badhost,not-an-ip,9999999,10,999000000,Invalid,XX,1,1,1,1,2weeks,op,,
*";
        let (servers, countries) = parse_vpngate_csv(sample);
        assert_eq!(servers.len(), 3);
        assert_eq!(countries.len(), 2);
        assert_eq!(countries[0].0, "US");
        assert_eq!(countries[0].2, 1);
        assert_eq!(countries[1].0, "JP");
        assert_eq!(countries[1].2, 2);
        assert_eq!(servers[0].ip, "198.51.100.42");
        assert_eq!(servers[0].speed_mbps, 210);
        assert_eq!(servers[1].ip, "219.100.37.141");
        assert_eq!(servers[1].ping_ms, 32);

        let auto_top = rank_auto_candidates(&servers, 2);
        assert_eq!(auto_top.len(), 2);
        assert_eq!(auto_top[0].ip, "219.100.37.141"); // JP 145Mbps / 32ms beats US 210Mbps / 60ms!
    }

    #[test]
    fn auto_ranking_excludes_steam_blocked_countries_and_prefers_sg_jp() {
        let servers = vec![
            VpnServer {
                hostname: "vpn-vn".into(),
                ip: "14.160.1.1".into(),
                country_code: "VN".into(),
                country_name: "Vietnam".into(),
                ping_ms: 8,
                speed_mbps: 500,
                score: 9_000_000,
                ovpn_b64: String::new(),
            },
            VpnServer {
                hostname: "vpn-sg".into(),
                ip: "103.10.1.1".into(),
                country_code: "SG".into(),
                country_name: "Singapore".into(),
                ping_ms: 35,
                speed_mbps: 120,
                score: 800_000,
                ovpn_b64: String::new(),
            },
            VpnServer {
                hostname: "vpn-de".into(),
                ip: "195.10.1.1".into(),
                country_code: "DE".into(),
                country_name: "Germany".into(),
                ping_ms: 190,
                speed_mbps: 120,
                score: 800_000,
                ovpn_b64: String::new(),
            },
        ];
        let ranked = rank_auto_candidates(&servers, 5);
        assert!(ranked.iter().all(|s| s.country_code != "VN"));
        assert_eq!(ranked[0].country_code, "SG");
    }

    #[test]
    fn patches_rasphone_pbk_for_full_tunnel_and_clean_dns() {
        let sample = "[OtherVPN]\r\nIpPrioritizeRemote=0\r\nIpDnsAddress=0.0.0.0\r\n\r\n\
[RustamicVPN]\r\nType=2\r\nIpPrioritizeRemote=0\r\nIpInterfaceMetric=0\r\nIpNameAssign=1\r\n\
IpDnsAddress=0.0.0.0\r\nIpDns2Address=0.0.0.0\r\nIpv6PrioritizeRemote=0\r\n\
Ipv6InterfaceMetric=0\r\nIpv6NameAssign=1\r\nIpv6DnsAddress=::\r\nIpv6Dns2Address=::\r\n\
DisableClassBasedDefaultRoute=0\r\nShareMsFilePrint=1\r\nBindMsNetClient=1\r\n\
NETCOMPONENTS=\r\nms_msclient=1\r\n";

        let patched = patch_rasphone_pbk_content(sample, "RustamicVPN");
        // Other VPN entry must stay completely untouched!
        assert!(patched.contains("[OtherVPN]\r\nIpPrioritizeRemote=0\r\nIpDnsAddress=0.0.0.0"));
        // RustamicVPN entry must enforce full tunnel + metric 1 + Cloudflare/Google DNS!
        assert!(patched.contains("[RustamicVPN]\r\nType=2\r\nIpPrioritizeRemote=1\r\n"));
        assert!(patched.contains("IpInterfaceMetric=1\r\n"));
        assert!(patched.contains("IpNameAssign=2\r\n"));
        assert!(patched.contains("IpDnsAddress=1.1.1.1\r\n"));
        assert!(patched.contains("IpDns2Address=8.8.8.8\r\n"));
        assert!(patched.contains("Ipv6PrioritizeRemote=1\r\n"));
        assert!(patched.contains("Ipv6DnsAddress=2606:4700:4700::1111\r\n"));
        assert!(patched.contains("DisableClassBasedDefaultRoute=1\r\n"));
        assert!(patched.contains("ShareMsFilePrint=0\r\n"));
        assert!(patched.contains("BindMsNetClient=0\r\n"));
    }
}
