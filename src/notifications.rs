use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::core::{s, w, GUID, HRESULT, IUnknown, Interface, PCWSTR, PWSTR, VARIANT};
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus,
};
use windows::UI::Notifications::{
    KnownNotificationBindings, NotificationKinds, UserNotification,
    UserNotificationChangedEventArgs, UserNotificationChangedKind,
};
use windows::Win32::Foundation::{
    CloseHandle, BOOL, HANDLE, HWND, LPARAM, RECT, WAIT_OBJECT_0, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::Storage::FileSystem::{
    FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification,
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
    CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
    REG_VALUE_TYPE,
};
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentProcessId, GetCurrentThreadId, OpenProcess,
    QueryFullProcessImageNameW, WaitForSingleObject, INFINITE, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, CUIAutomation8, IUIAutomation, IUIAutomation2, IUIAutomationCacheRequest,
    IUIAutomationCondition, IUIAutomationElement, IUIAutomationInvokePattern,
    IUIAutomationLegacyIAccessiblePattern, IUIAutomationRangeValuePattern,
    IUIAutomationSelectionItemPattern, IUIAutomationTogglePattern, IUIAutomationTreeWalker,
    IUIAutomationValuePattern, ToggleState_On, TreeScope_Descendants, TreeScope_Element,
    UIA_AutomationIdPropertyId, UIA_ButtonControlTypeId, UIA_ControlTypePropertyId,
    UIA_DocumentControlTypeId, UIA_EditControlTypeId, UIA_InvokePatternId,
    UIA_LegacyIAccessiblePatternId, UIA_NamePropertyId, UIA_RangeValuePatternId,
    UIA_SelectionItemPatternId, UIA_TabControlTypeId, UIA_TabItemControlTypeId,
    UIA_TextControlTypeId, UIA_TogglePatternId, UIA_ValuePatternId,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, BringWindowToTop, EnumWindows, FindWindowExW, GetClassNameW,
    GetForegroundWindow, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, PostMessageW,
    SetForegroundWindow, SetWindowPos, ShowWindow, ShowWindowAsync, SwitchToThisWindow, ASFW_ANY,
    SWP_ASYNCWINDOWPOS, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE,
    SW_RESTORE,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotifBanner {
    pub id: u64,
    pub app_name: String,
    pub title: String,
    pub body: String,
    pub accent_hex: &'static str,
    pub badge_text: &'static str,
    pub target_hwnd: isize,
    pub app_match_hint: String,
    /// If > 0, indicates a browser-tab unread count fallback (e.g. "(3) Instagram").
    pub unread_count: u32,
    /// If true, seed into notification history quietly without popping a live banner.
    pub silent: bool,
    /// Optional Windows Action Center (`UserNotificationListener`) ID for syncing dismissals.
    pub winrt_id: Option<u32>,
}

pub struct NotificationController {
    pub pending: Arc<Mutex<VecDeque<NotifBanner>>>,
    pub enabled_flag: Arc<AtomicBool>,
    pub hide_native_flag: Arc<AtomicBool>,
    pub winrt_allowed_flag: Arc<AtomicBool>,
    pub wpndb_active_flag: Arc<AtomicBool>,
    pub wake_tx: Sender<NotifWake>,
}

impl NotificationController {
    pub fn drain_pending(&self) -> Vec<NotifBanner> {
        if let Ok(mut q) = self.pending.lock() {
            q.drain(..).collect()
        } else {
            Vec::new()
        }
    }

    pub fn clear_all(&self) {
        if let Ok(mut q) = self.pending.lock() {
            q.clear();
        }
        let _ = self.wake_tx.send(NotifWake::ClearAll);
    }

    pub fn remove_system_notification(&self, winrt_id: u32) {
        let _ = self.wake_tx.send(NotifWake::RemoveWinRt(winrt_id));
    }
}

#[derive(Clone, Copy, Debug)]
pub enum NotifWake {
    ToastChanged,
    WpnDbChanged,
    ToastWindow { hwnd: isize },
    ConfigChanged,
    ClearAll,
    RemoveWinRt(u32),
}

fn sanitize_notif_text(raw: &str, max_chars: usize) -> String {
    let mut out = String::with_capacity(raw.len().min(max_chars));
    let mut prev_space = false;
    let mut char_count = 0usize;
    for ch in raw.chars() {
        let mapped = if ch.is_control() { ' ' } else { ch };
        if mapped == ' ' {
            if prev_space || out.is_empty() {
                continue;
            }
            prev_space = true;
        } else {
            prev_space = false;
        }
        out.push(mapped);
        char_count += 1;
        if char_count >= max_chars {
            break;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

fn hash_text(a: &str, b: &str, c: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    a.hash(&mut h);
    0xffu8.hash(&mut h);
    b.hash(&mut h);
    0xffu8.hash(&mut h);
    c.hash(&mut h);
    h.finish()
}

fn contains_ascii_ci(haystack: &str, needle: &str) -> bool {
    let nb = needle.as_bytes();
    let hb = haystack.as_bytes();
    if nb.is_empty() || nb.len() > hb.len() {
        return false;
    }
    hb.windows(nb.len()).any(|w| w.eq_ignore_ascii_case(nb))
}

fn classify_brand(
    app_name: &str,
    title: &str,
    body: &str,
) -> (&'static str, &'static str, Option<&'static str>) {
    let has = |needle: &str| {
        contains_ascii_ci(app_name, needle)
            || contains_ascii_ci(title, needle)
            || contains_ascii_ci(body, needle)
    };
    // Check Threads before Instagram (Threads notifications sometimes mention Instagram/Meta)
    if has("threads.net") || has("threads.com") || has("threads") {
        return ("#E2E8F0", "@", Some("Threads"));
    }
    if has("instagram") {
        return ("#E1306C", "IG", Some("Instagram"));
    }
    if has("messenger") {
        return ("#A033FF", "M", Some("Messenger"));
    }
    if has("facebook") {
        return ("#1877F2", "f", Some("Facebook"));
    }
    if has("zalo") {
        return ("#0068FF", "Z", Some("Zalo"));
    }
    if has("discord") {
        return ("#5865F2", "D", Some("Discord"));
    }
    if has("telegram") {
        return ("#26A5E4", "TG", Some("Telegram"));
    }
    if has("whatsapp") {
        return ("#25D366", "WA", Some("WhatsApp"));
    }
    if has("tiktok") {
        return ("#FE2C55", "TT", Some("TikTok"));
    }
    if has("youtube") {
        return ("#FF0033", "YT", Some("YouTube"));
    }
    if has("gmail") || has("mail") || has("outlook") {
        return ("#EA4335", "M", None);
    }
    if has("chrome") {
        return ("#4285F4", "C", None);
    }
    if has("edge") {
        return ("#0078D4", "E", None);
    }
    if has("coccoc")
        || app_name.to_lowercase().contains("cốc cốc")
        || title.to_lowercase().contains("cốc cốc")
    {
        return ("#34D399", "CC", None);
    }
    ("#38BDF8", "!", None)
}

fn strip_browser_suffix(raw: &str) -> String {
    let mut cleaned = raw.trim();

    let browsers = [
        " - Google Chrome",
        " - Microsoft Edge",
        " - Microsoft",
        " - Cốc Cốc",
        " - Brave",
        " — Mozilla Firefox",
        " - Opera",
        " — Zen Browser",
    ];
    for browser in browsers {
        if let Some(stripped) = cleaned.strip_suffix(browser) {
            cleaned = stripped;
            break;
        }
    }

    let audio_states = [
        " - Audio playing",
        " - Đang phát âm thanh",
    ];

    for state in audio_states {
        if let Some(stripped) = cleaned.strip_suffix(state) {
            cleaned = stripped;
            break;
        }
    }

    cleaned.trim().to_string()
}

/// Parses a browser window or background tab title like "(2) Threads", "(1) Instagram", "(9+) Messenger".
fn parse_social_tab_unread(raw_title: &str) -> Option<(&'static str, u32, String)> {
    let trimmed = raw_title.trim();
    if !trimmed.starts_with('(') {
        return None;
    }
    let close_idx = trimmed.find(')')?;
    let num_str = trimmed[1..close_idx].trim().trim_end_matches('+');
    let count: u32 = num_str.parse().ok()?;
    if count == 0 {
        return None;
    }
    let rest = trimmed[close_idx + 1..].trim();
    let brand = if contains_ascii_ci(rest, "threads") {
        "Threads"
    } else if contains_ascii_ci(rest, "instagram") {
        "Instagram"
    } else if contains_ascii_ci(rest, "messenger") {
        "Messenger"
    } else if contains_ascii_ci(rest, "facebook") {
        "Facebook"
    } else if contains_ascii_ci(rest, "zalo") {
        "Zalo"
    } else {
        return None;
    };
    Some((brand, count, strip_browser_suffix(rest)))
}

fn is_generic_brand_title(brand: &str, clean_tab: &str) -> bool {
    let t = clean_tab.trim();
    t.is_empty() || t.eq_ignore_ascii_case(brand)
}

fn window_exe_name(hwnd: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 300];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok || len == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        let exe = path.rsplit('\\').next().unwrap_or(&path);
        Some(exe.to_ascii_lowercase())
    }
}

/// Reliably restores and brings `hwnd` to the foreground even when called from a
/// non-activating (`WS_EX_NOACTIVATE`) overlay process!
unsafe fn bring_window_to_front(hwnd: HWND) {
    if !IsWindow(hwnd).as_bool() {
        return;
    }
    let _ = AllowSetForegroundWindow(ASFW_ANY);
    if IsIconic(hwnd).as_bool() {
        let _ = ShowWindow(hwnd, SW_RESTORE);
    }
    // SwitchToThisWindow (Alt+Tab API) reliably activates from a WS_EX_NOACTIVATE overlay!
    SwitchToThisWindow(hwnd, true);
    let fg = GetForegroundWindow();
    let fg_tid = if !fg.is_invalid() {
        GetWindowThreadProcessId(fg, None)
    } else {
        0
    };
    let cur_tid = GetCurrentThreadId();
    let attached = fg_tid != 0
        && fg_tid != cur_tid
        && AttachThreadInput(cur_tid, fg_tid, true).as_bool();
    let _ = BringWindowToTop(hwnd);
    let _ = SetForegroundWindow(hwnd);
    if attached {
        let _ = AttachThreadInput(cur_tid, fg_tid, false);
    }
}

/// Activates a browser `TabItem` UIA element using SelectionItem -> Invoke -> LegacyIAccessible fallback
/// (covers Chrome 130+, Edge, Brave, Cốc Cốc, Firefox, Opera, Vivaldi, Zen!).
unsafe fn activate_uia_tab(tab_el: &IUIAutomationElement) -> bool {
    if let Ok(sel) =
        tab_el.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)
    {
        if sel.Select().is_ok() {
            return true;
        }
    }
    if let Ok(inv) =
        tab_el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
    {
        if inv.Invoke().is_ok() {
            return true;
        }
    }
    if let Ok(leg) = tab_el
        .GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId)
    {
        if leg.DoDefaultAction().is_ok() {
            return true;
        }
    }
    false
}

/// Checks whether an HWND actually belongs to a real web browser process (filtering out Electron apps
/// like VS Code, Discord, Spotify, Slack, etc. that also use `Chrome_WidgetWin_1`!).
fn check_is_browser_process(hwnd: HWND) -> bool {
    let Some(exe) = window_exe_name(hwnd) else {
        return false;
    };
    matches!(
        exe.as_str(),
        "chrome.exe"
            | "msedge.exe"
            | "browser.exe"
            | "coccoc.exe"
            | "brave.exe"
            | "opera.exe"
            | "vivaldi.exe"
            | "firefox.exe"
            | "zen.exe"
            | "arc.exe"
            | "floorp.exe"
            | "waterfox.exe"
    )
}

/// Enumerates visible top-level Chromium/Firefox browser windows, filtering out Electron apps
/// with a per-HWND cache (0 process queries on repeat calls!).
fn collect_browser_windows(out: &mut Vec<HWND>, browser_cache: &mut HashMap<isize, bool>) {
    out.clear();
    struct Ctx<'a> {
        cls: [u16; 48],
        wins: &'a mut Vec<HWND>,
        cache: &'a mut HashMap<isize, bool>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut Ctx<'_>);
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let tlen = GetWindowTextLengthW(hwnd);
        if tlen <= 0 {
            return BOOL(1);
        }
        let clen = GetClassNameW(hwnd, &mut ctx.cls);
        if clen <= 0 {
            return BOOL(1);
        }
        let s = &ctx.cls[..clen as usize];
        const CHROMIUM: [u16; 18] = [
            b'C' as u16, b'h' as u16, b'r' as u16, b'o' as u16, b'm' as u16, b'e' as u16,
            b'_' as u16, b'W' as u16, b'i' as u16, b'd' as u16, b'g' as u16, b'e' as u16,
            b't' as u16, b'W' as u16, b'i' as u16, b'n' as u16, b'_' as u16, b'1' as u16,
        ];
        const FIREFOX: [u16; 18] = [
            b'M' as u16, b'o' as u16, b'z' as u16, b'i' as u16, b'l' as u16, b'l' as u16,
            b'a' as u16, b'W' as u16, b'i' as u16, b'n' as u16, b'd' as u16, b'o' as u16,
            b'w' as u16, b'C' as u16, b'l' as u16, b'a' as u16, b's' as u16, b's' as u16,
        ];
        if s == CHROMIUM || s == FIREFOX {
            let h = hwnd.0 as isize;
            let is_browser = *ctx
                .cache
                .entry(h)
                .or_insert_with(|| check_is_browser_process(hwnd));
            if is_browser {
                ctx.wins.push(hwnd);
            }
        }
        BOOL(1)
    }
    let mut ctx = Ctx {
        cls: [0u16; 48],
        wins: out,
        cache: browser_cache,
    };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut _ as isize));
    }
    if browser_cache.len() > 64 {
        browser_cache.retain(|&h, _| unsafe { IsWindow(HWND(h as *mut _)).as_bool() });
    }
}

/// Pre-built UIA resources + per-HWND TabStrip cache (including negative caching!) so background
/// tab scans NEVER traverse web DOM or non-tabbed popup windows!
struct UiaTabScanner {
    uia: IUIAutomation,
    tab_item_cond: IUIAutomationCondition,
    no_doc_walker: Option<IUIAutomationTreeWalker>,
    name_cache_req: Option<IUIAutomationCacheRequest>,
    /// Cached `UIA_TabControlTypeId` (TabStrip) container per browser HWND (`None` = negative cache for popup/PWA).
    tab_strip_cache: HashMap<isize, Option<IUIAutomationElement>>,
}

impl UiaTabScanner {
    fn new() -> Option<Self> {
        unsafe {
            let uia: IUIAutomation =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
                    .or_else(|_| CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER))
                    .ok()?;
            // Bound cross-process UIA RPC timeouts tightly so a busy browser UI thread
            // (e.g. Chrome during Alt+Tab / tab switch) can NEVER stall for 1–20 seconds!
            if let Ok(uia2) = uia.cast::<IUIAutomation2>() {
                let _ = uia2.SetConnectionTimeout(250);
                let _ = uia2.SetTransactionTimeout(400);
            }
            let tab_item_val = VARIANT::from(UIA_TabItemControlTypeId.0);
            let tab_item_cond = uia
                .CreatePropertyCondition(UIA_ControlTypePropertyId, &tab_item_val)
                .ok()?;

            // Tree walker that strictly skips UIA_DocumentControlTypeId (web page DOM!)
            let no_doc_walker = (|| -> Option<IUIAutomationTreeWalker> {
                let doc_val = VARIANT::from(UIA_DocumentControlTypeId.0);
                let doc_cond = uia
                    .CreatePropertyCondition(UIA_ControlTypePropertyId, &doc_val)
                    .ok()?;
                let not_doc = uia.CreateNotCondition(&doc_cond).ok()?;
                uia.CreateTreeWalker(&not_doc).ok()
            })();

            // CacheRequest batch-fetches UIA_NamePropertyId for all tabs in ONE cross-process IPC call!
            let name_cache_req = (|| -> Option<IUIAutomationCacheRequest> {
                let req = uia.CreateCacheRequest().ok()?;
                req.AddProperty(UIA_NamePropertyId).ok()?;
                req.SetTreeScope(TreeScope_Element).ok()?;
                Some(req)
            })();

            Some(Self {
                uia,
                tab_item_cond,
                no_doc_walker,
                name_cache_req,
                tab_strip_cache: HashMap::new(),
            })
        }
    }

    /// Bounded shallow DFS using `no_doc_walker` to locate the browser's TabStrip container
    /// WITHOUT ever entering the web page `Document` tree!
    fn find_tab_strip_element(&self, root: &IUIAutomationElement) -> Option<IUIAutomationElement> {
        let walker = self.no_doc_walker.as_ref()?;
        let mut stack: Vec<(IUIAutomationElement, u8)> = Vec::with_capacity(16);
        stack.push((root.clone(), 0));
        let mut visited = 0u32;

        unsafe {
            while let Some((el, depth)) = stack.pop() {
                visited += 1;
                if visited > 96 {
                    break;
                }
                if depth > 0 {
                    if let Ok(ct) = el.CurrentControlType() {
                        if ct == UIA_TabControlTypeId {
                            return Some(el);
                        }
                    }
                }
                if depth >= 10 {
                    continue;
                }
                let Ok(mut child) = walker.GetFirstChildElement(&el) else {
                    continue;
                };
                let mut siblings = 0u32;
                loop {
                    siblings += 1;
                    if siblings <= 16 {
                        stack.push((child.clone(), depth + 1));
                    }
                    match walker.GetNextSiblingElement(&child) {
                        Ok(next) => child = next,
                        Err(_) => break,
                    }
                }
            }
        }
        None
    }

    fn scan_window_tabs(
        &mut self,
        hwnd: HWND,
        seen_brand_in_win: &mut HashSet<(isize, &'static str)>,
        found: &mut Vec<(isize, &'static str, u32, String)>,
    ) {
        let h = hwnd.0 as isize;
        let tab_strip = if let Some(cached) = self.tab_strip_cache.get(&h) {
            let Some(el) = cached else {
                return; // Negative-cached popup/PWA window without TabStrip
            };
            el.clone()
        } else {
            let Ok(root_el) = (unsafe { self.uia.ElementFromHandle(hwnd) }) else {
                return;
            };
            let strip = self.find_tab_strip_element(&root_el);
            self.tab_strip_cache.insert(h, strip.clone());
            let Some(el) = strip else {
                return;
            };
            el
        };

        unsafe {
            let tabs_res = if let Some(ref req) = self.name_cache_req {
                tab_strip.FindAllBuildCache(TreeScope_Descendants, &self.tab_item_cond, req)
            } else {
                tab_strip.FindAll(TreeScope_Descendants, &self.tab_item_cond)
            };

            let Ok(tabs) = tabs_res else {
                // Stale cached TabStrip (e.g., browser recreated chrome) — evict for next pass
                self.tab_strip_cache.remove(&h);
                return;
            };
            let len = tabs.Length().unwrap_or(0);
            if len == 0 {
                // Could be a stale TabStrip reference
                self.tab_strip_cache.remove(&h);
                return;
            }
            let use_cached = self.name_cache_req.is_some();
            for i in 0..len {
                let Ok(tab_el) = tabs.GetElement(i) else {
                    continue;
                };
                let name_res = if use_cached {
                    tab_el.CachedName()
                } else {
                    tab_el.CurrentName()
                };
                let Ok(bstr_name) = name_res else {
                    continue;
                };
                let name = bstr_name.to_string();
                if !name.starts_with('(') {
                    continue;
                }
                if let Some((brand, count, clean_tab)) = parse_social_tab_unread(&name) {
                    if seen_brand_in_win.insert((h, brand)) {
                        found.push((h, brand, count, sanitize_notif_text(&clean_tab, 120)));
                    }
                }
            }
        }
    }

    fn prune_closed_windows(&mut self, live_wins: &[HWND]) {
        self.tab_strip_cache
            .retain(|&h, _| live_wins.iter().any(|w| w.0 as isize == h));
    }
}

/// Scans BOTH active browser titles AND ALL background browser tabs via cached TabStrip UIA!
fn scan_all_social_tabs(
    browser_wins: &[HWND],
    scanner: &mut Option<UiaTabScanner>,
    scan_background_uia: bool,
) -> Vec<(isize, &'static str, u32, String)> {
    let mut found: Vec<(isize, &'static str, u32, String)> = Vec::new();
    if browser_wins.is_empty() {
        if let Some(s) = scanner.as_mut() {
            s.tab_strip_cache.clear();
        }
        return found;
    }

    let mut seen_brand_in_win: HashSet<(isize, &'static str)> = HashSet::new();

    // Fast path: check active window titles first (zero allocs unless starting with '(')
    let mut buf = [0u16; 256];
    for &hwnd in browser_wins {
        let copied = unsafe { GetWindowTextW(hwnd, &mut buf) };
        if copied >= 6 && buf[0] == b'(' as u16 {
            let title = String::from_utf16_lossy(&buf[..copied as usize]);
            if let Some((brand, count, clean_tab)) = parse_social_tab_unread(&title) {
                let h = hwnd.0 as isize;
                if seen_brand_in_win.insert((h, brand)) {
                    found.push((h, brand, count, sanitize_notif_text(&clean_tab, 120)));
                }
            }
        }
    }

    // Background tabs path via cached TabStrip + FindAllBuildCache (0 web DOM traversal!)
    if scan_background_uia {
        let fg = unsafe { GetForegroundWindow() };
        if let Some(s) = scanner.as_mut() {
            s.prune_closed_windows(browser_wins);
            for &hwnd in browser_wins {
                // Skip cross-process UIA on the actively focused browser window so we never
                // contend with Chrome's UI thread during Alt+Tab or active typing (its active
                // title was already inspected above via zero-IPC GetWindowTextW).
                if hwnd == fg {
                    continue;
                }
                s.scan_window_tabs(hwnd, &mut seen_brand_in_win, &mut found);
            }
        }
    }

    found
}

/// Switches a browser window directly to the matching background tab via UI Automation (returns true if found).
fn try_select_browser_tab(hwnd: HWND, brand_hint: &str) -> bool {
    if brand_hint.is_empty() {
        return false;
    }
    let Some(scanner) = UiaTabScanner::new() else {
        return false;
    };
    unsafe {
        let Ok(root_el) = scanner.uia.ElementFromHandle(hwnd) else {
            return false;
        };
        let Some((tabs, use_cached)) = find_browser_tab_items(&scanner, &root_el) else {
            return false;
        };
        let len = tabs.Length().unwrap_or(0);
        for i in 0..len {
            let Ok(tab_el) = tabs.GetElement(i) else {
                continue;
            };
            let name_res = if use_cached {
                tab_el.CachedName()
            } else {
                tab_el.CurrentName()
            };
            let Ok(name) = name_res else {
                continue;
            };
            if contains_ascii_ci(&name.to_string(), brand_hint) && activate_uia_tab(&tab_el) {
                return true;
            }
        }
    }
    false
}

/// Brings the notification's source browser/app window to the foreground (and switches to the exact tab!).
pub fn activate_notification_target(target_hwnd: isize, app_match_hint: &str) {
    let hint = app_match_hint.to_string();
    let _ = std::thread::Builder::new()
        .name("notif-activate".to_string())
        .stack_size(256 * 1024)
        .spawn(move || unsafe {
            let com_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            if target_hwnd != 0 {
                let hwnd = HWND(target_hwnd as *mut _);
                if IsWindow(hwnd).as_bool() {
                    bring_window_to_front(hwnd);
                    let _ = try_select_browser_tab(hwnd, &hint);
                    if com_ok {
                        CoUninitialize();
                    }
                    return;
                }
            }
            if !hint.is_empty() {
                struct FindCtx {
                    needle: String,
                    found: Option<HWND>,
                }
                unsafe extern "system" fn find_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
                    let ctx = &mut *(lparam.0 as *mut FindCtx);
                    if ctx.found.is_some() || !IsWindowVisible(hwnd).as_bool() {
                        return BOOL(1);
                    }
                    let len = GetWindowTextLengthW(hwnd);
                    if len <= 1 || len > 300 {
                        return BOOL(1);
                    }
                    let mut buf = [0u16; 304];
                    let copied = GetWindowTextW(hwnd, &mut buf);
                    if copied > 0 {
                        let t = String::from_utf16_lossy(&buf[..copied as usize]);
                        if contains_ascii_ci(&t, &ctx.needle) {
                            ctx.found = Some(hwnd);
                            return BOOL(0);
                        }
                    }
                    BOOL(1)
                }
                let mut ctx = FindCtx {
                    needle: hint.clone(),
                    found: None,
                };
                let _ = EnumWindows(Some(find_cb), LPARAM(&mut ctx as *mut _ as isize));
                if let Some(hwnd) = ctx.found {
                    bring_window_to_front(hwnd);
                } else {
                    let mut wins = Vec::with_capacity(4);
                    let mut tmp_cache = HashMap::new();
                    collect_browser_windows(&mut wins, &mut tmp_cache);
                    for hwnd in wins {
                        if try_select_browser_tab(hwnd, &hint) {
                            bring_window_to_front(hwnd);
                            break;
                        }
                    }
                }
            }
            if com_ok {
                CoUninitialize();
            }
        });
}

fn expected_browser_exes(raw_app_id: &str, app_name: &str) -> &'static [&'static str] {
    if contains_ascii_ci(raw_app_id, "coccoc")
        || contains_ascii_ci(raw_app_id, "browser.exe")
        || app_name == "Cốc Cốc"
    {
        &["browser.exe", "coccoc.exe"]
    } else if contains_ascii_ci(raw_app_id, "msedge")
        || contains_ascii_ci(raw_app_id, "edge")
        || app_name == "Edge"
    {
        &["msedge.exe"]
    } else if contains_ascii_ci(raw_app_id, "brave") || app_name == "Brave" {
        &["brave.exe"]
    } else if contains_ascii_ci(raw_app_id, "firefox") || app_name == "Firefox" {
        &["firefox.exe"]
    } else if contains_ascii_ci(raw_app_id, "opera") || app_name == "Opera" {
        &["opera.exe"]
    } else if contains_ascii_ci(raw_app_id, "vivaldi") || app_name == "Vivaldi" {
        &["vivaldi.exe"]
    } else if contains_ascii_ci(raw_app_id, "zen") || app_name == "Zen" {
        &["zen.exe"]
    } else if contains_ascii_ci(raw_app_id, "arc") || app_name == "Arc" {
        &["arc.exe"]
    } else if contains_ascii_ci(raw_app_id, "chrome")
        || app_name == "Chrome"
        || app_name == "YouTube"
        || app_name == "YouTube Music"
    {
        &["chrome.exe"]
    } else {
        &[]
    }
}

/// Identifies the exact browser tab that owns a media track so clicking `CHROME` / album art /
/// `1/4` reliably jumps back even after sites like Spotify Web rewrite their tab title on pause!
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BrowserTabHint {
    pub hwnd: isize,
    pub tab_index: Option<usize>,
    pub tab_title: String,
    /// Optional 11-char YouTube / YouTube Music video ID read from the active browser address bar
    /// (used for privacy-preserving SponsorBlock intro-offset alignment on Official MVs).
    pub video_id: Option<String>,
    /// True when the matched browser tab is Spotify Web (`open.spotify.com`).
    pub is_spotify_web: bool,
}

/// Extracts an 11-character YouTube / YouTube Music video ID from a browser address-bar URL
/// (e.g. `music.youtube.com/watch?v=WgYQhO5D9uk&list=...`, `youtube.com/watch?v=...`, `youtu.be/...`).
pub fn extract_youtube_video_id_from_url(raw_url: &str) -> Option<String> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return None;
    }
    let low = trimmed.to_ascii_lowercase();
    let is_yt = low.contains("youtube.com/")
        || low.contains("youtu.be/")
        || low.starts_with("youtube.com/")
        || low.starts_with("music.youtube.com/")
        || low.starts_with("youtu.be/");
    if !is_yt {
        return None;
    }
    let is_valid_id = |s: &str| {
        s.len() == 11
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    };

    // Query parameter `v=XXXXXXXXXXX` (after `?` or `&`)
    if let Some(q_idx) = trimmed.find('?') {
        let query = &trimmed[q_idx + 1..];
        let query = query.split('#').next().unwrap_or(query);
        for pair in query.split('&') {
            if let Some(val) = pair.strip_prefix("v=").or_else(|| pair.strip_prefix("V=")) {
                if is_valid_id(val) {
                    return Some(val.to_string());
                }
            }
        }
    }

    // Path-based forms: `youtu.be/ID`, `/shorts/ID`, `/embed/ID`, `/live/ID`
    for marker in ["youtu.be/", "/shorts/", "/embed/", "/live/"] {
        if let Some(pos) = low.find(marker) {
            let rest = &trimmed[pos + marker.len()..];
            let cand = rest.split(['?', '&', '/', '#']).next().unwrap_or("");
            if is_valid_id(cand) {
                return Some(cand.to_string());
            }
        }
    }
    None
}

