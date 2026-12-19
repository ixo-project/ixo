// Chrome Web Store: the store's own "Add to Chrome" button calls Chrome's built-in
// installer (chrome.webstorePrivate), which needs a Chrome window that Ixo doesn't have
// and closes the whole browser on Linux. Route that button to Ixo's own installer, the
// same one the "Add to Ixo" toolbar button uses (downloads the CRX and checks its signature).
(function () {
  var host = location.hostname;
  if (host !== 'chromewebstore.google.com' &&
      !(host === 'chrome.google.com' && location.pathname.indexOf('/webstore') === 0)) return;
  var c = window.chrome;
  if (!c) return;
  var real;
  try { real = c.webstorePrivate; } catch (e) { return; }
  if (!real || real.__ixo) return;
  var shim = Object.create(real);
  var hand = function (id, cb) {
    if (typeof id === 'string') console.log('__IXO_WEBSTORE_INSTALL__:' + id);
    // Tell the store page the prompt was dismissed so its button goes back to normal;
    // Ixo shows the install progress on its Extensions page.
    var r = 'user_cancelled';
    if (typeof cb === 'function') { cb(r); return; }
    return Promise.resolve(r);
  };
  shim.beginInstallWithManifest3 = function (details, cb) { return hand(details && details.id, cb); };
  shim.install = function (id, cb) { return hand(id, typeof cb === 'function' ? cb : arguments[2]); };
  shim.completeInstall = function (id, cb) {
    if (typeof cb === 'function') { cb(); return; }
    return Promise.resolve();
  };
  Object.defineProperty(shim, '__ixo', { value: true });
  try {
    Object.defineProperty(c, 'webstorePrivate', { value: shim, configurable: true, writable: false, enumerable: true });
  } catch (e) {}
})();
