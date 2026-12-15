const BRIDGE_BASE = 'http://127.0.0.1:27184';
const ALARM_NAME = 'rustamic-media-keepalive';
const CLIENT_ID_KEY = 'rustamicClientId';
const SESSION_TABS_KEY = 'rustamicTabStates';

const SUPPORTED_MEDIA_URLS = [
  '*://open.spotify.com/*',
  '*://*.youtube.com/*',
  '*://soundcloud.com/*',
  '*://*.facebook.com/*',
];

let pollPromise = null;
let cachedIconBitmap = null;
let lastDotState = null;
let lastSyncedAdblock = null;
let cachedClientId = null;
let lastIsPrimary = false;
const tabStates = new Map();
let tabStatesLoaded = false;
const sentCaptionVids = new Set();

function detectBrowserFamily() {
  const ua = (navigator.userAgent || '').toLowerCase();
  if (ua.includes('edg/')) return 'edge';
  if (ua.includes('coc_coc')) return 'coccoc';
  if (ua.includes('opr/') || ua.includes('opera')) return 'opera';
  if (ua.includes('vivaldi')) return 'vivaldi';
  if (ua.includes('firefox')) return 'firefox';
  if (navigator.brave) return 'brave';
  return 'chrome';
}

const BROWSER_FAMILY = detectBrowserFamily();

async function getClientId() {
  if (cachedClientId) return cachedClientId;
  const stored = await chrome.storage.local.get({ [CLIENT_ID_KEY]: '' });
  if (stored[CLIENT_ID_KEY] && typeof stored[CLIENT_ID_KEY] === 'string') {
    cachedClientId = stored[CLIENT_ID_KEY];
    return cachedClientId;
  }
  const rand =
    typeof crypto?.randomUUID === 'function'
      ? crypto.randomUUID().replace(/-/g, '').slice(0, 14)
      : `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 8)}`;
  cachedClientId = `${BROWSER_FAMILY}-${rand}`;
  await chrome.storage.local.set({ [CLIENT_ID_KEY]: cachedClientId });
  return cachedClientId;
}

async function loadTabStates() {
  if (tabStatesLoaded) return;
  tabStatesLoaded = true;
  try {
    const res = await chrome.storage.session.get({ [SESSION_TABS_KEY]: {} });
    const saved = res[SESSION_TABS_KEY];
    if (saved && typeof saved === 'object') {
      for (const [k, v] of Object.entries(saved)) {
        const id = Number(k);
        if (Number.isFinite(id) && v && typeof v === 'object') {
          tabStates.set(id, v);
        }
      }
    }
  } catch {
    // Ignore session storage errors
  }
}

async function persistTabStates() {
  try {
    const obj = {};
    for (const [id, st] of tabStates.entries()) {
      obj[String(id)] = st;
    }
    await chrome.storage.session.set({ [SESSION_TABS_KEY]: obj });
  } catch {
    // Ignore session storage errors
  }
}

async function syncYouTubeAdblock(enabled, broadcast = true) {
  const next = Boolean(enabled);
  const changed = lastSyncedAdblock !== next;
  lastSyncedAdblock = next;
  await chrome.storage.local.set({ ytAdblock: next });
  if (!broadcast && !changed) return;
  try {
    const tabs = await chrome.tabs.query({
      url: ['*://www.youtube.com/*', '*://music.youtube.com/*'],
    });
    for (const t of tabs) {
      if (typeof t.id === 'number') {
        chrome.tabs.sendMessage(t.id, { type: 'rustamic-config', ytAdblock: next }).catch(() => {});
      }
    }
  } catch {
    // Ignore tab query errors
  }
}

async function ensureContentScriptAndPing(tabId, tabUrl = '') {
  try {
    await chrome.tabs.sendMessage(tabId, { type: 'rustamic-ping-state' });
  } catch {
    // Tab was already open before extension install/reload — auto-inject scripts without needing F5!
    try {
      if (chrome.scripting?.executeScript) {
        const u = String(tabUrl || '').toLowerCase();
        if (u.includes('www.youtube.com/') || u.includes('music.youtube.com/')) {
          await chrome.scripting
            .executeScript({
              target: { tabId },
              files: ['yt-adblock-main.js'],
              world: 'MAIN',
            })
            .catch(() => {});
        }
        await chrome.scripting.executeScript({
          target: { tabId },
          files: ['content.js'],
        });
      }
    } catch {
      // Ignore discarded or restricted tabs
    }
  }
}

