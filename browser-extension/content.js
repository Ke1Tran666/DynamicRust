(() => {
  // Cleanly tear down any stale instance left behind after an extension reload
  if (typeof window.__rustamicCleanup === 'function') {
    try {
      window.__rustamicCleanup();
    } catch {
      // Ignore cleanup errors from invalidated context
    }
  }
  const cleanupCallbacks = [];
  window.__rustamicCleanup = () => {
    for (const fn of cleanupCallbacks) {
      try {
        fn();
      } catch {
        // Ignore
      }
    }
    cleanupCallbacks.length = 0;
  };

  const host = location.hostname.toLowerCase();
  const isYouTubeHost = host.includes('youtube.com');
  const isYtmHost = host.includes('music.youtube.com');
  const isSpotifyHost = host.includes('open.spotify.com');
  const isSoundCloudHost = host.includes('soundcloud.com');
  const isFacebookHost = host === 'facebook.com' || host.endsWith('.facebook.com');

  const YT_ADBLOCK_STYLE_ID = 'rustamic-yt-adblock-style';
  const YT_ADBLOCK_STORAGE_KEY = 'rustamic_yt_adblock';
  const YT_ADBLOCK_CSS = `
    ytd-ad-slot-renderer,
    ytd-in-feed-ad-layout-renderer,
    ytd-banner-promo-renderer,
    ytd-banner-promo-renderer-background,
    ytd-promoted-sparkles-web-renderer,
    ytd-promoted-video-renderer,
    ytd-compact-promoted-video-renderer,
    ytd-display-ad-renderer,
    ytd-companion-slot-renderer,
    ytd-action-companion-ad-renderer,
    ytd-player-legacy-desktop-watch-ads-renderer,
    ytd-engagement-panel-section-list-renderer[target-id="engagement-panel-ads"],
    ytd-merch-shelf-renderer,
    ytd-statement-banner-renderer,
    ytm-promoted-sparkles-web-renderer,
    ytmusic-mealbar-promo-renderer,
    #masthead-ad,
    #player-ads,
    .ytd-mealbar-promo-renderer,
    .ytp-ad-overlay-container,
    .ytp-ad-message-container,
    .ytp-featured-product,
    .ytp-suggested-action {
      display: none !important;
    }
  `;

  let ytAdblockEnabled = false;
  let savedAdPlayback = null;
  let adTickTimer = null;
  let lastAdReportAt = 0;

  // Authoritative YouTube player metadata & caption tracks pushed by yt-adblock-main.js (MAIN world)
  const ytMetaById = new Map();
  const fetchedCaptionVids = new Set();
  const lastGoodYtMetricsByVid = new Map();
  let lastPushedYtSnapshot = { video_id: null, title: '' };

  function isYouTubeAdShowing() {
    if (!isYouTubeHost) return false;
    const player = document.querySelector('#movie_player, .html5-video-player');
    return Boolean(
      player &&
        (player.classList.contains('ad-showing') ||
          player.classList.contains('ad-interrupting') ||
          document.querySelector('.ytp-ad-player-overlay, .ytp-ad-player-overlay-layout'))
    );
  }

  function baseLangCode(lang) {
    return String(lang || '')
      .toLowerCase()
      .split(/[-_]/)[0];
  }

  function detectTitleLangHint(title) {
    const t = String(title || '');
    if (/[ăâđêôơưàáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵ]/i.test(t)) {
      return 'vi';
    }
    if (/[가-힣]/.test(t)) return 'ko';
    if (/[ぁ-んァ-ン]/.test(t)) return 'ja';
    if (/[一-龥]/.test(t)) return 'zh';
    return null;
  }

  function pickBestCaptionTrack(tracks, title) {
    if (!Array.isArray(tracks) || tracks.length === 0) return null;
    const hintLang = detectTitleLangHint(title);
    const asrTracks = tracks.filter((t) => t.kind === 'asr');
    const manualTracks = tracks.filter((t) => t.kind !== 'asr');
    const asrLang = asrTracks.length ? baseLangCode(asrTracks[0].languageCode) : null;
    const targetLang = hintLang || asrLang;

    if (targetLang) {
      const manualMatch = manualTracks.find((t) => baseLangCode(t.languageCode) === targetLang);
      if (manualMatch) return manualMatch;
      const asrMatch = asrTracks.find((t) => baseLangCode(t.languageCode) === targetLang);
      if (asrMatch) return asrMatch;
    }
    if (asrTracks.length) return asrTracks[0];
    return manualTracks[0] || tracks[0];
  }

  function isNoiseCaptionCue(text) {
    const trimmed = text.trim();
    if (!trimmed) return true;
    const noNotes = trimmed.replace(/[♪♫♬♩\s\-–—.…•*]+/g, '');
    if (!noNotes) return true;
    if (/^\[[^\]]{1,32}\]$/.test(trimmed) || /^\([^)]{1,32}\)$/.test(trimmed)) {
      const inner = trimmed.slice(1, -1).trim().toLowerCase();
      if (
        ['music', 'âm nhạc', 'nhạc', 'applause', 'vỗ tay', 'laughter', 'cheering', 'instrumental', 'silence', 'tiếng nhạc'].includes(
          inner
        )
      ) {
        return true;
      }
    }
    return false;
  }

  function parseTimedtextCues(bodyText) {
    if (!bodyText || bodyText.length < 10) return [];
    const trimmed = bodyText.trim();
    const cues = [];
    if (trimmed.startsWith('{')) {
      try {
        const data = JSON.parse(trimmed);
        const events = Array.isArray(data?.events) ? data.events : [];
        for (const ev of events) {
          if (cues.length >= 450) break;
          const startMs = Number(ev?.tStartMs);
          if (!Number.isFinite(startMs) || startMs < 0) continue;
          const segs = Array.isArray(ev?.segs) ? ev.segs : null;
          if (!segs) continue;
          const rawText = segs
            .map((s) => (typeof s?.utf8 === 'string' ? s.utf8 : ''))
            .join('')
            .replace(/\s+/g, ' ')
            .trim();
          if (isNoiseCaptionCue(rawText)) continue;
          const durMs = Number(ev?.dDurationMs || 0);
          cues.push({
            t: Math.round(startMs) / 1000,
            d: Number.isFinite(durMs) && durMs > 0 ? Math.round(durMs) / 1000 : 0,
            s: rawText.slice(0, 180),
          });
        }
        return cues;
      } catch {
        return [];
      }
    }
    if (trimmed.startsWith('<')) {
      try {
        const doc = new DOMParser().parseFromString(trimmed, 'text/xml');
        const nodes = doc.querySelectorAll('text, p');
        for (const node of nodes) {
          if (cues.length >= 450) break;
          const startAttr = node.getAttribute('start') ?? node.getAttribute('t');
          if (startAttr == null) continue;
          const isMs = node.tagName.toLowerCase() === 'p' && !startAttr.includes('.');
          const start = Number(startAttr) / (isMs ? 1000 : 1);
          if (!Number.isFinite(start) || start < 0) continue;
          const durAttr = node.getAttribute('dur') ?? node.getAttribute('d') ?? '0';
          const dur = Number(durAttr) / (isMs ? 1000 : 1);
          const rawText = (node.textContent || '').replace(/\s+/g, ' ').trim();
          if (isNoiseCaptionCue(rawText)) continue;
          cues.push({
            t: Math.round(start * 1000) / 1000,
            d: Number.isFinite(dur) && dur > 0 ? Math.round(dur * 1000) / 1000 : 0,
            s: rawText.slice(0, 180),
          });
        }
      } catch {
        return [];
      }
    }
    return cues;
  }

  async function sendCaptionsToBridge(videoId, isAsr, lang, cues) {
    if (!videoId || cues.length < 3 || !chrome?.runtime?.id) return;
    fetchedCaptionVids.add(videoId);
    if (fetchedCaptionVids.size > 32) {
      const oldest = fetchedCaptionVids.values().next().value;
      if (oldest) fetchedCaptionVids.delete(oldest);
    }
    await chrome.runtime.sendMessage({
      type: 'rustamic-yt-captions',
      payload: {
        video_id: videoId,
        is_asr: Boolean(isAsr),
        lang: baseLangCode(lang),
        cues,
      },
    });
  }

  async function maybeFetchYouTubeCaptions(videoId, titleHint) {
    if (!isYouTubeHost || !videoId || !chrome?.runtime?.id) return;
    if (fetchedCaptionVids.has(videoId)) return;
    const meta = ytMetaById.get(videoId);
    if (!meta || !Array.isArray(meta.captionTracks) || meta.captionTracks.length === 0) return;

    const track = pickBestCaptionTrack(meta.captionTracks, titleHint || meta.title);
    if (!track || !track.baseUrl) return;
    fetchedCaptionVids.add(videoId);

    try {
      const url = track.baseUrl.includes('fmt=')
        ? track.baseUrl
        : `${track.baseUrl}${track.baseUrl.includes('?') ? '&' : '?'}fmt=json3`;
      let res = await fetch(url, { credentials: 'include', cache: 'force-cache' });
      let text = res.ok ? await res.text() : '';
      let cues = parseTimedtextCues(text);
      if (cues.length < 3 && track.baseUrl !== url) {
        res = await fetch(track.baseUrl, { credentials: 'include', cache: 'force-cache' });
        text = res.ok ? await res.text() : '';
        cues = parseTimedtextCues(text);
      }
      if (cues.length >= 3) {
        await sendCaptionsToBridge(videoId, track.kind === 'asr', track.languageCode, cues);
      } else {
        // Allow later /api/timedtext interception from YouTube's player to populate captions
        fetchedCaptionVids.delete(videoId);
      }
    } catch {
      fetchedCaptionVids.delete(videoId);
    }
  }

  function requestYtPlayerMeta() {
    if (!isYouTubeHost) return;
    try {
      window.dispatchEvent(new CustomEvent('rustamic-request-yt-meta'));
    } catch {
      // Ignore
    }
  }

  if (isYouTubeHost) {
    const onPlayerMeta = (ev) => {
      const d = ev?.detail;
      if (!d || typeof d.videoId !== 'string' || d.videoId.length !== 11) return;
      ytMetaById.set(d.videoId, d);
      if (ytMetaById.size > 16) {
        const oldest = ytMetaById.keys().next().value;
        if (oldest) ytMetaById.delete(oldest);
      }
      void maybeFetchYouTubeCaptions(d.videoId, d.title);
      void pushState(false);
    };
    const onTimedtextRaw = (ev) => {
      const d = ev?.detail;
      if (!d || typeof d.videoId !== 'string' || d.videoId.length !== 11 || !d.body) return;
      if (fetchedCaptionVids.has(d.videoId)) return;
      const cues = parseTimedtextCues(d.body);
      if (cues.length < 3) return;
      let isAsr = false;
      let lang = '';
      try {
        const u = new URL(d.url, location.href);
        isAsr = u.searchParams.get('kind') === 'asr';
        lang = u.searchParams.get('lang') || '';
      } catch {
        // ignore
      }
      void sendCaptionsToBridge(d.videoId, isAsr, lang, cues);
    };
    window.addEventListener('rustamic-yt-timedtext-raw', onTimedtextRaw);
    cleanupCallbacks.push(() =>
      window.removeEventListener('rustamic-yt-timedtext-raw', onTimedtextRaw)
    );
    window.addEventListener('rustamic-yt-player-meta', onPlayerMeta);
    cleanupCallbacks.push(() => window.removeEventListener('rustamic-yt-player-meta', onPlayerMeta));
    requestYtPlayerMeta();
  }

  function reportAdBlocked() {
    const now = Date.now();
    if (now - lastAdReportAt < 1800) return;
    lastAdReportAt = now;
    if (!chrome?.runtime?.id) return;
    chrome.runtime.sendMessage({ type: 'rustamic-ad-blocked' }).catch(() => {});
  }

  function applyCosmeticAdblock(enabled) {
    if (!isYouTubeHost) return;
    const existing = document.getElementById(YT_ADBLOCK_STYLE_ID);
    if (enabled) {
      if (!existing) {
        const style = document.createElement('style');
        style.id = YT_ADBLOCK_STYLE_ID;
        style.textContent = YT_ADBLOCK_CSS;
        (document.head || document.documentElement)?.appendChild(style);
      }
    } else if (existing) {
      existing.remove();
    }
  }

  function restorePlaybackAfterAd() {
    if (adTickTimer) {
      clearInterval(adTickTimer);
      adTickTimer = null;
    }
    if (!savedAdPlayback) return;
    const video = document.querySelector('video.html5-main-video');
    if (video) {
      try {
        video.muted = savedAdPlayback.muted;
        if (Number.isFinite(savedAdPlayback.rate) && savedAdPlayback.rate > 0) {
          video.playbackRate = savedAdPlayback.rate;
        }
      } catch {
        // Ignore media state errors
      }
    }
    savedAdPlayback = null;
  }

  function sweepYouTubeAds() {
    if (!isYouTubeHost || !ytAdblockEnabled) {
      restorePlaybackAfterAd();
      return;
    }

    const player = document.querySelector('#movie_player, .html5-video-player');
    const adShowing = Boolean(
      player &&
        (player.classList.contains('ad-showing') ||
          player.classList.contains('ad-interrupting') ||
          document.querySelector('.ytp-ad-player-overlay, .ytp-ad-player-overlay-layout'))
    );

    const skipBtn = document.querySelector(
      '.ytp-skip-ad-button, .ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-ad-skip-button-slot button, button.ytp-skip-ad-button__text'
    );
    if (skipBtn && skipBtn.offsetParent !== null) {
      skipBtn.click();
      reportAdBlocked();
    }

    const enforcement = document.querySelector('ytd-enforcement-message-view-model');
    if (enforcement) {
      const dialog = enforcement.closest('tp-yt-paper-dialog');
      if (dialog) dialog.remove();
      document.querySelector('tp-yt-iron-overlay-backdrop')?.remove();
      const v = document.querySelector('video.html5-main-video');
      if (v && v.paused) {
        v.play().catch(() => {});
      }
    }

    if (adShowing) {
      const video = document.querySelector('video.html5-main-video');
      if (video) {
        if (!savedAdPlayback) {
          savedAdPlayback = {
            muted: video.muted,
            rate: video.playbackRate || 1,
          };
          reportAdBlocked();
        }
        try {
          if (!video.muted) video.muted = true;
          if (Number.isFinite(video.duration) && video.duration > 0 && video.duration < 600) {
            const target = Math.max(video.duration - 0.05, 0);
            if (video.currentTime < target - 0.1) {
              video.currentTime = target;
            }
          }
          if (video.playbackRate < 16) {
            video.playbackRate = 16;
          }
        } catch {
          // Ignore seek/rate clamps
        }
      }
      if (!adTickTimer) {
        adTickTimer = setInterval(sweepYouTubeAds, 200);
      }
    } else {
      restorePlaybackAfterAd();
    }
  }

  function setYouTubeAdblock(enabled) {
    if (!isYouTubeHost) return;
    ytAdblockEnabled = Boolean(enabled);
    try {
      localStorage.setItem(YT_ADBLOCK_STORAGE_KEY, ytAdblockEnabled ? '1' : '0');
    } catch {
      // Ignore storage errors
    }
    window.dispatchEvent(
      new CustomEvent('rustamic-yt-adblock-toggle', { detail: { enabled: ytAdblockEnabled } })
    );
    applyCosmeticAdblock(ytAdblockEnabled);
    sweepYouTubeAds();
  }

  if (isYouTubeHost) {
    window.addEventListener('rustamic-yt-ad-stripped', () => {
      if (ytAdblockEnabled) reportAdBlocked();
    });
    if (chrome?.storage?.local) {
      chrome.storage.local.get({ ytAdblock: false }, (res) => {
        setYouTubeAdblock(Boolean(res?.ytAdblock));
      });
    }
  }

  // ------------------------------------------------------------------ Helpers

  function isPressed(el) {
    if (!el) return false;
    const aria = (el.getAttribute('aria-pressed') || '').toLowerCase();
    if (aria === 'true') return true;
    if (aria === 'false') return false;
    const cls = (el.className || '').toString().toLowerCase();
    return cls.includes('active') || cls.includes('selected') || cls.includes('m-active');
  }

  function clickVisible(el) {
    if (!el) return false;
    el.click();
    return true;
  }

  function stripNotifPrefix(str) {
    return (str || '').replace(/^(?:\(\d+\+?\)|\[\d+\+?\])\s*/g, '').trim();
  }

  function parseClockSecs(str) {
    if (!str) return 0;
    const parts = str.trim().split(':').map((p) => Number(p));
    if (parts.some((n) => !Number.isFinite(n) || n < 0)) return 0;
    if (parts.length === 2) return parts[0] * 60 + parts[1];
    if (parts.length === 3) return parts[0] * 3600 + parts[1] * 60 + parts[2];
    return 0;
  }

  function extractYtVideoId(rawUrl) {
    try {
      const u = new URL(rawUrl || location.href);
      const v = u.searchParams.get('v');
      if (v && /^[A-Za-z0-9_-]{11}$/.test(v)) return v;
      const m = u.pathname.match(/\/(?:shorts|live|embed)\/([A-Za-z0-9_-]{11})/);
      if (m) return m[1];
    } catch {
      // Ignore malformed URL
    }
    return null;
  }

  function safeTime(val) {
    return Number.isFinite(val) && val >= 0 && val < 86400 * 3 ? val : 0;
  }

  function safeRate(val) {
    return Number.isFinite(val) && val > 0.1 && val <= 4.0 ? val : 1.0;
  }

  function readVideoMetrics(video) {
    if (!video) {
      return {
        is_playing: false,
        muted: false,
        position_secs: 0,
        duration_secs: 0,
        playback_rate: 1.0,
      };
    }
    const dur = safeTime(video.duration);
    const pos = safeTime(video.currentTime);
    return {
      is_playing: Boolean(!video.paused && !video.ended && video.readyState >= 2),
      muted: Boolean(video.muted || video.volume === 0),
      position_secs: Math.round(pos * 100) / 100,
      duration_secs: Math.round(dur),
      playback_rate: safeRate(video.playbackRate),
    };
  }

  function isElementVisible(el) {
    if (!el || !el.isConnected) return false;
    const r = el.getBoundingClientRect();
    return r.width > 40 && r.height > 40 && r.bottom > 0 && r.top < window.innerHeight;
  }

  // Remember the most recently played <video> so Facebook/multi-video pages stay locked to it when paused
  let lastPlayedVideo = null;
  let hasPlayedAnyVideo = false;
  let lastUrlSeen = location.href;

  function checkNavigationReset() {
    if (location.href !== lastUrlSeen) {
      lastUrlSeen = location.href;
      if (isFacebookHost) {
        if (!lastPlayedVideo || !lastPlayedVideo.isConnected) {
          lastPlayedVideo = null;
          hasPlayedAnyVideo = false;
        }
      }
    }
  }

  function pickFacebookVideo() {
    checkNavigationReset();
    const videos = Array.from(document.querySelectorAll('video')).filter((v) => v.isConnected);
    if (!videos.length) {
      lastPlayedVideo = null;
      hasPlayedAnyVideo = false;
      return null;
    }

    // 1. Actively playing & unmuted video (prefer visible)
    const playingUnmuted = videos.filter(
      (v) => !v.paused && !v.ended && !v.muted && v.volume > 0 && v.readyState >= 2
    );
    if (playingUnmuted.length) {
      const vis = playingUnmuted.find(isElementVisible);
      lastPlayedVideo = vis || playingUnmuted[0];
      hasPlayedAnyVideo = true;
      return lastPlayedVideo;
    }

    // 2. Actively playing visible video (even if muted on autoplay)
    const playingVis = videos.find(
      (v) => !v.paused && !v.ended && v.readyState >= 2 && isElementVisible(v)
    );
    if (playingVis) {
      lastPlayedVideo = playingVis;
      hasPlayedAnyVideo = true;
      return lastPlayedVideo;
    }

    // 3. Previously played video that is still in the DOM (user paused it)
    if (lastPlayedVideo && lastPlayedVideo.isConnected && hasPlayedAnyVideo) {
      return lastPlayedVideo;
    }

    // 4. Dedicated watch/reel page video that has already started playing
    if (hasPlayedAnyVideo) {
      const started = videos.find((v) => v.currentTime > 0 && !v.ended && isElementVisible(v));
      if (started) {
        lastPlayedVideo = started;
        return started;
      }
    }
    return null;
  }

  // ------------------------------------------------------------------ Site Readers

  function getSpotifyState() {
    const shuf = document.querySelector('[data-testid="control-button-shuffle"]');
    const rep = document.querySelector('[data-testid="control-button-repeat"]');
    const like =
      document.querySelector('[data-testid="add-button"][aria-checked]') ||
      document.querySelector('[data-testid="now-playing-widget"] button[aria-checked]') ||
      document.querySelector('[data-testid="NowPlayingBar"] button[aria-checked]') ||
      document.querySelector(
        'footer button[aria-label*="Like"], footer button[aria-label*="Save"], footer button[aria-label*="Remove from"]'
      );
    const playBtn = document.querySelector('[data-testid="control-button-playpause"]');
    const nextBtn = document.querySelector('[data-testid="control-button-skip-forward"]');
    const prevBtn = document.querySelector('[data-testid="control-button-skip-back"]');
    const progressEl = document.querySelector('[data-testid="playback-progressbar"]');

    const title =
      document
        .querySelector('[data-testid="context-item-info-title"] a, [data-testid="context-item-link"]')
        ?.textContent?.trim() || '';
    const artist = Array.from(
      document.querySelectorAll('[data-testid="context-item-info-subtitles"] a')
    )
      .map((a) => a.textContent?.trim())
      .filter(Boolean)
      .join(', ');
    const artwork_url = document.querySelector('[data-testid="cover-art-image"]')?.src || '';

    const posTxt = document.querySelector('[data-testid="playback-position"]')?.textContent || '';
    const durTxt = document.querySelector('[data-testid="playback-duration"]')?.textContent || '';
    const position_secs = parseClockSecs(posTxt);
    const duration_secs = parseClockSecs(durTxt);

    const playLabel = (playBtn?.getAttribute('aria-label') || '').toLowerCase();
    const is_playing =
      playLabel.includes('pause') ||
      playLabel.includes('tạm dừng') ||
      playLabel.includes('暂停') ||
      playLabel.includes('pausa');

    const shufActive = shuf
      ? shuf.getAttribute('aria-checked') === 'true' || isPressed(shuf)
      : false;
    let repeat = 0;
    if (rep) {
      const ariaChecked = (rep.getAttribute('aria-checked') || '').toLowerCase();
      const label = (rep.getAttribute('aria-label') || '').toLowerCase();
      if (
        ariaChecked === 'mixed' ||
        label.includes('repeat one') ||
        label.includes('lặp lại một') ||
        label.includes('1')
      ) {
        repeat = 2;
      } else if (ariaChecked === 'true' || isPressed(rep)) {
        repeat = 1;
      }
    }
    const liked = like
      ? like.getAttribute('aria-checked') === 'true' || isPressed(like)
      : null;

    return {
      source: 'spotify',
      has_media: Boolean(title && playBtn),
      is_short: false,
      video_id: null,
      title,
      artist,
      album: '',
      artwork_url,
      is_playing,
      muted: false,
      position_secs,
      duration_secs,
      playback_rate: 1.0,
      can_shuffle: Boolean(shuf),
      can_repeat: Boolean(rep),
      can_like: Boolean(like),
      shuffle: shuf ? shufActive : null,
      repeat: rep ? repeat : null,
      liked,
      playBtn,
      nextBtn,
      prevBtn,
      progressEl,
      shufEl: shuf,
      repEl: rep,
      likeEl: like,
    };
  }

  function getYtmState() {
    const shuf = document.querySelector(
      'ytmusic-player-bar .shuffle button, ytmusic-player-bar yt-icon-button.shuffle, ytmusic-player-bar tp-yt-paper-icon-button.shuffle, ytmusic-player-bar button[aria-label*="Shuffle" i], ytmusic-player-bar button[aria-label*="Phát ngẫu nhiên" i], ytmusic-player-bar button[aria-label*="Trộn" i]'
    );
    let rep = document.querySelector(
      'ytmusic-player-bar .repeat button, ytmusic-player-bar yt-icon-button.repeat, ytmusic-player-bar tp-yt-paper-icon-button.repeat, ytmusic-player-bar button[aria-label*="Repeat" i], ytmusic-player-bar button[aria-label*="Phát lại" i], ytmusic-player-bar button[aria-label*="Lặp" i], ytmusic-player-bar button[aria-label*="循环"], ytmusic-player-bar button[aria-label*="重复"]'
    );
    if (!rep && shuf) {
      const btns = Array.from(
        document.querySelectorAll(
          'ytmusic-player-bar .right-controls-buttons button, ytmusic-player-bar .right-controls-buttons yt-icon-button'
        )
      );
      const idx = btns.indexOf(shuf);
      if (idx > 0) {
        const cand = btns[idx - 1];
        const lbl = (cand?.getAttribute('aria-label') || '').toLowerCase();
        if (
          !lbl.includes('mute') &&
          !lbl.includes('volume') &&
          !lbl.includes('tắt tiếng') &&
          !lbl.includes('âm lượng')
        ) {
          rep = cand;
        }
      }
    }
    const like = document.querySelector(
      'ytmusic-player-bar #like-button-renderer #button-shape-like button, ytmusic-player-bar yt-button-shape#button-shape-like button'
    );
    const playBtn = document.querySelector(
      'ytmusic-player-bar #play-pause-button button, ytmusic-player-bar #play-pause-button'
    );
    const nextBtn = document.querySelector(
      'ytmusic-player-bar .next-button button, ytmusic-player-bar .next-button'
    );
    const prevBtn = document.querySelector(
      'ytmusic-player-bar .previous-button button, ytmusic-player-bar .previous-button'
    );
    const video = document.querySelector('video.html5-main-video, video');

    const title =
      document.querySelector('ytmusic-player-bar .title')?.textContent?.trim() ||
      stripNotifPrefix(document.title).replace(/\s*-\s*YouTube Music$/i, '').trim();
    const bylineEl = document.querySelector('ytmusic-player-bar .byline');
    let artist = '';
    if (bylineEl) {
      const firstLink = bylineEl.querySelector('a');
      artist = (firstLink?.textContent || bylineEl.textContent || '')
        .split('•')[0]
        .trim();
    }
    const linkHref =
      document.querySelector('ytmusic-player-bar a.ytp-title-link')?.href ||
      document.querySelector('ytmusic-player-bar .title a')?.href ||
      location.href;
    const video_id = extractYtVideoId(linkHref) || extractYtVideoId(location.href);
    const imgSrc = document.querySelector('ytmusic-player-bar img.image')?.src || '';
    const artwork_url =
      imgSrc && imgSrc.startsWith('https://')
        ? imgSrc
        : video_id
          ? `https://i.ytimg.com/vi/${video_id}/hqdefault.jpg`
          : '';

    const meta = video_id ? ytMetaById.get(video_id) : null;
    if (video_id && meta) {
      void maybeFetchYouTubeCaptions(video_id, title || meta.title);
    }
    const adShowing = isYouTubeAdShowing();
    let metrics = readVideoMetrics(video);
    if (adShowing) {
      const saved = video_id ? lastGoodYtMetricsByVid.get(video_id) : null;
      metrics = saved
        ? { ...saved, is_playing: false }
        : {
            is_playing: false,
            muted: metrics.muted,
            position_secs: 0,
            duration_secs: meta?.lengthSeconds ? Math.round(meta.lengthSeconds) : 0,
            playback_rate: 1.0,
          };
    } else if (video_id && metrics.duration_secs > 0) {
      lastGoodYtMetricsByVid.set(video_id, metrics);
      if (lastGoodYtMetricsByVid.size > 12) {
        const oldest = lastGoodYtMetricsByVid.keys().next().value;
        if (oldest) lastGoodYtMetricsByVid.delete(oldest);
      }
    }
    const has_media = Boolean(title && (video || metrics.duration_secs > 0 || metrics.is_playing));

    let repeat = 0;
    const bar = document.querySelector('ytmusic-player-bar');
    const repMode = (
      bar?.getAttribute('repeat-mode_') ||
      bar?.getAttribute('repeat-mode') ||
      ''
    ).toUpperCase();
    if (repMode === 'ONE') {
      repeat = 2;
    } else if (repMode === 'ALL') {
      repeat = 1;
    } else if (repMode === 'NONE') {
      repeat = 0;
    } else if (rep) {
      const lbl = (rep.getAttribute('aria-label') || '').toLowerCase();
      if (lbl.includes('one') || lbl.includes('một') || lbl.includes('1')) repeat = 2;
      else if (lbl.includes('all') || lbl.includes('tất cả')) repeat = 1;
      else if (lbl.includes('off') || lbl.includes('tắt')) repeat = 0;
      else if (isPressed(rep)) repeat = 1;
    }

    const liked = like ? isPressed(like) : null;
    return {
      source: 'ytmusic',
      has_media,
      is_short: false,
      video_id,
      title,
      artist,
      album: '',
      artwork_url,
      ...metrics,
      can_shuffle: Boolean(shuf),
      can_repeat: Boolean(rep),
      can_like: Boolean(like),
      shuffle: shuf ? isPressed(shuf) : null,
      repeat: rep ? repeat : null,
      liked,
      videoEl: video,
      playBtn,
      nextBtn,
      prevBtn,
      shufEl: shuf,
      repEl: rep,
      likeEl: like,
    };
  }

  function getYouTubeState() {
    const isShorts = location.pathname.startsWith('/shorts/');
    const isWatch = location.pathname.startsWith('/watch') || location.pathname.startsWith('/live/');
    const shuf = document.querySelector(
      '#playlist-actions button[aria-label*="Shuffle"], #playlist button[aria-label*="Shuffle"], #playlist button[aria-label*="Phát ngẫu nhiên"], #playlist button[aria-label*="Trộn"]'
    );
    const repBtn = document.querySelector(
      '#playlist-actions button[aria-label*="Loop"], #playlist button[aria-label*="Loop"], #playlist button[aria-label*="Lặp"], ytd-playlist-loop-button-renderer button'
    );
    const like = document.querySelector(
      'ytd-watch-metadata like-button-view-model button, #segmented-like-button button'
    );
    const video = isShorts
      ? document.querySelector('ytd-reel-video-renderer[is-active] video, video.html5-main-video, video')
      : document.querySelector('video.html5-main-video, video');
    const playBtn = document.querySelector('.ytp-play-button');
    const nextBtn = document.querySelector('.ytp-next-button');
    const prevBtn = document.querySelector('.ytp-prev-button');

    const video_id = extractYtVideoId(location.href);
    const meta = video_id ? ytMetaById.get(video_id) : null;
    if (video_id && meta) {
      void maybeFetchYouTubeCaptions(video_id, meta.title);
    }
    let title = '';
    let artist = '';
    if (isShorts) {
      title =
        document
          .querySelector(
            'ytd-reel-video-renderer[is-active] h2, ytd-reel-video-renderer[is-active] .ytShortsVideoTitleViewModelShortsVideoTitle'
          )
          ?.textContent?.trim() || '';
      artist =
        document
          .querySelector(
            'ytd-reel-video-renderer[is-active] ytd-channel-name a, ytd-reel-video-renderer[is-active] .ytReelChannelBarViewModelChannelName a'
          )
          ?.textContent?.trim() || '';
    } else {
      title =
        document
          .querySelector(
            'ytd-watch-metadata h1 yt-formatted-string, h1.ytd-watch-metadata, #title h1 yt-formatted-string'
          )
          ?.textContent?.trim() || '';
      artist =
        document
          .querySelector(
            'ytd-watch-metadata ytd-channel-name #text a, #owner ytd-channel-name a, ytd-watch-metadata ytd-channel-name a'
          )
          ?.textContent?.trim() || '';
    }
    // Prefer authoritative player metadata when SPA DOM hasn't refreshed after video_id change
    const switchedVid =
      Boolean(video_id) &&
      Boolean(lastPushedYtSnapshot.video_id) &&
      video_id !== lastPushedYtSnapshot.video_id;
    if (meta && meta.title && (!title || (switchedVid && title === lastPushedYtSnapshot.title))) {
      title = meta.title;
    }
    if (meta && meta.author && (!artist || switchedVid)) {
      artist = meta.author;
    }
    if (!title) {
      const docTitle = stripNotifPrefix(document.title)
        .replace(/\s*-\s*YouTube$/i, '')
        .trim();
      if (docTitle && docTitle.toLowerCase() !== 'youtube') {
        title = docTitle;
      }
    }

    // SPA navigation guard: don't emit mismatched (new video_id + stale previous title) before metadata arrives
    if (switchedVid && !meta && title && title === lastPushedYtSnapshot.title) {
      requestYtPlayerMeta();
      return null;
    }

    const adShowing = isYouTubeAdShowing();
    let metrics = readVideoMetrics(video);
    if (adShowing) {
      const saved = video_id ? lastGoodYtMetricsByVid.get(video_id) : null;
      metrics = saved
        ? { ...saved, is_playing: false }
        : {
            is_playing: false,
            muted: metrics.muted,
            position_secs: 0,
            duration_secs: meta?.lengthSeconds ? Math.round(meta.lengthSeconds) : 0,
            playback_rate: 1.0,
          };
    } else {
      if (metrics.duration_secs <= 0 && meta?.lengthSeconds > 0) {
        metrics.duration_secs = Math.round(meta.lengthSeconds);
      }
      if (video_id && metrics.duration_secs > 0) {
        lastGoodYtMetricsByVid.set(video_id, metrics);
        if (lastGoodYtMetricsByVid.size > 12) {
          const oldest = lastGoodYtMetricsByVid.keys().next().value;
          if (oldest) lastGoodYtMetricsByVid.delete(oldest);
        }
      }
    }
    if (video_id && title) {
      lastPushedYtSnapshot = { video_id, title };
    }
    const artwork_url = video_id ? `https://i.ytimg.com/vi/${video_id}/hqdefault.jpg` : '';
    // Advertise as a media tab on watch/shorts/live pages with a loaded video_id or active playback
    const has_media = Boolean(
      title &&
        ((video && (metrics.is_playing || metrics.duration_secs > 0)) ||
          ((isWatch || isShorts) && Boolean(video_id)))
    );

    let repeat = 0;
    if (video?.loop) {
      repeat = 2;
    } else if (repBtn && isPressed(repBtn)) {
      repeat = 1;
    }

    const liked = like ? isPressed(like) : null;
    return {
      source: 'youtube',
      has_media,
      is_short: isShorts,
      video_id,
      title,
      artist,
      album: '',
      artwork_url,
      ...metrics,
      can_shuffle: Boolean(shuf),
      can_repeat: Boolean(repBtn || video),
      can_like: Boolean(like),
      shuffle: shuf ? isPressed(shuf) : null,
      repeat,
      liked,
      videoEl: video,
      playBtn,
      nextBtn,
      prevBtn,
      shufEl: shuf,
      repEl: repBtn,
      likeEl: like,
    };
  }

  function getSoundCloudState() {
    const shuf = document.querySelector('.playControls__shuffle .shuffleControl, button.shuffleControl');
    const rep = document.querySelector('.playControls__repeat .repeatControl, button.repeatControl');
    const like = document.querySelector(
      '.playControls__soundBadge .playbackSoundBadge__like, .playControls button.sc-button-like'
    );
    const playBtn = document.querySelector('.playControls .playControl');
    const nextBtn = document.querySelector('.playControls .skipControl__next');
    const prevBtn = document.querySelector('.playControls .skipControl__previous');
    const progressEl = document.querySelector('.playbackTimeline__progressWrapper');

    const title =
      document
        .querySelector('.playbackSoundBadge__titleLink span[aria-hidden="true"], .playbackSoundBadge__titleLink')
        ?.textContent?.trim() || '';
    const artist =
      document.querySelector('.playbackSoundBadge__lightLink')?.textContent?.trim() || '';
    let artwork_url = '';
    const artEl = document.querySelector('.playbackSoundBadge__avatar .sc-artwork');
    if (artEl) {
      const bg = getComputedStyle(artEl).backgroundImage || '';
      const m = bg.match(/url\(["']?(https:\/\/[^"')]+)["']?\)/i);
      if (m) artwork_url = m[1];
    }

    const posTxt =
      document.querySelector('.playbackTimeline__timePassed span[aria-hidden="true"]')?.textContent || '';
    const durTxt =
      document.querySelector('.playbackTimeline__duration span[aria-hidden="true"]')?.textContent || '';
    const is_playing = Boolean(playBtn && playBtn.classList.contains('playing'));

    let repeat = 0;
    if (rep) {
      const cls = (rep.className || '').toLowerCase();
      if (cls.includes('m-one')) repeat = 2;
      else if (cls.includes('m-all') || cls.includes('m-active') || isPressed(rep)) repeat = 1;
    }

    const liked = like
      ? like.classList.contains('sc-button-selected') || isPressed(like)
      : null;
    const shufActive = shuf
      ? shuf.classList.contains('m-shuffling') || isPressed(shuf)
      : false;

    return {
      source: 'soundcloud',
      has_media: Boolean(title && playBtn),
      is_short: false,
      video_id: null,
      title,
      artist,
      album: '',
      artwork_url,
      is_playing,
      muted: false,
      position_secs: parseClockSecs(posTxt),
      duration_secs: parseClockSecs(durTxt),
      playback_rate: 1.0,
      can_shuffle: Boolean(shuf),
      can_repeat: Boolean(rep),
      can_like: Boolean(like),
      shuffle: shuf ? shufActive : null,
      repeat: rep ? repeat : null,
      liked,
      playBtn,
      nextBtn,
      prevBtn,
      progressEl,
      shufEl: shuf,
      repEl: rep,
      likeEl: like,
    };
  }

  function getFacebookState() {
    const video = pickFacebookVideo();
    if (!video) {
      return {
        source: 'facebook',
        has_media: false,
        is_short: false,
        video_id: null,
        title: '',
        artist: '',
        album: '',
        artwork_url: '',
        is_playing: false,
        muted: false,
        position_secs: 0,
        duration_secs: 0,
        playback_rate: 1.0,
        can_shuffle: false,
        can_repeat: false,
        can_like: false,
        shuffle: null,
        repeat: null,
        liked: null,
        videoEl: null,
      };
    }

    const metrics = readVideoMetrics(video);
    const isReel =
      location.pathname.startsWith('/reel') ||
      location.pathname.includes('/reels/') ||
      (metrics.duration_secs > 0 && metrics.duration_secs < 60);

    let title = '';
    let artist = '';
    const container =
      video.closest('[role="dialog"], [role="article"], [data-pagelet*="Video"], [data-pagelet*="Watch"]') ||
      video.parentElement?.parentElement;
    if (container) {
      const authorEl = container.querySelector('h2 a strong, h3 a strong, a[role="link"] strong span, h2 a span');
      if (authorEl) artist = authorEl.textContent?.trim() || '';
      const headingEl = container.querySelector(
        '[data-ad-preview="message"], div[dir="auto"] > span, h1'
      );
      const rawText = headingEl?.textContent?.trim() || '';
      if (rawText && rawText.length >= 2) {
        title = rawText.split('\n')[0].trim().slice(0, 110);
      }
    }

    if (!title) {
      const cleanDoc = stripNotifPrefix(document.title)
        .replace(/\s*[|\-•]\s*Facebook$/i, '')
        .trim();
      title =
        cleanDoc && cleanDoc.toLowerCase() !== 'facebook' && cleanDoc.toLowerCase() !== 'watch'
          ? cleanDoc
          : artist
            ? `${artist} · Video`
            : 'Facebook Video';
    }

    let poster = video.poster && video.poster.startsWith('https://') ? video.poster : '';
    if (!poster && container) {
      const imgs = Array.from(container.querySelectorAll('img[src^="https://"]'));
      const large = imgs.find((im) => im.naturalWidth >= 90 && im.naturalHeight >= 90);
      const any = large || imgs.find((im) => im.naturalWidth >= 32 && im.naturalHeight >= 32);
      if (any?.src) {
        poster = any.src;
      }
    }

    return {
      source: 'facebook',
      has_media: true,
      is_short: isReel,
      video_id: null,
      title,
      artist,
      album: '',
      artwork_url: poster,
      ...metrics,
      can_shuffle: false,
      can_repeat: false,
      can_like: false,
      shuffle: null,
      repeat: null,
      liked: null,
      videoEl: video,
    };
  }

  function readSiteState() {
    if (isSpotifyHost) return getSpotifyState();
    if (isYtmHost) return getYtmState();
    if (isYouTubeHost) return getYouTubeState();
    if (isSoundCloudHost) return getSoundCloudState();
    if (isFacebookHost) return getFacebookState();
    return null;
  }

  // ------------------------------------------------------------------ State Push & Commands

  let lastPayloadSig = '';
  let lastPushAt = 0;

  async function pushState(force = false) {
    if (!chrome?.runtime?.id) return;
    const raw = readSiteState();
    if (!raw) return;

    const payload = {
      source: raw.source,
      has_media: Boolean(raw.has_media),
      is_short: Boolean(raw.is_short),
      video_id: raw.video_id || null,
      title: raw.title || '',
      artist: raw.artist || '',
      album: raw.album || '',
      artwork_url: raw.artwork_url || '',
      is_playing: Boolean(raw.is_playing),
      muted: Boolean(raw.muted),
      position_secs: Number(raw.position_secs || 0),
      duration_secs: Number(raw.duration_secs || 0),
      playback_rate: Number(raw.playback_rate || 1.0),
      shuffle: raw.shuffle,
      repeat: raw.repeat,
      liked: raw.liked,
      can_shuffle: Boolean(raw.can_shuffle),
      can_repeat: Boolean(raw.can_repeat),
      can_like: Boolean(raw.can_like),
    };

    const now = Date.now();
    // Quantize position to 0.5s for change detection so idle jitter doesn't spam IPC
    const sigObj = {
      ...payload,
      position_secs: Math.round(payload.position_secs * 2) / 2,
    };
    const sig = JSON.stringify(sigObj);
    const keepaliveDue = payload.has_media && now - lastPushAt >= 8000;
    if (!force && !keepaliveDue && sig === lastPayloadSig) return;

    lastPayloadSig = sig;
    lastPushAt = now;
    try {
      await chrome.runtime.sendMessage({ type: 'rustamic-tab-state', payload });
    } catch {
      // Service worker asleep or reloading
    }
  }

  function seekProgressElement(progressEl, secs, dur) {
    if (!progressEl || !Number.isFinite(dur) || dur <= 0) return false;
    const rect = progressEl.getBoundingClientRect();
    if (rect.width <= 0) return false;
    const ratio = Math.max(0, Math.min(1, secs / dur));
    const clientX = rect.left + rect.width * ratio;
    const clientY = rect.top + rect.height * 0.5;
    for (const type of ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click']) {
      progressEl.dispatchEvent(
        new MouseEvent(type, { bubbles: true, cancelable: true, clientX, clientY })
      );
    }
    return true;
  }

  const onMessageListener = (msg, _sender, sendResponse) => {
    if (msg?.type === 'rustamic-config') {
      if (typeof msg.ytAdblock === 'boolean') {
        setYouTubeAdblock(msg.ytAdblock);
      }
      sendResponse({ ok: true });
      return true;
    }
    if (msg?.type === 'rustamic-ping-state') {
      void pushState(true);
      sendResponse({ ok: true });
      return true;
    }
    if (msg?.type !== 'rustamic-cmd') return false;

    const st = readSiteState();
    if (!st) {
      sendResponse({ ok: false });
      return true;
    }

    let ok = false;
    const cmd = msg.cmd;
    if (cmd === 'toggle_play') {
      if (st.videoEl && (isFacebookHost || !st.playBtn)) {
        if (st.videoEl.paused || st.videoEl.ended) {
          st.videoEl.play().catch(() => {});
        } else {
          st.videoEl.pause();
        }
        ok = true;
      } else if (st.playBtn) {
        ok = clickVisible(st.playBtn);
      } else if (st.videoEl) {
        if (st.videoEl.paused || st.videoEl.ended) {
          st.videoEl.play().catch(() => {});
        } else {
          st.videoEl.pause();
        }
        ok = true;
      }
    } else if (cmd === 'next') {
      if (st.nextBtn) {
        ok = clickVisible(st.nextBtn);
      } else if (st.videoEl && Number.isFinite(st.videoEl.duration) && st.videoEl.duration > 0) {
        st.videoEl.currentTime = Math.min(st.videoEl.duration, st.videoEl.currentTime + 10);
        ok = true;
      }
    } else if (cmd === 'previous') {
      if (st.videoEl && st.videoEl.currentTime > 4 && (!st.prevBtn || isYouTubeHost)) {
        st.videoEl.currentTime = 0;
        ok = true;
      } else if (st.prevBtn) {
        ok = clickVisible(st.prevBtn);
      } else if (st.videoEl) {
        st.videoEl.currentTime = Math.max(0, st.videoEl.currentTime - 10);
        ok = true;
      }
    } else if (cmd === 'seek') {
      const target = Number(msg.value);
      if (Number.isFinite(target) && target >= 0) {
        if (st.videoEl) {
          const maxDur = Number.isFinite(st.videoEl.duration) && st.videoEl.duration > 0
            ? st.videoEl.duration
            : target;
          st.videoEl.currentTime = Math.max(0, Math.min(maxDur, target));
          ok = true;
        } else if (st.progressEl) {
          ok = seekProgressElement(st.progressEl, target, st.duration_secs);
        }
      }
    } else if (cmd === 'toggle_shuffle') {
      ok = clickVisible(st.shufEl);
    } else if (cmd === 'cycle_repeat') {
      if (st.repEl) {
        ok = clickVisible(st.repEl);
      } else if (st.videoEl) {
        st.videoEl.loop = !st.videoEl.loop;
        ok = true;
      }
    } else if (cmd === 'toggle_like') {
      ok = clickVisible(st.likeEl);
    }

    setTimeout(() => void pushState(true), 120);
    setTimeout(() => void pushState(true), 450);
    sendResponse({ ok });
    return true;
  };
  chrome.runtime.onMessage.addListener(onMessageListener);
  cleanupCallbacks.push(() => {
    try {
      chrome.runtime.onMessage.removeListener(onMessageListener);
    } catch {
      // Context already invalidated
    }
  });

  // Capture-phase media events: immediate state updates for any <video>/<audio> on the page
  for (const ev of ['play', 'playing', 'pause', 'ended', 'seeked', 'ratechange', 'volumechange', 'loadedmetadata', 'durationchange']) {
    const handler = (e) => {
      const target = e.target;
      if (target instanceof HTMLVideoElement || target instanceof HTMLAudioElement) {
        if (ev === 'play' || ev === 'playing') {
          lastPlayedVideo = target;
          hasPlayedAnyVideo = true;
        }
        void pushState(ev === 'play' || ev === 'pause' || ev === 'seeked' || ev === 'ended');
      }
    };
    document.addEventListener(ev, handler, true);
    cleanupCallbacks.push(() => document.removeEventListener(ev, handler, true));
  }

  let debounceTimer = null;
  const observer = new MutationObserver(() => {
    if (ytAdblockEnabled) {
      sweepYouTubeAds();
    }
    if (debounceTimer) clearTimeout(debounceTimer);
    debounceTimer = setTimeout(() => void pushState(false), 320);
  });
  if (document.body) {
    observer.observe(document.body, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ['aria-pressed', 'aria-checked', 'aria-label', 'class', 'repeat-mode_'],
    });
    cleanupCallbacks.push(() => observer.disconnect());
  }

  // Instant SPA navigation sync (YouTube video changes update URL & artwork immediately)
  if (isYouTubeHost) {
    const onYtNav = () => {
      requestYtPlayerMeta();
      void pushState(true);
      setTimeout(() => {
        requestYtPlayerMeta();
        void pushState(true);
      }, 350);
    };
    window.addEventListener('yt-navigate-finish', onYtNav);
    cleanupCallbacks.push(() => window.removeEventListener('yt-navigate-finish', onYtNav));
  }
  const onPopState = () => {
    setTimeout(() => void pushState(true), 150);
  };
  window.addEventListener('popstate', onPopState);
  cleanupCallbacks.push(() => window.removeEventListener('popstate', onPopState));

  void pushState(true);
  const pollTimer = setInterval(() => {
    const st = readSiteState();
    if (st && (st.is_playing || st.has_media)) {
      void pushState(false);
    }
  }, 2000);
  cleanupCallbacks.push(() => clearInterval(pollTimer));
})();
