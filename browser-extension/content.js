(() => {
  const host = location.hostname.toLowerCase();
  const isYouTubeHost = host.includes('youtube.com');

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

    // Click any visible skip button immediately
    const skipBtn = document.querySelector(
      '.ytp-skip-ad-button, .ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-ad-skip-button-slot button, button.ytp-skip-ad-button__text'
    );
    if (skipBtn && skipBtn.offsetParent !== null) {
      skipBtn.click();
      reportAdBlocked();
    }

    // Dismiss anti-adblock popup dialog if one appears and keep playback moving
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

  function getSpotifyState() {
    const shuf = document.querySelector('[data-testid="control-button-shuffle"]');
    const rep = document.querySelector('[data-testid="control-button-repeat"]');
    const like =
      document.querySelector('[data-testid="add-button"][aria-checked]') ||
      document.querySelector('[data-testid="now-playing-widget"] button[aria-checked]') ||
      document.querySelector('[data-testid="NowPlayingBar"] button[aria-checked]') ||
      document.querySelector('footer button[aria-label*="Like"], footer button[aria-label*="Save"], footer button[aria-label*="Remove from"]');

    const shufActive = shuf ? (shuf.getAttribute('aria-checked') === 'true' || isPressed(shuf)) : false;
    let repeat = 0;
    if (rep) {
      const ariaChecked = (rep.getAttribute('aria-checked') || '').toLowerCase();
      const label = (rep.getAttribute('aria-label') || '').toLowerCase();
      if (ariaChecked === 'mixed' || label.includes('repeat one') || label.includes('lặp lại một') || label.includes('1')) {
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
      can_shuffle: Boolean(shuf),
      can_repeat: Boolean(rep),
      can_like: Boolean(like),
      shuffle: shuf ? shufActive : null,
      repeat: rep ? repeat : null,
      liked,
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
        document.querySelectorAll('ytmusic-player-bar .right-controls-buttons button, ytmusic-player-bar .right-controls-buttons yt-icon-button')
      );
      const idx = btns.indexOf(shuf);
      if (idx > 0) {
        const cand = btns[idx - 1];
        const lbl = (cand?.getAttribute('aria-label') || '').toLowerCase();
        if (!lbl.includes('mute') && !lbl.includes('volume') && !lbl.includes('tắt tiếng') && !lbl.includes('âm lượng')) {
          rep = cand;
        }
      }
    }
    const like = document.querySelector(
      'ytmusic-player-bar #like-button-renderer #button-shape-like button, ytmusic-player-bar yt-button-shape#button-shape-like button'
    );

    let repeat = 0;
    const bar = document.querySelector('ytmusic-player-bar');
    const repMode = (bar?.getAttribute('repeat-mode_') || bar?.getAttribute('repeat-mode') || '').toUpperCase();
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
      can_shuffle: Boolean(shuf),
      can_repeat: Boolean(rep),
      can_like: Boolean(like),
      shuffle: shuf ? isPressed(shuf) : null,
      repeat: rep ? repeat : null,
      liked,
      shufEl: shuf,
      repEl: rep,
      likeEl: like,
    };
  }

  function getYouTubeState() {
    const shuf = document.querySelector(
      '#playlist-actions button[aria-label*="Shuffle"], #playlist button[aria-label*="Shuffle"], #playlist button[aria-label*="Phát ngẫu nhiên"], #playlist button[aria-label*="Trộn"]'
    );
    const repBtn = document.querySelector(
      '#playlist-actions button[aria-label*="Loop"], #playlist button[aria-label*="Loop"], #playlist button[aria-label*="Lặp"], ytd-playlist-loop-button-renderer button'
    );
    const like = document.querySelector('ytd-watch-metadata like-button-view-model button, #segmented-like-button button');
    const video = document.querySelector('video.html5-main-video');

    let repeat = 0;
    if (video?.loop) {
      repeat = 2;
    } else if (repBtn && isPressed(repBtn)) {
      repeat = 1;
    }

    const liked = like ? isPressed(like) : null;
    return {
      source: 'youtube',
      can_shuffle: Boolean(shuf),
      can_repeat: Boolean(repBtn || video),
      can_like: Boolean(like),
      shuffle: shuf ? isPressed(shuf) : null,
      repeat,
      liked,
      shufEl: shuf,
      repEl: repBtn,
      likeEl: like,
      videoEl: video,
    };
  }

  function getSoundCloudState() {
    const shuf = document.querySelector('.playControls__shuffle .shuffleControl, button.shuffleControl');
    const rep = document.querySelector('.playControls__repeat .repeatControl, button.repeatControl');
    const like = document.querySelector('.playControls__soundBadge .playbackSoundBadge__like, .playControls button.sc-button-like');

    let repeat = 0;
    if (rep) {
      const cls = (rep.className || '').toLowerCase();
      if (cls.includes('m-one')) repeat = 2;
      else if (cls.includes('m-all') || cls.includes('m-active') || isPressed(rep)) repeat = 1;
    }

    const liked = like
      ? like.classList.contains('sc-button-selected') || isPressed(like)
      : null;
    const shufActive = shuf ? shuf.classList.contains('m-shuffling') || isPressed(shuf) : false;

    return {
      source: 'soundcloud',
      can_shuffle: Boolean(shuf),
      can_repeat: Boolean(rep),
      can_like: Boolean(like),
      shuffle: shuf ? shufActive : null,
      repeat: rep ? repeat : null,
      liked,
      shufEl: shuf,
      repEl: rep,
      likeEl: like,
    };
  }

  function readSiteState() {
    if (host.includes('open.spotify.com')) return getSpotifyState();
    if (host.includes('music.youtube.com')) return getYtmState();
    if (host.includes('youtube.com')) return getYouTubeState();
    if (host.includes('soundcloud.com')) return getSoundCloudState();
    return null;
  }

  let lastJson = '';
  async function pushState(force = false) {
    if (!chrome?.runtime?.id) return;
    const raw = readSiteState();
    if (!raw) return;
    const payload = {
      source: raw.source,
      shuffle: raw.shuffle,
      repeat: raw.repeat,
      liked: raw.liked,
      can_shuffle: raw.can_shuffle,
      can_repeat: raw.can_repeat,
      can_like: raw.can_like,
    };
    const json = JSON.stringify(payload);
    if (!force && json === lastJson) return;
    lastJson = json;
    try {
      await chrome.runtime.sendMessage({ type: 'rustamic-state', payload });
    } catch {
      // Service worker asleep or reloading
    }
  }

  chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
    if (msg?.type === 'rustamic-config') {
      if (typeof msg.ytAdblock === 'boolean') {
        setYouTubeAdblock(msg.ytAdblock);
      }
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
    if (msg.cmd === 'toggle_shuffle') {
      ok = clickVisible(st.shufEl);
    } else if (msg.cmd === 'cycle_repeat') {
      if (st.repEl) {
        ok = clickVisible(st.repEl);
      } else if (st.videoEl) {
        st.videoEl.loop = !st.videoEl.loop;
        ok = true;
      }
    } else if (msg.cmd === 'toggle_like') {
      ok = clickVisible(st.likeEl);
    }
    setTimeout(() => void pushState(true), 180);
    sendResponse({ ok });
    return true;
  });

  let debounceTimer = null;
  const observer = new MutationObserver(() => {
    if (ytAdblockEnabled) {
      sweepYouTubeAds();
    }
    if (debounceTimer) clearTimeout(debounceTimer);
    debounceTimer = setTimeout(() => void pushState(false), 300);
  });
  if (document.body) {
    observer.observe(document.body, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ['aria-pressed', 'aria-checked', 'aria-label', 'class', 'repeat-mode_'],
    });
  }

  void pushState(true);
  setInterval(() => void pushState(false), 5000);
})();
