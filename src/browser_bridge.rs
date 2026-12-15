#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

const BRIDGE_ADDR: &str = "127.0.0.1:27184";
const MAX_STATE_AGE: Duration = Duration::from_secs(18);
const MAX_POLL_AGE: Duration = Duration::from_secs(30);
const CLIENT_ALIVE_TIMEOUT: Duration = Duration::from_secs(16);
const LONG_POLL_WAIT: Duration = Duration::from_secs(7);
const MAX_CONCURRENT_CONNS: usize = 16;
const MAX_BODY_BYTES: usize = 65_536;
const MAX_CAPTIONS_BODY_BYTES: usize = 256 * 1024;
const MAX_CACHED_CAPTIONS: usize = 24;
const MAX_CAPTION_CUES: usize = 500;

static ACTIVE_CONNS: AtomicUsize = AtomicUsize::new(0);

struct ConnGuard;
impl Drop for ConnGuard {
    fn drop(&mut self) {
        ACTIVE_CONNS.fetch_sub(1, Ordering::Relaxed);
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct BrowserMediaState {
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub shuffle: Option<bool>,
    #[serde(default)]
    pub repeat: Option<u8>,
    #[serde(default)]
    pub liked: Option<bool>,
    #[serde(default)]
    pub can_shuffle: bool,
    #[serde(default)]
    pub can_repeat: bool,
    #[serde(default)]
    pub can_like: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct BrowserTabMedia {
    pub tab_id: i64,
    #[serde(default)]
    pub window_id: i64,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub is_short: bool,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub video_id: Option<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub artwork_url: String,
    #[serde(default)]
    pub is_playing: bool,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub audible: bool,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub position_secs: f64,
    #[serde(default)]
    pub duration_secs: f64,
    #[serde(default)]
    pub playback_rate: f64,
    #[serde(default)]
    pub shuffle: Option<bool>,
    #[serde(default)]
    pub repeat: Option<u8>,
    #[serde(default)]
    pub liked: Option<bool>,
    #[serde(default)]
    pub can_shuffle: bool,
    #[serde(default)]
    pub can_repeat: bool,
    #[serde(default)]
    pub can_like: bool,
    #[serde(default)]
    pub first_seen_ms: u64,
    #[serde(default)]
    pub last_played_ms: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CaptionCue {
    pub t: f64,
    #[serde(default)]
    pub d: f64,
    pub s: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct VideoCaptions {
    pub video_id: String,
    #[serde(default)]
    pub is_asr: bool,
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub cues: Vec<CaptionCue>,
}

#[derive(Debug, Clone, Default)]
pub struct PrimaryBrowserSnapshot {
    pub client_id: String,
    pub browser: String,
    pub tabs: Vec<BrowserTabMedia>,
    pub updated_at: Option<Instant>,
}

#[derive(Debug, Deserialize)]
struct TabsPayload {
    client_id: String,
    #[serde(default)]
    browser: String,
    #[serde(default)]
    tabs: Vec<BrowserTabMedia>,
}

#[derive(Debug, Deserialize)]
struct ByePayload {
    client_id: String,
}

#[derive(Debug, Clone)]
struct QueuedCommand {
    seq: u64,
    target_client: Option<String>,
    tab_id: Option<i64>,
    cmd: String,
    value: Option<f64>,
}

#[derive(Debug, Clone)]
struct BrowserClientEntry {
    browser: String,
    tabs: Vec<BrowserTabMedia>,
    first_seen: Instant,
    last_seen: Instant,
    tabs_updated_at: Option<Instant>,
}

type CaptionsListener = Arc<dyn Fn(&str) + Send + Sync>;

struct BridgeState {
    seq: u64,
    yt_adblock_seq: u64,
    primary_seq: u64,
    cmds: VecDeque<QueuedCommand>,
    media: Option<BrowserMediaState>,
    media_at: Option<Instant>,
    last_poll_at: Option<Instant>,
    yt_adblock: bool,
    clients: HashMap<String, BrowserClientEntry>,
    primary_client_id: Option<String>,
    captions: HashMap<String, VideoCaptions>,
    captions_order: VecDeque<String>,
    captions_listeners: Vec<CaptionsListener>,
}

impl Default for BridgeState {
    fn default() -> Self {
        Self {
            seq: 0,
            yt_adblock_seq: 0,
            primary_seq: 0,
            cmds: VecDeque::with_capacity(24),
            media: None,
            media_at: None,
            last_poll_at: None,
            yt_adblock: false,
            clients: HashMap::new(),
            primary_client_id: None,
            captions: HashMap::new(),
            captions_order: VecDeque::with_capacity(MAX_CACHED_CAPTIONS + 1),
            captions_listeners: Vec::new(),
        }
    }
}

impl BridgeState {
    fn touch_client(&mut self, client_id: &str, browser: &str, now: Instant) {
        let entry = self
            .clients
            .entry(client_id.to_string())
            .or_insert_with(|| BrowserClientEntry {
                browser: browser.to_string(),
                tabs: Vec::new(),
                first_seen: now,
                last_seen: now,
                tabs_updated_at: None,
            });
        entry.last_seen = now;
        if !browser.is_empty() {
            entry.browser = browser.to_string();
        }
    }

    /// Prunes dead profiles and enforces the single-profile sticky lock:
    /// stays locked on `primary_client_id` while that browser profile is still alive,
    /// and automatically promotes the next live profile once the first one closes.
    fn ensure_primary_client(&mut self, now: Instant) -> bool {
        let prev = self.primary_client_id.clone();
        self.clients
            .retain(|_, c| now.saturating_duration_since(c.last_seen) <= CLIENT_ALIVE_TIMEOUT);

        if let Some(ref cur) = self.primary_client_id {
            if let Some(entry) = self.clients.get(cur) {
                let cur_has_media = !entry.tabs.is_empty();
                let other_has_media = self
                    .clients
                    .iter()
                    .any(|(id, c)| id != cur && !c.tabs.is_empty());
                if cur_has_media || !other_has_media {
                    return false;
                }
            }
            self.primary_client_id = None;
        }

        if !self.clients.is_empty() {
            let mut best: Option<(&String, u8, Instant)> = None;
            for (id, c) in &self.clients {
                let rank = if c.tabs.iter().any(|t| t.is_playing && !t.muted) {
                    2
                } else if !c.tabs.is_empty() {
                    1
                } else {
                    0
                };
                let replace = match best {
                    None => true,
                    Some((_, best_rank, best_first)) => {
                        rank > best_rank || (rank == best_rank && c.first_seen < best_first)
                    }
                };
                if replace {
                    best = Some((id, rank, c.first_seen));
                }
            }
            self.primary_client_id = best.map(|(id, _, _)| id.clone());
        }

        let changed = self.primary_client_id != prev;
        if changed && self.primary_client_id.is_some() {
            self.seq = self.seq.wrapping_add(1).max(1);
            self.primary_seq = self.seq;
        }
        changed
    }

    fn next_command_for(&self, client_id: Option<&str>, after: u64) -> Option<QueuedCommand> {
        self.cmds
            .iter()
            .find(|c| {
                c.seq > after
                    && match (&c.target_client, client_id) {
                        (None, _) => true,
                        (Some(target), Some(cid)) => target == cid,
                        (Some(_), None) => false,
                    }
            })
            .cloned()
    }

    fn has_update_for(&self, client_id: Option<&str>, after: u64) -> bool {
        let promoted_primary = self.primary_seq > after
            && match (&self.primary_client_id, client_id) {
                (Some(pid), Some(cid)) => pid == cid,
                _ => false,
            };
        promoted_primary
            || self.yt_adblock_seq > after
            || self.next_command_for(client_id, after).is_some()
    }
}

struct BridgeHub {
    mu: Mutex<BridgeState>,
    cv: Condvar,
}

static HUB: OnceLock<Arc<BridgeHub>> = OnceLock::new();
static STARTED: OnceLock<()> = OnceLock::new();

fn hub() -> &'static Arc<BridgeHub> {
    HUB.get_or_init(|| {
        Arc::new(BridgeHub {
            mu: Mutex::new(BridgeState::default()),
            cv: Condvar::new(),
        })
    })
}

pub fn start(on_state_change: Arc<dyn Fn() + Send + Sync>) {
    STARTED.get_or_init(|| {
        let _ = std::thread::Builder::new()
            .name("browser-bridge".to_string())
            .stack_size(256 * 1024)
            .spawn(move || run_server(on_state_change));
    });
}

pub fn primary_snapshot() -> Option<PrimaryBrowserSnapshot> {
    let mut g = hub().mu.lock().ok()?;
    let now = Instant::now();
    g.ensure_primary_client(now);
    let primary_id = g.primary_client_id.clone()?;
    let client = g.clients.get(&primary_id)?;
    Some(PrimaryBrowserSnapshot {
        client_id: primary_id,
        browser: client.browser.clone(),
        tabs: client.tabs.clone(),
        updated_at: client.tabs_updated_at.or(Some(client.last_seen)),
    })
}

pub fn captions_for_video(video_id: &str) -> Option<VideoCaptions> {
    let g = hub().mu.lock().ok()?;
    g.captions.get(video_id).cloned()
}

pub fn register_captions_listener(cb: CaptionsListener) {
    if let Ok(mut g) = hub().mu.lock() {
        g.captions_listeners.push(cb);
    }
}

pub fn live_state() -> Option<BrowserMediaState> {
    let mut g = hub().mu.lock().ok()?;
    let now = Instant::now();
    g.ensure_primary_client(now);
    if let Some(ref pid) = g.primary_client_id {
        if let Some(client) = g.clients.get(pid) {
            if let Some(tab) = client
                .tabs
                .iter()
                .find(|t| t.is_playing && !t.muted)
                .or_else(|| client.tabs.first())
            {
                return Some(BrowserMediaState {
                    source: tab.source.clone(),
                    shuffle: tab.shuffle,
                    repeat: tab.repeat,
                    liked: tab.liked,
                    can_shuffle: tab.can_shuffle,
                    can_repeat: tab.can_repeat,
                    can_like: tab.can_like,
                });
            }
        }
    }
    let at = g.media_at?;
    if at.elapsed() <= MAX_STATE_AGE {
        g.media.clone()
    } else {
        None
    }
}

pub fn is_client_connected() -> bool {
    let Ok(mut g) = hub().mu.lock() else {
        return false;
    };
    g.ensure_primary_client(Instant::now());
    if !g.clients.is_empty() {
        return true;
    }
    g.last_poll_at
        .is_some_and(|at| at.elapsed() <= MAX_POLL_AGE)
}

pub fn set_youtube_adblock(enabled: bool) {
    let h = hub();
    let Ok(mut g) = h.mu.lock() else {
        return;
    };
    if g.yt_adblock != enabled {
        g.yt_adblock = enabled;
        g.seq = g.seq.wrapping_add(1).max(1);
        g.yt_adblock_seq = g.seq;
        h.cv.notify_all();
    }
}

pub fn youtube_adblock_enabled() -> bool {
    hub()
        .mu
        .lock()
        .map(|g| g.yt_adblock)
        .unwrap_or(false)
}

pub fn send_tab_command(client_id: &str, tab_id: i64, cmd: &str, value: Option<f64>) -> bool {
    let h = hub();
    let Ok(mut g) = h.mu.lock() else {
        return false;
    };
    let now = Instant::now();
    g.ensure_primary_client(now);
    let connected = g.clients.contains_key(client_id);
    g.seq = g.seq.wrapping_add(1).max(1);
    let seq = g.seq;
    if g.cmds.len() >= 24 {
        g.cmds.pop_front();
    }
    g.cmds.push_back(QueuedCommand {
        seq,
        target_client: Some(client_id.to_string()),
        tab_id: Some(tab_id),
        cmd: cmd.to_string(),
        value,
    });
    h.cv.notify_all();
    connected
}

pub fn send_command(cmd: &str) -> bool {
    let h = hub();
    let Ok(mut g) = h.mu.lock() else {
        return false;
    };
    let now = Instant::now();
    g.ensure_primary_client(now);
    let target = g.primary_client_id.clone();
    let connected = target.is_some()
        || g.last_poll_at
            .is_some_and(|at| at.elapsed() <= MAX_POLL_AGE);
    g.seq = g.seq.wrapping_add(1).max(1);
    let seq = g.seq;
    if g.cmds.len() >= 24 {
        g.cmds.pop_front();
    }
    g.cmds.push_back(QueuedCommand {
        seq,
        target_client: target,
        tab_id: None,
        cmd: cmd.to_string(),
        value: None,
    });
    h.cv.notify_all();
    connected
}

fn is_origin_allowed(origin_header: Option<&str>) -> bool {
    let Some(raw) = origin_header else {
        return true;
    };
    let o = raw.trim().to_ascii_lowercase();
    if o.is_empty() {
        return false;
    }
    o.starts_with("chrome-extension://")
        || o.starts_with("moz-extension://")
        || o.starts_with("extension://")
}

fn is_host_allowed(host_header: Option<&str>) -> bool {
    let Some(raw) = host_header else {
        return true;
    };
    let h = raw.trim().to_ascii_lowercase();
    h == "127.0.0.1:27184" || h == "127.0.0.1"
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_query_param(path: &str, key: &str) -> Option<String> {
    let q = path.split('?').nth(1)?;
    for pair in q.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(percent_decode(v.trim()));
            }
        }
    }
    None
}

fn parse_poll_after(path: &str) -> u64 {
    parse_query_param(path, "after")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0)
}

fn write_http_response(
    stream: &mut TcpStream,
    status: &str,
    body: &str,
    allowed_origin: Option<&str>,
) -> bool {
    let cors_hdr = match allowed_origin {
        Some(o) if !o.trim().is_empty() => format!(
            "Access-Control-Allow-Origin: {}\r\nVary: Origin\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\n",
            o.trim()
        ),
        _ => String::new(),
    };
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json; charset=utf-8\r\n{cors_hdr}Cache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(resp.as_bytes()).is_ok() && stream.flush().is_ok()
}

/// Non-blocking check to detect TCP FIN/RST immediately when a browser profile shuts down
/// while holding an active long-poll socket.
fn is_stream_closed(stream: &TcpStream) -> bool {
    if stream.set_nonblocking(true).is_err() {
        return false;
    }
    let mut b = [0u8; 1];
    let closed = match stream.peek(&mut b) {
        Ok(0) => true,
        Ok(_) => false,
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => false,
        Err(_) => true,
    };
    let _ = stream.set_nonblocking(false);
    closed
}

fn schedule_disconnect_cleanup(
    client_id: String,
    disconnected_at: Instant,
    on_state_change: Arc<dyn Fn() + Send + Sync>,
) {
    let _ = std::thread::Builder::new()
        .name("bridge-failover".to_string())
        .stack_size(128 * 1024)
        .spawn(move || {
            // Brief grace (1.2s) so a momentary network hiccup can reconnect without losing lock,
            // while closing Chrome Profile 1 automatically promotes Profile 2 in ~1.5s!
            std::thread::sleep(Duration::from_millis(1200));
            let h = hub();
            let mut promoted = false;
            if let Ok(mut g) = h.mu.lock() {
                let still_disconnected = g
                    .clients
                    .get(&client_id)
                    .is_some_and(|c| c.last_seen <= disconnected_at);
                if still_disconnected {
                    let was_primary =
                        g.primary_client_id.as_deref() == Some(client_id.as_str());
                    g.clients.remove(&client_id);
                    let changed = g.ensure_primary_client(Instant::now());
                    promoted = was_primary || changed;
                    if promoted {
                        h.cv.notify_all();
                    }
                }
            }
            if promoted {
                on_state_change();
            }
        });
}

fn read_body(stream: &mut TcpStream, initial: &[u8], content_len: usize) -> Vec<u8> {
    let mut body_bytes = initial.to_vec();
    while body_bytes.len() < content_len {
        let mut extra = [0u8; 4096];
        let Ok(m) = stream.read(&mut extra) else {
            break;
        };
        if m == 0 {
            break;
        }
        let remain = content_len.saturating_sub(body_bytes.len());
        body_bytes.extend_from_slice(&extra[..m.min(remain)]);
    }
    body_bytes
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn handle_client(mut stream: TcpStream, on_state_change: Arc<dyn Fn() + Send + Sync>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));

