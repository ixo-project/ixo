(() => {
  if (!/(^|\.)youtube\.com$/.test(location.hostname)) return;
  if (window.__ixoYtStealth) return;
  window.__ixoYtStealth = true;

  // Pre-seed YouTube's ad-status bait globals at document_start so inline probes
  // see ads as healthy even before the local 200 OK surrogate scripts execute.
  try {
    if (typeof window.google_ad_status === 'undefined') {
      window.google_ad_status = 1;
    }
    if (!window.adsbygoogle) {
      const stub = [];
      stub.loaded = true;
      stub.push = function () {
        return 0;
      };
      window.adsbygoogle = stub;
    }
  } catch (_) {}

  // Mask `.toString()` on patched built-ins so integrity checks see `[native code]`.
  const nativeToStringMap = new WeakMap();
  const origFnToString = Function.prototype.toString;
  const registerNativeMask = (fn, origFn, fallbackName) => {
    try {
      const nativeStr =
        typeof origFn === 'function'
          ? origFnToString.call(origFn)
          : `function ${fallbackName}() { [native code] }`;
      nativeToStringMap.set(fn, nativeStr);
      if (typeof origFn === 'function') {
        const nameDesc = Object.getOwnPropertyDescriptor(origFn, 'name');
        if (nameDesc) {
          Object.defineProperty(fn, 'name', {
            value: nameDesc.value,
            configurable: true,
          });
        }
        const lenDesc = Object.getOwnPropertyDescriptor(origFn, 'length');
        if (lenDesc) {
          Object.defineProperty(fn, 'length', {
            value: lenDesc.value,
            configurable: true,
          });
        }
      }
    } catch (_) {}
    return fn;
  };
  try {
    const maskedToString = function toString() {
      if (typeof this === 'function' && nativeToStringMap.has(this)) {
        return nativeToStringMap.get(this);
      }
      return origFnToString.apply(this, arguments);
    };
    registerNativeMask(maskedToString, origFnToString, 'toString');
    Object.defineProperty(Function.prototype, 'toString', {
      value: maskedToString,
      writable: true,
      configurable: true,
    });
  } catch (_) {}

  const adKeys = [
    'adPlacements',
    'playerAds',
    'adSlots',
    'adBreakHeartbeatParams',
    'adBreakParams',
    'adBlockEnforcement',
  ];
  const adRendererRe =
    /^(adSlot|inFeedAd|displayAd|promoted|compactPromoted|bannerPromo|brandVideo|statementBanner|feedAd|sparkleAd|searchPyv|primetimePromo|mealbarPromo|videoMastheadAd)/i;

  const hasAdRendererKey = (obj) => {
    if (!obj || typeof obj !== 'object') return false;
    for (const k in obj) {
      if (adRendererRe.test(k)) return true;
    }
    return false;
  };

  const isEnforcementAction = (action) => {
    if (!action || typeof action !== 'object') return false;
    const popup = action.openPopupAction && action.openPopupAction.popup;
    if (!popup || typeof popup !== 'object') return false;
    if (popup.enforcementMessageViewModel || popup.bkaEnforcementMessageViewModel) return true;
    const dlg = popup.confirmDialogRenderer || popup.upsellDialogRenderer;
    if (dlg && (dlg.bkaEnforcementMessageViewModel || dlg.enforcementMessageViewModel)) {
      return true;
    }
    return false;
  };

  const stripEnforcement = (obj) => {
    if (!obj || typeof obj !== 'object') return;
    const msgRenderers = obj.auxiliaryUi && obj.auxiliaryUi.messageRenderers;
    if (msgRenderers && typeof msgRenderers === 'object') {
      if ('bkaEnforcementMessageViewModel' in msgRenderers) {
        delete msgRenderers.bkaEnforcementMessageViewModel;
      }
      if ('enforcementMessageViewModel' in msgRenderers) {
        delete msgRenderers.enforcementMessageViewModel;
      }
    }
    if ('bkaEnforcementMessageViewModel' in obj) delete obj.bkaEnforcementMessageViewModel;
    if ('enforcementMessageViewModel' in obj) delete obj.enforcementMessageViewModel;
    const errScreen =
      obj.playabilityStatus &&
      obj.playabilityStatus.errorScreen &&
      obj.playabilityStatus.errorScreen.playerErrorMessageRenderer;
    if (errScreen && typeof errScreen === 'object') {
      if (errScreen.bkaEnforcementMessageViewModel || errScreen.enforcementMessageViewModel) {
        delete errScreen.bkaEnforcementMessageViewModel;
        delete errScreen.enforcementMessageViewModel;
      }
    }
  };

  const isAdRichItem = (item) =>
    Boolean(item && item.richItemRenderer && hasAdRendererKey(item.richItemRenderer.content));

  const isAdRichSection = (item) =>
    Boolean(
      item && item.richSectionRenderer && hasAdRendererKey(item.richSectionRenderer.content)
    );

  const isDirectAdItem = (item) => hasAdRendererKey(item);

  const cleanSectionItems = (arr) => {
    if (!Array.isArray(arr) || arr.length === 0) return;
    let write = 0;
    for (let i = 0; i < arr.length; i++) {
      const it = arr[i];
      if (isDirectAdItem(it) || isAdRichItem(it) || isAdRichSection(it)) continue;
      arr[write++] = it;
    }
    if (write !== arr.length) arr.length = write;
  };

  const cleanRichGridList = (list) => {
    if (!Array.isArray(list) || list.length === 0) return;

    let hasAd = false;
    for (let i = 0; i < list.length; i++) {
      const it = list[i];
      if (isAdRichItem(it) || isAdRichSection(it) || isDirectAdItem(it)) {
        hasAd = true;
      } else if (it && it.itemSectionRenderer && Array.isArray(it.itemSectionRenderer.contents)) {
        cleanSectionItems(it.itemSectionRenderer.contents);
      }
    }
    if (!hasAd) return;

    // Partition items into runs separated by non-ad barriers (e.g. Shorts shelf).
    // Track how many ad cards were stripped from each run (`deficit`) so we can
    // backfill the exact count from real videos after the shelf, keeping every
    // row above Shorts/shelves completely filled (no trailing blank column).
    const segments = [{ items: [], deficit: 0, barrier: null }];
    for (let i = 0; i < list.length; i++) {
      const it = list[i];
      if (!it || typeof it !== 'object') continue;
      if (isAdRichItem(it)) {
        segments[segments.length - 1].deficit++;
        continue;
      }
      if (isAdRichSection(it) || isDirectAdItem(it)) {
        continue;
      }
      if (it.richItemRenderer) {
        segments[segments.length - 1].items.push(it);
      } else {
        segments[segments.length - 1].barrier = it;
        segments.push({ items: [], deficit: 0, barrier: null });
      }
    }

    for (let s = 0; s < segments.length - 1; s++) {
      const seg = segments[s];
      if (!seg.barrier || !seg.barrier.richSectionRenderer) continue;
      let need = seg.deficit;
      let donorIdx = s + 1;
      while (need > 0 && donorIdx < segments.length) {
        const donor = segments[donorIdx];
        while (need > 0 && donor.items.length > 0) {
          seg.items.push(donor.items.shift());
          donor.deficit++;
          need--;
        }
        if (donor.barrier && donor.barrier.continuationItemRenderer) break;
        donorIdx++;
      }
    }

    const rebuilt = [];
    for (let s = 0; s < segments.length; s++) {
      const seg = segments[s];
      for (let j = 0; j < seg.items.length; j++) rebuilt.push(seg.items[j]);
      if (seg.barrier) rebuilt.push(seg.barrier);
    }
    list.length = 0;
    for (let i = 0; i < rebuilt.length; i++) list.push(rebuilt[i]);
  };

  const cleanRichGrid = (grid) => {
    if (!grid || typeof grid !== 'object') return;
    if (grid.masthead && hasAdRendererKey(grid.masthead)) {
      delete grid.masthead;
    }
    if (Array.isArray(grid.contents)) cleanRichGridList(grid.contents);
  };

  const cleanSectionList = (sl) => {
    const contents = sl && sl.contents;
    if (!Array.isArray(contents)) return;
    cleanSectionItems(contents);
    for (let i = 0; i < contents.length; i++) {
      const isr = contents[i] && contents[i].itemSectionRenderer;
      if (isr && Array.isArray(isr.contents)) cleanSectionItems(isr.contents);
    }
  };

  const cleanBrowseTabs = (tabs) => {
    if (!Array.isArray(tabs)) return;
    for (let i = 0; i < tabs.length; i++) {
      const content = tabs[i] && tabs[i].tabRenderer && tabs[i].tabRenderer.content;
      if (!content || typeof content !== 'object') continue;
      if (content.richGridRenderer) cleanRichGrid(content.richGridRenderer);
      if (content.sectionListRenderer) cleanSectionList(content.sectionListRenderer);
    }
  };

  const cleanActions = (actions) => {
    if (!Array.isArray(actions)) return;
    let write = 0;
    for (let i = 0; i < actions.length; i++) {
      const a = actions[i];
      if (isEnforcementAction(a)) continue;
      if (a && typeof a === 'object') {
        const reload = a.reloadContinuationItemsCommand;
        if (reload && Array.isArray(reload.continuationItems)) {
          cleanRichGridList(reload.continuationItems);
        }
        const append = a.appendContinuationItemsAction;
        if (append && Array.isArray(append.continuationItems)) {
          cleanRichGridList(append.continuationItems);
        }
      }
      actions[write++] = a;
    }
    if (write !== actions.length) actions.length = write;
  };

  const prune = (obj) => {
    try {
      if (!obj || typeof obj !== 'object') return obj;
      if (Array.isArray(obj)) {
        if (obj.length <= 8) {
          for (let i = 0; i < obj.length; i++) {
            const el = obj[i];
            if (el && typeof el === 'object' && ('playerResponse' in el || 'response' in el)) {
              prune(el);
            }
          }
        }
        return obj;
      }
      for (const key of adKeys) {
        if (key in obj) delete obj[key];
      }
      stripEnforcement(obj);
      if (obj.playerResponse && typeof obj.playerResponse === 'object') {
        prune(obj.playerResponse);
      }
      if (obj.response && typeof obj.response === 'object') {
        prune(obj.response);
      }
      if (obj.contents && typeof obj.contents === 'object') {
        const c = obj.contents;
        if (c.twoColumnBrowseResultsRenderer) {
          cleanBrowseTabs(c.twoColumnBrowseResultsRenderer.tabs);
        }
        if (c.singleColumnBrowseResultsRenderer) {
          cleanBrowseTabs(c.singleColumnBrowseResultsRenderer.tabs);
        }
        if (
          c.twoColumnSearchResultsRenderer &&
          c.twoColumnSearchResultsRenderer.primaryContents &&
          c.twoColumnSearchResultsRenderer.primaryContents.sectionListRenderer
        ) {
          cleanSectionList(c.twoColumnSearchResultsRenderer.primaryContents.sectionListRenderer);
        }
        if (
          c.twoColumnWatchNextResults &&
          c.twoColumnWatchNextResults.secondaryResults &&
          c.twoColumnWatchNextResults.secondaryResults.secondaryResults &&
          Array.isArray(c.twoColumnWatchNextResults.secondaryResults.secondaryResults.results)
        ) {
          cleanSectionItems(
            c.twoColumnWatchNextResults.secondaryResults.secondaryResults.results
          );
        }
      }
      if (Array.isArray(obj.onResponseReceivedActions)) {
        cleanActions(obj.onResponseReceivedActions);
      }
      if (Array.isArray(obj.onResponseReceivedEndpoints)) {
        cleanActions(obj.onResponseReceivedEndpoints);
      }
    } catch (_) {}
    return obj;
  };

  const origJsonParse = JSON.parse;
  const wrappedParse = function parse(...args) {
    return prune(origJsonParse.apply(this, args));
  };
  registerNativeMask(wrappedParse, origJsonParse, 'parse');
  JSON.parse = wrappedParse;

  const origResponseJson = Response.prototype.json;
  const wrappedJson = function json(...args) {
    return origResponseJson.apply(this, args).then(prune);
  };
  registerNativeMask(wrappedJson, origResponseJson, 'json');
  Response.prototype.json = wrappedJson;

  try {
    const desc = Object.getOwnPropertyDescriptor(XMLHttpRequest.prototype, 'response');
    if (desc && typeof desc.get === 'function') {
      const seen = new WeakSet();
      const origGet = desc.get;
      const wrappedGet = function () {
        const val = origGet.call(this);
        if (this.responseType === 'json' && val && typeof val === 'object' && !seen.has(val)) {
          seen.add(val);
          prune(val);
        }
        return val;
      };
      registerNativeMask(wrappedGet, origGet, 'get response');
      Object.defineProperty(XMLHttpRequest.prototype, 'response', {
        configurable: true,
        enumerable: desc.enumerable,
        get: wrappedGet,
      });
    }
  } catch (_) {}

  const hookWindowProp = (prop) => {
    try {
      let current = prune(window[prop]);
      Object.defineProperty(window, prop, {
        configurable: true,
        enumerable: true,
        get: () => current,
        set: (value) => {
          current = prune(value);
        },
      });
    } catch (_) {}
  };
  hookWindowProp('ytInitialPlayerResponse');
  hookWindowProp('ytInitialData');

  // Lightweight fallback: if YouTube renders an already-cached enforcement dialog
  // (`ytd-enforcement-message-view-model`), dismiss it and resume playback cleanly.
  const dismissEnforcementOverlay = () => {
    try {
      const el = document.querySelector('ytd-enforcement-message-view-model');
      if (!el) return;
      const dialog = el.closest('tp-yt-paper-dialog') || el;
      dialog.remove();
      const backdrops = document.querySelectorAll('tp-yt-iron-overlay-backdrop');
      for (const bd of backdrops) {
        if (bd.opened || bd.hasAttribute('opened')) bd.remove();
      }
      if (document.body && document.body.style.overflow === 'hidden') {
        document.body.style.overflow = '';
      }
      const video = document.querySelector('video.html5-main-video');
      if (video && video.paused && !video.ended && video.readyState >= 2) {
        video.play().catch(() => {});
      }
    } catch (_) {}
  };

  try {
    const attachObserver = () => {
      const root = document.documentElement || document.body;
      if (!root) return;
      dismissEnforcementOverlay();
      const obs = new MutationObserver((mutations) => {
        for (let i = 0; i < mutations.length; i++) {
          const added = mutations[i].addedNodes;
          for (let j = 0; j < added.length; j++) {
            const node = added[j];
            if (node.nodeType !== 1) continue;
            const tag = node.tagName;
            if (
              tag === 'YTD-ENFORCEMENT-MESSAGE-VIEW-MODEL' ||
              tag === 'TP-YT-PAPER-DIALOG' ||
              (node.querySelector && node.querySelector('ytd-enforcement-message-view-model'))
            ) {
              dismissEnforcementOverlay();
              return;
            }
          }
        }
      });
      obs.observe(root, { childList: true, subtree: true });
    };
    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', attachObserver, { once: true });
    } else {
      attachObserver();
    }
  } catch (_) {}
})();
