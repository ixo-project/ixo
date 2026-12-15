(() => {
  if (!/(^|\.)youtube\.com$/.test(location.hostname)) return;
  const keys = ['adPlacements', 'playerAds', 'adSlots', 'adBreakHeartbeatParams'];
  const prune = (obj) => {
    if (obj && typeof obj === 'object') {
      for (const key of keys) if (key in obj) delete obj[key];
      if (obj.playerResponse && typeof obj.playerResponse === 'object') prune(obj.playerResponse);
    }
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
  let initial = prune(window.ytInitialPlayerResponse);
  Object.defineProperty(window, 'ytInitialPlayerResponse', {
    configurable: true,
    get: () => initial,
    set: (value) => {
      initial = prune(value);
    },
  });
})();