/// Reads the YouTube video ID from a browser window's active address bar via UIA (strictly skips
/// web page `Document` DOM, bounded depth <= 10 / visited <= 96). Returns `None` if the active
/// tab is not YouTube or does not match this track.
unsafe fn read_active_browser_youtube_video_id(
    scanner: &UiaTabScanner,
    root_el: &IUIAutomationElement,
    hwnd: HWND,
    title_lower: &str,
    clean_title_lower: &str,
) -> Option<String> {
    let mut wbuf = [0u16; 256];
    let n = GetWindowTextW(hwnd, &mut wbuf);
    if n <= 0 {
        return None;
    }
    let wtitle_lower = String::from_utf16_lossy(&wbuf[..n as usize]).to_lowercase();
    if !wtitle_lower.contains("youtube") {
        return None;
    }
    let title_ok = (title_lower.chars().count() >= 2 && wtitle_lower.contains(title_lower))
        || (clean_title_lower.chars().count() >= 2 && wtitle_lower.contains(clean_title_lower));
    if !title_ok {
        return None;
    }

    let walker = scanner.no_doc_walker.as_ref()?;
    let mut stack: Vec<(IUIAutomationElement, u8)> = Vec::with_capacity(24);
    stack.push((root_el.clone(), 0));
    let mut visited = 0u32;

    while let Some((el, depth)) = stack.pop() {
        visited += 1;
        if visited > 96 {
            break;
        }
        if depth > 0 {
            if let Ok(ct) = el.CurrentControlType() {
                if ct == UIA_EditControlTypeId {
                    if let Ok(vp) =
                        el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
                    {
                        if let Ok(val) = vp.CurrentValue() {
                            if let Some(vid) = extract_youtube_video_id_from_url(&val.to_string()) {
                                return Some(vid);
                            }
                        }
                    }
                }
            }
        }
        if depth >= 10 {
            continue;
        }
        let Ok(mut child) = walker.GetFirstChildElement(&el) else {
            continue;
        };
        let mut siblings = 0u32;
        loop {
            siblings += 1;
            if siblings <= 16 {
                stack.push((child.clone(), depth + 1));
            }
            match walker.GetNextSiblingElement(&child) {
                Ok(next) => child = next,
                Err(_) => break,
            }
        }
    }
    None
}

/// Lists all UIA `TabItem` elements for a browser window, handling BOTH classic horizontal tabs
/// AND Chrome/Edge/Brave/Zen Vertical Tabs — strictly skipping `UIA_DocumentControlTypeId` so we
/// NEVER trigger a full-DOM UIA crawl inside Chrome/Chromium!
unsafe fn find_browser_tab_items(
    scanner: &UiaTabScanner,
    root_el: &IUIAutomationElement,
) -> Option<(windows::Win32::UI::Accessibility::IUIAutomationElementArray, bool)> {
    let query = |container: &IUIAutomationElement| {
        if let Some(ref req) = scanner.name_cache_req {
            container
                .FindAllBuildCache(TreeScope_Descendants, &scanner.tab_item_cond, req)
                .ok()
                .map(|arr| (arr, true))
        } else {
            container
                .FindAll(TreeScope_Descendants, &scanner.tab_item_cond)
                .ok()
                .map(|arr| (arr, false))
        }
    };

    // Walk browser chrome ONLY via `no_doc_walker` (never enters web page Document DOM!),
    // inspecting up to 4 TabControl containers so both horizontal and vertical sidebar tab strips work.
    let walker = scanner.no_doc_walker.as_ref()?;
    let mut stack: Vec<(IUIAutomationElement, u8)> = Vec::with_capacity(16);
    stack.push((root_el.clone(), 0));
    let mut visited = 0u32;
    let mut tab_controls_checked = 0u8;

    while let Some((el, depth)) = stack.pop() {
        visited += 1;
        if visited > 112 {
            break;
        }
        if depth > 0 {
            if let Ok(ct) = el.CurrentControlType() {
                if ct == UIA_TabControlTypeId {
                    tab_controls_checked += 1;
                    if let Some((arr, cached)) = query(&el) {
                        if arr.Length().unwrap_or(0) > 0 {
                            return Some((arr, cached));
                        }
                    }
                    if tab_controls_checked >= 4 {
                        break;
                    }
                    continue;
                }
            }
        }
        if depth >= 10 {
            continue;
        }
        let Ok(mut child) = walker.GetFirstChildElement(&el) else {
            continue;
        };
        let mut siblings = 0u32;
        loop {
            siblings += 1;
            if siblings <= 16 {
                stack.push((child.clone(), depth + 1));
            }
            match walker.GetNextSiblingElement(&child) {
                Ok(next) => child = next,
                Err(_) => break,
            }
        }
    }
    None
}

fn tab_item_name(tab_el: &IUIAutomationElement, use_cached: bool) -> Option<String> {
    unsafe {
        let res = if use_cached {
            tab_el.CachedName()
        } else {
            tab_el.CurrentName()
        };
        res.ok().map(|b| b.to_string())
    }
}

#[allow(clippy::too_many_arguments)]
fn score_media_tab_name(
    tab_lower: &str,
    title_lower: &str,
    clean_title_lower: &str,
    artist_lower: &str,
    full_artist_lower: &str,
    album_lower: &str,
    target_is_playing: bool,
    hint_title_lower: &str,
    same_window_and_index: bool,
) -> i32 {
    let mut score = 0i32;
    let mut matched_identity = false;
    let tab_stripped = strip_browser_suffix(tab_lower);
    let tab_clean = tab_stripped.as_str();

    if title_lower.chars().count() >= 2 && tab_lower.contains(title_lower) {
        score += 140;
        matched_identity = true;
        if tab_clean.starts_with(title_lower) {
            score += 50;
        }
        // Spotify Web & Apple Music Web format playing tab titles as "<Title> • <Artist>" / "<Title> · <Artist>"
        if tab_clean.starts_with(&format!("{title_lower} \u{2022}"))
            || tab_clean.starts_with(&format!("{title_lower} \u{00b7}"))
        {
            score += 70;
        }
    } else if clean_title_lower.chars().count() >= 2 && tab_lower.contains(clean_title_lower) {
        score += 110;
        matched_identity = true;
        if tab_clean.starts_with(clean_title_lower) {
            score += 35;
        }
    }
    if full_artist_lower.chars().count() >= 2
        && full_artist_lower != artist_lower
        && tab_lower.contains(full_artist_lower)
    {
        score += 60;
        matched_identity = true;
    }
    if artist_lower.chars().count() >= 2 && tab_lower.contains(artist_lower) {
        score += 55;
        matched_identity = true;
    }
    if album_lower.chars().count() >= 2
        && album_lower != title_lower
        && tab_lower.contains(album_lower)
    {
        score += 65;
        matched_identity = true;
    }
    if hint_title_lower.chars().count() >= 3
        && (tab_clean == hint_title_lower
            || tab_lower.contains(hint_title_lower)
            || hint_title_lower.contains(tab_clean))
    {
        score += 130;
        matched_identity = true;
    }
    if same_window_and_index {
        score += 105;
        matched_identity = true;
    }

    // Tightness preference: if two tabs both contain the song name (e.g. Spotify Web
    // "Về Đi Em • Trúc Nhân, Rhymastic" vs YouTube "TRÚC NHÂN ft. RHYMASTIC | VỀ ĐI EM | OFFICIAL PERFORMANCE - YouTube"),
    // slightly penalize tabs carrying lots of extra unmatched text/suffixes!
    if matched_identity
        && !title_lower.is_empty()
        && tab_clean.chars().count() > title_lower.chars().count() + full_artist_lower.chars().count() + 18
    {
        score -= 20;
    }

    let tab_is_audio_playing = tab_lower.contains("audio playing")
        || tab_lower.contains("đang phát âm thanh")
        || tab_lower.contains("playing audio")
        || tab_lower.contains("正在播放");
    if tab_is_audio_playing {
        if target_is_playing {
            score += 60;
        } else if !matched_identity {
            // Target track is PAUSED: strongly penalize an unrelated tab that is currently playing
            // (prevents clicking a paused Spotify Web tab from jumping to a playing YouTube Music tab!)
            score -= 65;
        }
    }

    // Brand fallback bonus ONLY when title/artist didn't match (e.g. Spotify Web paused tab title
    // reverted to "Spotify – Web Player"), so "- YouTube" never steals a match from Spotify Web!
    if !matched_identity
        && (tab_lower.contains("spotify")
            || tab_lower.contains("youtube")
            || tab_lower.contains("apple music")
            || tab_lower.contains("soundcloud")
            || tab_lower.contains("zing mp3")
            || tab_lower.contains("nhaccuatui")
            || tab_lower.contains("tidal")
            || tab_lower.contains("deezer"))
    {
        score += 20;
    }
    score
}

/// Inspects open browser tabs in a single UIA pass to detect BOTH:
/// 1. Whether the active track is playing from Apple Music Web (`music.apple.com`), AND
/// 2. The exact `(hwnd, tab_index, tab_title)` owning this track so later tab switches work
///    even when sites like Spotify Web rewrite their tab title to `"Spotify – Web Player"` on pause!
pub fn inspect_browser_media_tab(
    raw_app_id: &str,
    app_name: &str,
    title: &str,
    artist: &str,
    album: &str,
    is_playing: bool,
) -> (bool, Option<BrowserTabHint>) {
    let browser_exes = expected_browser_exes(raw_app_id, app_name);
    if browser_exes.is_empty() {
        return (false, None);
    }

    let full_title = title.trim();
    let title_lower = full_title.to_lowercase();
    let clean_title_lower = full_title
        .split(" (")
        .next()
        .unwrap_or(full_title)
        .split(" | ")
        .next()
        .unwrap_or(full_title)
        .split(" - ")
        .next()
        .unwrap_or(full_title)
        .trim()
        .to_lowercase();
    let full_artist_lower = artist.trim().to_lowercase();
    let artist_lower = artist
        .trim()
        .split(',')
        .next()
        .unwrap_or(artist)
        .trim()
        .to_lowercase();
    let album_lower = album.trim().to_lowercase();

    let mut wins = Vec::with_capacity(6);
    let mut tmp_cache = HashMap::new();
    collect_browser_windows(&mut wins, &mut tmp_cache);
    if wins.is_empty() {
        return (false, None);
    }

    let matching_wins: Vec<HWND> = wins
        .iter()
        .copied()
        .filter(|&h| {
            window_exe_name(h)
                .map(|e| browser_exes.contains(&e.as_str()))
                .unwrap_or(false)
        })
        .collect();
    let target_wins = if matching_wins.is_empty() {
        &wins
    } else {
        &matching_wins
    };

    let mut best_tab: Option<(bool, i32, BrowserTabHint)> = None;
    let mut active_am_hint: Option<BrowserTabHint> = None;
    if let Some(scanner) = UiaTabScanner::new() {
        unsafe {
            for &hwnd in target_wins {
                let Ok(root_el) = scanner.uia.ElementFromHandle(hwnd) else {
                    continue;
                };
                let Some((tabs, use_cached)) = find_browser_tab_items(&scanner, &root_el) else {
                    continue;
                };
                let len = tabs.Length().unwrap_or(0);
                for i in 0..len {
                    let Ok(tab_el) = tabs.GetElement(i) else {
                        continue;
                    };
                    let Some(name_str) = tab_item_name(&tab_el, use_cached) else {
                        continue;
                    };
                    let tab_lower = name_str.to_lowercase();
                    let is_am = tab_lower.contains("apple music")
                        || tab_lower.contains("music.apple.com");
                    let is_audio_playing = tab_lower.contains("audio playing")
                        || tab_lower.contains("đang phát âm thanh")
                        || tab_lower.contains("playing audio")
                        || tab_lower.contains("正在播放");
                    let sc = score_media_tab_name(
                        &tab_lower,
                        &title_lower,
                        &clean_title_lower,
                        &artist_lower,
                        &full_artist_lower,
                        &album_lower,
                        is_playing,
                        "",
                        false,
                    );
                    let tab_title_clean = strip_browser_suffix(&name_str);
                    let is_spotify_web = !is_am
                        && (tab_lower.contains("spotify")
                            || tab_title_clean.contains(" \u{2022} ")
                            || tab_title_clean.contains(" \u{00B7} "));
                    let hint = BrowserTabHint {
                        hwnd: hwnd.0 as isize,
                        tab_index: Some(i as usize),
                        tab_title: tab_title_clean,
                        video_id: None,
                        is_spotify_web,
                    };
                    if is_am && is_audio_playing && is_playing {
                        active_am_hint = Some(hint.clone());
                    }
                    if sc >= 20 && best_tab.as_ref().map(|b| sc > b.1).unwrap_or(true) {
                        best_tab = Some((is_am, sc, hint));
                    }
                }
            }

            // If our winning tab is YouTube / YouTube Music and currently visible in its window,
            // grab the exact 11-char video ID from the browser address bar (<1ms, 0 DOM walk!).
            if let Some((tab_is_am, tab_sc, ref mut hint)) = best_tab {
                if !tab_is_am
                    && tab_sc >= 45
                    && hint.tab_title.to_lowercase().contains("youtube")
                {
                    let target_hwnd = HWND(hint.hwnd as *mut _);
                    if let Ok(root_el) = scanner.uia.ElementFromHandle(target_hwnd) {
                        hint.video_id = read_active_browser_youtube_video_id(
                            &scanner,
                            &root_el,
                            target_hwnd,
                            &title_lower,
                            &clean_title_lower,
                        );
                    }
                }
            }
        }
    }

    if let Some(am_hint) = active_am_hint {
        return (true, Some(am_hint));
    }

    if let Some((tab_is_am, tab_sc, hint)) = best_tab {
        let matched_hint = if tab_sc >= 45 { Some(hint) } else { None };
        if tab_sc >= 45 {
            return (tab_is_am, matched_hint);
        }
        if tab_is_am {
            return (true, matched_hint);
        }
    }

    // Fallback for minimized browsers or Apple Music installed as a Chrome/Edge PWA window
    let mut best_win: Option<(bool, i32)> = None;
    let mut buf = [0u16; 256];
    for &hwnd in target_wins {
        let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
        if n <= 0 {
            continue;
        }
        let wtitle = String::from_utf16_lossy(&buf[..n as usize]).to_lowercase();
        let is_am = wtitle.contains("apple music") || wtitle.contains("music.apple.com");
        let sc = score_media_tab_name(
            &wtitle,
            &title_lower,
            &clean_title_lower,
            &artist_lower,
            &full_artist_lower,
            &album_lower,
            is_playing,
            "",
            false,
        );
        if sc >= 20 && best_win.map(|b| sc > b.1).unwrap_or(true) {
            best_win = Some((is_am, sc));
        }
    }
    (best_win.map(|(is_am, _)| is_am).unwrap_or(false), None)
}