async function pingAllMediaTabs() {
  try {
    await loadTabStates();
    const tabs = await chrome.tabs.query({ url: SUPPORTED_MEDIA_URLS });
    const liveIds = new Set(tabs.map((t) => t.id).filter((id) => typeof id === 'number'));
    let removedAny = false;
    for (const id of Array.from(tabStates.keys())) {
      if (!liveIds.has(id)) {
        tabStates.delete(id);
        removedAny = true;
      }
    }
    if (removedAny) {
      await persistTabStates();
    }
    await Promise.all(
      tabs
        .filter((t) => typeof t.id === 'number' && !t.discarded)
        .map((t) => ensureContentScriptAndPing(t.id, t.url))
    );
  } catch {
    // Ignore tab query errors
  }
}

async function incrementBlockedCount() {
  const { ytAdsBlocked = 0 } = await chrome.storage.local.get({ ytAdsBlocked: 0 });
  const next = Number(ytAdsBlocked || 0) + 1;
  await chrome.storage.local.set({ ytAdsBlocked: next });
  return next;
}

async function ensureAlarm() {
  const existing = await chrome.alarms.get(ALARM_NAME);
  if (!existing) {
    chrome.alarms.create(ALARM_NAME, { periodInMinutes: 1 });
  }
}

async function getBaseIconBitmap() {
  if (cachedIconBitmap) return cachedIconBitmap;
  const res = await fetch(chrome.runtime.getURL('icons/icon-32.png'));
  const blob = await res.blob();
  cachedIconBitmap = await createImageBitmap(blob);
  return cachedIconBitmap;
}

async function updateActionIcon(connected) {
  await chrome.action.setBadgeText({ text: '' });
  if (lastDotState === connected) return;
  lastDotState = connected;

  try {
    const bmp = await getBaseIconBitmap();
    const canvas = new OffscreenCanvas(32, 32);
    const ctx = canvas.getContext('2d');
    ctx.clearRect(0, 0, 32, 32);
    ctx.drawImage(bmp, 0, 0, 32, 32);

    ctx.beginPath();
    ctx.arc(25, 25, 6.2, 0, Math.PI * 2);
    ctx.fillStyle = '#0b1220';
    ctx.fill();

    ctx.beginPath();
    ctx.arc(25, 25, 4.6, 0, Math.PI * 2);
    ctx.fillStyle = connected ? '#22c55e' : '#64748b';
    ctx.fill();

    const imageData = ctx.getImageData(0, 0, 32, 32);
    await chrome.action.setIcon({ imageData: { 32: imageData } });
  } catch {
    // Fallback to static manifest icon
  }
}

async function setConnected(ok) {
  await chrome.storage.session.set({ connected: ok, updatedAt: Date.now() });
  await updateActionIcon(ok);
}

async function pingBridgeStatus() {
  try {
    const res = await fetch(`${BRIDGE_BASE}/status`, {
      method: 'GET',
      cache: 'no-store',
      signal: AbortSignal.timeout(2500),
    });
    const ok = res.ok;
    if (ok) {
      try {
        const data = await res.json();
        if (typeof data?.yt_adblock === 'boolean') {
          await syncYouTubeAdblock(data.yt_adblock, false);
        }
      } catch {
        // Ignore malformed body
      }
      await pushTabsSnapshot();
    }
    await setConnected(ok);
    return ok;
  } catch {
    await setConnected(false);
    return false;
  }
}

async function pushTabsSnapshot() {
  await loadTabStates();
  const client_id = await getClientId();
  // Keep all open media tabs deterministically ordered by first_seen_ms (closed tabs are pruned via onRemoved)
  const list = Array.from(tabStates.values());
  list.sort((a, b) => (a.first_seen_ms || 0) - (b.first_seen_ms || 0) || a.tab_id - b.tab_id);

  try {
    const res = await fetch(`${BRIDGE_BASE}/tabs`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        client_id,
        browser: BROWSER_FAMILY,
        tabs: list,
      }),
      cache: 'no-store',
      signal: AbortSignal.timeout(2000),
    });
    if (res.ok) {
      await setConnected(true);
    }
  } catch {
    await setConnected(false);
  }
}

function sendByeSync() {
  const client_id = cachedClientId;
  if (!client_id) return;
  try {
    void fetch(`${BRIDGE_BASE}/bye`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ client_id }),
      keepalive: true,
      cache: 'no-store',
    });
  } catch {
    // Ignore shutdown errors
  }
}