    let mut buf = [0u8; 8192];
    let n = match stream.read(&mut buf) {
        Ok(n) if n > 0 => n,
        _ => return,
    };
    let (head_bytes, initial_body) = match find_header_end(&buf[..n]) {
        Some(pos) => (&buf[..pos], &buf[pos + 4..n]),
        None => (&buf[..n], &[][..]),
    };
    let head = String::from_utf8_lossy(head_bytes);
    let mut lines = head.lines();
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");

    let mut origin: Option<&str> = None;
    let mut host: Option<&str> = None;
    let mut content_len: usize = 0;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            if k.eq_ignore_ascii_case("Origin") {
                origin = Some(v.trim());
            } else if k.eq_ignore_ascii_case("Host") {
                host = Some(v.trim());
            } else if k.eq_ignore_ascii_case("Content-Length") {
                let cap = if path.starts_with("/captions") {
                    MAX_CAPTIONS_BODY_BYTES
                } else {
                    MAX_BODY_BYTES
                };
                content_len = v.trim().parse::<usize>().unwrap_or(0).min(cap);
            }
        }
    }

    if !is_host_allowed(host) || !is_origin_allowed(origin) {
        write_http_response(&mut stream, "403 Forbidden", r#"{"ok":false}"#, None);
        return;
    }

    if method.eq_ignore_ascii_case("OPTIONS") {
        write_http_response(&mut stream, "204 No Content", "", origin);
        return;
    }

    if method.eq_ignore_ascii_case("GET") && path.starts_with("/status") {
        let yt_adblock = youtube_adblock_enabled();
        let json = format!(r#"{{"ok":true,"app":"rustamic","yt_adblock":{yt_adblock}}}"#);
        write_http_response(&mut stream, "200 OK", &json, origin);
        return;
    }

    if method.eq_ignore_ascii_case("GET") && path.starts_with("/poll") {
        let raw_after = parse_poll_after(path);
        let client_id = parse_query_param(path, "client").filter(|s| !s.is_empty());
        let browser = parse_query_param(path, "browser").unwrap_or_default();
        let h = hub();
        let mut g = match h.mu.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        let now = Instant::now();
        g.last_poll_at = Some(now);
        if let Some(ref cid) = client_id {
            g.touch_client(cid, &browser, now);
        }
        let primary_changed_pre = g.ensure_primary_client(now);
        // If DynamicRust restarted while the browser stayed open, client's `after` may exceed
        // our fresh `g.seq` — reset effective cursor to 0 so commands are never missed!
        let after = if raw_after > g.seq { 0 } else { raw_after };
        let seq_reset = raw_after > g.seq;
        let cid_ref = client_id.as_deref();
        let mut peer_closed = false;
        if !seq_reset && !g.has_update_for(cid_ref, after) {
            let deadline = Instant::now() + LONG_POLL_WAIT;
            while !g.has_update_for(cid_ref, after) {
                let now_step = Instant::now();
                if now_step >= deadline {
                    break;
                }
                let slice = deadline
                    .saturating_duration_since(now_step)
                    .min(Duration::from_millis(250));
                let (guard, _) = match h.cv.wait_timeout(g, slice) {
                    Ok(res) => res,
                    Err(_) => return,
                };
                g = guard;
                if is_stream_closed(&stream) {
                    peer_closed = true;
                    break;
                }
            }
        }
        if peer_closed {
            drop(g);
            if let Some(cid) = client_id {
                schedule_disconnect_cleanup(cid, now, on_state_change);
            }
            return;
        }
        let now_after = Instant::now();
        let primary_changed_post = g.ensure_primary_client(now_after);
        let next_cmd = g.next_command_for(cid_ref, after);
        let yt_adblock = g.yt_adblock;
        let is_primary = match (&g.primary_client_id, cid_ref) {
            (Some(pid), Some(cid)) => pid == cid,
            (None, _) => true,
            _ => false,
        };
        let (resp_seq, cmd_json, tab_json, val_json) = if let Some(c) = next_cmd {
            let tab_s = c
                .tab_id
                .map(|id| id.to_string())
                .unwrap_or_else(|| "null".to_string());
            let val_s = c
                .value
                .filter(|v| v.is_finite())
                .map(|v| format!("{v:.3}"))
                .unwrap_or_else(|| "null".to_string());
            (c.seq, format!("\"{}\"", c.cmd), tab_s, val_s)
        } else {
            let base_seq = if is_primary {
                g.yt_adblock_seq.max(g.primary_seq).max(after)
            } else {
                g.yt_adblock_seq.max(after)
            };
            (
                base_seq,
                "null".to_string(),
                "null".to_string(),
                "null".to_string(),
            )
        };
        if primary_changed_pre || primary_changed_post {
            h.cv.notify_all();
        }
        drop(g);
        if primary_changed_pre || primary_changed_post {
            on_state_change();
        }
        let json = format!(
            r#"{{"seq":{resp_seq},"cmd":{cmd_json},"tab_id":{tab_json},"value":{val_json},"yt_adblock":{yt_adblock},"is_primary":{is_primary}}}"#
        );
        let wrote_ok = write_http_response(&mut stream, "200 OK", &json, origin);
        if wrote_ok {
            if let Ok(mut g2) = h.mu.lock() {
                let ts = Instant::now();
                g2.last_poll_at = Some(ts);
                if let Some(ref cid) = client_id {
                    if g2.clients.contains_key(cid) {
                        g2.touch_client(cid, &browser, ts);
                    }
                }
            }
        } else if let Some(cid) = client_id {
            schedule_disconnect_cleanup(cid, now, on_state_change);
        }
        return;
    }

    if method.eq_ignore_ascii_case("POST") && path.starts_with("/tabs") {
        let body_bytes = read_body(&mut stream, initial_body, content_len);
        if let Ok(parsed) = serde_json::from_slice::<TabsPayload>(&body_bytes) {
            if !parsed.client_id.trim().is_empty() {
                let h = hub();
                let mut should_notify = false;
                if let Ok(mut g) = h.mu.lock() {
                    let now = Instant::now();
                    g.last_poll_at = Some(now);
                    g.touch_client(&parsed.client_id, &parsed.browser, now);
                    let mut tabs_changed = false;
                    if let Some(entry) = g.clients.get_mut(&parsed.client_id) {
                        tabs_changed = entry.tabs != parsed.tabs;
                        entry.tabs = parsed.tabs;
                        entry.tabs_updated_at = Some(now);
                    }
                    let primary_changed = g.ensure_primary_client(now);
                    let is_primary =
                        g.primary_client_id.as_deref() == Some(parsed.client_id.as_str());
                    if primary_changed {
                        h.cv.notify_all();
                        should_notify = true;
                    } else if is_primary && tabs_changed {
                        should_notify = true;
                    }
                }
                if should_notify {
                    on_state_change();
                }
                write_http_response(&mut stream, "200 OK", r#"{"ok":true}"#, origin);
            } else {
                write_http_response(&mut stream, "400 Bad Request", r#"{"ok":false}"#, origin);
            }
        } else {
            write_http_response(&mut stream, "400 Bad Request", r#"{"ok":false}"#, origin);
        }
        return;
    }

    if method.eq_ignore_ascii_case("POST") && path.starts_with("/captions") {
        let body_bytes = read_body(&mut stream, initial_body, content_len);
        if let Ok(mut parsed) = serde_json::from_slice::<VideoCaptions>(&body_bytes) {
            let valid_id = parsed.video_id.len() == 11
                && parsed
                    .video_id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
            if valid_id && !parsed.cues.is_empty() {
                parsed.cues.retain(|c| c.t.is_finite() && c.t >= 0.0 && !c.s.trim().is_empty());
                parsed.cues.truncate(MAX_CAPTION_CUES);
                if parsed.cues.len() >= 3 {
                    let vid = parsed.video_id.clone();
                    let listeners = if let Ok(mut g) = hub().mu.lock() {
                        let changed = g.captions.get(&vid) != Some(&parsed);
                        g.captions_order.retain(|k| k != &vid);
                        if g.captions_order.len() >= MAX_CACHED_CAPTIONS {
                            if let Some(old) = g.captions_order.pop_front() {
                                g.captions.remove(&old);
                            }
                        }
                        g.captions_order.push_back(vid.clone());
                        g.captions.insert(vid.clone(), parsed);
                        if changed {
                            g.captions_listeners.clone()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                    for cb in listeners {
                        cb(&vid);
                    }
                    write_http_response(&mut stream, "200 OK", r#"{"ok":true}"#, origin);
                    return;
                }
            }
        }
        write_http_response(&mut stream, "400 Bad Request", r#"{"ok":false}"#, origin);
        return;
    }

    if method.eq_ignore_ascii_case("POST") && path.starts_with("/bye") {
        let body_bytes = read_body(&mut stream, initial_body, content_len);
        if let Ok(parsed) = serde_json::from_slice::<ByePayload>(&body_bytes) {
            let h = hub();
            let mut should_notify = false;
            if let Ok(mut g) = h.mu.lock() {
                let was_primary = g.primary_client_id.as_deref() == Some(parsed.client_id.as_str());
                g.clients.remove(&parsed.client_id);
                let primary_changed = g.ensure_primary_client(Instant::now());
                should_notify = was_primary || primary_changed;
                if should_notify {
                    h.cv.notify_all();
                }
            }
            if should_notify {
                on_state_change();
            }
            write_http_response(&mut stream, "200 OK", r#"{"ok":true}"#, origin);
        } else {
            write_http_response(&mut stream, "400 Bad Request", r#"{"ok":false}"#, origin);
        }
        return;
    }

    if method.eq_ignore_ascii_case("POST") && path.starts_with("/state") {
        let body_bytes = read_body(&mut stream, initial_body, content_len);
        if let Ok(parsed) = serde_json::from_slice::<BrowserMediaState>(&body_bytes) {
            let h = hub();
            if let Ok(mut g) = h.mu.lock() {
                let changed = g.media.as_ref() != Some(&parsed);
                g.media = Some(parsed);
                g.media_at = Some(Instant::now());
                g.last_poll_at = Some(Instant::now());
                drop(g);
                if changed {
                    on_state_change();
                }
            }
            write_http_response(&mut stream, "200 OK", r#"{"ok":true}"#, origin);
        } else {
            write_http_response(&mut stream, "400 Bad Request", r#"{"ok":false}"#, origin);
        }
        return;
    }

    write_http_response(&mut stream, "404 Not Found", r#"{"ok":false}"#, origin);
}

fn run_server(on_state_change: Arc<dyn Fn() + Send + Sync>) {
    let Ok(listener) = TcpListener::bind(BRIDGE_ADDR) else {
        return;
    };
    for incoming in listener.incoming() {
        let Ok(stream) = incoming else {
            break;
        };
        if ACTIVE_CONNS.load(Ordering::Relaxed) >= MAX_CONCURRENT_CONNS {
            drop(stream);
            continue;
        }
        ACTIVE_CONNS.fetch_add(1, Ordering::Relaxed);
        let cb = on_state_change.clone();
        if std::thread::Builder::new()
            .name("bridge-req".to_string())
            .stack_size(128 * 1024)
            .spawn(move || {
                let _guard = ConnGuard;
                handle_client(stream, cb);
            })
            .is_err()
        {
            ACTIVE_CONNS.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_poll_after_extracts_seq() {
        assert_eq!(parse_poll_after("/poll?after=42"), 42);
        assert_eq!(parse_poll_after("/poll?foo=1&after=19&bar=2"), 19);
        assert_eq!(parse_poll_after("/poll"), 0);
    }

    #[test]
    fn origin_guard_strictly_allows_only_extensions_and_rejects_null_and_web() {
        assert!(!is_origin_allowed(Some("https://evil.example.com")));
        assert!(!is_origin_allowed(Some("http://localhost:3000")));
        assert!(!is_origin_allowed(Some("null")));
        assert!(!is_origin_allowed(Some("file:///C:/test.html")));
        assert!(!is_origin_allowed(Some("")));
        assert!(is_origin_allowed(Some("chrome-extension://abcdef123456")));
        assert!(is_origin_allowed(Some("moz-extension://abcdef123456")));
        assert!(is_origin_allowed(Some("extension://abcdef123456")));
        assert!(is_origin_allowed(None));
    }

    #[test]
    fn host_guard_blocks_dns_rebinding() {
        assert!(is_host_allowed(Some("127.0.0.1:27184")));
        assert!(is_host_allowed(Some("127.0.0.1")));
        assert!(is_host_allowed(None));
        assert!(!is_host_allowed(Some("evil.attacker.com:27184")));
        assert!(!is_host_allowed(Some("localhost:27184")));
    }

    #[test]
    fn youtube_adblock_flag_updates_and_bumps_poll_sequence() {
        set_youtube_adblock(false);
        assert!(!youtube_adblock_enabled());
        let seq_before = hub().mu.lock().unwrap().seq;
        set_youtube_adblock(true);
        assert!(youtube_adblock_enabled());
        let seq_after = hub().mu.lock().unwrap().seq;
        assert!(seq_after > seq_before);
        set_youtube_adblock(false);
        assert!(!youtube_adblock_enabled());
    }

    #[test]
    fn primary_profile_stays_locked_while_having_media_then_hands_over() {
        let mut st = BridgeState::default();
        let t0 = Instant::now();

        // Profile 1 connects with an active YouTube tab and becomes primary
        st.touch_client("chrome-prof1", "chrome", t0);
        st.clients.get_mut("chrome-prof1").unwrap().tabs.push(BrowserTabMedia {
            tab_id: 10,
            source: "youtube".into(),
            title: "Profile 1 Video".into(),
            is_playing: true,
            ..Default::default()
        });
        assert!(st.ensure_primary_client(t0));
        assert_eq!(st.primary_client_id.as_deref(), Some("chrome-prof1"));

        // Profile 2 connects later AND starts playing media — must NOT hijack Profile 1!
        let t1 = t0 + Duration::from_secs(2);
        st.touch_client("chrome-prof2", "chrome", t1);
        st.clients.get_mut("chrome-prof2").unwrap().tabs.push(BrowserTabMedia {
            tab_id: 99,
            source: "youtube".into(),
            title: "Profile 2 Video".into(),
            is_playing: true,
            ..Default::default()
        });
        assert!(!st.ensure_primary_client(t1));
        assert_eq!(st.primary_client_id.as_deref(), Some("chrome-prof1"));

        // Profile 1 closes its media tab (0 media left) -> immediately hands over to Profile 2!
        st.clients.get_mut("chrome-prof1").unwrap().tabs.clear();
        assert!(st.ensure_primary_client(t1));
        assert_eq!(st.primary_client_id.as_deref(), Some("chrome-prof2"));
        assert!(st.has_update_for(Some("chrome-prof2"), 0));
    }

    #[test]
    fn primary_profile_fails_over_after_timeout() {
        let mut st = BridgeState::default();
        let t0 = Instant::now();
        st.touch_client("chrome-prof1", "chrome", t0);
        st.ensure_primary_client(t0);

        let t1 = t0 + Duration::from_secs(10);
        st.touch_client("chrome-prof2", "chrome", t1);
        st.ensure_primary_client(t1);
        assert_eq!(st.primary_client_id.as_deref(), Some("chrome-prof1"));

        // At t0 + 18s, Profile 1 has timed out (>16s), while Profile 2 is still fresh (8s)
        let t2 = t0 + Duration::from_secs(18);
        assert!(st.ensure_primary_client(t2));
        assert_eq!(st.primary_client_id.as_deref(), Some("chrome-prof2"));
    }

    #[test]
    fn commands_are_strictly_isolated_per_client_profile() {
        let mut st = BridgeState::default();
        st.cmds.push_back(QueuedCommand {
            seq: 1,
            target_client: Some("chrome-prof1".into()),
            tab_id: Some(101),
            cmd: "toggle_play".into(),
            value: None,
        });
        assert!(st.next_command_for(Some("chrome-prof1"), 0).is_some());
        assert!(st.next_command_for(Some("chrome-prof2"), 0).is_none());
    }
}
