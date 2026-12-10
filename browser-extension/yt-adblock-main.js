(() => {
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
    if (enabled && current) {
      stripPlayerAds(current);
    }
    try {
      Object.defineProperty(window, 'ytInitialPlayerResponse', {
        configurable: true,
        enumerable: true,
        get() {
          return current;
        },
        set(val) {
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
      if (!enabled) return res;

      let url = '';
      try {
        url = typeof input === 'string' ? input : (input?.url || '');
      } catch {
        return res;
      }

      if (!url.includes('/youtubei/v1/player')) {
        return res;
      }

      try {
        const cloned = res.clone();
        const data = await cloned.json();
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
