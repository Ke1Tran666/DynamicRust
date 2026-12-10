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

#[derive(Debug, Clone, Default)]
pub struct VpnSnapshot {
    pub status: VpnStatus,
    pub active_mode_auto: bool,
    pub active_server: Option<VpnServer>,
    pub active_protocol: String,
    pub public_ip: String,
    pub public_country: String,
    pub status_detail: String,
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

/// Picks up to `limit` fastest low-latency candidates across all countries for standalone Auto mode.
pub fn rank_auto_candidates(servers: &[VpnServer], limit: usize) -> Vec<VpnServer> {
    let mut list = servers.to_vec();
    list.sort_by(|a, b| {
        let a_good_ping = a.ping_ms.clamp(1, 999) as u64;
        let b_good_ping = b.ping_ms.clamp(1, 999) as u64;
        // Prefer high speed & low latency relays
        let a_rank = (a.speed_mbps as u64 * 1000) / a_good_ping + (a.score / 5000);
        let b_rank = (b.speed_mbps as u64 * 1000) / b_good_ping + (b.score / 5000);
        b_rank.cmp(&a_rank).then_with(|| a.ping_ms.cmp(&b.ping_ms))
    });
    list.truncate(limit);
    list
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
        WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS, WINHTTP_QUERY_FLAG_NUMBER,
        WINHTTP_QUERY_STATUS_CODE,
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

        let (ok_dial, out_dial) = run_hidden("rasdial.exe", &[VPN_PROFILE_NAME, "vpn", "vpn"])?;
        if ok_dial {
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
                            }

                            let (ip, cc) = fetch_public_ip();
                            if !ip.is_empty() {
                                snap.public_ip = ip;
                                snap.public_country = cc;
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
                                snap.status_detail = "Loading servers...".to_string();
                                publish(&latest_bg, hwnd_raw, msg_id, &snap);
                                if let Ok((servers, countries)) = fetch_vpngate_servers() {
                                    snap.servers = servers;
                                    snap.countries = countries;
                                }
                            }

                            let candidates = rank_auto_candidates(&snap.servers, 10);
                            if candidates.is_empty() {
                                snap.status = VpnStatus::Error;
                                snap.status_detail = "No VPN servers available".to_string();
                                publish(&latest_bg, hwnd_raw, msg_id, &snap);
                                continue;
                            }

                            snap.status = VpnStatus::Connecting;
                            snap.active_mode_auto = true;
                            snap.status_detail = "Finding fastest route...".to_string();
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

                            let mut connected: Option<(VpnServer, &'static str)> = None;
                            let mut last_err = String::new();
                            for (srv, sstp_ok) in probed.into_iter().take(4) {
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
                                        connected = Some((srv, proto));
                                        break;
                                    }
                                    Err(e) => {
                                        last_err = e;
                                    }
                                }
                            }

                            if let Some((srv, proto)) = connected {
                                snap.status = VpnStatus::Connected;
                                snap.active_mode_auto = true;
                                snap.active_server = Some(srv.clone());
                                snap.active_protocol = proto.to_string();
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
                                snap.status_detail = if last_err.is_empty() {
                                    "All auto relays busy — pick a country".to_string()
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
                            snap.status_detail = format!("{} · {}...", srv.country_code, srv.ip);
                            publish(&latest_bg, hwnd_raw, msg_id, &snap);

                            disconnect_ras();

                            match dial_server_standalone(&srv) {
                                Ok(proto) => {
                                    snap.status = VpnStatus::Connected;
                                    snap.active_mode_auto = false;
                                    snap.active_server = Some(srv.clone());
                                    snap.active_protocol = proto.to_string();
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
                                    snap.status_detail = e;
                                }
                            }
                            publish(&latest_bg, hwnd_raw, msg_id, &snap);
                        }
                        VpnCommand::Disconnect => {
                            snap.status = VpnStatus::Disconnecting;
                            snap.status_detail.clear();
                            publish(&latest_bg, hwnd_raw, msg_id, &snap);

                            disconnect_ras();
                            snap.active_server = None;
                            snap.active_protocol.clear();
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
        assert_eq!(auto_top[0].ip, "219.100.37.141"); // 145Mbps / 32ms beats 210Mbps / 60ms!
    }
}