async function sendBye() {
  try {
    const client_id = await getClientId();
    await fetch(`${BRIDGE_BASE}/bye`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ client_id }),
      keepalive: true,
      cache: 'no-store',
    });
  } catch {
    // Ignore shutdown errors
  }
}

async function pickTargetMediaTab() {
  const tabs = await chrome.tabs.query({ url: SUPPORTED_MEDIA_URLS });
  if (!tabs.length) return null;
  tabs.sort((a, b) => {
    const score = (t) => (t.audible ? 100 : 0) + (t.active ? 20 : 0) + (t.pinned ? 5 : 0);
    return score(b) - score(a);
  });
  return tabs[0];
}

async function dispatchCommandToTab(cmd, targetTabId, value) {
  if (cmd === 'close_tab' && typeof targetTabId === 'number' && targetTabId > 0) {
    try {
      await chrome.tabs.remove(targetTabId);
    } catch {
      // Tab may already be closed
    }
    await loadTabStates();
    if (tabStates.delete(targetTabId)) {
      await persistTabStates();
      await pushTabsSnapshot();
    }
    return;
  }
  if (cmd === 'focus_tab' && typeof targetTabId === 'number' && targetTabId > 0) {
    try {
      const tab = await chrome.tabs.get(targetTabId);
      if (tab && typeof tab.windowId === 'number') {
        await chrome.windows.update(tab.windowId, { focused: true });
      }
      await chrome.tabs.update(targetTabId, { active: true });
    } catch {
      // Tab may have been closed
    }
    return;
  }

  let tabId = typeof targetTabId === 'number' && targetTabId > 0 ? targetTabId : null;
  if (tabId === null) {
    const tab = await pickTargetMediaTab();
    tabId = tab && typeof tab.id === 'number' ? tab.id : null;
  }
  if (tabId === null) return;
  try {
    await chrome.tabs.sendMessage(tabId, { type: 'rustamic-cmd', cmd, value });
  } catch {
    // Tab content script not ready or closed
  }
}

