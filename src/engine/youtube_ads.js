(() => {
  if (!/(^|\.)youtube\.com$/.test(location.hostname)) return;
  const playerKeys = ['adPlacements', 'playerAds', 'adSlots', 'adBreakHeartbeatParams'];
  const isPlayerObj = (obj) =>
    obj &&
    typeof obj === 'object' &&
    ('videoDetails' in obj || 'streamingData' in obj || 'playabilityStatus' in obj);
  const prune = (obj) => {
    try {
      if (obj && typeof obj === 'object') {
        if (isPlayerObj(obj)) {
          for (const key of playerKeys) {
            if (key in obj) delete obj[key];
          }
        }
        if (obj.playerResponse && typeof obj.playerResponse === 'object') {
          prune(obj.playerResponse);
        }
      }
    } catch (_) {}
    return obj;
  };
  const parse = JSON.parse;
  JSON.parse = function (...args) {
    return prune(parse.apply(this, args));
  };
  const json = Response.prototype.json;
  Response.prototype.json = function (...args) {
    return json.apply(this, args).then(prune);
  };
  try {
    let initial = prune(window.ytInitialPlayerResponse);
    Object.defineProperty(window, 'ytInitialPlayerResponse', {
      configurable: true,
      get: () => initial,
      set: (value) => {
        initial = prune(value);
      },
    });
  } catch (_) {}
})();
