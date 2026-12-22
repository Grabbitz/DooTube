(() => {
  'use strict';

  DT.register('dearrow', (ctx) => {
    if (!ctx.settings.dearrow) return;
    const { signal } = ctx;
    const cardSelector = 'ytd-rich-item-renderer, ytd-video-renderer, ytd-grid-video-renderer, ytd-compact-video-renderer, ytd-playlist-video-renderer, yt-lockup-view-model';
    const titleSelector = '#video-title, a#video-title-link yt-formatted-string, .yt-lockup-metadata-view-model__title span, h3 a span, h3';
    const watchTitleSelector = 'ytd-watch-metadata h1 yt-formatted-string, h1.ytd-watch-metadata yt-formatted-string';

    const cache = new Map();
    const inflight = new Set();
    const queued = new Set();
    const modifiedTitles = new Set();
    const modifiedImages = new Set();
    let flushTimer = null;
    const style = document.createElement?.('style');
    if (style) {
      style.textContent = `
        @keyframes dt-dearrow-fade { from { opacity: 0.35; } to { opacity: 1; } }
        .dt-dearrow-swap { animation: dt-dearrow-fade 0.24s cubic-bezier(0.16, 1, 0.3, 1); }
        @media (prefers-reduced-motion: reduce) { .dt-dearrow-swap { animation-duration: 0.01ms !important; } }
      `;
      document.head?.append(style);
    }
    function pulseSwap(el) {
      if (!el?.classList) return;
      el.classList.remove('dt-dearrow-swap');
      void el.offsetWidth;
      el.classList.add('dt-dearrow-swap');
    }

    function extractVideoId(href) {
      if (!href) return null;
      let url;
      try { url = new URL(href, location.origin); } catch { return null; }
      if (!['youtube.com', 'www.youtube.com', 'm.youtube.com'].includes(url.hostname)) return null;
      let id = null;
      if (url.pathname === '/watch') id = url.searchParams.get('v');
      else if (url.pathname.startsWith('/shorts/')) id = url.pathname.split('/')[2] || null;
      return id && /^[A-Za-z0-9_-]{11}$/.test(id) ? id : null;
    }

    function watchId() {
      return location.pathname === '/watch' ? extractVideoId(location.href) : null;
    }

    function restoreTitle(el) {
      if (!el || !el.hasAttribute('data-dt-dearrow-orig-title')) return;
      el.textContent = el.getAttribute('data-dt-dearrow-orig-title');
      el.removeAttribute('data-dt-dearrow-orig-title');
      el.removeAttribute('data-dt-dearrow-id');
      modifiedTitles.delete(el);
    }

    function applyTitle(el, id, title) {
      if (!el || !title) return;
      const currentId = el.getAttribute('data-dt-dearrow-id');
      if (currentId === id && el.textContent === title) return;
      if (!el.hasAttribute('data-dt-dearrow-orig-title')) {
        el.setAttribute('data-dt-dearrow-orig-title', el.textContent || '');
      }
      el.setAttribute('data-dt-dearrow-id', id);
      if (el.textContent !== title) {
        el.textContent = title;
        pulseSwap(el);
      }
      modifiedTitles.add(el);
    }

    function restoreImage(img) {
      if (!img || !img.hasAttribute('data-dt-dearrow-orig-thumb')) return;
      const orig = img.getAttribute('data-dt-dearrow-orig-thumb');
      if (orig) img.src = orig;
      img.removeAttribute('data-dt-dearrow-orig-thumb');
      img.removeAttribute('data-dt-dearrow-id');
      modifiedImages.delete(img);
    }

    function applyImage(img, id, thumbUrl) {
      if (!img || !thumbUrl) return;
      if (img.getAttribute('data-dt-dearrow-failed') === id) return;
      const currentId = img.getAttribute('data-dt-dearrow-id');
      if (currentId === id && img.src === thumbUrl) return;
      if (!img.hasAttribute('data-dt-dearrow-orig-thumb')) {
        const orig = img.getAttribute('src') || img.src || '';
        if (!orig) return;
        img.setAttribute('data-dt-dearrow-orig-thumb', orig);
      }
      img.setAttribute('data-dt-dearrow-id', id);
      if (!img.dataset.dtDearrowBound) {
        img.dataset.dtDearrowBound = '1';
        img.addEventListener('error', () => {
          const failedId = img.getAttribute('data-dt-dearrow-id');
          if (failedId) img.setAttribute('data-dt-dearrow-failed', failedId);
          restoreImage(img);
        }, { signal });
      }
      if (img.src !== thumbUrl) {
        img.src = thumbUrl;
        pulseSwap(img);
      }
      modifiedImages.add(img);
    }

    function queueLookup(id) {
      if (!id || cache.has(id) || inflight.has(id)) return;
      queued.add(id);
      if (flushTimer !== null) return;
      flushTimer = setTimeout(flush, 100);
    }

    async function flush() {
      flushTimer = null;
      if (signal.aborted || !queued.size) return;
      const batch = [...queued].slice(0, 12);
      for (const id of batch) {
        queued.delete(id);
        inflight.add(id);
      }
      if (queued.size && flushTimer === null) {
        flushTimer = setTimeout(flush, 100);
      }
      try {
        const response = await ctx.request({ type: 'dearrow', ids: batch });
        if (signal.aborted) return;
        const entries = response?.ok && response.entries ? response.entries : {};
        for (const id of batch) {
          inflight.delete(id);
          cache.set(id, entries[id] || null);
        }
        applyAll([document.documentElement]);
      } catch {
        for (const id of batch) inflight.delete(id);
      }
    }

    function updateCard(card) {
      const link = card.querySelector('a#thumbnail[href], a[href*="/watch?"], a[href*="/shorts/"]');
      const id = extractVideoId(link?.getAttribute('href') || link?.href);
      const titleEl = card.querySelector(titleSelector);
      const img = card.querySelector('ytd-thumbnail img, yt-thumbnail-view-model img, img.yt-core-image');
      if (!id) {
        restoreTitle(titleEl);
        restoreImage(img);
        return;
      }
      if (!cache.has(id)) {
        if (titleEl && titleEl.getAttribute('data-dt-dearrow-id') && titleEl.getAttribute('data-dt-dearrow-id') !== id) {
          restoreTitle(titleEl);
        }
        if (img && img.getAttribute('data-dt-dearrow-id') && img.getAttribute('data-dt-dearrow-id') !== id) {
          restoreImage(img);
        }
        queueLookup(id);
        return;
      }
      const entry = cache.get(id);
      if (entry?.title && titleEl) applyTitle(titleEl, id, entry.title);
      else restoreTitle(titleEl);
      if (entry?.thumbnail && img) applyImage(img, id, entry.thumbnail);
      else restoreImage(img);
    }

    function updateWatchTitle() {
      const id = watchId();
      const titleEl = document.querySelector(watchTitleSelector);
      if (!id || !titleEl) return;
      if (!cache.has(id)) {
        if (titleEl.getAttribute('data-dt-dearrow-id') && titleEl.getAttribute('data-dt-dearrow-id') !== id) {
          restoreTitle(titleEl);
        }
        queueLookup(id);
        return;
      }
      const entry = cache.get(id);
      if (entry?.title) applyTitle(titleEl, id, entry.title);
      else restoreTitle(titleEl);
    }

    function applyAll(roots) {
      if (signal.aborted) return;
      for (const el of modifiedTitles) {
        if (!el.isConnected) modifiedTitles.delete(el);
      }
      for (const img of modifiedImages) {
        if (!img.isConnected) modifiedImages.delete(img);
      }
      const cards = new Set();
      for (const root of roots) {
        if (!(root instanceof Element)) continue;
        if (root.matches(cardSelector)) cards.add(root);
        const parentCard = root.parentElement?.closest(cardSelector);
        if (parentCard) cards.add(parentCard);
        for (const card of root.querySelectorAll(cardSelector)) cards.add(card);
      }
      for (const card of cards) {
        if (card.parentElement?.closest(cardSelector)) continue;
        updateCard(card);
      }
      updateWatchTitle();
    }

    ctx.onChange(applyAll);
    const cleanup = () => {
      if (flushTimer !== null) {
        clearTimeout(flushTimer);
        flushTimer = null;
      }
      for (const el of [...modifiedTitles]) restoreTitle(el);
      for (const img of [...modifiedImages]) restoreImage(img);
      modifiedTitles.clear();
      modifiedImages.clear();
      style?.remove();
    };
    signal.addEventListener('abort', cleanup, { once: true });
    return cleanup;
  });
})();