unsafe fn is_uia_tab_playing_audio(
    scanner: &UiaTabScanner,
    tab_el: &IUIAutomationElement,
    tab_lower: &str,
) -> bool {
    if tab_lower.contains("muted")
        || tab_lower.contains("đã tắt tiếng")
        || tab_lower.contains("已静音")
    {
        return false;
    }
    if tab_lower.contains("audio playing")
        || tab_lower.contains("đang phát âm thanh")
        || tab_lower.contains("playing audio")
        || tab_lower.contains("playing sound")
        || tab_lower.contains("phát âm thanh")
        || tab_lower.contains("正在播放")
    {
        return true;
    }
    // Modern Chrome/Edge (including Vietnamese UI) expose the speaker icon as a child Button
    // ("Mute tab" / "Tắt tiếng thẻ") inside the TabItem even when the tab Name omits the suffix.
    let Ok(btn_cond) = scanner.uia.CreatePropertyCondition(
        UIA_ControlTypePropertyId,
        &VARIANT::from(UIA_ButtonControlTypeId.0),
    ) else {
        return false;
    };
    let Ok(buttons) = tab_el.FindAll(TreeScope_Descendants, &btn_cond) else {
        return false;
    };
    let count = buttons.Length().unwrap_or(0);
    for i in 0..count {
        let Ok(btn) = buttons.GetElement(i) else {
            continue;
        };
        let bname = btn
            .CurrentName()
            .ok()
            .map(|b| b.to_string().to_lowercase())
            .unwrap_or_default();
        if bname.contains("unmute") || bname.contains("bật tiếng") || bname.contains("取消静音") {
            return false;
        }
        if bname.contains("mute")
            || bname.contains("tắt tiếng")
            || bname.contains("audio")
            || bname.contains("âm thanh")
            || bname.contains("静音")
        {
            return true;
        }
    }
    false
}

fn is_known_media_tab_title(clean_tab_title: &str) -> bool {
    let mut t = clean_tab_title.trim();
    while let Some(rest) = t.strip_prefix('(') {
        if let Some(close) = rest.find(')') {
            let inside = rest[..close].trim();
            if !inside.is_empty() && inside.bytes().all(|b| b.is_ascii_digit() || b == b'+') {
                t = rest[close + 1..].trim_start();
                continue;
            }
        }
        break;
    }
    if t.is_empty() {
        return false;
    }
    let low = t.to_lowercase();
    if let Some(pos) = low.rfind(" - youtube music") {
        return !t[..pos].trim().is_empty();
    }
    if let Some(pos) = low.rfind(" - youtube") {
        let head = t[..pos].trim();
        return !head.is_empty() && !head.eq_ignore_ascii_case("youtube");
    }
    if low.contains("apple music") || low.contains("music.apple.com") {
        return !low.eq_ignore_ascii_case("apple music");
    }
    if low.contains("spotify") && (t.contains(" \u{2022} ") || t.contains(" \u{00B7} ")) {
        return true;
    }
    if let Some(pos) = low
        .rfind(" | soundcloud")
        .or_else(|| low.rfind(" - soundcloud"))
    {
        return !t[..pos].trim().is_empty();
    }
    false
}

/// Scans all open windows of the target browser via UI Automation and returns all active
/// media tabs (either currently playing audio OR paused on a known media site like YouTube,
/// YT Music, Spotify Web, SoundCloud, Apple Music), ordered deterministically by `(hwnd, tab_index)`.
pub fn scan_playing_browser_tabs(raw_app_id: &str, app_name: &str) -> Vec<BrowserTabHint> {
    let browser_exes = expected_browser_exes(raw_app_id, app_name);
    if browser_exes.is_empty() {
        return Vec::new();
    }
    let mut wins = Vec::with_capacity(8);
    let mut tmp_cache = HashMap::new();
    collect_browser_windows(&mut wins, &mut tmp_cache);
    let mut matching_wins: Vec<HWND> = wins
        .into_iter()
        .filter(|&h| {
            window_exe_name(h)
                .map(|e| browser_exes.contains(&e.as_str()))
                .unwrap_or(false)
        })
        .collect();
    if matching_wins.is_empty() {
        return Vec::new();
    }
    matching_wins.sort_by_key(|h| h.0 as isize);

    let Some(scanner) = UiaTabScanner::new() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    unsafe {
        for hwnd in matching_wins {
            let Ok(root_el) = scanner.uia.ElementFromHandle(hwnd) else {
                continue;
            };
            let Some((tabs, use_cached)) = find_browser_tab_items(&scanner, &root_el) else {
                continue;
            };
            let len = tabs.Length().unwrap_or(0);
            for i in 0..len {
                let Ok(tab_el) = tabs.GetElement(i) else {
                    continue;
                };
                let Some(name_str) = tab_item_name(&tab_el, use_cached) else {
                    continue;
                };
                let tab_lower = name_str.to_lowercase();
                let clean_title = strip_browser_suffix(&name_str);
                let is_media_tab = is_known_media_tab_title(&clean_title)
                    || is_uia_tab_playing_audio(&scanner, &tab_el, &tab_lower);
                if !is_media_tab {
                    continue;
                }
                let is_spotify_web = tab_lower.contains("spotify")
                    || clean_title.contains(" \u{2022} ")
                    || clean_title.contains(" \u{00B7} ");
                out.push(BrowserTabHint {
                    hwnd: hwnd.0 as isize,
                    tab_index: Some(i as usize),
                    tab_title: clean_title,
                    video_id: None,
                    is_spotify_web,
                });
            }
        }
    }
    out
}

unsafe fn focus_browser_tab_hint_sync(hint: &BrowserTabHint) -> bool {
    let hwnd = HWND(hint.hwnd as *mut _);
    if hint.hwnd == 0 {
        return false;
    }
    let Some(scanner) = UiaTabScanner::new() else {
        return false;
    };
    let Ok(root_el) = scanner.uia.ElementFromHandle(hwnd) else {
        return false;
    };
    let Some((tabs, use_cached)) = find_browser_tab_items(&scanner, &root_el) else {
        return false;
    };
    let len = tabs.Length().unwrap_or(0);
    let mut chosen: Option<IUIAutomationElement> = None;
    let target_lower = hint.tab_title.trim().to_lowercase();
    if let Some(idx) = hint.tab_index {
        if (idx as i32) < len {
            if let Ok(el) = tabs.GetElement(idx as i32) {
                let name_ok = tab_item_name(&el, use_cached)
                    .map(|n| {
                        let nl = strip_browser_suffix(&n).to_lowercase();
                        target_lower.is_empty()
                            || nl == target_lower
                            || nl.contains(&target_lower)
                            || target_lower.contains(&nl)
                    })
                    .unwrap_or(false);
                if name_ok {
                    chosen = Some(el);
                }
            }
        }
    }
    if chosen.is_none() && !target_lower.is_empty() {
        for i in 0..len {
            if let Ok(el) = tabs.GetElement(i) {
                if let Some(n) = tab_item_name(&el, use_cached) {
                    let nl = strip_browser_suffix(&n).to_lowercase();
                    if nl == target_lower
                        || nl.contains(&target_lower)
                        || target_lower.contains(&nl)
                    {
                        chosen = Some(el);
                        break;
                    }
                }
            }
        }
    }
    if let Some(tab_el) = chosen {
        let was_minimized = IsIconic(hwnd).as_bool();
        bring_window_to_front(hwnd);
        if was_minimized {
            std::thread::sleep(Duration::from_millis(60));
        }
        let _ = activate_uia_tab(&tab_el);
        return true;
    }
    false
}

/// Switches the browser directly to the target media tab (keeping its current play/pause state).
pub fn switch_to_browser_tab_hint(hint: BrowserTabHint) {
    let _ = std::thread::Builder::new()
        .name("media-tab-switch".to_string())
        .stack_size(256 * 1024)
        .spawn(move || unsafe {
            let com_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let _ = focus_browser_tab_hint_sync(&hint);
            if com_ok {
                CoUninitialize();
            }
        });
}

/// Switches to a paused browser media tab and triggers playback (`K` on YouTube, `Space` elsewhere)
/// so the browser immediately starts playing that tab and updates Windows SMTC.
pub fn play_browser_tab_hint(hint: BrowserTabHint) {
    let _ = std::thread::Builder::new()
        .name("media-tab-play".to_string())
        .stack_size(256 * 1024)
        .spawn(move || unsafe {
            let com_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            if focus_browser_tab_hint_sync(&hint) {
                std::thread::sleep(Duration::from_millis(90));
                let low = hint.tab_title.to_lowercase();
                let vk = if low.contains("youtube") {
                    VIRTUAL_KEY(0x4B) // 'K' toggles YouTube / YT Music playback without scrolling
                } else {
                    VK_SPACE
                };
                let inputs = [
                    INPUT {
                        r#type: INPUT_KEYBOARD,
                        Anonymous: INPUT_0 {
                            ki: KEYBDINPUT {
                                wVk: vk,
                                ..Default::default()
                            },
                        },
                    },
                    INPUT {
                        r#type: INPUT_KEYBOARD,
                        Anonymous: INPUT_0 {
                            ki: KEYBDINPUT {
                                wVk: vk,
                                dwFlags: KEYEVENTF_KEYUP,
                                ..Default::default()
                            },
                        },
                    },
                ];
                let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
            }
            if com_ok {
                CoUninitialize();
            }
        });
}

/// Double-click / tab-switch helper: focuses the desktop/UWP music app OR switches a browser
/// directly to the exact tab owning the target track (supports both horizontal & vertical tabs!).
#[allow(clippy::too_many_arguments)]
pub fn activate_media_target(
    raw_app_id: &str,
    app_name: &str,
    title: &str,
    artist: &str,
    album: &str,
    is_playing: bool,
    tab_hint: Option<BrowserTabHint>,
) {
    let raw_id = raw_app_id.to_string();
    let app = app_name.to_string();
    let full_title = title.trim().to_string();
    let raw_artist = artist.trim().to_string();
    let raw_album = album.trim().to_string();

    let _ = std::thread::Builder::new()
        .name("media-activate".to_string())
        .stack_size(256 * 1024)
        .spawn(move || unsafe {
            let com_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let title_lower = full_title.to_lowercase();
            let clean_title_lower = full_title
                .split(" (")
                .next()
                .unwrap_or(&full_title)
                .split(" | ")
                .next()
                .unwrap_or(&full_title)
                .split(" - ")
                .next()
                .unwrap_or(&full_title)
                .trim()
                .to_lowercase();
            let full_artist_lower = raw_artist.to_lowercase();
            let artist_lower = raw_artist
                .split(',')
                .next()
                .unwrap_or(&raw_artist)
                .trim()
                .to_lowercase();
            let album_lower = raw_album.to_lowercase();
            let hint_title_lower = tab_hint
                .as_ref()
                .map(|h| h.tab_title.trim().to_lowercase())
                .unwrap_or_default();
            let hint_hwnd = tab_hint.as_ref().map(|h| h.hwnd).unwrap_or(0);
            let hint_index = tab_hint.as_ref().and_then(|h| h.tab_index);
            let app_lower = app.to_lowercase();
            let raw_id_lower = raw_id.to_ascii_lowercase();
            let browser_exes = expected_browser_exes(&raw_id, &app);

            // 1. Browser source: switch straight to the exact tab via UIA (horizontal OR vertical tabs!)
            if !browser_exes.is_empty() {
                let mut wins = Vec::with_capacity(6);
                let mut tmp_cache = HashMap::new();
                collect_browser_windows(&mut wins, &mut tmp_cache);

                // Prioritize exact hinted window first, then matching browser exe
                wins.sort_by_key(|&h| {
                    if hint_hwnd != 0 && h.0 as isize == hint_hwnd {
                        0u8
                    } else if window_exe_name(h)
                        .map(|e| browser_exes.contains(&e.as_str()))
                        .unwrap_or(false)
                    {
                        1u8
                    } else {
                        2u8
                    }
                });

                if let Some(scanner) = UiaTabScanner::new() {
                    let mut best: Option<(HWND, IUIAutomationElement, i32)> = None;
                    for &hwnd in &wins {
                        let exe_bonus = if window_exe_name(hwnd)
                            .map(|e| browser_exes.contains(&e.as_str()))
                            .unwrap_or(false)
                        {
                            25
                        } else {
                            0
                        };
                        let Ok(root_el) = scanner.uia.ElementFromHandle(hwnd) else {
                            continue;
                        };
                        let Some((tabs, use_cached)) = find_browser_tab_items(&scanner, &root_el)
                        else {
                            continue;
                        };
                        let len = tabs.Length().unwrap_or(0);
                        for i in 0..len {
                            let Ok(tab_el) = tabs.GetElement(i) else {
                                continue;
                            };
                            let Some(name_str) = tab_item_name(&tab_el, use_cached) else {
                                continue;
                            };
                            let tab_lower = name_str.to_lowercase();
                            let same_win_idx = hint_hwnd != 0
                                && hwnd.0 as isize == hint_hwnd
                                && hint_index == Some(i as usize);
                            let score = score_media_tab_name(
                                &tab_lower,
                                &title_lower,
                                &clean_title_lower,
                                &artist_lower,
                                &full_artist_lower,
                                &album_lower,
                                is_playing,
                                &hint_title_lower,
                                same_win_idx,
                            ) + exe_bonus;
                            if score >= 45
                                && best.as_ref().map(|b| score > b.2).unwrap_or(true)
                            {
                                best = Some((hwnd, tab_el, score));
                            }
                        }
                    }

                    if let Some((hwnd, tab_el, _)) = best {
                        let was_minimized = IsIconic(hwnd).as_bool();
                        bring_window_to_front(hwnd);
                        if was_minimized {
                            std::thread::sleep(Duration::from_millis(60));
                        }
                        let _ = activate_uia_tab(&tab_el);
                        if com_ok {
                            CoUninitialize();
                        }
                        return;
                    }
                }

                // Fallback for browser PWA windows (e.g. Spotify/YouTube Music installed as Chrome App)
                // or minimized browser whose tab strip populates after restore
                let mut best_win: Option<(HWND, i32)> = None;
                for &hwnd in &wins {
                    let mut buf = [0u16; 256];
                    let n = GetWindowTextW(hwnd, &mut buf);
                    let wtitle = if n > 0 {
                        String::from_utf16_lossy(&buf[..n as usize]).to_lowercase()
                    } else {
                        String::new()
                    };
                    let mut sc = if hint_hwnd != 0 && hwnd.0 as isize == hint_hwnd {
                        80
                    } else if window_exe_name(hwnd)
                        .map(|e| browser_exes.contains(&e.as_str()))
                        .unwrap_or(false)
                    {
                        40
                    } else {
                        0
                    };
                    sc += score_media_tab_name(
                        &wtitle,
                        &title_lower,
                        &clean_title_lower,
                        &artist_lower,
                        &full_artist_lower,
                        &album_lower,
                        is_playing,
                        &hint_title_lower,
                        false,
                    );
                    if sc > 0 && best_win.as_ref().map(|b| sc > b.1).unwrap_or(true) {
                        best_win = Some((hwnd, sc));
                    }
                }
                if let Some((hwnd, _)) = best_win {
                    let was_minimized = IsIconic(hwnd).as_bool();
                    bring_window_to_front(hwnd);
                    if was_minimized {
                        std::thread::sleep(Duration::from_millis(90));
                        if let Some(scanner) = UiaTabScanner::new() {
                            if let Ok(root_el) = scanner.uia.ElementFromHandle(hwnd) {
                                if let Some((tabs, use_cached)) =
                                    find_browser_tab_items(&scanner, &root_el)
                                {
                                    let len = tabs.Length().unwrap_or(0);
                                    let mut best_tab: Option<(IUIAutomationElement, i32)> = None;
                                    for i in 0..len {
                                        let Ok(tab_el) = tabs.GetElement(i) else {
                                            continue;
                                        };
                                        let Some(name_str) = tab_item_name(&tab_el, use_cached)
                                        else {
                                            continue;
                                        };
                                        let same_win_idx = hint_hwnd != 0
                                            && hwnd.0 as isize == hint_hwnd
                                            && hint_index == Some(i as usize);
                                        let sc = score_media_tab_name(
                                            &name_str.to_lowercase(),
                                            &title_lower,
                                            &clean_title_lower,
                                            &artist_lower,
                                            &full_artist_lower,
                                            &album_lower,
                                            is_playing,
                                            &hint_title_lower,
                                            same_win_idx,
                                        );
                                        if sc >= 20
                                            && best_tab.as_ref().map(|b| sc > b.1).unwrap_or(true)
                                        {
                                            best_tab = Some((tab_el, sc));
                                        }
                                    }
                                    if let Some((tab_el, _)) = best_tab {
                                        let _ = activate_uia_tab(&tab_el);
                                    }
                                }
                            }
                        }
                    }
                    if com_ok {
                        CoUninitialize();
                    }
                    return;
                }
            }

            // 2. Desktop / UWP / Microsoft Store app (Spotify, Apple Music, iTunes, VLC, foobar2000, Tidal, etc.)
            struct DesktopFind {
                own_pid: u32,
                raw_id_lower: String,
                app_lower: String,
                title_lower: String,
                clean_title_lower: String,
                best: Option<(HWND, i32)>,
            }
            unsafe extern "system" fn desktop_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
                let ctx = &mut *(lparam.0 as *mut DesktopFind);
                if !IsWindowVisible(hwnd).as_bool() {
                    return BOOL(1);
                }
                let mut pid = 0u32;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                if pid == 0 || pid == ctx.own_pid {
                    return BOOL(1);
                }
                let tlen = GetWindowTextLengthW(hwnd);
                if tlen <= 0 || tlen > 300 {
                    return BOOL(1);
                }
                let mut buf = [0u16; 304];
                let copied = GetWindowTextW(hwnd, &mut buf);
                if copied <= 0 {
                    return BOOL(1);
                }
                let wtitle = String::from_utf16_lossy(&buf[..copied as usize]).to_lowercase();
                let exe = window_exe_name(hwnd).unwrap_or_default();
                let exe_stem = exe.trim_end_matches(".exe");

                let mut score = 0i32;
                if !exe_stem.is_empty()
                    && exe != "applicationframehost.exe"
                    && (ctx.raw_id_lower.contains(exe_stem)
                        || (ctx.app_lower == "apple music" && exe_stem.contains("applemusic"))
                        || (ctx.app_lower == "spotify" && exe_stem == "spotify"))
                {
                    score += 150;
                }
                if exe == "applicationframehost.exe"
                    && !ctx.app_lower.is_empty()
                    && wtitle.contains(&ctx.app_lower)
                {
                    score += 140;
                }
                if ctx.title_lower.chars().count() >= 3 && wtitle.contains(&ctx.title_lower) {
                    score += 100;
                } else if ctx.clean_title_lower.chars().count() >= 3
                    && wtitle.contains(&ctx.clean_title_lower)
                {
                    score += 80;
                }
                if ctx.app_lower.chars().count() >= 3 && wtitle.contains(&ctx.app_lower) {
                    score += 65;
                }
                if score >= 65 && ctx.best.as_ref().map(|b| score > b.1).unwrap_or(true) {
                    ctx.best = Some((hwnd, score));
                }
                BOOL(1)
            }

            let mut dctx = DesktopFind {
                own_pid: GetCurrentProcessId(),
                raw_id_lower,
                app_lower,
                title_lower,
                clean_title_lower,
                best: None,
            };
            let _ = EnumWindows(Some(desktop_cb), LPARAM(&mut dctx as *mut _ as isize));
            if let Some((hwnd, _)) = dctx.best {
                bring_window_to_front(hwnd);
            }
            if com_ok {
                CoUninitialize();
            }
        });
}

/// Fast lock-free guard read inside the `SetWinEventHook` hot path so unrelated window events
/// pay zero mutex overhead when native popup suppression is disabled.
static INTERCEPT_NATIVE_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Fast lock-free guard for Windows 10/11 native Volume Flyout (Hardware OSD) suppression.
static INTERCEPT_VOLUME_OSD_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Fast lock-free guard for Windows 10/11 native Brightness Flyout (Hardware OSD) suppression.
static INTERCEPT_BRIGHTNESS_OSD_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Monotonic millisecond timestamps of the most recent external Volume / Brightness events so
/// we can selectively suppress the shared Windows Hardware OSD (`XamlExplorerHostIslandWindow` /
/// `Xaml_WindowedPopupClass` / `NativeHWNDHost`) even when only one of Volume or Brightness
/// suppression is enabled, and safely gate `Xaml_WindowedPopupClass` away from taskbar menus.
static HW_OSD_EPOCH: OnceLock<Instant> = OnceLock::new();
static LAST_VOLUME_EVENT_MS: AtomicU64 = AtomicU64::new(0);
static LAST_BRIGHTNESS_EVENT_MS: AtomicU64 = AtomicU64::new(0);

#[inline]
fn hw_osd_now_ms() -> u64 {
    let epoch = HW_OSD_EPOCH.get_or_init(Instant::now);
    (epoch.elapsed().as_millis() as u64).saturating_add(1)
}

#[inline]
pub fn mark_recent_volume_change() {
    LAST_VOLUME_EVENT_MS.store(hw_osd_now_ms(), Ordering::Relaxed);
}

#[inline]
pub fn mark_recent_brightness_change() {
    LAST_BRIGHTNESS_EVENT_MS.store(hw_osd_now_ms(), Ordering::Relaxed);
}

#[inline]
fn is_recent_ms(slot: &AtomicU64, window_ms: u64) -> bool {
    let ts = slot.load(Ordering::Relaxed);
    if ts == 0 {
        return false;
    }
    hw_osd_now_ms().saturating_sub(ts) <= window_ms
}

/// Tracks native Windows toast popup HWNDs we have hidden/clipped/moved off-screen along with
/// their original coordinates so we can cleanly restore them when the user disables suppression
/// or exits DynamicRust.
static SUPPRESSED_TOAST_HWNDS: OnceLock<Mutex<HashMap<isize, (i32, i32)>>> = OnceLock::new();

/// Tracks suppressed native Windows 10/11 Volume OSD HWNDs and their original screen coordinates.
static SUPPRESSED_VOLUME_OSD_HWNDS: OnceLock<Mutex<HashMap<isize, (i32, i32)>>> = OnceLock::new();