async function runPollLoop() {
  await ensureAlarm();
  await loadTabStates();
  const client_id = await getClientId();
  let errs = 0;
  let firstConnect = true;

  while (errs < 2) {
    try {
      const { lastSeq = 0 } = await chrome.storage.session.get({ lastSeq: 0 });
      const url = `${BRIDGE_BASE}/poll?client=${encodeURIComponent(client_id)}&browser=${encodeURIComponent(BROWSER_FAMILY)}&after=${lastSeq}`;
      const res = await fetch(url, {
        method: 'GET',
        cache: 'no-store',
        signal: AbortSignal.timeout(12000),
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      errs = 0;
      await setConnected(true);
      if (firstConnect) {
        firstConnect = false;
        void pingAllMediaTabs();
        void pushTabsSnapshot();
      }
      const data = await res.json();
      if (typeof data?.seq === 'number') {
        await chrome.storage.session.set({ lastSeq: data.seq });
      }
      if (typeof data?.is_primary === 'boolean') {
        const promoted = data.is_primary && !lastIsPrimary;
        lastIsPrimary = data.is_primary;
        if (promoted) {
          // Immediately refresh all open media tabs when promoted from Standby -> Primary!
          void pingAllMediaTabs();
          void pushTabsSnapshot();
        }
      }
      if (typeof data?.yt_adblock === 'boolean') {
        await syncYouTubeAdblock(data.yt_adblock, false);
      }
      if (typeof data?.cmd === 'string' && data.cmd) {
        await dispatchCommandToTab(data.cmd, data.tab_id, data.value);
      }
    } catch {
      errs += 1;
      firstConnect = true;
      lastIsPrimary = false;
      await chrome.storage.session.set({ lastSeq: 0 });
      if (errs < 2) {
        await new Promise((r) => setTimeout(r, 1200));
      }
    }
  }
  await setConnected(false);
}

function ensurePollLoop() {
  if (!pollPromise) {
    pollPromise = (async () => {
      try {
        await runPollLoop();
      } finally {
        pollPromise = null;
      }
    })();
  }
  return pollPromise;
}

chrome.runtime.onInstalled.addListener(() => {
  void updateActionIcon(false);
  void ensureAlarm();
  void ensurePollLoop();
  void pingAllMediaTabs();
});

chrome.runtime.onStartup.addListener(() => {
  void updateActionIcon(false);
  void ensureAlarm();
  void ensurePollLoop();
  void pingAllMediaTabs();
});

chrome.alarms.onAlarm.addListener((alarm) => {
  if (alarm.name === ALARM_NAME) {
    void ensurePollLoop();
  }
});

chrome.tabs.onRemoved.addListener(async (tabId) => {
  await loadTabStates();
  if (tabStates.delete(tabId)) {
    await persistTabStates();
    await pushTabsSnapshot();
  }
});

chrome.tabs.onUpdated.addListener(async (tabId, changeInfo, tab) => {
  await loadTabStates();
  const prev = tabStates.get(tabId);
  if (!prev) {
    if (changeInfo.status === 'complete' && tab?.url) {
      const u = tab.url.toLowerCase();
      if (
        u.includes('youtube.com/') ||
        u.includes('open.spotify.com/') ||
        u.includes('soundcloud.com/') ||
        u.includes('facebook.com/')
      ) {
        void ensureContentScriptAndPing(tabId, tab.url);
      }
    }
    return;
  }

  if (changeInfo.url) {
    const u = changeInfo.url.toLowerCase();
    const stillSupported =
      u.includes('youtube.com/') ||
      u.includes('open.spotify.com/') ||
      u.includes('soundcloud.com/') ||
      u.includes('facebook.com/');
    if (!stillSupported) {
      tabStates.delete(tabId);
      await persistTabStates();
      await pushTabsSnapshot();
      return;
    }
    prev.url = changeInfo.url;
  }
  if (typeof changeInfo.audible === 'boolean') {
    prev.audible = changeInfo.audible;
    if (prev.source === 'spotify' && changeInfo.audible) {
      prev.is_playing = true;
    }
  }
  if (changeInfo.mutedInfo && typeof changeInfo.mutedInfo.muted === 'boolean') {
    prev.muted = Boolean(prev.muted_video || changeInfo.mutedInfo.muted);
  }
  if (typeof tab?.active === 'boolean') {
    prev.active = tab.active;
  }
  if (changeInfo.url || changeInfo.title) {
    chrome.tabs.sendMessage(tabId, { type: 'rustamic-ping-state' }).catch(() => {});
  }
  prev.updated_at_ms = Date.now();
  await persistTabStates();
  await pushTabsSnapshot();
});

chrome.tabs.onActivated.addListener(async (activeInfo) => {
  await loadTabStates();
  if (!tabStates.size) return;
  let changed = false;
  for (const [id, st] of tabStates.entries()) {
    if (st.window_id === activeInfo.windowId) {
      const nextActive = id === activeInfo.tabId;
      if (st.active !== nextActive) {
        st.active = nextActive;
        changed = true;
      }
    }
  }
  if (changed) {
    await persistTabStates();
    await pushTabsSnapshot();
  }
});

chrome.windows.onRemoved.addListener(async () => {
  try {
    const wins = await chrome.windows.getAll();
    if (!wins || wins.length === 0) {
      tabStates.clear();
      sendByeSync();
      await sendBye();
    }
  } catch {
    sendByeSync();
  }
});

chrome.windows.onFocusChanged.addListener((windowId) => {
  if (windowId === chrome.windows.WINDOW_ID_NONE) return;
  void ensurePollLoop();
  void pingAllMediaTabs();
});

chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  (async () => {
    if ((msg?.type === 'rustamic-tab-state' || msg?.type === 'rustamic-state') && msg.payload) {
      await loadTabStates();
      const tab = sender?.tab;
      const tabId = tab?.id;
      if (typeof tabId === 'number') {
        const p = msg.payload;
        if (p.has_media === false) {
          if (tabStates.delete(tabId)) {
            await persistTabStates();
            await pushTabsSnapshot();
          }
        } else {
          const now = Date.now();
          const prev = tabStates.get(tabId);
          const tabMuted = Boolean(tab.mutedInfo?.muted);
          const videoMuted = Boolean(p.muted);
          const audible = Boolean(tab.audible);
          const isPlaying = Boolean(p.is_playing || (p.source === 'spotify' && audible));
          const entry = {
            tab_id: tabId,
            window_id: typeof tab.windowId === 'number' ? tab.windowId : 0,
            source: String(p.source || 'web'),
            is_short: Boolean(p.is_short),
            url: String(tab.url || ''),
            video_id: typeof p.video_id === 'string' && p.video_id.length === 11 ? p.video_id : null,
            title: String(p.title || ''),
            artist: String(p.artist || ''),
            album: String(p.album || ''),
            artwork_url: String(p.artwork_url || ''),
            is_playing: isPlaying,
            muted: videoMuted || tabMuted,
            muted_video: videoMuted,
            audible,
            active: Boolean(tab.active),
            position_secs: Number.isFinite(Number(p.position_secs)) ? Number(p.position_secs) : 0,
            duration_secs: Number.isFinite(Number(p.duration_secs)) ? Number(p.duration_secs) : 0,
            playback_rate: Number.isFinite(Number(p.playback_rate)) && Number(p.playback_rate) > 0 ? Number(p.playback_rate) : 1.0,
            shuffle: typeof p.shuffle === 'boolean' ? p.shuffle : null,
            repeat: typeof p.repeat === 'number' ? p.repeat : null,
            liked: typeof p.liked === 'boolean' ? p.liked : null,
            can_shuffle: Boolean(p.can_shuffle),
            can_repeat: Boolean(p.can_repeat),
            can_like: Boolean(p.can_like),
            first_seen_ms: prev?.first_seen_ms || now,
            last_played_ms: isPlaying && !(videoMuted || tabMuted) ? now : prev?.last_played_ms || 0,
            updated_at_ms: now,
          };
          tabStates.set(tabId, entry);
          await persistTabStates();
          await pushTabsSnapshot();
        }
      }
      void ensurePollLoop();
      sendResponse({ ok: true });
      return;
    }
    if (msg?.type === 'rustamic-reconnect') {
      await pingAllMediaTabs();
      const connected = await pingBridgeStatus();
      void ensurePollLoop();
      const { ytAdblock = false, ytAdsBlocked = 0 } = await chrome.storage.local.get({
        ytAdblock: false,
        ytAdsBlocked: 0,
      });
      sendResponse({
        connected,
        ytAdblock,
        ytAdsBlocked,
        tabCount: tabStates.size,
        isPrimary: lastIsPrimary,
        checkedAt: Date.now(),
      });
      return;
    }
    if (msg?.type === 'rustamic-get-status') {
      await pingAllMediaTabs();
      const connected = await pingBridgeStatus();
      void ensurePollLoop();
      const { ytAdblock = false, ytAdsBlocked = 0 } = await chrome.storage.local.get({
        ytAdblock: false,
        ytAdsBlocked: 0,
      });
      sendResponse({
        connected,
        ytAdblock,
        ytAdsBlocked,
        tabCount: tabStates.size,
        isPrimary: lastIsPrimary,
        checkedAt: Date.now(),
      });
      return;
    }
    if (msg?.type === 'rustamic-yt-captions' && msg.payload) {
      const p = msg.payload;
      const vid = typeof p.video_id === 'string' && p.video_id.length === 11 ? p.video_id : null;
      const cues = Array.isArray(p.cues) ? p.cues.slice(0, 450) : [];
      if (vid && cues.length >= 3) {
        const key = `${vid}:${p.is_asr ? 'a' : 'm'}:${cues.length}`;
        if (!sentCaptionVids.has(key)) {
          try {
            const res = await fetch(`${BRIDGE_BASE}/captions`, {
              method: 'POST',
              headers: { 'Content-Type': 'application/json' },
              body: JSON.stringify({
                video_id: vid,
                is_asr: Boolean(p.is_asr),
                lang: String(p.lang || ''),
                cues,
              }),
              cache: 'no-store',
              signal: AbortSignal.timeout(3000),
            });
            if (res.ok) {
              sentCaptionVids.add(key);
              if (sentCaptionVids.size > 32) {
                const oldest = sentCaptionVids.values().next().value;
                if (oldest) sentCaptionVids.delete(oldest);
              }
            }
          } catch {
            // Bridge temporarily unreachable
          }
        }
      }
      sendResponse({ ok: true });
      return;
    }
    if (msg?.type === 'rustamic-ad-blocked') {
      const ytAdsBlocked = await incrementBlockedCount();
      sendResponse({ ok: true, ytAdsBlocked });
      return;
    }
    if (msg?.type === 'rustamic-get-adblock') {
      const { ytAdblock = false } = await chrome.storage.local.get({ ytAdblock: false });
      sendResponse({ ok: true, ytAdblock });
      return;
    }
    sendResponse({ ok: false });
  })();
  return true;
});

void updateActionIcon(false);
void ensureAlarm();
void ensurePollLoop();
void pingAllMediaTabs();
