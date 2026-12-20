(() => {
  if (!/(^|\.)youtube\.com$/.test(location.hostname)) return;

  const adKeys = ['adPlacements', 'playerAds', 'adSlots', 'adBreakHeartbeatParams'];
  const adRendererRe =
    /^(adSlot|inFeedAd|displayAd|promoted|compactPromoted|bannerPromo|brandVideo|statementBanner|feedAd|sparkleAd|searchPyv|primetimePromo|mealbarPromo|videoMastheadAd)/i;

  const hasAdRendererKey = (obj) => {
    if (!obj || typeof obj !== 'object') return false;
    for (const k in obj) {
      if (adRendererRe.test(k)) return true;
    }
    return false;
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
    for (let i = 0; i < actions.length; i++) {
      const a = actions[i];
      if (!a || typeof a !== 'object') continue;
      const reload = a.reloadContinuationItemsCommand;
      if (reload && Array.isArray(reload.continuationItems)) {
        cleanRichGridList(reload.continuationItems);
      }
      const append = a.appendContinuationItemsAction;
      if (append && Array.isArray(append.continuationItems)) {
        cleanRichGridList(append.continuationItems);
      }
    }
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

  const parse = JSON.parse;
  JSON.parse = function (...args) {
    return prune(parse.apply(this, args));
  };

  const json = Response.prototype.json;
  Response.prototype.json = function (...args) {
    return json.apply(this, args).then(prune);
  };

  try {
    const desc = Object.getOwnPropertyDescriptor(XMLHttpRequest.prototype, 'response');
    if (desc && typeof desc.get === 'function') {
      const seen = new WeakSet();
      const origGet = desc.get;
      Object.defineProperty(XMLHttpRequest.prototype, 'response', {
        configurable: true,
        enumerable: desc.enumerable,
        get() {
          const val = origGet.call(this);
          if (this.responseType === 'json' && val && typeof val === 'object' && !seen.has(val)) {
            seen.add(val);
            prune(val);
          }
          return val;
        },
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
})();