/// Per-HWND throttle for dispatching UIA fallback extraction on animated toast windows
/// (`EVENT_OBJECT_LOCATIONCHANGE` can fire at 60Hz while `ShellExperienceHost` slides a toast).
static TOAST_UIA_DISPATCH_TIMES: OnceLock<Mutex<HashMap<isize, Instant>>> = OnceLock::new();

fn suppressed_toast_map() -> &'static Mutex<HashMap<isize, (i32, i32)>> {
    SUPPRESSED_TOAST_HWNDS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn suppressed_volume_osd_map() -> &'static Mutex<HashMap<isize, (i32, i32)>> {
    SUPPRESSED_VOLUME_OSD_HWNDS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn toast_uia_dispatch_map() -> &'static Mutex<HashMap<isize, Instant>> {
    TOAST_UIA_DISPATCH_TIMES.get_or_init(|| Mutex::new(HashMap::new()))
}

#[inline]
pub fn should_intercept_native_toasts() -> bool {
    INTERCEPT_NATIVE_ACTIVE.load(Ordering::Relaxed)
}

#[inline]
pub fn should_intercept_native_hardware_osd() -> bool {
    INTERCEPT_VOLUME_OSD_ACTIVE.load(Ordering::Relaxed)
        || INTERCEPT_BRIGHTNESS_OSD_ACTIVE.load(Ordering::Relaxed)
}

#[inline]
pub fn should_intercept_native_brightness_osd() -> bool {
    INTERCEPT_BRIGHTNESS_OSD_ACTIVE.load(Ordering::Relaxed)
}

pub fn sync_native_intercept_active(enabled: bool, hide_native: bool) {
    let active = enabled && hide_native;
    let prev = INTERCEPT_NATIVE_ACTIVE.swap(active, Ordering::Relaxed);
    if !active && prev {
        restore_suppressed_toast_windows();
    } else if active && !prev {
        hide_active_native_toast_windows();
    }
}

pub fn sync_native_hardware_osd_active(volume_active: bool, brightness_active: bool) {
    let prev_any = INTERCEPT_VOLUME_OSD_ACTIVE.swap(volume_active, Ordering::Relaxed)
        || INTERCEPT_BRIGHTNESS_OSD_ACTIVE.swap(brightness_active, Ordering::Relaxed);
    let now_any = volume_active || brightness_active;
    if !now_any && prev_any {
        restore_suppressed_volume_osd_windows();
    } else if now_any && !prev_any {
        hide_active_native_hardware_osd_windows();
    }
}

fn restore_tracked_windows(map: &Mutex<HashMap<isize, (i32, i32)>>) {
    let entries: Vec<(isize, (i32, i32))> = map
        .lock()
        .map(|mut m| m.drain().collect())
        .unwrap_or_default();
    for (hwnd_raw, (orig_x, orig_y)) in entries {
        unsafe {
            let hwnd = HWND(hwnd_raw as *mut _);
            if !IsWindow(hwnd).as_bool() {
                continue;
            }
            if orig_x > -10000 && orig_y > -10000 {
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    orig_x,
                    orig_y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                );
            }
        }
    }
}

/// Restores any previously clipped/off-screen native toast popup windows back to normal Windows
/// behavior (clears empty GDI clip region and restores their original screen coordinates).
pub fn restore_suppressed_toast_windows() {
    if let Ok(mut d) = toast_uia_dispatch_map().lock() {
        d.clear();
    }
    restore_tracked_windows(suppressed_toast_map());
}

/// Clears any tracked Hardware OSD cooldown entries when disabling suppression.
pub fn restore_suppressed_volume_osd_windows() {
    if let Ok(mut m) = hw_osd_hide_map().lock() {
        m.clear();
    }
    restore_tracked_windows(suppressed_volume_osd_map());
}

// =================================================================================================
// Layer 4: OS-level Windows Quiet Hours / Do Not Disturb Suppression (`CLSID_QuietHoursSettings`)
// =================================================================================================

const CLSID_QUIET_HOURS_SETTINGS: GUID = GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf);
const IID_QUIET_HOURS_SETTINGS: GUID = GUID::from_u128(0x6bff4732_81ec_4ffb_ae67_b6c1bc29631f);

const QH_PROFILE_UNRESTRICTED: &str = "Microsoft.QuietHoursProfile.Unrestricted";
const QH_PROFILE_ALARMS_ONLY: &str = "Microsoft.QuietHoursProfile.AlarmsOnly";
const QH_PROFILE_PRIORITY_ONLY: &str = "Microsoft.QuietHoursProfile.PriorityOnly";

/// Reads Windows kernel `WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED` directly via `ntdll.dll`
/// (0 = Unrestricted, 1 = PriorityOnly, 2 = AlarmsOnly) in <1µs with zero COM overhead.
fn query_quiet_hours_wnf_state() -> Option<u32> {
    type FnNtQueryWnf = unsafe extern "system" fn(
        *const [u32; 2],
        *const c_void,
        *const c_void,
        *mut u32,
        *mut u8,
        *mut u32,
    ) -> i32;
    static FN_QUERY_WNF: OnceLock<Option<FnNtQueryWnf>> = OnceLock::new();
    let func = (*FN_QUERY_WNF.get_or_init(|| unsafe {
        let ntdll = LoadLibraryW(w!("ntdll.dll")).ok()?;
        let proc = GetProcAddress(ntdll, s!("NtQueryWnfStateData"))?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, FnNtQueryWnf>(proc))
    }))?;
    unsafe {
        let state_name: [u32; 2] = [0xA3BF_1C75, 0x0D83_063E];
        let mut stamp = 0u32;
        let mut val = 0u32;
        let mut len = std::mem::size_of::<u32>() as u32;
        let status = func(
            &state_name,
            std::ptr::null(),
            std::ptr::null(),
            &mut stamp,
            &mut val as *mut u32 as *mut u8,
            &mut len,
        );
        if status >= 0 && len >= 4 {
            Some(val)
        } else {
            None
        }
    }
}

fn expected_wnf_for_profile(profile: &str) -> Option<u32> {
    match profile {
        QH_PROFILE_UNRESTRICTED => Some(0),
        QH_PROFILE_PRIORITY_ONLY => Some(1),
        QH_PROFILE_ALARMS_ONLY => Some(2),
        _ => None,
    }
}

fn set_quiet_hours_profile_verified(qh: &QuietHoursCom, profile: &str) -> bool {
    let want_wnf = expected_wnf_for_profile(profile);
    for attempt in 0..2 {
        if !qh.set_profile(profile) {
            return false;
        }
        for _ in 0..6 {
            if let Some(target_wnf) = want_wnf {
                if query_quiet_hours_wnf_state() == Some(target_wnf) {
                    return true;
                }
            } else if qh.get_profile().as_deref() == Some(profile) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        if qh.get_profile().as_deref() == Some(profile) {
            return true;
        }
        if attempt == 0 {
            std::thread::sleep(Duration::from_millis(40));
        }
    }
    false
}

#[repr(C)]
struct IQuietHoursSettingsVtbl {
    query_interface:
        unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    get_user_selected_profile: unsafe extern "system" fn(*mut c_void, *mut PWSTR) -> HRESULT,
    put_user_selected_profile: unsafe extern "system" fn(*mut c_void, PCWSTR) -> HRESULT,
}

struct QuietHoursCom {
    ptr: *mut c_void,
}

impl QuietHoursCom {
    unsafe fn create() -> Option<Self> {
        let unk: IUnknown =
            CoCreateInstance(&CLSID_QUIET_HOURS_SETTINGS, None, CLSCTX_LOCAL_SERVER).ok()?;
        let mut raw: *mut c_void = std::ptr::null_mut();
        let hr = unk.query(&IID_QUIET_HOURS_SETTINGS, &mut raw);
        if hr.is_err() || raw.is_null() {
            return None;
        }
        Some(Self { ptr: raw })
    }

    #[inline]
    unsafe fn vtbl(&self) -> &IQuietHoursSettingsVtbl {
        &*(*(self.ptr as *const *const IQuietHoursSettingsVtbl))
    }

    fn get_profile(&self) -> Option<String> {
        unsafe {
            let mut out = PWSTR::null();
            let hr = (self.vtbl().get_user_selected_profile)(self.ptr, &mut out);
            if hr.is_err() || out.is_null() {
                return None;
            }
            let s = out.to_string().ok();
            CoTaskMemFree(Some(out.0 as *const c_void));
            s
        }
    }

    fn set_profile(&self, profile: &str) -> bool {
        let wide: Vec<u16> = profile.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            (self.vtbl().put_user_selected_profile)(self.ptr, PCWSTR(wide.as_ptr())).is_ok()
        }
    }
}

impl Drop for QuietHoursCom {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe {
                let _ = (self.vtbl().release)(self.ptr);
            }
            self.ptr = std::ptr::null_mut();
        }
    }
}

#[derive(Default)]
struct QuietHoursState {
    /// Original user Quiet Hours profile saved before DynamicRust enabled OS-level DND suppression.
    owned_prev_profile: Option<String>,
    /// The profile we actually applied (`AlarmsOnly` or `PriorityOnly`).
    applied_profile: Option<String>,
}

static QUIET_HOURS_STATE: OnceLock<Mutex<QuietHoursState>> = OnceLock::new();

fn quiet_hours_state() -> &'static Mutex<QuietHoursState> {
    QUIET_HOURS_STATE.get_or_init(|| Mutex::new(QuietHoursState::default()))
}

fn quiet_hours_marker_path() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("DynamicRust").join(".quiet_hours_restore")
}

fn read_quiet_hours_marker() -> Option<String> {
    let text = std::fs::read_to_string(quiet_hours_marker_path()).ok()?;
    let trimmed = text.trim();
    if trimmed.starts_with("Microsoft.QuietHoursProfile.") {
        Some(trimmed.to_string())
    } else {
        None
    }
}

fn write_quiet_hours_marker(profile: &str) {
    let path = quiet_hours_marker_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, profile);
}

fn clear_quiet_hours_marker() {
    let _ = std::fs::remove_file(quiet_hours_marker_path());
}

/// Synchronizes Windows Focus Assist / Do Not Disturb (`IQuietHoursSettings`) so native Windows
/// toast banners are suppressed natively at the OS level (0ms flash, 0 native banner) whenever
/// DynamicRust has a direct notification feed (`UserNotificationListener` or `wpndatabase.db`).
///
/// Always preserves and restores the user's original Quiet Hours profile when toggled off or on exit.
fn sync_quiet_hours_suppression(should_suppress: bool) {
    let Ok(mut state) = quiet_hours_state().lock() else {
        return;
    };

    // Recover crash-persisted restore profile from an earlier unclean termination if present.
    if state.owned_prev_profile.is_none() {
        if let Some(recovered) = read_quiet_hours_marker() {
            state.owned_prev_profile = Some(recovered);
        }
    }

    if should_suppress {
        if let Some(ref applied_prof) = state.applied_profile {
            // Re-verify via zero-cost kernel WNF in case Windows' automatic fullscreen/game DND
            // rule silently reset Quiet Hours back to Unrestricted (0).
            let expected_wnf = expected_wnf_for_profile(applied_prof);
            if expected_wnf.is_none() || query_quiet_hours_wnf_state() == expected_wnf {
                return;
            }
            if let Some(qh) = unsafe { QuietHoursCom::create() } {
                let _ = set_quiet_hours_profile_verified(&qh, applied_prof);
            }
            return;
        }
        let Some(qh) = (unsafe { QuietHoursCom::create() }) else {
            return;
        };
        let Some(current) = qh.get_profile() else {
            return;
        };
        if current == QH_PROFILE_ALARMS_ONLY && query_quiet_hours_wnf_state().unwrap_or(2) == 2 {
            // Already at maximum suppression (either user-configured or from a prior crashed session).
            if state.owned_prev_profile.is_some() {
                state.applied_profile = Some(QH_PROFILE_ALARMS_ONLY.to_string());
            }
            return;
        }

        let prev_to_save = state
            .owned_prev_profile
            .clone()
            .unwrap_or_else(|| current.clone());

        // Try AlarmsOnly first (WNF=2: suppresses ALL app & system toast banners, even priority apps).
        // Fall back to PriorityOnly (WNF=1: Windows 11 Do Not Disturb) if AlarmsOnly is rejected.
        let mut applied: Option<&'static str> = None;
        for candidate in [QH_PROFILE_ALARMS_ONLY, QH_PROFILE_PRIORITY_ONLY] {
            if current == candidate
                && expected_wnf_for_profile(candidate) == query_quiet_hours_wnf_state()
            {
                applied = Some(candidate);
                break;
            }
            if set_quiet_hours_profile_verified(&qh, candidate) {
                applied = Some(candidate);
                break;
            }
        }

        if let Some(target) = applied {
            if target != prev_to_save {
                write_quiet_hours_marker(&prev_to_save);
                state.owned_prev_profile = Some(prev_to_save);
                state.applied_profile = Some(target.to_string());
            }
        }
    } else {
        let Some(prev_profile) = state.owned_prev_profile.take() else {
            state.applied_profile = None;
            clear_quiet_hours_marker();
            return;
        };
        let applied = state.applied_profile.take();
        if let Some(qh) = unsafe { QuietHoursCom::create() } {
            let current = qh.get_profile();
            let should_restore = match (current.as_deref(), applied.as_deref()) {
                (Some(cur), Some(app)) => cur == app,
                (Some(cur), None) => {
                    cur == QH_PROFILE_ALARMS_ONLY || cur == QH_PROFILE_PRIORITY_ONLY
                }
                _ => true,
            };
            if should_restore && current.as_deref() != Some(prev_profile.as_str()) {
                let _ = set_quiet_hours_profile_verified(&qh, &prev_profile);
            }
        }
        clear_quiet_hours_marker();
    }
}

/// Synchronously restores both Windows Quiet Hours (if engaged by DynamicRust) and any suppressed
/// native toast popup windows. Safe to call multiple times during shutdown (`WM_DESTROY`,
/// `WM_ENDSESSION`, process exit).
pub fn shutdown_native_toast_suppression() {
    INTERCEPT_NATIVE_ACTIVE.store(false, Ordering::Relaxed);
    INTERCEPT_VOLUME_OSD_ACTIVE.store(false, Ordering::Relaxed);
    INTERCEPT_BRIGHTNESS_OSD_ACTIVE.store(false, Ordering::Relaxed);
    restore_suppressed_toast_windows();
    restore_suppressed_volume_osd_windows();
    unsafe {
        let com_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        sync_quiet_hours_suppression(false);
        if com_ok {
            CoUninitialize();
        }
    }
}

// =================================================================================================
// Unpacked Windows Toast Stream via Built-in `winsqlite3.dll` (`wpndatabase.db`, READ-ONLY)
// =================================================================================================

const SQLITE_OK: c_int = 0;
const SQLITE_ROW: c_int = 100;
const SQLITE_OPEN_READONLY: c_int = 0x0000_0001;

enum Sqlite3 {}
enum Sqlite3Stmt {}

type FnSqliteOpenV2 =
    unsafe extern "C" fn(*const c_char, *mut *mut Sqlite3, c_int, *const c_char) -> c_int;
type FnSqliteCloseV2 = unsafe extern "C" fn(*mut Sqlite3) -> c_int;
type FnSqliteBusyTimeout = unsafe extern "C" fn(*mut Sqlite3, c_int) -> c_int;
type FnSqlitePrepareV2 = unsafe extern "C" fn(
    *mut Sqlite3,
    *const c_char,
    c_int,
    *mut *mut Sqlite3Stmt,
    *mut *const c_char,
) -> c_int;
type FnSqliteStep = unsafe extern "C" fn(*mut Sqlite3Stmt) -> c_int;
type FnSqliteFinalize = unsafe extern "C" fn(*mut Sqlite3Stmt) -> c_int;
type FnSqliteColumnInt64 = unsafe extern "C" fn(*mut Sqlite3Stmt, c_int) -> i64;
type FnSqliteColumnText = unsafe extern "C" fn(*mut Sqlite3Stmt, c_int) -> *const u8;
type FnSqliteColumnBlob = unsafe extern "C" fn(*mut Sqlite3Stmt, c_int) -> *const c_void;
type FnSqliteColumnBytes = unsafe extern "C" fn(*mut Sqlite3Stmt, c_int) -> c_int;

struct WinSqlite3Api {
    open_v2: FnSqliteOpenV2,
    close_v2: FnSqliteCloseV2,
    busy_timeout: FnSqliteBusyTimeout,
    prepare_v2: FnSqlitePrepareV2,
    step: FnSqliteStep,
    finalize: FnSqliteFinalize,
    column_int64: FnSqliteColumnInt64,
    column_text: FnSqliteColumnText,
    column_blob: FnSqliteColumnBlob,
    column_bytes: FnSqliteColumnBytes,
}

static WINSQLITE3_API: OnceLock<Option<WinSqlite3Api>> = OnceLock::new();

fn winsqlite3() -> Option<&'static WinSqlite3Api> {
    WINSQLITE3_API
        .get_or_init(|| unsafe {
            let hmod = LoadLibraryW(w!("winsqlite3.dll")).ok()?;
            macro_rules! load_sym {
                ($name:literal, $ty:ty) => {{
                    let proc = GetProcAddress(hmod, s!($name))?;
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, $ty>(proc)
                }};
            }
            Some(WinSqlite3Api {
                open_v2: load_sym!("sqlite3_open_v2", FnSqliteOpenV2),
                close_v2: load_sym!("sqlite3_close_v2", FnSqliteCloseV2),
                busy_timeout: load_sym!("sqlite3_busy_timeout", FnSqliteBusyTimeout),
                prepare_v2: load_sym!("sqlite3_prepare_v2", FnSqlitePrepareV2),
                step: load_sym!("sqlite3_step", FnSqliteStep),
                finalize: load_sym!("sqlite3_finalize", FnSqliteFinalize),
                column_int64: load_sym!("sqlite3_column_int64", FnSqliteColumnInt64),
                column_text: load_sym!("sqlite3_column_text", FnSqliteColumnText),
                column_blob: load_sym!("sqlite3_column_blob", FnSqliteColumnBlob),
                column_bytes: load_sym!("sqlite3_column_bytes", FnSqliteColumnBytes),
            })
        })
        .as_ref()
}

fn wpndb_dir_path() -> Option<PathBuf> {
    let local = std::env::var("LOCALAPPDATA").ok()?;
    let trimmed = local.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(
        PathBuf::from(trimmed)
            .join("Microsoft")
            .join("Windows")
            .join("Notifications"),
    )
}

fn current_windows_filetime() -> i64 {
    const UNIX_TO_FILETIME_SECS: u64 = 11_644_473_600;
    let Ok(dur) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return 0;
    };
    let ticks = (dur.as_secs() + UNIX_TO_FILETIME_SECS)
        .saturating_mul(10_000_000)
        .saturating_add((dur.subsec_nanos() / 100) as u64);
    ticks as i64
}

fn unescape_xml_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            if let Some(rel_semi) = input[i..].find(';') {
                if rel_semi <= 12 {
                    let entity = &input[i + 1..i + rel_semi];
                    let decoded: Option<char> = match entity {
                        "amp" => Some('&'),
                        "lt" => Some('<'),
                        "gt" => Some('>'),
                        "quot" => Some('"'),
                        "apos" => Some('\''),
                        _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                            u32::from_str_radix(&entity[2..], 16)
                                .ok()
                                .and_then(char::from_u32)
                        }
                        _ if entity.starts_with('#') => {
                            entity[1..].parse::<u32>().ok().and_then(char::from_u32)
                        }
                        _ => None,
                    };
                    if let Some(ch) = decoded {
                        out.push(ch);
                        i += rel_semi + 1;
                        continue;
                    }
                }
            }
        }
        if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

/// Extracts `<text ...>...</text>` content lines and optional attribution text from a Windows
/// toast XML payload stored in `wpndatabase.db`.
fn parse_toast_xml_payload(xml: &str) -> (Vec<String>, Option<String>) {
    let cleaned = xml.trim_matches(|c: char| c == '\0' || c == '\u{FEFF}');
    let mut lines: Vec<String> = Vec::new();
    let mut attribution: Option<String> = None;
    let mut pos = 0usize;

    while pos < cleaned.len() {
        let Some(open_rel) = cleaned[pos..].find('<') else {
            break;
        };
        let tag_start = pos + open_rel;
        let rest = &cleaned[tag_start + 1..];
        let is_text_tag = rest.len() >= 4
            && rest.as_bytes()[..4].eq_ignore_ascii_case(b"text")
            && rest
                .as_bytes()
                .get(4)
                .is_none_or(|b| matches!(b, b'>' | b' ' | b'\t' | b'\r' | b'\n' | b'/'));
        if !is_text_tag {
            pos = tag_start + 1;
            continue;
        }
        let Some(tag_end_rel) = cleaned[tag_start..].find('>') else {
            break;
        };
        let tag_end = tag_start + tag_end_rel;
        let tag_header = &cleaned[tag_start..=tag_end];
        if tag_header.ends_with("/>") {
            pos = tag_end + 1;
            continue;
        }
        let is_attribution = contains_ascii_ci(tag_header, "placement=\"attribution\"")
            || contains_ascii_ci(tag_header, "placement='attribution'");

        let body_start = tag_end + 1;
        let mut close_idx: Option<usize> = None;
        let mut scan = body_start;
        while scan < cleaned.len() {
            let Some(c_rel) = cleaned[scan..].find("</") else {
                break;
            };
            let cand = scan + c_rel;
            let after = &cleaned[cand + 2..];
            if after.len() >= 5
                && after.as_bytes()[..4].eq_ignore_ascii_case(b"text")
                && after.as_bytes()[4] == b'>'
            {
                close_idx = Some(cand);
                break;
            }
            scan = cand + 2;
        }
        let Some(body_end) = close_idx else {
            break;
        };
        let raw_text = &cleaned[body_start..body_end];
        let unescaped = unescape_xml_entities(raw_text);
        let text = sanitize_notif_text(&unescaped, 220);
        if !text.is_empty() {
            if is_attribution {
                if attribution.is_none() {
                    attribution = Some(text);
                }
            } else {
                lines.push(text);
            }
        }
        pos = body_end + 7; // "</text>".len()
    }

    (lines, attribution)
}

