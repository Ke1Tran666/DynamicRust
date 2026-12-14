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

    const metrics = readVideoMetrics(video);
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
    if (!title) {
      const docTitle = stripNotifPrefix(document.title)
        .replace(/\s*-\s*YouTube$/i, '')
        .trim();
      if (docTitle && docTitle.toLowerCase() !== 'youtube') {
        title = docTitle;
      }
    }

    const metrics = readVideoMetrics(video);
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
      void pushState(true);
      setTimeout(() => void pushState(true), 350);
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
