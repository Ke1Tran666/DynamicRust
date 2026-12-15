(() => {
  if (window.__rustamicMainInstalled) return;
  window.__rustamicMainInstalled = true;
  const STORAGE_KEY = 'rustamic_yt_adblock';

  function readEnabled() {
    try {
      return localStorage.getItem(STORAGE_KEY) === '1';
    } catch {
      return false;
    }
  }

  let enabled = readEnabled();

  window.addEventListener('rustamic-yt-adblock-toggle', (ev) => {
    enabled = Boolean(ev?.detail?.enabled);
  });

  let lastPublishedMeta = null;

  function extractPlayerMeta(obj) {
    if (!obj || typeof obj !== 'object') return null;
    const root = obj.playerResponse && typeof obj.playerResponse === 'object' ? obj.playerResponse : obj;
    const vd = root.videoDetails;
    const videoId = typeof vd?.videoId === 'string' && /^[A-Za-z0-9_-]{11}$/.test(vd.videoId)
      ? vd.videoId
      : null;
    if (!videoId) return null;
    const rawTracks = root?.captions?.playerCaptionsTracklistRenderer?.captionTracks;
    const captionTracks = Array.isArray(rawTracks)
      ? rawTracks
          .slice(0, 8)
          .filter((t) => typeof t?.baseUrl === 'string' && t.baseUrl.startsWith('https://'))
          .map((t) => ({
            baseUrl: t.baseUrl,
            languageCode: String(t.languageCode || ''),
            kind: String(t.kind || ''),
            name: String(t.name?.simpleText || t.name?.runs?.[0]?.text || ''),
          }))
      : [];
    const lengthSeconds = Number(vd?.lengthSeconds || 0);
    return {
      videoId,
      title: String(vd?.title || '').trim(),
      author: String(vd?.author || '').trim(),
      lengthSeconds: Number.isFinite(lengthSeconds) && lengthSeconds > 0 ? lengthSeconds : 0,
      captionTracks,
    };
  }

  function publishPlayerMeta(obj) {
    const meta = extractPlayerMeta(obj);
    if (!meta) return;
    lastPublishedMeta = meta;
    try {
      window.dispatchEvent(new CustomEvent('rustamic-yt-player-meta', { detail: meta }));
    } catch {
      // Ignore event dispatch errors
    }
  }

  window.addEventListener('rustamic-request-yt-meta', () => {
    try {
      const player = document.querySelector('#movie_player');
      if (player && typeof player.getPlayerResponse === 'function') {
        const resp = player.getPlayerResponse();
        if (resp) {
          publishPlayerMeta(resp);
          return;
        }
      }
    } catch {
      // Ignore player inspection errors
    }
    if (window.ytInitialPlayerResponse) {
      publishPlayerMeta(window.ytInitialPlayerResponse);
    } else if (lastPublishedMeta) {
      try {
        window.dispatchEvent(new CustomEvent('rustamic-yt-player-meta', { detail: lastPublishedMeta }));
      } catch {
        // Ignore
      }
    }
  });

  function stripPlayerAds(obj) {
    if (!obj || typeof obj !== 'object') return obj;
    if (Array.isArray(obj.adPlacements)) obj.adPlacements = [];
    if (Array.isArray(obj.playerAds)) obj.playerAds = [];
    if (Array.isArray(obj.adSlots)) obj.adSlots = [];
    if ('adBreakHeartbeatParams' in obj) delete obj.adBreakHeartbeatParams;
    if (obj.playerResponse && typeof obj.playerResponse === 'object') {
      stripPlayerAds(obj.playerResponse);
    }
    return obj;
  }

  function installInitialResponseTrap() {
    let current = window.ytInitialPlayerResponse;
    if (current) {
      publishPlayerMeta(current);
      if (enabled) {
        stripPlayerAds(current);
      }
    }
    try {
      Object.defineProperty(window, 'ytInitialPlayerResponse', {
        configurable: true,
        enumerable: true,
        get() {
          return current;
        },
        set(val) {
          publishPlayerMeta(val);
          current = enabled ? stripPlayerAds(val) : val;
        },
      });
    } catch {
      // Property non-configurable
    }
  }

  function installFetchHook() {
    const origFetch = window.fetch;
    if (typeof origFetch !== 'function') return;

    window.fetch = async function rustamicFetch(input, init) {
      const res = await origFetch.apply(this, arguments);

      let url = '';
      try {
        url = typeof input === 'string' ? input : (input?.url || '');
      } catch {
        return res;
      }

      if (url.includes('/api/timedtext')) {
        try {
          res
            .clone()
            .text()
            .then((body) => {
              if (!body || body.length < 20) return;
              let vid = null;
              try {
                vid = new URL(url, location.href).searchParams.get('v');
              } catch {
                // ignore
              }
              if (!vid && lastPublishedMeta?.videoId) vid = lastPublishedMeta.videoId;
              if (vid && /^[A-Za-z0-9_-]{11}$/.test(vid)) {
                window.dispatchEvent(
                  new CustomEvent('rustamic-yt-timedtext-raw', {
                    detail: { videoId: vid, url, body },
                  })
                );
              }
            })
            .catch(() => {});
        } catch {
          // Ignore clone errors
        }
        return res;
      }

      if (!url.includes('/youtubei/v1/player')) {
        return res;
      }

      if (!enabled) {
        try {
          res
            .clone()
            .json()
            .then((data) => publishPlayerMeta(data))
            .catch(() => {});
        } catch {
          // Ignore clone errors
        }
        return res;
      }

      try {
        const cloned = res.clone();
        const data = await cloned.json();
        publishPlayerMeta(data);
        const hadAds =
          (Array.isArray(data?.adPlacements) && data.adPlacements.length > 0) ||
          (Array.isArray(data?.playerAds) && data.playerAds.length > 0) ||
          (Array.isArray(data?.adSlots) && data.adSlots.length > 0);
        if (!hadAds) return res;

        stripPlayerAds(data);
        window.dispatchEvent(new CustomEvent('rustamic-yt-ad-stripped'));

        const headers = new Headers(res.headers);
        headers.delete('content-length');
        headers.delete('content-encoding');
        headers.set('content-type', 'application/json; charset=UTF-8');

        return new Response(JSON.stringify(data), {
          status: res.status,
          statusText: res.statusText,
          headers,
        });
      } catch {
        return res;
      }
    };
  }

  installInitialResponseTrap();
  installFetchHook();
})();