fn friendly_app_name_from_primary_id(primary_id: &str) -> String {
    let trimmed = primary_id.trim();
    if trimmed.is_empty() {
        return "Notification".to_string();
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower == "chrome" || lower.starts_with("chrome.") || lower.contains("google.chrome") {
        return "Google Chrome".to_string();
    }
    if lower == "msedge" || lower.starts_with("msedge.") || lower.contains("microsoft.edge") {
        return "Microsoft Edge".to_string();
    }
    if lower.contains("coccoc") {
        return "Cốc Cốc".to_string();
    }
    if lower.contains("firefox") {
        return "Firefox".to_string();
    }
    if lower.contains("brave") {
        return "Brave".to_string();
    }
    if lower.contains("discord") {
        return "Discord".to_string();
    }
    if lower.contains("zalo") {
        return "Zalo".to_string();
    }
    if lower.contains("telegram") {
        return "Telegram".to_string();
    }
    if lower.contains("whatsapp") {
        return "WhatsApp".to_string();
    }
    if lower.contains("messenger") {
        return "Messenger".to_string();
    }
    if lower.contains("outlook") {
        return "Outlook".to_string();
    }
    if lower.contains("teams") {
        return "Microsoft Teams".to_string();
    }
    if lower.contains("securityandmaintenance") || lower.contains("sechealthui") {
        return "Windows Security".to_string();
    }
    if lower.starts_with("windows.systemtoast.") {
        let rest = &trimmed["windows.systemtoast.".len()..];
        let clean = sanitize_notif_text(rest, 40);
        if !clean.is_empty() {
            return clean;
        }
        return "Windows".to_string();
    }
    // File path like `C:\Users\...\Foo.exe` or `{GUID}\Foo\Bar.exe`
    if trimmed.contains('\\') {
        let base = trimmed.rsplit('\\').next().unwrap_or(trimmed);
        let stem = base.strip_suffix(".exe").or_else(|| base.strip_suffix(".EXE")).unwrap_or(base);
        let clean = sanitize_notif_text(stem, 48);
        if !clean.is_empty() {
            return clean;
        }
    }
    // UWP AUMID like `Publisher.AppName_8wekyb3d8bbwe!App`
    let before_bang = trimmed.split('!').next().unwrap_or(trimmed);
    let before_pkg = before_bang.split('_').next().unwrap_or(before_bang);
    let last_seg = before_pkg.rsplit('.').next().unwrap_or(before_pkg);
    let clean = sanitize_notif_text(last_seg, 48);
    if clean.is_empty() {
        "Notification".to_string()
    } else {
        clean
    }
}

/// Polls Windows' local Push Notification database (`wpndatabase.db`) read-only via built-in
/// `winsqlite3.dll`. Returns `Some(banners)` on a valid read (even if empty), or `None` if the
/// database cannot be opened/queried on this system.
fn poll_wpndb_toasts(
    seen_wpndb: &mut HashMap<i64, ToastSig>,
    wpndb_seeded: &mut bool,
    wpndb_seed_cutoff: &mut i64,
    next_banner_id: &AtomicU64,
) -> Option<Vec<NotifBanner>> {
    let api = winsqlite3()?;
    let db_path = wpndb_dir_path()?.join("wpndatabase.db");
    if !db_path.exists() {
        return None;
    }
    let c_path = CString::new(db_path.to_string_lossy().as_bytes()).ok()?;

    let mut db: *mut Sqlite3 = std::ptr::null_mut();
    let rc = unsafe { (api.open_v2)(c_path.as_ptr(), &mut db, SQLITE_OPEN_READONLY, std::ptr::null()) };
    if rc != SQLITE_OK || db.is_null() {
        if !db.is_null() {
            unsafe {
                let _ = (api.close_v2)(db);
            }
        }
        return None;
    }

    struct DbGuard {
        api: &'static WinSqlite3Api,
        db: *mut Sqlite3,
    }
    impl Drop for DbGuard {
        fn drop(&mut self) {
            if !self.db.is_null() {
                unsafe {
                    let _ = (self.api.close_v2)(self.db);
                }
            }
        }
    }
    let _db_guard = DbGuard { api, db };
    unsafe {
        let _ = (api.busy_timeout)(db, 150);
    }

    // Optional friendly DisplayName map from HandlerAssets (best-effort; ignore if schema differs).
    let mut handler_names: HashMap<i64, String> = HashMap::new();
    let assets_sql =
        CString::new("SELECT HandlerId, AssetValue FROM HandlerAssets WHERE AssetKey = 'DisplayName'")
            .ok();
    if let Some(ref sql) = assets_sql {
        let mut astmt: *mut Sqlite3Stmt = std::ptr::null_mut();
        if unsafe { (api.prepare_v2)(db, sql.as_ptr(), -1, &mut astmt, std::ptr::null_mut()) }
            == SQLITE_OK
            && !astmt.is_null()
        {
            while unsafe { (api.step)(astmt) } == SQLITE_ROW {
                let hid = unsafe { (api.column_int64)(astmt, 0) };
                let ptr = unsafe { (api.column_text)(astmt, 1) };
                if !ptr.is_null() {
                    if let Ok(s) = unsafe { CStr::from_ptr(ptr as *const c_char) }.to_str() {
                        let clean = sanitize_notif_text(s, 64);
                        if !clean.is_empty() && !clean.starts_with("ms-resource:") {
                            handler_names.insert(hid, clean);
                        }
                    }
                }
            }
            unsafe {
                let _ = (api.finalize)(astmt);
            }
        }
    }

    let queries = [
        "SELECT n.Id, n.HandlerId, COALESCE(nh.PrimaryId, ''), n.Payload, COALESCE(n.ArrivalTime, 0), COALESCE(n.ExpiryTime, 0) \
         FROM Notification n LEFT JOIN NotificationHandler nh ON n.HandlerId = nh.RecordId \
         WHERE lower(COALESCE(n.Type, '')) = 'toast' ORDER BY n.ArrivalTime ASC",
        "SELECT n.rowid, n.HandlerId, COALESCE(nh.PrimaryId, ''), n.Payload, COALESCE(n.ArrivalTime, 0), COALESCE(n.ExpiryTime, 0) \
         FROM Notification n LEFT JOIN NotificationHandler nh ON n.HandlerId = nh.RecordId \
         WHERE lower(COALESCE(n.Type, '')) = 'toast' ORDER BY n.ArrivalTime ASC",
    ];

    let mut stmt: *mut Sqlite3Stmt = std::ptr::null_mut();
    for q in queries {
        let Ok(csql) = CString::new(q) else { continue };
        let prc = unsafe { (api.prepare_v2)(db, csql.as_ptr(), -1, &mut stmt, std::ptr::null_mut()) };
        if prc == SQLITE_OK && !stmt.is_null() {
            break;
        }
        stmt = std::ptr::null_mut();
    }
    if stmt.is_null() {
        return None;
    }

    struct StmtGuard {
        api: &'static WinSqlite3Api,
        stmt: *mut Sqlite3Stmt,
    }
    impl Drop for StmtGuard {
        fn drop(&mut self) {
            if !self.stmt.is_null() {
                unsafe {
                    let _ = (self.api.finalize)(self.stmt);
                }
            }
        }
    }
    let _stmt_guard = StmtGuard { api, stmt };

    let now_ft = current_windows_filetime();
    let mut live_ids: HashSet<i64> = HashSet::new();
    let mut fresh: Vec<(i64, NotifBanner)> = Vec::new();
    let mut seeded: Vec<(i64, NotifBanner)> = Vec::new();
    let mut max_arrival = *wpndb_seed_cutoff;

    while unsafe { (api.step)(stmt) } == SQLITE_ROW {
        let nid = unsafe { (api.column_int64)(stmt, 0) };
        let hid = unsafe { (api.column_int64)(stmt, 1) };
        let arrival = unsafe { (api.column_int64)(stmt, 4) };
        let expiry = unsafe { (api.column_int64)(stmt, 5) };

        if expiry > 0 && now_ft > 0 && expiry < now_ft {
            continue;
        }
        live_ids.insert(nid);
        if arrival > max_arrival {
            max_arrival = arrival;
        }

        if *wpndb_seeded {
            if let Some(prev) = seen_wpndb.get(&nid) {
                if prev.creation_ticks == arrival {
                    continue;
                }
            }
        }

        let primary_id = unsafe {
            let p = (api.column_text)(stmt, 2);
            if p.is_null() {
                String::new()
            } else {
                CStr::from_ptr(p as *const c_char)
                    .to_string_lossy()
                    .into_owned()
            }
        };

        let payload_xml = unsafe {
            let blob = (api.column_blob)(stmt, 3);
            let len = (api.column_bytes)(stmt, 3);
            if blob.is_null() || len <= 0 {
                String::new()
            } else {
                let bytes = std::slice::from_raw_parts(blob as *const u8, len as usize);
                String::from_utf8_lossy(bytes).into_owned()
            }
        };
        if payload_xml.is_empty() {
            continue;
        }

        let (lines, attribution) = parse_toast_xml_payload(&payload_xml);
        if lines.is_empty() {
            continue;
        }

        let raw_app = handler_names
            .get(&hid)
            .cloned()
            .unwrap_or_else(|| friendly_app_name_from_primary_id(&primary_id));
        if contains_ascii_ci(&raw_app, "rustamic")
            || contains_ascii_ci(&raw_app, "dynamic rust")
            || contains_ascii_ci(&primary_id, "dynamicrust")
            || contains_ascii_ci(&primary_id, "rustamic")
        {
            continue;
        }

        let title = sanitize_notif_text(lines.first().map(|s| s.as_str()).unwrap_or(&raw_app), 160);
        let body = if lines.len() > 1 {
            sanitize_notif_text(&lines[1..].join(" · "), 240)
        } else {
            String::new()
        };

        let brand_app_hint = attribution
            .as_deref()
            .filter(|a| !a.is_empty())
            .map(|a| format!("{raw_app} {a}"))
            .unwrap_or_else(|| raw_app.clone());
        let (accent_hex, badge_text, brand_override) =
            classify_brand(&brand_app_hint, &title, &body);
        let display_app = brand_override
            .map(|s| s.to_string())
            .unwrap_or_else(|| raw_app.clone());
        let hint = brand_override.unwrap_or(raw_app.as_str()).to_string();

        let sig = ToastSig {
            creation_ticks: arrival,
            content_hash: hash_text(&display_app, &title, &body),
        };
        let changed = seen_wpndb.get(&nid).map(|prev| *prev != sig).unwrap_or(true);
        seen_wpndb.insert(nid, sig);

        let banner_id = next_banner_id.fetch_add(1, Ordering::Relaxed).max(1);
        let banner = NotifBanner {
            id: banner_id,
            app_name: display_app,
            title,
            body,
            accent_hex,
            badge_text,
            target_hwnd: 0,
            app_match_hint: hint,
            unread_count: 0,
            silent: !*wpndb_seeded,
            winrt_id: None,
        };

        if !*wpndb_seeded {
            seeded.push((arrival, banner));
        } else if changed && (arrival == 0 || arrival >= *wpndb_seed_cutoff) {
            fresh.push((arrival, banner));
        }
    }

    seen_wpndb.retain(|id, _| live_ids.contains(id));

    if !*wpndb_seeded {
        *wpndb_seeded = true;
        *wpndb_seed_cutoff = max_arrival;
        seeded.sort_by_key(|(ticks, _)| *ticks);
        let skip = seeded.len().saturating_sub(10);
        return Some(seeded.into_iter().skip(skip).map(|(_, b)| b).collect());
    }

    *wpndb_seed_cutoff = max_arrival;
    fresh.sort_by_key(|(ticks, _)| *ticks);
    Some(fresh.into_iter().map(|(_, b)| b).collect())
}

fn spawn_wpndb_watcher(
    enabled_flag: Arc<AtomicBool>,
    winrt_allowed_flag: Arc<AtomicBool>,
    wake_tx: Sender<NotifWake>,
) {
    let Some(dir) = wpndb_dir_path() else {
        return;
    };
    if !dir.exists() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("wpndb-watch".to_string())
        .stack_size(64 * 1024)
        .spawn(move || {
            let wide: Vec<u16> = dir
                .to_string_lossy()
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let handle: HANDLE = match unsafe {
                FindFirstChangeNotificationW(
                    PCWSTR(wide.as_ptr()),
                    false,
                    FILE_NOTIFY_CHANGE_LAST_WRITE
                        | FILE_NOTIFY_CHANGE_SIZE
                        | FILE_NOTIFY_CHANGE_FILE_NAME,
                )
            } {
                Ok(h) if !h.is_invalid() => h,
                _ => return,
            };

            loop {
                let wait = unsafe { WaitForSingleObject(handle, INFINITE) };
                if wait != WAIT_OBJECT_0 {
                    break;
                }
                // Coalesce rapid SQLite WAL write bursts into a single read with minimal latency.
                std::thread::sleep(Duration::from_millis(15));
                if unsafe { FindNextChangeNotification(handle) }.is_err() {
                    break;
                }
                if enabled_flag.load(Ordering::Relaxed)
                    && !winrt_allowed_flag.load(Ordering::Relaxed)
                    && wake_tx.send(NotifWake::WpnDbChanged).is_err()
                {
                    break;
                }
            }

            unsafe {
                let _ = FindCloseChangeNotification(handle);
            }
        });
}

/// Snapshot fingerprint of a WinRT/WPN toast so in-place replaced/spammed toasts
/// with the SAME `Id` still trigger whenever their CreationTime or text changes!
#[derive(Clone, Copy, PartialEq, Eq)]
struct ToastSig {
    creation_ticks: i64,
    content_hash: u64,
}

fn is_native_toast_title(lower: &str) -> bool {
    matches!(
        lower,
        "new notification"
            | "notification"
            | "thông báo mới"
            | "thông báo"
            | "新通知"
            | "新的通知"
            | "通知"
            | "neue benachrichtigung"
            | "benachrichtigung"
            | "nouvelle notification"
            | "nueva notificación"
            | "notificación"
            | "新しい通知"
            | "새 알림"
            | "알림"
            | "nova notificação"
            | "notificação"
            | "nuova notifica"
            | "notifica"
            | "nowe powiadomienie"
            | "powiadomienie"
            | "новое уведомление"
            | "уведомление"
            | "nieuwe melding"
            | "melding"
            | "yeni bildirim"
            | "bildirim"
            | "การแจ้งเตือนใหม่"
            | "การแจ้งเตือน"
            | "pemberitahuan baru"
            | "notifikasi baru"
    )
}

#[inline]
fn utf16_slice_eq_ascii(buf: &[u16], expected: &[u8]) -> bool {
    buf.len() == expected.len()
        && buf
            .iter()
            .zip(expected.iter())
            .all(|(&w, &b)| w == b as u16)
}

#[inline]
fn is_toast_host_window_class(cls: &[u16]) -> bool {
    utf16_slice_eq_ascii(cls, b"Windows.UI.Core.CoreWindow")
        || utf16_slice_eq_ascii(cls, b"XamlExplorerHostIslandWindow")
}

/// Strictly identifies the floating Windows 10/11 native toast popup window across
/// `ShellExperienceHost.exe`, `ShellHost.exe` (Windows 11 24H2/25H2), and `explorer.exe`
/// at any display DPI (100%–300%). Never matches Action Center / Notification Center,
/// Quick Settings, or Start Menu.
pub fn is_native_toast_popup_window(hwnd: HWND) -> bool {
    unsafe {
        if hwnd.is_invalid() || !IsWindow(hwnd).as_bool() {
            return false;
        }
        let mut cls = [0u16; 64];
        let cn = GetClassNameW(hwnd, &mut cls);
        if cn <= 0 || !is_toast_host_window_class(&cls[..cn as usize]) {
            return false;
        }
        let mut tbuf = [0u16; 96];
        let tn = GetWindowTextW(hwnd, &mut tbuf);
        if tn <= 0 {
            return false;
        }
        let title_lower = String::from_utf16_lossy(&tbuf[..tn as usize])
            .trim()
            .to_lowercase();
        if !is_native_toast_title(&title_lower) {
            return false;
        }
        let mut rc = RECT::default();
        if GetWindowRect(hwnd, &mut rc).is_ok() {
            // Fast short-circuit: already hidden AND already moved off-screen -> break any
            // `EVENT_OBJECT_LOCATIONCHANGE` feedback loop before calling `OpenProcess`!
            if !IsWindowVisible(hwnd).as_bool() && rc.left <= -10000 && rc.top <= -10000 {
                return false;
            }
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;
            if w != 0 || h != 0 {
                let dpi = GetDpiForWindow(hwnd);
                let scale = if dpi > 0 {
                    (dpi as f32 / 96.0).max(1.0)
                } else {
                    1.0
                };
                let w_dip = (w as f32 / scale).round() as i32;
                let h_dip = (h as f32 / scale).round() as i32;
                if !(20..=760).contains(&w_dip) || !(16..=1050).contains(&h_dip) {
                    return false;
                }
            }
        }
        matches!(
            window_exe_name(hwnd).as_deref(),
            Some("shellexperiencehost.exe" | "shellhost.exe" | "explorer.exe")
        )
    }
}

/// Moves a matched native toast popup window off-screen and optionally hides it using STRICTLY
/// asynchronous Win32 calls (never synchronous cross-process `SetWindowRgn`/`DwmSetWindowAttribute`,
/// which can deadlock with `explorer.exe`/`ShellExperienceHost.exe`).
/// Short-circuits if already off-screen & hidden to prevent `EVENT_OBJECT_LOCATIONCHANGE` feedback loops.
unsafe fn suppress_toast_hwnd_visual(hwnd: HWND, hide_now: bool) {
    let visible = IsWindowVisible(hwnd).as_bool();
    let mut rc = RECT::default();
    let has_rect = GetWindowRect(hwnd, &mut rc).is_ok();
    let on_screen = !has_rect || (rc.left > -10000 && rc.top > -10000);
    if !on_screen && (!hide_now || !visible) {
        return;
    }
    if has_rect && on_screen {
        if let Ok(mut map) = suppressed_toast_map().lock() {
            map.entry(hwnd.0 as isize).or_insert((rc.left, rc.top));
        }
    }
    if on_screen {
        let mut flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
        if hide_now {
            flags |= SWP_HIDEWINDOW;
        }
        let _ = SetWindowPos(hwnd, None, -32000, -32000, 0, 0, flags);
    }
    if hide_now && visible {
        let _ = ShowWindowAsync(hwnd, SW_HIDE);
    }
}

#[inline]
fn is_bottom_center_hardware_osd_rect(win: RECT, mon: RECT, scale: f32) -> bool {
    let mon_w = mon.right - mon.left;
    let mon_h = mon.bottom - mon.top;
    if mon_w <= 0 || mon_h <= 0 {
        return false;
    }
    let win_cx = (win.left + win.right) / 2;
    let mon_cx = (mon.left + mon.right) / 2;
    let dx_dip = ((win_cx - mon_cx).abs() as f32 / scale).round() as i32;
    let dist_bottom_dip = ((mon.bottom - win.bottom) as f32 / scale).round() as i32;
    // Windows 11 hardware volume/brightness OSD sits horizontally centered ~48..140 DIPs above monitor bottom.
    dx_dip <= 120 && (16..=220).contains(&dist_bottom_dip)
}

#[inline]
fn is_volume_osd_dip_bounds(is_win11_xaml: bool, w_dip: i32, h_dip: i32) -> bool {
    if is_win11_xaml {
        // Windows 11 floating Volume/Brightness hardware OSD pill (~216x52 DIPs).
        // Strictly excludes Alt+Tab (`Task Switching`), Task View, and Quick Settings.
        (120..=380).contains(&w_dip) && (32..=140).contains(&h_dip)
    } else {
        // Windows 10 `NativeHWNDHost` + `DirectUIHWND` hardware OSD (~64x148 or media flyout).
        (32..=480).contains(&w_dip) && (32..=280).contains(&h_dip)
    }
}

/// Strictly identifies the floating Windows 10 (`NativeHWNDHost` + `DirectUIHWND`) or
/// Windows 11 (`XamlExplorerHostIslandWindow` empty-title compact pill, or bottom-centered
/// `Xaml_WindowedPopupClass` pill right after a Volume/Brightness event) native Hardware OSD
/// flyout window. Never matches Alt+Tab (`Task Switching`), Task View, Quick Settings, Start Menu,
/// or taskbar right-click context menus.
pub fn is_native_hardware_osd_window(hwnd: HWND, recent_hw_event: bool) -> bool {
    unsafe {
        if hwnd.is_invalid() || !IsWindow(hwnd).as_bool() {
            return false;
        }
        let mut cls = [0u16; 64];
        let cn = GetClassNameW(hwnd, &mut cls);
        if cn <= 0 {
            return false;
        }
        let cls_slice = &cls[..cn as usize];
        let is_win11_xaml = utf16_slice_eq_ascii(cls_slice, b"XamlExplorerHostIslandWindow");
        let is_win11_popup =
            !is_win11_xaml && utf16_slice_eq_ascii(cls_slice, b"Xaml_WindowedPopupClass");
        let is_win10_host = !is_win11_xaml
            && !is_win11_popup
            && utf16_slice_eq_ascii(cls_slice, b"NativeHWNDHost");
        if !is_win11_xaml && !is_win11_popup && !is_win10_host {
            return false;
        }
        if is_win11_popup && !recent_hw_event {
            return false;
        }
        // Native Volume/Brightness OSD windows have an empty title (or "PopupHost" on Xaml_WindowedPopupClass).
        let tlen = GetWindowTextLengthW(hwnd);
        if is_win11_popup {
            if tlen > 0 {
                let mut tbuf = [0u16; 32];
                let tn = GetWindowTextW(hwnd, &mut tbuf);
                if tn <= 0 || !utf16_slice_eq_ascii(&tbuf[..tn as usize], b"PopupHost") {
                    return false;
                }
            }
        } else if tlen != 0 {
            return false;
        }
        if is_win10_host {
            let child = FindWindowExW(hwnd, HWND::default(), w!("DirectUIHWND"), PCWSTR::null())
                .unwrap_or_default();
            if child.is_invalid() {
                return false;
            }
        }
        let mut rc = RECT::default();
        if GetWindowRect(hwnd, &mut rc).is_ok() {
            // Fast short-circuit: already hidden AND already moved off-screen -> break any
            // `EVENT_OBJECT_LOCATIONCHANGE` feedback loop before calling `OpenProcess`!
            if !IsWindowVisible(hwnd).as_bool() && rc.left <= -10000 && rc.top <= -10000 {
                return false;
            }
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;
            let dpi = GetDpiForWindow(hwnd);
            let scale = if dpi > 0 {
                (dpi as f32 / 96.0).max(1.0)
            } else {
                1.0
            };
            if is_win11_popup {
                let w_dip = (w as f32 / scale).round() as i32;
                let h_dip = (h as f32 / scale).round() as i32;
                if !(150..=360).contains(&w_dip) || !(36..=110).contains(&h_dip) {
                    return false;
                }
                let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if !GetMonitorInfoW(hmon, &mut mi).as_bool()
                    || !is_bottom_center_hardware_osd_rect(rc, mi.rcMonitor, scale)
                {
                    return false;
                }
            } else if is_win11_xaml || w != 0 || h != 0 {
                let w_dip = (w as f32 / scale).round() as i32;
                let h_dip = (h as f32 / scale).round() as i32;
                if !is_volume_osd_dip_bounds(is_win11_xaml, w_dip, h_dip) {
                    return false;
                }
            }
        } else if is_win11_xaml || is_win11_popup {
            return false;
        }
        matches!(
            window_exe_name(hwnd).as_deref(),
            Some("explorer.exe" | "shellhost.exe" | "shellexperiencehost.exe")
        )
    }
}

fn should_suppress_hardware_osd_now() -> (bool, bool) {
    let vol_on = INTERCEPT_VOLUME_OSD_ACTIVE.load(Ordering::Relaxed);
    let bright_on = INTERCEPT_BRIGHTNESS_OSD_ACTIVE.load(Ordering::Relaxed);
    if !vol_on && !bright_on {
        return (false, false);
    }
    let recent_vol = vol_on && is_recent_ms(&LAST_VOLUME_EVENT_MS, 650);
    let recent_bright = bright_on && is_recent_ms(&LAST_BRIGHTNESS_EVENT_MS, 650);
    let recent_hw = recent_vol || recent_bright;
    // When both Volume & Brightness suppression are enabled, suppress unconditionally (0ms race).
    // When only one is enabled, suppress only within 650ms of the enabled hardware event.
    let allow = (vol_on && bright_on) || recent_hw;
    (allow, recent_hw)
}

/// Per-HWND cooldown timestamp so a re-showing XAML Island can never create a WinEvent ping-pong loop.
static HW_OSD_HIDE_TIMES: OnceLock<Mutex<HashMap<isize, Instant>>> = OnceLock::new();

fn hw_osd_hide_map() -> &'static Mutex<HashMap<isize, Instant>> {
    HW_OSD_HIDE_TIMES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Hides a matched Windows 10/11 Hardware OSD window using ONLY asynchronous `ShowWindowAsync(SW_HIDE)`.
/// Never calls synchronous cross-process `SetWindowRgn`/`DwmSetWindowAttribute` and never mutates
/// window coordinates via `SetWindowPos` (which triggers XAML Island `WM_WINDOWPOSCHANGED` snap-back
/// ping-pong loops on Windows 11). Rate-limited per HWND so WinEvent bursts cannot stall the UI thread.
unsafe fn suppress_volume_osd_hwnd_visual(hwnd: HWND) -> bool {
    if !IsWindowVisible(hwnd).as_bool() {
        return false;
    }
    let key = hwnd.0 as isize;
    let allowed = hw_osd_hide_map()
        .try_lock()
        .map(|mut map| {
            let now = Instant::now();
            if map
                .get(&key)
                .is_some_and(|t| now.duration_since(*t) < Duration::from_millis(40))
            {
                return false;
            }
            if map.len() > 32 {
                map.retain(|_, t| now.duration_since(*t) < Duration::from_secs(5));
            }
            map.insert(key, now);
            true
        })
        .unwrap_or(false);
    if !allowed {
        return false;
    }
    let _ = ShowWindowAsync(hwnd, SW_HIDE);
    true
}

/// Immediately suppresses a matched Windows 10/11 native Volume/Brightness Hardware OSD window.
/// Returns `true` if `hwnd` matched and was actively hidden/moved.
pub fn try_intercept_native_hardware_osd_hwnd(hwnd: HWND) -> bool {
    let (allow, recent_hw) = should_suppress_hardware_osd_now();
    if !allow {
        return false;
    }
    if !is_native_hardware_osd_window(hwnd, recent_hw) {
        return false;
    }
    unsafe { suppress_volume_osd_hwnd_visual(hwnd) }
}

/// Hides any currently visible native Windows 10/11 Volume/Brightness Hardware OSD window.
pub fn hide_active_native_hardware_osd_windows() {
    let (allow, recent_hw) = should_suppress_hardware_osd_now();
    if !allow {
        return;
    }
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let recent = lparam.0 != 0;
        if IsWindowVisible(hwnd).as_bool() && is_native_hardware_osd_window(hwnd, recent) {
            let _ = suppress_volume_osd_hwnd_visual(hwnd);
        }
        BOOL(1)
    }
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(if recent_hw { 1 } else { 0 }));
    }
}

/// Hides and clips any currently visible native Windows toast popup window asynchronously.
pub fn hide_active_native_toast_windows() {
    unsafe extern "system" fn cb(hwnd: HWND, _lparam: LPARAM) -> BOOL {
        if IsWindowVisible(hwnd).as_bool() && is_native_toast_popup_window(hwnd) {
            suppress_toast_hwnd_visual(hwnd, true);
        }
        BOOL(1)
    }
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(0));
    }
}

/// Called from `SetWinEventHook` (`CREATE`, `SHOW`, `LOCATIONCHANGE`, `NAMECHANGE`, `UNCLOAKED`)
/// in <1ms whenever a top-level shell window appears, uncloaks, renames, or slides into view.
/// When hiding native toasts is enabled:
/// - If WinRT `UserNotificationListener` or `wpndatabase.db` is active: clips, shifts off-screen,
///   and hides the native toast popup immediately on every show/uncloak/animation frame (0 flash).
/// - If falling back to UIA toast capture: clips to 0×0 & shifts off-screen immediately so 0 pixels
///   are visible, reads text via UIA on `notif-svc`, invokes Dismiss, and keeps it hidden off-screen.
pub fn try_intercept_native_toast_hwnd(hwnd: HWND, ctrl: &NotificationController) {
    if !ctrl.enabled_flag.load(Ordering::Relaxed) || !ctrl.hide_native_flag.load(Ordering::Relaxed)
    {
        return;
    }
    if !is_native_toast_popup_window(hwnd) {
        return;
    }
    let has_direct_feed = ctrl.winrt_allowed_flag.load(Ordering::Relaxed)
        || ctrl.wpndb_active_flag.load(Ordering::Relaxed);
    if has_direct_feed {
        unsafe {
            suppress_toast_hwnd_visual(hwnd, true);
        }
        return;
    }
    unsafe {
        suppress_toast_hwnd_visual(hwnd, false);
    }
    let key = hwnd.0 as isize;
    let should_dispatch = toast_uia_dispatch_map()
        .lock()
        .map(|mut map| {
            let now = Instant::now();
            let recent = map
                .get(&key)
                .is_some_and(|t| now.duration_since(*t) < Duration::from_millis(250));
            if !recent {
                map.insert(key, now);
                true
            } else {
                false
            }
        })
        .unwrap_or(true);
    if should_dispatch {
        let _ = ctrl.wake_tx.send(NotifWake::ToastWindow { hwnd: key });
    }
}

fn push_banner_and_notify(
    pending: &Arc<Mutex<VecDeque<NotifBanner>>>,
    hwnd_raw: isize,
    msg_id: u32,
    banner: NotifBanner,
) {
    if let Ok(mut q) = pending.lock() {
        if q.len() >= 32 {
            q.pop_front();
        }
        q.push_back(banner);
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

fn is_toast_chrome_text(s: &str) -> bool {
    let lower = s.trim().to_lowercase();
    matches!(
        lower.as_str(),
        "" | "close"
            | "dismiss"
            | "settings"
            | "more options"
            | "notification settings"
            | "đóng"
            | "bỏ qua"
            | "cài đặt"
            | "tùy chọn khác"
            | "关闭"
            | "忽略"
            | "设置"
    )
}

fn extract_toast_window_banner(
    hwnd_raw: isize,
    uia_scanner: &mut Option<UiaTabScanner>,
    next_banner_id: &AtomicU64,
) -> Option<(u64, NotifBanner)> {
    let hwnd = HWND(hwnd_raw as *mut _);
    unsafe {
        if !IsWindow(hwnd).as_bool() {
            return None;
        }
    }
    if uia_scanner.is_none() {
        *uia_scanner = UiaTabScanner::new();
    }
    let scanner = uia_scanner.as_ref()?;
    let cond = unsafe {
        scanner
            .uia
            .CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_TextControlTypeId.0),
            )
            .ok()?
    };

    let mut lines: Vec<String> = Vec::new();
    let mut root_el: Option<IUIAutomationElement> = None;
    for attempt in 0..2 {
        lines.clear();
        if let Ok(root) = unsafe { scanner.uia.ElementFromHandle(hwnd) } {
            if let Ok(arr) = unsafe { root.FindAll(TreeScope_Descendants, &cond) } {
                let len = unsafe { arr.Length().unwrap_or(0) }.min(16);
                for i in 0..len {
                    if let Ok(el) = unsafe { arr.GetElement(i) } {
                        if let Ok(name) = unsafe { el.CurrentName() } {
                            let clean = sanitize_notif_text(&name.to_string(), 200);
                            if !clean.is_empty()
                                && !is_toast_chrome_text(&clean)
                                && !lines.iter().any(|p| p == &clean)
                            {
                                lines.push(clean);
                            }
                        }
                    }
                }
            }
            root_el = Some(root);
        }
        if !lines.is_empty() || attempt == 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }

    // Safely invoke the native toast's Dismiss/Close button (by AutomationId only) so Windows ends
    // its 5-second toast animation/queue timer immediately instead of re-showing or delaying the next toast.
    if let Some(root) = root_el {
        try_dismiss_toast_via_uia(&scanner.uia, &root);
    }

    if lines.is_empty() {
        return None;
    }

    let (raw_app, title, body) = if lines.len() >= 3 {
        (
            lines[0].clone(),
            lines[1].clone(),
            sanitize_notif_text(&lines[2..].join(" · "), 240),
        )
    } else if lines.len() == 2 {
        (lines[0].clone(), lines[0].clone(), lines[1].clone())
    } else {
        ("Notification".to_string(), lines[0].clone(), String::new())
    };

    if contains_ascii_ci(&raw_app, "rustamic") || contains_ascii_ci(&raw_app, "dynamic rust") {
        return None;
    }

    let content_hash = hash_text(&raw_app, &title, &body);
    let (accent_hex, badge_text, brand_override) = classify_brand(&raw_app, &title, &body);
    let display_app = brand_override
        .map(|s| s.to_string())
        .unwrap_or_else(|| raw_app.clone());
    let hint = brand_override.unwrap_or(raw_app.as_str()).to_string();
    let id = next_banner_id.fetch_add(1, Ordering::Relaxed).max(1);

    Some((
        content_hash,
        NotifBanner {
            id,
            app_name: display_app,
            title,
            body,
            accent_hex,
            badge_text,
            target_hwnd: 0,
            app_match_hint: hint,
            unread_count: 0,
            silent: false,
            winrt_id: None,
        },
    ))
}

fn try_dismiss_toast_via_uia(uia: &IUIAutomation, root: &IUIAutomationElement) {
    unsafe {
        let Ok(btn_cond) = uia.CreatePropertyCondition(
            UIA_ControlTypePropertyId,
            &VARIANT::from(UIA_ButtonControlTypeId.0),
        ) else {
            return;
        };
        let Ok(arr) = root.FindAll(TreeScope_Descendants, &btn_cond) else {
            return;
        };
        let len = arr.Length().unwrap_or(0).min(12);
        for i in 0..len {
            let Ok(el) = arr.GetElement(i) else { continue };
            let auto_id = el
                .CurrentAutomationId()
                .ok()
                .map(|s| s.to_string().to_ascii_lowercase())
                .unwrap_or_default();
            if matches!(
                auto_id.as_str(),
                "dismissbutton" | "closebutton" | "toastdismissbutton"
            ) {
                if let Ok(pat) = el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
                    let _ = pat.Invoke();
                }
                return;
            }
        }
    }
}

fn extract_winrt_user_notification(
    n: &UserNotification,
    toast_binding: Option<&windows::core::HSTRING>,
    next_banner_id: &AtomicU64,
    silent: bool,
) -> Option<(u32, ToastSig, NotifBanner)> {
    let id = n.Id().ok()?;
    let creation_ticks = n.CreationTime().map(|t| t.UniversalTime).unwrap_or(0);
    let raw_app = n
        .AppInfo()
        .ok()
        .and_then(|a| a.DisplayInfo().ok())
        .and_then(|d| d.DisplayName().ok())
        .map(|s| s.to_string())
        .unwrap_or_else(|| "Notification".to_string());

    let mut lines: Vec<String> = Vec::new();
    if let Ok(notif) = n.Notification() {
        if let Ok(vis) = notif.Visual() {
            if let Some(binding_name) = toast_binding {
                if let Ok(binding) = vis.GetBinding(binding_name) {
                    if let Ok(texts) = binding.GetTextElements() {
                        let tcount = texts.Size().unwrap_or(0);
                        for j in 0..tcount {
                            if let Ok(el) = texts.GetAt(j) {
                                if let Ok(t) = el.Text() {
                                    let s = t.to_string();
                                    let tr = s.trim();
                                    if !tr.is_empty() {
                                        lines.push(tr.to_string());
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let title = sanitize_notif_text(lines.first().map(|s| s.as_str()).unwrap_or(&raw_app), 160);
    let body = if lines.len() > 1 {
        sanitize_notif_text(&lines[1..].join(" · "), 240)
    } else {
        String::new()
    };

    let sig = ToastSig {
        creation_ticks,
        content_hash: hash_text(&raw_app, &title, &body),
    };
    let (accent_hex, badge_text, brand_override) = classify_brand(&raw_app, &title, &body);
    let display_app = brand_override
        .map(|s| s.to_string())
        .unwrap_or_else(|| raw_app.clone());
    let hint = brand_override.unwrap_or(raw_app.as_str()).to_string();
    let banner_id = next_banner_id.fetch_add(1, Ordering::Relaxed).max(1);

    Some((
        id,
        sig,
        NotifBanner {
            id: banner_id,
            app_name: display_app,
            title,
            body,
            accent_hex,
            badge_text,
            target_hwnd: 0,
            app_match_hint: hint,
            unread_count: 0,
            silent,
            winrt_id: Some(id),
        },
    ))
}

#[allow(clippy::too_many_arguments)]
fn poll_winrt_toasts(
    listener: &UserNotificationListener,
    seen_toasts: &Arc<Mutex<HashMap<u32, ToastSig>>>,
    winrt_seeded: &mut bool,
    next_banner_id: &AtomicU64,
    hide_native: bool,
) -> Vec<NotifBanner> {
    let Ok(op) = listener.GetNotificationsAsync(NotificationKinds::Toast) else {
        return Vec::new();
    };
    let Ok(list) = op.get() else {
        return Vec::new();
    };
    let count = list.Size().unwrap_or(0);
    let mut live_ids = HashSet::with_capacity(count as usize);
    let toast_binding = KnownNotificationBindings::ToastGeneric().ok();

    let mut fresh: Vec<(i64, u32, NotifBanner)> = Vec::new();
    let mut seeded_items: Vec<(i64, NotifBanner)> = Vec::new();

    for i in 0..count {
        let Ok(n) = list.GetAt(i) else { continue };
        let Ok(id) = n.Id() else { continue };
        live_ids.insert(id);

        let creation_ticks = n.CreationTime().map(|t| t.UniversalTime).unwrap_or(0);
        if *winrt_seeded {
            if let Ok(seen) = seen_toasts.lock() {
                if seen
                    .get(&id)
                    .is_some_and(|prev| prev.creation_ticks == creation_ticks)
                {
                    continue;
                }
            }
        }

        let Some((nid, sig, banner)) =
            extract_winrt_user_notification(&n, toast_binding.as_ref(), next_banner_id, !*winrt_seeded)
        else {
            continue;
        };

        if !*winrt_seeded {
            if let Ok(mut seen) = seen_toasts.lock() {
                seen.insert(nid, sig);
            }
            seeded_items.push((creation_ticks, banner));
            continue;
        }

        let is_new_or_updated = if let Ok(mut seen) = seen_toasts.lock() {
            let changed = seen.get(&nid).map(|prev| *prev != sig).unwrap_or(true);
            seen.insert(nid, sig);
            changed
        } else {
            true
        };

        if is_new_or_updated {
            if hide_native {
                let _ = listener.RemoveNotification(nid);
            }
            fresh.push((creation_ticks, nid, banner));
        }
    }

    if let Ok(mut seen) = seen_toasts.lock() {
        seen.retain(|id, _| live_ids.contains(id));
    }

    if !*winrt_seeded {
        *winrt_seeded = true;
        // Seed up to 10 most recent existing Action Center notifications quietly into History!
        seeded_items.sort_by_key(|(ticks, _)| *ticks);
        let skip = seeded_items.len().saturating_sub(10);
        return seeded_items.into_iter().skip(skip).map(|(_, b)| b).collect();
    }

    if !fresh.is_empty() && hide_native {
        hide_active_native_toast_windows();
    }
    fresh.sort_by_key(|(ticks, _, _)| *ticks);
    fresh.into_iter().map(|(_, _, b)| b).collect()
}

pub fn start_notification_service(
    hwnd_raw: isize,
    msg_id: u32,
    initially_enabled: bool,
    initially_hide_native: bool,
) -> NotificationController {
    let pending: Arc<Mutex<VecDeque<NotifBanner>>> = Arc::new(Mutex::new(VecDeque::new()));
    let enabled_flag = Arc::new(AtomicBool::new(initially_enabled));
    let hide_native_flag = Arc::new(AtomicBool::new(initially_hide_native));
    let winrt_allowed_flag = Arc::new(AtomicBool::new(false));
    let wpndb_active_flag = Arc::new(AtomicBool::new(false));
    let (wake_tx, wake_rx) = mpsc::channel::<NotifWake>();

    sync_native_intercept_active(initially_enabled, initially_hide_native);

    let pending_ref = pending.clone();
    let enabled_ref = enabled_flag.clone();
    let hide_native_ref = hide_native_flag.clone();
    let winrt_allowed_ref = winrt_allowed_flag.clone();
    let wpndb_active_ref = wpndb_active_flag.clone();
    let event_tx = wake_tx.clone();

    let _ = std::thread::Builder::new()
        .name("notif-svc".to_string())
        .stack_size(256 * 1024)
        .spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }

            let mut uia_scanner: Option<UiaTabScanner> = None;
            let mut uia_attempted = false;
            let mut browser_wins: Vec<HWND> = Vec::with_capacity(4);
            let mut browser_hwnd_cache: HashMap<isize, bool> = HashMap::with_capacity(16);

            let mut winrt_listener: Option<UserNotificationListener> = None;
            let mut winrt_allowed = false;
            let mut winrt_event_attached = false;
            let mut winrt_seeded = false;
            let mut toast_dirty = true;
            let seen_toasts: Arc<Mutex<HashMap<u32, ToastSig>>> =
                Arc::new(Mutex::new(HashMap::new()));
            let mut last_access_check = Instant::now() - Duration::from_secs(30);

            // Unpacked fallback stream: Windows Push Notification SQLite DB (`wpndatabase.db`)
            let mut wpndb_active = false;
            let mut wpndb_seeded = false;
            let mut wpndb_seed_cutoff: i64 = 0;
            let mut wpndb_dirty = true;
            let mut wpndb_watcher_started = false;
            let mut seen_wpndb: HashMap<i64, ToastSig> = HashMap::new();

            // Browser tab unread state: (hwnd, brand) -> (last_count, last_clean_title)
            let mut tab_states: HashMap<(isize, &'static str), (u32, String)> = HashMap::new();
            let mut tabs_seeded = false;
            let mut last_uia_scan = Instant::now() - Duration::from_secs(10);
            let next_banner_id = Arc::new(AtomicU64::new(1));
            let mut last_uia_toast_hash: Option<(u64, Instant)> = None;

            if let Ok(listener) = UserNotificationListener::Current() {
                if let Ok(op) = listener.RequestAccessAsync() {
                    if let Ok(status) = op.get() {
                        if status == UserNotificationListenerAccessStatus::Allowed {
                            winrt_allowed = true;
                            winrt_allowed_ref.store(true, Ordering::Relaxed);
                        }
                    }
                }
                let tx_cb = event_tx.clone();
                let pending_cb = pending_ref.clone();
                let enabled_cb = enabled_ref.clone();
                let hide_native_cb = hide_native_ref.clone();
                let seen_cb = seen_toasts.clone();
                let id_cb = next_banner_id.clone();
                let handler = TypedEventHandler::<
                    UserNotificationListener,
                    UserNotificationChangedEventArgs,
                >::new(move |sender, args| {
                    if !enabled_cb.load(Ordering::Relaxed) {
                        return Ok(());
                    }
                    let Some(args) = args.as_ref() else {
                        let _ = tx_cb.send(NotifWake::ToastChanged);
                        return Ok(());
                    };
                    if args.ChangeKind().ok() != Some(UserNotificationChangedKind::Added) {
                        // Ignore Removed events (prevents loops when we call RemoveNotification!)
                        return Ok(());
                    }
                    let hide_native = hide_native_cb.load(Ordering::Relaxed);
                    if let (Some(l), Ok(nid)) = (sender.as_ref(), args.UserNotificationId()) {
                        if let Ok(n) = l.GetNotification(nid) {
                            let binding = KnownNotificationBindings::ToastGeneric().ok();
                            if let Some((uid, sig, banner)) =
                                extract_winrt_user_notification(&n, binding.as_ref(), &id_cb, false)
                            {
                                let is_new = if let Ok(mut seen) = seen_cb.lock() {
                                    let changed =
                                        seen.get(&uid).map(|prev| *prev != sig).unwrap_or(true);
                                    seen.insert(uid, sig);
                                    changed
                                } else {
                                    true
                                };
                                if hide_native {
                                    let _ = l.RemoveNotification(uid);
                                    hide_active_native_toast_windows();
                                }
                                if is_new {
                                    push_banner_and_notify(&pending_cb, hwnd_raw, msg_id, banner);
                                }
                                return Ok(());
                            }
                        }
                    }
                    let _ = tx_cb.send(NotifWake::ToastChanged);
                    Ok(())
                });
                if listener.NotificationChanged(&handler).is_ok() {
                    winrt_event_attached = true;
                }
                winrt_listener = Some(listener);
            }

            loop {
                if !enabled_ref.load(Ordering::Relaxed) {
                    // Immediately restore Windows Quiet Hours & any suppressed native toast windows.
                    sync_native_intercept_active(false, false);
                    sync_quiet_hours_suppression(false);
                    // Scrub any cached notification metadata & UIA handles from RAM immediately when disabled
                    let has_seen = seen_toasts.lock().map(|g| !g.is_empty()).unwrap_or(false);
                    if has_seen
                        || !seen_wpndb.is_empty()
                        || !tab_states.is_empty()
                        || uia_scanner.is_some()
                    {
                        if let Ok(mut g) = seen_toasts.lock() {
                            g.clear();
                        }
                        seen_wpndb.clear();
                        tab_states.clear();
                        uia_scanner = None;
                        uia_attempted = false;
                        winrt_seeded = false;
                        wpndb_seeded = false;
                        tabs_seeded = false;
                        if let Ok(mut g) = pending_ref.lock() {
                            g.clear();
                        }
                    }
                    // Block completely in kernel (0.00% CPU, 0 wakeups!) until re-enabled
                    if wake_rx.recv().is_err() {
                        break;
                    }
                    while wake_rx.try_recv().is_ok() {}
                    toast_dirty = true;
                    wpndb_dirty = true;
                    continue;
                }

                if !winrt_allowed && last_access_check.elapsed() >= Duration::from_secs(15) {
                    last_access_check = Instant::now();
                    if let Some(ref listener) = winrt_listener {
                        if listener.GetAccessStatus().ok()
                            == Some(UserNotificationListenerAccessStatus::Allowed)
                        {
                            winrt_allowed = true;
                            winrt_allowed_ref.store(true, Ordering::Relaxed);
                            winrt_seeded = false;
                            toast_dirty = true;
                            if let Ok(mut g) = seen_toasts.lock() {
                                g.clear();
                            }
                        }
                    }
                }

                let mut fresh_banners: Vec<NotifBanner> = Vec::new();
                let hide_native = hide_native_ref.load(Ordering::Relaxed);
                sync_native_intercept_active(true, hide_native);

                // 1. Event-driven WinRT Windows Action Center Toasts (0 polling when NotificationChanged is attached!)
                if winrt_allowed && (toast_dirty || !winrt_event_attached) {
                    toast_dirty = false;
                    if let Some(ref listener) = winrt_listener {
                        fresh_banners = poll_winrt_toasts(
                            listener,
                            &seen_toasts,
                            &mut winrt_seeded,
                            &next_banner_id,
                            hide_native,
                        );
                    }
                } else if !winrt_allowed && (wpndb_dirty || !wpndb_seeded) {
                    // 1b. Unpacked Windows Push Notification SQLite DB (`wpndatabase.db`, READ-ONLY)
                    wpndb_dirty = false;
                    if let Some(db_banners) = poll_wpndb_toasts(
                        &mut seen_wpndb,
                        &mut wpndb_seeded,
                        &mut wpndb_seed_cutoff,
                        &next_banner_id,
                    ) {
                        if !wpndb_active {
                            wpndb_active = true;
                            wpndb_active_ref.store(true, Ordering::Relaxed);
                        }
                        if !wpndb_watcher_started {
                            wpndb_watcher_started = true;
                            spawn_wpndb_watcher(
                                enabled_ref.clone(),
                                winrt_allowed_ref.clone(),
                                event_tx.clone(),
                            );
                        }
                        if hide_native && !db_banners.is_empty() {
                            hide_active_native_toast_windows();
                        }
                        fresh_banners = db_banners;
                    }
                }

                // Engage OS-level Quiet Hours / Do Not Disturb ONLY when we have a direct OS toast
                // feed (WinRT or wpndatabase.db) that continues delivering notifications under DND!
                sync_quiet_hours_suppression(hide_native && (winrt_allowed || wpndb_active));

                // 2. Background & Active Browser Tab Watcher using cached TabStrip + FindAllBuildCache
                // (ZERO web DOM traversal, ZERO Electron UIA traffic, adaptive backoff when idle!)
                collect_browser_windows(&mut browser_wins, &mut browser_hwnd_cache);
                let uia_interval = Duration::from_secs(8);

                if !tabs_seeded || last_uia_scan.elapsed() >= uia_interval {
                    last_uia_scan = Instant::now();
                    if !browser_wins.is_empty() && !uia_attempted {
                        uia_attempted = true;
                        uia_scanner = UiaTabScanner::new();
                    }
                    let active_tabs =
                        scan_all_social_tabs(&browser_wins, &mut uia_scanner, !browser_wins.is_empty());
                    let mut live_keys = HashSet::with_capacity(active_tabs.len());
                    for (tab_hwnd, brand, count, clean_tab) in active_tabs {
                        let key = (tab_hwnd, brand);
                        live_keys.insert(key);
                        let prev = tab_states.get(&key).cloned();
                        tab_states.insert(key, (count, clean_tab.clone()));

                        if tabs_seeded && fresh_banners.is_empty() {
                            let triggered = match prev {
                                None => true,
                                Some((prev_count, prev_title)) => {
                                    count > prev_count
                                        || (clean_tab != prev_title
                                            && !is_generic_brand_title(brand, &clean_tab))
                                }
                            };
                            if triggered {
                                let (accent_hex, badge_text, _) =
                                    classify_brand(brand, &clean_tab, "");
                                let bid = next_banner_id.fetch_add(1, Ordering::Relaxed).max(1);
                                fresh_banners.push(NotifBanner {
                                    id: bid,
                                    app_name: brand.to_string(),
                                    title: clean_tab,
                                    body: String::new(),
                                    accent_hex,
                                    badge_text,
                                    target_hwnd: tab_hwnd,
                                    app_match_hint: brand.to_string(),
                                    unread_count: count,
                                    silent: false,
                                    winrt_id: None,
                                });
                            }
                        }
                    }
                    tab_states.retain(|k, _| live_keys.contains(k));
                    tabs_seeded = true;
                }

                for banner in fresh_banners {
                    push_banner_and_notify(&pending_ref, hwnd_raw, msg_id, banner);
                }

                // Sleep cleanly until either a WinRT Toast event arrives instantly OR the next UIA tab tick
                let next_wait = if !winrt_event_attached && winrt_allowed {
                    Duration::from_millis(800)
                } else {
                    uia_interval
                        .saturating_sub(last_uia_scan.elapsed())
                        .max(Duration::from_millis(200))
                };

                let mut handle_wake = |ev: NotifWake| match ev {
                    NotifWake::ToastChanged => {
                        toast_dirty = true;
                    }
                    NotifWake::WpnDbChanged => {
                        wpndb_dirty = true;
                    }
                    NotifWake::ToastWindow { hwnd } => {
                        let extracted =
                            extract_toast_window_banner(hwnd, &mut uia_scanner, &next_banner_id);
                        if hide_native_ref.load(Ordering::Relaxed) {
                            unsafe {
                                let h = HWND(hwnd as *mut _);
                                if IsWindow(h).as_bool() {
                                    suppress_toast_hwnd_visual(h, true);
                                }
                            }
                        }
                        if let Some((hval, banner)) = extracted {
                            let dup = last_uia_toast_hash
                                .is_some_and(|(ph, t)| ph == hval && t.elapsed() < Duration::from_secs(2));
                            if !dup {
                                last_uia_toast_hash = Some((hval, Instant::now()));
                                push_banner_and_notify(&pending_ref, hwnd_raw, msg_id, banner);
                            }
                        }
                    }
                    NotifWake::ConfigChanged => {
                        let en = enabled_ref.load(Ordering::Relaxed);
                        let hn = hide_native_ref.load(Ordering::Relaxed);
                        sync_native_intercept_active(en, hn);
                        sync_quiet_hours_suppression(en && hn && (winrt_allowed || wpndb_active));
                        if en && !winrt_allowed {
                            wpndb_dirty = true;
                        }
                    }
                    NotifWake::ClearAll => {
                        if let Ok(mut q) = pending_ref.lock() {
                            q.clear();
                        }
                        if winrt_allowed {
                            if let Some(ref listener) = winrt_listener {
                                if listener.ClearNotifications().is_ok() {
                                    if let Ok(mut seen) = seen_toasts.lock() {
                                        seen.clear();
                                    }
                                }
                            }
                        }
                    }
                    NotifWake::RemoveWinRt(uid) => {
                        if winrt_allowed {
                            if let Some(ref listener) = winrt_listener {
                                if listener.RemoveNotification(uid).is_ok() {
                                    if let Ok(mut seen) = seen_toasts.lock() {
                                        seen.remove(&uid);
                                    }
                                }
                            }
                        }
                    }
                };

                match wake_rx.recv_timeout(next_wait) {
                    Ok(ev) => {
                        handle_wake(ev);
                        while let Ok(more) = wake_rx.try_recv() {
                            handle_wake(more);
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }

            // Clean restore on thread exit (channel dropped)
            sync_native_intercept_active(false, false);
            sync_quiet_hours_suppression(false);
            unsafe {
                CoUninitialize();
            }
        });

    NotificationController {
        pending,
        enabled_flag,
        hide_native_flag,
        winrt_allowed_flag,
        wpndb_active_flag,
        wake_tx,
    }
}

/// Timeline snapshot read from the Windows Apple Music app (`AppleMusic.exe` WinUI 3) via
/// native Win32 UI Automation (`CurrentTime`, `Duration`, and `LCDScrubber` / `Scrubber`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AppleMusicTimeline {
    pub position_secs: f64,
    pub duration_secs: f64,
    pub progress_ratio: Option<f64>,
}

fn parse_clock_secs(raw: &str) -> Option<f64> {
    let trimmed = raw
        .trim()
        .trim_start_matches(['-', '\u{2212}', '+'])
        .trim();
    if trimmed.is_empty() {
        return None;
    }
    let parts: Vec<&str> = trimmed.split(':').collect();
    match parts.as_slice() {
        [m, s] => {
            let mins: u64 = m.trim().parse().ok()?;
            let secs: u64 = s.trim().parse().ok()?;
            if secs >= 60 {
                return None;
            }
            Some((mins * 60 + secs) as f64)
        }
        [h, m, s] => {
            let hrs: u64 = h.trim().parse().ok()?;
            let mins: u64 = m.trim().parse().ok()?;
            let secs: u64 = s.trim().parse().ok()?;
            if mins >= 60 || secs >= 60 {
                return None;
            }
            Some((hrs * 3600 + mins * 60 + secs) as f64)
        }
        _ => None,
    }
}

fn combine_current_and_duration(
    current_raw: Option<&str>,
    dur_raw: Option<&str>,
) -> Option<(f64, f64)> {
    let cur = parse_clock_secs(current_raw?)?;
    let total = if let Some(raw_d) = dur_raw {
        let t = raw_d.trim();
        if let Some(d_val) = parse_clock_secs(t) {
            if t.starts_with('-') || t.starts_with('\u{2212}') {
                // Apple Music's `Duration` label displays remaining time with a leading minus sign.
                cur + d_val
            } else if d_val >= cur {
                d_val
            } else {
                cur + d_val
            }
        } else {
            0.0
        }
    } else {
        0.0
    };
    Some((cur, total))
}

#[derive(Debug, Clone, Copy, Default)]
pub struct AppleMusicControlsState {
    pub shuffle: Option<bool>,
    pub repeat_mode: Option<u8>,
}

#[derive(Default)]
struct AppleMusicUiaReader {
    uia: Option<IUIAutomation>,
    cached_hwnd: isize,
    current_time_el: Option<IUIAutomationElement>,
    duration_el: Option<IUIAutomationElement>,
    scrubber_el: Option<IUIAutomationElement>,
    shuffle_el: Option<IUIAutomationElement>,
    repeat_el: Option<IUIAutomationElement>,
    last_discover_at: Option<Instant>,
}

impl AppleMusicUiaReader {
    fn clear_elements(&mut self) {
        self.cached_hwnd = 0;
        self.current_time_el = None;
        self.duration_el = None;
        self.scrubber_el = None;
        self.shuffle_el = None;
        self.repeat_el = None;
    }

    fn ensure_uia(&mut self) -> Option<&IUIAutomation> {
        if self.uia.is_none() {
            let uia: Option<IUIAutomation> = unsafe {
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
                    .or_else(|_| CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER))
                    .ok()
            };
            if let Some(ref u) = uia {
                if let Ok(u2) = u.cast::<IUIAutomation2>() {
                    unsafe {
                        let _ = u2.SetConnectionTimeout(250);
                        let _ = u2.SetTransactionTimeout(400);
                    }
                }
            }
            self.uia = uia;
        }
        self.uia.as_ref()
    }

    fn find_apple_music_window() -> Option<(HWND, bool)> {
        struct SearchCtx {
            best: Option<(HWND, bool)>,
        }
        unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let ctx = &mut *(lparam.0 as *mut SearchCtx);
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                return BOOL(1);
            }
            let Some(stem) = window_exe_name(hwnd) else {
                return BOOL(1);
            };
            if stem.trim_end_matches(".exe") != "applemusic" {
                return BOOL(1);
            }
            let len = GetWindowTextLengthW(hwnd);
            let title = if len > 0 && len < 256 {
                let mut buf = vec![0u16; (len + 1) as usize];
                let n = GetWindowTextW(hwnd, &mut buf) as usize;
                String::from_utf16_lossy(&buf[..n])
            } else {
                String::new()
            };
            let is_mini = title.replace(' ', "").eq_ignore_ascii_case("miniplayer");
            if is_mini {
                ctx.best = Some((hwnd, true));
                return BOOL(0);
            }
            if ctx.best.is_none() {
                ctx.best = Some((hwnd, false));
            }
            BOOL(1)
        }

        let mut ctx = SearchCtx { best: None };
        unsafe {
            let _ = EnumWindows(Some(enum_cb), LPARAM(&mut ctx as *mut SearchCtx as isize));
        }
        ctx.best
    }

    unsafe fn find_by_automation_id(
        uia: &IUIAutomation,
        scope_el: &IUIAutomationElement,
        id: &str,
    ) -> Option<IUIAutomationElement> {
        let cond = uia
            .CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(id))
            .ok()?;
        scope_el.FindFirst(TreeScope_Descendants, &cond).ok()
    }

    fn ensure_elements(&mut self) -> bool {
        let Some((hwnd, is_mini)) = Self::find_apple_music_window() else {
            self.clear_elements();
            return false;
        };
        let raw_hwnd = hwnd.0 as isize;
        let has_any = self.current_time_el.is_some() || self.scrubber_el.is_some();
        if self.cached_hwnd == raw_hwnd && has_any {
            return true;
        }
        if self.cached_hwnd == raw_hwnd
            && self
                .last_discover_at
                .is_some_and(|t| t.elapsed() < Duration::from_millis(2500))
        {
            return false;
        }
        self.clear_elements();
        self.cached_hwnd = raw_hwnd;
        self.last_discover_at = Some(Instant::now());

        let Some(uia) = self.ensure_uia().cloned() else {
            return false;
        };
        unsafe {
            let Ok(root) = uia.ElementFromHandle(hwnd) else {
                return false;
            };
            // Narrow main-window searches to TransportBar -> LCD so we only scan ~15 nodes.
            let transport_root = if is_mini {
                root.clone()
            } else {
                Self::find_by_automation_id(&uia, &root, "TransportBar").unwrap_or(root)
            };
            let lcd_container = if is_mini {
                transport_root.clone()
            } else {
                Self::find_by_automation_id(&uia, &transport_root, "LCD")
                    .unwrap_or_else(|| transport_root.clone())
            };

            self.current_time_el =
                Self::find_by_automation_id(&uia, &lcd_container, "CurrentTime");
            self.duration_el = Self::find_by_automation_id(&uia, &lcd_container, "Duration");
            self.scrubber_el = if is_mini {
                Self::find_by_automation_id(&uia, &lcd_container, "Scrubber")
                    .or_else(|| Self::find_by_automation_id(&uia, &lcd_container, "LCDScrubber"))
            } else {
                Self::find_by_automation_id(&uia, &lcd_container, "LCDScrubber")
                    .or_else(|| Self::find_by_automation_id(&uia, &lcd_container, "Scrubber"))
            };
            self.shuffle_el =
                Self::find_by_automation_id(&uia, &transport_root, "ShuffleButton");
            self.repeat_el = Self::find_by_automation_id(&uia, &transport_root, "RepeatButton");
        }
        self.current_time_el.is_some()
            || self.scrubber_el.is_some()
            || self.shuffle_el.is_some()
            || self.repeat_el.is_some()
    }

    fn read_timeline(&mut self) -> Option<AppleMusicTimeline> {
        if !self.ensure_elements() {
            return None;
        }
        let mut stale = false;
        let cur_text = self.current_time_el.as_ref().and_then(|el| unsafe {
            match el.CurrentName() {
                Ok(b) => Some(b.to_string()),
                Err(_) => {
                    stale = true;
                    None
                }
            }
        });
        let dur_text = self.duration_el.as_ref().and_then(|el| unsafe {
            match el.CurrentName() {
                Ok(b) => Some(b.to_string()),
                Err(_) => {
                    stale = true;
                    None
                }
            }
        });

        let mut sc_pos: Option<f64> = None;
        let mut sc_dur: Option<f64> = None;
        let mut sc_ratio: Option<f64> = None;
        if let Some(ref sc_el) = self.scrubber_el {
            unsafe {
                match sc_el
                    .GetCurrentPatternAs::<IUIAutomationRangeValuePattern>(UIA_RangeValuePatternId)
                {
                    Ok(pat) => {
                        if let (Ok(val), Ok(max)) = (pat.CurrentValue(), pat.CurrentMaximum()) {
                            if val.is_finite() && max.is_finite() && max > 0.0 {
                                if max >= 10.0 {
                                    sc_pos = Some(val.clamp(0.0, max));
                                    sc_dur = Some(max);
                                } else {
                                    sc_ratio = Some((val / max).clamp(0.0, 1.0));
                                }
                            }
                        }
                    }
                    Err(_) => stale = true,
                }
            }
        }

        if stale {
            self.clear_elements();
        }

        if let Some((cur, total)) =
            combine_current_and_duration(cur_text.as_deref(), dur_text.as_deref())
        {
            let duration_secs = if total > 0.0 {
                total
            } else {
                sc_dur.unwrap_or(0.0)
            };
            return Some(AppleMusicTimeline {
                position_secs: cur,
                duration_secs,
                progress_ratio: sc_ratio,
            });
        }

        if let Some(pos) = sc_pos {
            return Some(AppleMusicTimeline {
                position_secs: pos,
                duration_secs: sc_dur.unwrap_or(0.0),
                progress_ratio: sc_ratio,
            });
        }

        sc_ratio.map(|ratio| AppleMusicTimeline {
            position_secs: 0.0,
            duration_secs: 0.0,
            progress_ratio: Some(ratio),
        })
    }

    fn seek(&mut self, secs: f64, duration_hint: f64) -> bool {
        if !self.ensure_elements() {
            return false;
        }
        let Some(ref sc_el) = self.scrubber_el else {
            return false;
        };
        unsafe {
            let Ok(pat) = sc_el
                .GetCurrentPatternAs::<IUIAutomationRangeValuePattern>(UIA_RangeValuePatternId)
            else {
                self.clear_elements();
                return false;
            };
            let Ok(max) = pat.CurrentMaximum() else {
                return false;
            };
            if !max.is_finite() || max <= 0.0 {
                return false;
            }
            let target = if max >= 10.0 {
                secs.clamp(0.0, max)
            } else if duration_hint > 0.0 {
                (secs / duration_hint).clamp(0.0, 1.0) * max
            } else {
                return false;
            };
            pat.SetValue(target).is_ok()
        }
    }

    fn read_controls(&mut self) -> Option<AppleMusicControlsState> {
        if !self.ensure_elements() {
            return None;
        }
        let shuffle = self.shuffle_el.as_ref().and_then(|el| unsafe {
            el.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)
                .ok()
                .and_then(|p| p.CurrentToggleState().ok())
                .map(|st| st == ToggleState_On)
        });
        let repeat_mode = self.repeat_el.as_ref().and_then(|el| unsafe {
            let name = el
                .CurrentName()
                .ok()
                .map(|b| b.to_string().to_lowercase())
                .unwrap_or_default();
            if name.contains("one") || name.contains("một") || name.contains('1') {
                Some(2)
            } else if name.contains("all")
                || name.contains("tất cả")
                || name.contains("on")
                || name.contains("bật")
            {
                Some(1)
            } else if name.contains("off") || name.contains("tắt") || name.contains("none") {
                Some(0)
            } else {
                el.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)
                    .ok()
                    .and_then(|p| p.CurrentToggleState().ok())
                    .map(|st| if st == ToggleState_On { 1 } else { 0 })
            }
        });
        if shuffle.is_none() && repeat_mode.is_none() {
            None
        } else {
            Some(AppleMusicControlsState {
                shuffle,
                repeat_mode,
            })
        }
    }

    fn toggle_shuffle(&mut self) -> bool {
        if !self.ensure_elements() {
            return false;
        }
        let Some(ref el) = self.shuffle_el else {
            return false;
        };
        unsafe {
            if let Ok(pat) =
                el.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)
            {
                if pat.Toggle().is_ok() {
                    return true;
                }
            }
            if let Ok(pat) =
                el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
            {
                return pat.Invoke().is_ok();
            }
            false
        }
    }

    fn cycle_repeat(&mut self) -> bool {
        if !self.ensure_elements() {
            return false;
        }
        let Some(ref el) = self.repeat_el else {
            return false;
        };
        unsafe {
            if let Ok(pat) = el
                .GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(
                    UIA_LegacyIAccessiblePatternId,
                )
            {
                if pat.DoDefaultAction().is_ok() {
                    return true;
                }
            }
            if let Ok(pat) =
                el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
            {
                if pat.Invoke().is_ok() {
                    return true;
                }
            }
            if let Ok(pat) =
                el.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)
            {
                return pat.Toggle().is_ok();
            }
            false
        }
    }
}

thread_local! {
    static APPLE_MUSIC_UIA: std::cell::RefCell<AppleMusicUiaReader> =
        std::cell::RefCell::new(AppleMusicUiaReader::default());
}

/// Reads the live playback position & duration of the Windows Apple Music desktop app via cached
/// Win32 UI Automation elements (`<1 ms` after initial attach; returns `None` when minimized).
pub fn read_apple_music_uia_timeline() -> Option<AppleMusicTimeline> {
    APPLE_MUSIC_UIA.with(|cell| cell.borrow_mut().read_timeline())
}

/// Scrubs the Windows Apple Music desktop app's `LCDScrubber` / `Scrubber` via UI Automation when
/// WinRT SMTC `TryChangePlaybackPositionAsync` is ignored by Apple Music.
pub fn seek_apple_music_uia(secs: f64, duration_hint: f64) -> bool {
    APPLE_MUSIC_UIA.with(|cell| cell.borrow_mut().seek(secs, duration_hint))
}

/// Reads Apple Music Windows `ShuffleButton` and `RepeatButton` state via UI Automation.
pub fn read_apple_music_uia_controls() -> Option<AppleMusicControlsState> {
    APPLE_MUSIC_UIA.with(|cell| cell.borrow_mut().read_controls())
}

/// Toggles Apple Music Windows `ShuffleButton` in the background via UI Automation.
pub fn toggle_apple_music_shuffle_uia() -> bool {
    APPLE_MUSIC_UIA.with(|cell| cell.borrow_mut().toggle_shuffle())
}

/// Cycles Apple Music Windows `RepeatButton` (Off -> All -> One) in the background via UI Automation.
pub fn cycle_apple_music_repeat_uia() -> bool {
    APPLE_MUSIC_UIA.with(|cell| cell.borrow_mut().cycle_repeat())
}

fn read_hkcu_dword(subkey: PCWSTR, value_name: PCWSTR) -> Option<u32> {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey, 0, KEY_READ, &mut hkey).is_err() {
            return None;
        }
        let mut reg_type = REG_VALUE_TYPE::default();
        let mut val = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        let ok = RegQueryValueExW(
            hkey,
            value_name,
            None,
            Some(&mut reg_type),
            Some(&mut val as *mut u32 as *mut u8),
            Some(&mut size),
        )
        .is_ok()
            && reg_type == REG_DWORD;
        let _ = RegCloseKey(hkey);
        if ok {
            Some(val)
        } else {
            None
        }
    }
}

fn has_clock_time_pattern(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() < 4 {
        return false;
    }
    for i in 1..bytes.len().saturating_sub(2) {
        if bytes[i] == b':'
            && bytes[i - 1].is_ascii_digit()
            && bytes[i + 1].is_ascii_digit()
            && bytes[i + 2].is_ascii_digit()
        {
            return true;
        }
    }
    false
}

#[derive(Default)]
struct TaskbarUiaHits {
    seen_elements: usize,
    saw_quick_settings: bool,
    clock: bool,
    battery: bool,
    mic: bool,
    camera: bool,
    sys_stats: bool,
}

fn classify_taskbar_uia_element(auto_id_lower: &str, name_lower: &str, hits: &mut TaskbarUiaHits) {
    if auto_id_lower.contains("clock")
        || auto_id_lower.contains("datetime")
        || auto_id_lower.contains("trayclock")
        || has_clock_time_pattern(name_lower)
    {
        hits.clock = true;
    }

    if name_lower.contains("network")
        || name_lower.contains("internet")
        || name_lower.contains("wi-fi")
        || name_lower.contains("wifi")
        || name_lower.contains("speakers")
        || name_lower.contains("volume")
        || name_lower.contains("âm thanh")
        || name_lower.contains("loa")
        || name_lower.contains("mạng")
        || name_lower.contains("网络")
        || name_lower.contains("扬声器")
    {
        hits.saw_quick_settings = true;
    }

    let is_peripheral_bat = name_lower.contains("bluetooth")
        || name_lower.contains("mouse")
        || name_lower.contains("keyboard")
        || name_lower.contains("headset")
        || name_lower.contains("earbud")
        || name_lower.contains("chuột")
        || name_lower.contains("bàn phím")
        || name_lower.contains("tai nghe");
    if !is_peripheral_bat
        && (auto_id_lower.contains("battery")
            || auto_id_lower.contains("power")
            || name_lower.contains("battery")
            || name_lower.contains("trạng thái pin")
            || name_lower.contains("pin:")
            || name_lower.contains("% pin")
            || name_lower.contains("đang sạc")
            || name_lower.contains("charging")
            || name_lower.contains("电池")
            || name_lower.contains("电量"))
    {
        hits.battery = true;
    }

    if auto_id_lower.contains("microphone")
        || name_lower.contains("microphone")
        || name_lower.contains("micrô")
        || name_lower.contains("micro đang")
        || name_lower.contains("麦克风")
    {
        hits.mic = true;
    }

    if auto_id_lower.contains("camera")
        || name_lower.contains("camera")
        || name_lower.contains("webcam")
        || name_lower.contains("máy ảnh")
        || name_lower.contains("摄像头")
    {
        hits.camera = true;
    }

    if name_lower.contains("cpu")
        && (name_lower.contains("ram") || name_lower.contains("mem") || name_lower.contains('%'))
    {
        hits.sys_stats = true;
    }
}

/// Fast (<0.2ms) synchronous Registry + Win32 baseline for what a Windows Taskbar is showing.
pub fn quick_taskbar_presence(tb_hwnd: HWND, has_system_battery: bool) -> crate::ui::TaskbarPresence {
    let mut cls = [0u16; 48];
    let is_primary = unsafe {
        let n = GetClassNameW(tb_hwnd, &mut cls);
        n > 0 && String::from_utf16_lossy(&cls[..n as usize]) == "Shell_TrayWnd"
    };

    let hide_clock_policy = read_hkcu_dword(
        w!(r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer"),
        w!("HideClock"),
    ) == Some(1);
    let hide_systray_dt = read_hkcu_dword(
        w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced"),
        w!("HideSystrayDateTime"),
    ) == Some(1);
    let show_clock_adv = read_hkcu_dword(
        w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced"),
        w!("ShowClock"),
    ) != Some(0);
    let reg_clock_visible = !hide_clock_policy && !hide_systray_dt && show_clock_adv;

    let hide_power_policy = read_hkcu_dword(
        w!(r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer"),
        w!("HideSCAPower"),
    ) == Some(1);

    let win32_clock = unsafe {
        let tray = FindWindowExW(tb_hwnd, HWND::default(), w!("TrayNotifyWnd"), PCWSTR::null()).ok();
        tray.and_then(|t| {
            let clk = FindWindowExW(t, HWND::default(), w!("TrayClockWClass"), PCWSTR::null()).ok()?;
            let vis = IsWindowVisible(clk).as_bool();
            let mut rc = RECT::default();
            let non_empty = GetWindowRect(clk, &mut rc).is_ok() && (rc.right - rc.left) > 4;
            Some(vis && non_empty)
        })
    };

    crate::ui::TaskbarPresence {
        docked_in_taskbar: true,
        has_clock: win32_clock.unwrap_or(reg_clock_visible),
        has_battery: is_primary && has_system_battery && !hide_power_policy,
        has_mic_privacy: false,
        has_camera_privacy: false,
        has_sys_stats: false,
    }
}

/// Live UI Automation scan of a Windows Taskbar (`Shell_TrayWnd` / `Shell_SecondaryTrayWnd`)
/// to detect the exact items currently rendered on that monitor's taskbar.
/// Designed to run on a one-shot background thread so the UI thread never stalls.
pub fn inspect_taskbar_presence_uia(
    tb_hwnd_raw: isize,
    has_system_battery: bool,
) -> crate::ui::TaskbarPresence {
    let tb_hwnd = HWND(tb_hwnd_raw as *mut _);
    let mut base = quick_taskbar_presence(tb_hwnd, has_system_battery);
    unsafe {
        if tb_hwnd.is_invalid() || !IsWindow(tb_hwnd).as_bool() {
            return base;
        }
        let com_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let uia: Option<IUIAutomation> =
            CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
                .or_else(|_| CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER))
                .ok();
        if let Some(uia) = uia {
            if let Ok(root) = uia.ElementFromHandle(tb_hwnd) {
                let cond_btn = uia
                    .CreatePropertyCondition(
                        UIA_ControlTypePropertyId,
                        &VARIANT::from(UIA_ButtonControlTypeId.0),
                    )
                    .ok();
                let cond_txt = uia
                    .CreatePropertyCondition(
                        UIA_ControlTypePropertyId,
                        &VARIANT::from(UIA_TextControlTypeId.0),
                    )
                    .ok();
                let cond = match (cond_btn, cond_txt) {
                    (Some(b), Some(t)) => uia.CreateOrCondition(&b, &t).ok(),
                    (Some(b), None) => Some(b),
                    (None, Some(t)) => Some(t),
                    (None, None) => None,
                };
                if let Some(cond) = cond {
                    if let Ok(arr) = root.FindAll(TreeScope_Descendants, &cond) {
                        let len = arr.Length().unwrap_or(0).min(260);
                        let mut hits = TaskbarUiaHits::default();
                        for i in 0..len {
                            let Ok(el) = arr.GetElement(i) else { continue };
                            if let Ok(rc) = el.CurrentBoundingRectangle() {
                                if (rc.right - rc.left) <= 2 || (rc.bottom - rc.top) <= 2 {
                                    continue;
                                }
                            }
                            hits.seen_elements += 1;
                            let name_lower = el
                                .CurrentName()
                                .map(|s| s.to_string().to_lowercase())
                                .unwrap_or_default();
                            let auto_id_lower = el
                                .CurrentAutomationId()
                                .map(|s| s.to_string().to_lowercase())
                                .unwrap_or_default();
                            classify_taskbar_uia_element(&auto_id_lower, &name_lower, &mut hits);
                        }
                        if hits.seen_elements >= 3 {
                            base.has_clock = hits.clock && base.has_clock;
                            base.has_battery =
                                hits.battery || (base.has_battery && !hits.saw_quick_settings);
                            base.has_mic_privacy = hits.mic;
                            base.has_camera_privacy = hits.camera;
                            base.has_sys_stats = hits.sys_stats;
                        }
                    }
                }
            }
        }
        if com_ok {
            CoUninitialize();
        }
    }
    base
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paused_spotify_web_tab_beats_playing_youtube_music_tab() {
        // Exact screenshot scenario 1: Suit & Tie is paused on Spotify Web (tab title reset to
        // "Spotify – Web Player"), while YouTube Music is actively playing another song.
        let spotify_score = score_media_tab_name(
            "spotify – web player: music for everyone",
            "suit & tie",
            "suit & tie",
            "rpt mck",
            "rpt mck, hoàng tôn",
            "99%",
            false,
            "suit & tie • rpt mck",
            true,
        );
        let yt_playing_score = score_media_tab_name(
            "tệ thật, anh nhớ em - youtube music - audio playing",
            "suit & tie",
            "suit & tie",
            "rpt mck",
            "rpt mck, hoàng tôn",
            "99%",
            false,
            "suit & tie • rpt mck",
            false,
        );
        assert!(
            spotify_score > yt_playing_score,
            "expected spotify ({spotify_score}) > yt playing ({yt_playing_score})"
        );
        let spotify_no_hint = score_media_tab_name(
            "spotify – web player: music for everyone",
            "suit & tie",
            "suit & tie",
            "rpt mck",
            "rpt mck, hoàng tôn",
            "",
            false,
            "",
            false,
        );
        assert!(spotify_no_hint > yt_playing_score);
    }

    #[test]
    fn spotify_web_same_song_beats_youtube_tab() {
        // Exact screenshot scenario 2: BOTH Spotify Web and YouTube have "Về Đi Em" open in Chrome!
        let spotify_sc = score_media_tab_name(
            "về đi em • trúc nhân, rhymastic",
            "về đi em",
            "về đi em",
            "trúc nhân",
            "trúc nhân, rhymastic",
            "về đi em",
            true,
            "",
            false,
        );
        let yt_sc = score_media_tab_name(
            "trúc nhân ft. rhymastic | về đi em | official performance - youtube",
            "về đi em",
            "về đi em",
            "trúc nhân",
            "trúc nhân, rhymastic",
            "về đi em",
            true,
            "",
            false,
        );
        assert!(
            spotify_sc > yt_sc,
            "expected spotify ({spotify_sc}) > youtube ({yt_sc})"
        );
    }

    #[test]
    fn extracts_youtube_video_id_from_browser_urls() {
        assert_eq!(
            extract_youtube_video_id_from_url(
                "https://music.youtube.com/watch?v=WgYQhO5D9uk&list=RDAMVMX5KvHXWPYm4"
            ),
            Some("WgYQhO5D9uk".to_string())
        );
        assert_eq!(
            extract_youtube_video_id_from_url("youtube.com/watch?list=PL123&v=dQw4w9WgXcQ#t=10"),
            Some("dQw4w9WgXcQ".to_string())
        );
        assert_eq!(
            extract_youtube_video_id_from_url("https://youtu.be/WgYQhO5D9uk?si=abc"),
            Some("WgYQhO5D9uk".to_string())
        );
        assert_eq!(
            extract_youtube_video_id_from_url("https://open.spotify.com/track/6BnPsHZv1jPbPAsQsm0s5b"),
            None
        );
    }

    #[test]
    fn parses_apple_music_uia_clock_and_remaining_duration() {
        assert_eq!(parse_clock_secs("0:05"), Some(5.0));
        assert_eq!(parse_clock_secs("1:23"), Some(83.0));
        assert_eq!(parse_clock_secs("1:02:15"), Some(3735.0));
        assert_eq!(parse_clock_secs("-2:15"), Some(135.0));
        assert_eq!(parse_clock_secs("\u{2212}2:15"), Some(135.0));
        assert_eq!(parse_clock_secs("bad"), None);

        assert_eq!(
            combine_current_and_duration(Some("1:23"), Some("-2:15")),
            Some((83.0, 218.0))
        );
        assert_eq!(
            combine_current_and_duration(Some("0:42"), Some("\u{2212}3:00")),
            Some((42.0, 222.0))
        );
        assert_eq!(
            combine_current_and_duration(Some("1:00"), Some("3:40")),
            Some((60.0, 220.0))
        );
    }

    #[test]
    fn taskbar_uia_classifier_detects_clock_battery_privacy_and_ignores_peripherals() {
        let mut hits = TaskbarUiaHits::default();
        classify_taskbar_uia_element("systemtrayicon", "15:08\n09/12/2026", &mut hits);
        assert!(hits.clock);
        assert!(!hits.battery);

        // Windows 11 Quick Settings Vietnamese without battery (desktop)
        let mut desktop_hits = TaskbarUiaHits::default();
        classify_taskbar_uia_element(
            "systemtrayicon",
            &"Truy cập Internet, Loa: 64%".to_lowercase(),
            &mut desktop_hits,
        );
        assert!(desktop_hits.saw_quick_settings);
        assert!(!desktop_hits.battery);

        // Laptop Quick Settings with battery
        let mut laptop_hits = TaskbarUiaHits::default();
        classify_taskbar_uia_element(
            "systemtrayicon",
            &"Network Internet access, Speakers: 50%, Battery status: 82% remaining".to_lowercase(),
            &mut laptop_hits,
        );
        assert!(laptop_hits.saw_quick_settings);
        assert!(laptop_hits.battery);

        // Bluetooth mouse battery tray tooltip must NOT count as laptop battery
        let mut bt_hits = TaskbarUiaHits::default();
        classify_taskbar_uia_element("", &"Bluetooth Mouse Battery 90%".to_lowercase(), &mut bt_hits);
        assert!(!bt_hits.battery);

        // Microphone privacy icon & 3rd-party CPU/RAM tray monitor
        let mut priv_hits = TaskbarUiaHits::default();
        classify_taskbar_uia_element(
            "",
            &"Discord đang sử dụng micrô của bạn".to_lowercase(),
            &mut priv_hits,
        );
        classify_taskbar_uia_element("", &"CPU 18% RAM 62%".to_lowercase(), &mut priv_hits);
        assert!(priv_hits.mic);
        assert!(!priv_hits.camera);
        assert!(priv_hits.sys_stats);
    }

    #[test]
    fn parses_wpndatabase_toast_xml_payload_and_entities() {
        let xml = r#"<toast><visual><binding template="ToastGeneric"><text id="1">Alice &amp; Bob</text><text id="2">See &lt;docs&gt; &#x2764;</text><text/><text placement="attribution">messenger.com</text></binding></visual></toast>"#;
        let (lines, attr) = parse_toast_xml_payload(xml);
        assert_eq!(lines, vec!["Alice & Bob", "See <docs> \u{2764}"]);
        assert_eq!(attr.as_deref(), Some("messenger.com"));
    }

    #[test]
    fn maps_wpn_primary_ids_to_friendly_app_names() {
        assert_eq!(friendly_app_name_from_primary_id("Chrome"), "Google Chrome");
        assert_eq!(friendly_app_name_from_primary_id("MSEdge"), "Microsoft Edge");
        assert_eq!(
            friendly_app_name_from_primary_id("com.squirrel.Discord.Discord"),
            "Discord"
        );
        assert_eq!(
            friendly_app_name_from_primary_id(r"C:\Users\demo\AppData\Local\Programs\Zalo\Zalo.exe"),
            "Zalo"
        );
        assert_eq!(
            friendly_app_name_from_primary_id("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"),
            "WhatsApp"
        );
        assert_eq!(
            friendly_app_name_from_primary_id("Contoso.SampleApp_8wekyb3d8bbwe!App"),
            "SampleApp"
        );
    }

    #[test]
    fn native_toast_matcher_accepts_toasts_and_excludes_shell_panels() {
        assert!(is_native_toast_title("new notification"));
        assert!(is_native_toast_title("notification"));
        assert!(is_native_toast_title("thông báo mới"));
        assert!(is_native_toast_title("thông báo"));
        assert!(!is_native_toast_title("notification center"));
        assert!(!is_native_toast_title("trung tâm thông báo"));
        assert!(!is_native_toast_title("action center"));
        assert!(!is_native_toast_title("quick settings"));

        let core_w: Vec<u16> = "Windows.UI.Core.CoreWindow".encode_utf16().collect();
        let xaml_w: Vec<u16> = "XamlExplorerHostIslandWindow".encode_utf16().collect();
        let chrome_w: Vec<u16> = "Chrome_WidgetWin_1".encode_utf16().collect();
        assert!(is_toast_host_window_class(&core_w));
        assert!(is_toast_host_window_class(&xaml_w));
        assert!(!is_toast_host_window_class(&chrome_w));

        // Windows 11 Volume OSD compact pill vs Alt+Tab / Quick Settings
        assert!(is_volume_osd_dip_bounds(true, 216, 52));
        assert!(!is_volume_osd_dip_bounds(true, 1536, 816)); // Alt+Tab Task Switching
        assert!(!is_volume_osd_dip_bounds(true, 360, 520));  // Quick Settings tall flyout
        // Windows 10 NativeHWNDHost + DirectUIHWND OSD
        assert!(is_volume_osd_dip_bounds(false, 64, 148));
        assert!(!is_volume_osd_dip_bounds(false, 900, 600));

        // Windows 11 bottom-center Xaml_WindowedPopupClass OSD placement check
        let mon = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let osd = RECT { left: 852, top: 964, right: 1068, bottom: 1016 };
        let tray_menu = RECT { left: 1680, top: 740, right: 1900, bottom: 1020 };
        assert!(is_bottom_center_hardware_osd_rect(osd, mon, 1.0));
        assert!(!is_bottom_center_hardware_osd_rect(tray_menu, mon, 1.0));
    }

    #[test]
    #[ignore = "read-only live OS check for QuietHours COM, WNF state, and wpndatabase.db"]
    fn live_windows_quiet_hours_and_wpndb_smoke() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let qh_profile = unsafe { QuietHoursCom::create() }.and_then(|q| q.get_profile());
        let wnf = query_quiet_hours_wnf_state();
        println!("QuietHours COM profile={qh_profile:?}, WNF={wnf:?}");
        assert!(
            qh_profile.is_some(),
            "CLSID_QuietHoursSettings should resolve on Windows 10/11"
        );
        assert!(wnf.is_some(), "WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED should resolve");

        let mut seen = HashMap::new();
        let mut seeded = false;
        let mut cutoff = 0i64;
        let next_id = AtomicU64::new(1);
        let db_res = poll_wpndb_toasts(&mut seen, &mut seeded, &mut cutoff, &next_id);
        println!(
            "wpndatabase.db opened: {}, seeded rows: {}, seen ids: {}",
            db_res.is_some(),
            db_res.as_ref().map(|v| v.len()).unwrap_or(0),
            seen.len()
        );
        assert!(db_res.is_some(), "winsqlite3.dll should open wpndatabase.db read-only");
        unsafe {
            CoUninitialize();
        }
    }
}
