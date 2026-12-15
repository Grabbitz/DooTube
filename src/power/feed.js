(() => {
  'use strict';

  DT.register('feed', (ctx) => {
    const { settings, signal } = ctx;
    const path = location.pathname;
    const search = path === '/results';
    const home = path === '/';
    const watch = path === '/watch';
    if (!settings.hideShorts && !settings.hideWatched && !settings.focusHome && !settings.focusRecs && !settings.focusComments && !settings.focusEnd && !settings.cleanSearch) return;
    const style = document.createElement('style');
    style.textContent = `
      [data-dt-feed-hidden] { display: none !important; }
      .dt-newest-videos { display:inline-block; margin:12px 0; color:var(--yt-spec-call-to-action, #3ea6ff); font-size:14px; font-weight:600; text-decoration:none; }
      .dt-newest-videos:focus-visible { outline:2px solid currentColor; outline-offset:4px; }
      ${home && settings.focusHome ? 'ytd-browse[page-subtype="home"] ytd-rich-grid-renderer, ytd-browse[page-subtype="home"] #primary { display:none !important; }' : ''}
      ${settings.focusRecs ? 'ytd-watch-next-secondary-results-renderer, ytd-watch-flexy #related { display:none !important; }' : ''}
      ${settings.focusComments ? 'ytd-comments, #comments.ytd-watch-flexy { display:none !important; }' : ''}
      ${settings.focusEnd ? '.ytp-ce-element, .ytp-endscreen-content, .html5-endscreen { display:none !important; }' : ''}
    `;
    document.documentElement.append(style);

    const cards = 'ytd-rich-item-renderer, ytd-video-renderer, ytd-grid-video-renderer, ytd-compact-video-renderer, ytd-playlist-video-renderer, ytd-reel-item-renderer, yt-lockup-view-model, yt-shorts-lockup-view-model, ytm-shorts-lockup-view-model';
    const shelves = 'ytd-reel-shelf-renderer, ytd-rich-shelf-renderer, ytd-shelf-renderer, ytd-horizontal-card-list-renderer, ytd-rich-section-renderer';
    const thresholdValue = Number(settings.watchedThreshold);
    const threshold = Number.isFinite(thresholdValue) ? Math.max(0, Math.min(100, thresholdValue)) : 90;
    const marked = new Set();
    let newestLink;

    function watched(card) {
      const badge = card.querySelector('ytd-thumbnail-overlay-bottom-panel-renderer, yt-thumbnail-badge-view-model, [aria-label="Watched" i], [aria-label="ดูแล้ว"]');
      if (badge) {
        const ariaLabel = badge.getAttribute('aria-label')?.trim().toLowerCase();
        const text = badge.textContent.trim().toLowerCase();
        if (ariaLabel === 'watched' || ariaLabel === 'ดูแล้ว' || text === 'watched' || text === 'ดูแล้ว') return true;
      }
      const progress = card.querySelector('ytd-thumbnail-overlay-resume-playback-renderer #progress, yt-thumbnail-overlay-progress-bar-view-model [role="progressbar"], #progress.ytd-thumbnail-overlay-resume-playback-renderer, .ytThumbnailOverlayProgressBarHostWatchedProgressBarSegment');
      if (!progress) return false;
      const aria = progress.getAttribute('aria-valuenow');
      const width = progress.style.width || progress.getAttribute('style')?.match(/width\s*:\s*([\d.]+%)/i)?.[1];
      const value = aria !== null && aria !== '' ? Number(aria) : width && width.endsWith('%') ? parseFloat(width) : NaN;
      return Number.isFinite(value) && value > 0 && value >= threshold;
    }

    function isShort(card) {
      return card.matches('ytd-reel-item-renderer, yt-shorts-lockup-view-model, ytm-shorts-lockup-view-model') || !!card.querySelector('a[href^="/shorts/"], a[href*="youtube.com/shorts/"], ytd-thumbnail-overlay-time-status-renderer[overlay-style="SHORTS"]');
    }

    function update(element, hide) {
      if (hide) {
        if (!element.hasAttribute('data-dt-feed-hidden')) element.setAttribute('data-dt-feed-hidden', '');
        marked.add(element);
      } else if (element.hasAttribute('data-dt-feed-hidden')) {
        element.removeAttribute('data-dt-feed-hidden');
        marked.delete(element);
      }
    }

    function scan(roots) {
      for (const element of marked) {
        if (!element.isConnected) {
          element.removeAttribute('data-dt-feed-hidden');
          marked.delete(element);
        }
      }
      if (search && settings.cleanSearch && (!newestLink || !newestLink.isConnected)) {
        const params = new URLSearchParams(location.search);
        const primary = document.querySelector('ytd-search #primary');
        if (primary && params.has('search_query')) {
          params.set('sp', 'CAISAhAB');
          newestLink = document.createElement('a');
          newestLink.className = 'dt-newest-videos';
          newestLink.textContent = 'Newest videos';
          newestLink.href = `/results?${params}`;
          primary.prepend(newestLink);
        }
      }
      const candidates = new Set();
      const guide = 'ytd-guide-entry-renderer, ytd-mini-guide-entry-renderer';
      const selector = `${cards}, ${shelves}, ${guide}`;
      for (const root of roots) {
        if (!(root instanceof Element)) continue;
        if (root.matches(selector)) candidates.add(root);
        for (let ancestor = root.parentElement?.closest(selector); ancestor; ancestor = ancestor.parentElement?.closest(selector)) candidates.add(ancestor);
        for (const element of root.querySelectorAll(selector)) candidates.add(element);
      }
      for (const element of candidates) {
        if (element.matches(guide)) {
          update(element, !!settings.hideShorts && !!element.querySelector('a[href^="/shorts"], a[href*="youtube.com/shorts"]'));
        } else if (element.matches(shelves)) {
          const shortsShelf = element.matches('ytd-reel-shelf-renderer') || !!element.querySelector('ytd-reel-item-renderer, yt-shorts-lockup-view-model, ytm-shorts-lockup-view-model') && !element.querySelector('ytd-video-renderer, ytd-grid-video-renderer, yt-lockup-view-model');
          const discoveryShelf = element.matches('ytd-reel-shelf-renderer, ytd-rich-shelf-renderer, ytd-shelf-renderer, ytd-horizontal-card-list-renderer');
          update(element, (search && settings.cleanSearch && discoveryShelf) || ((settings.hideShorts || (search && settings.cleanSearch)) && shortsShelf));
        } else {
          const recommendations = watch && !!element.closest('ytd-watch-next-secondary-results-renderer, ytd-watch-flexy #secondary');
          update(element, (settings.hideShorts && isShort(element)) || (settings.hideWatched && (home || recommendations) && watched(element)) || (search && settings.cleanSearch && isShort(element)));
        }
      }
    }
    ctx.onChange(scan);
    const cleanup = () => {
      style.remove();
      if (newestLink) newestLink.remove();
      for (const element of marked) element.removeAttribute('data-dt-feed-hidden');
      marked.clear();
    };
    signal.addEventListener('abort', cleanup, { once: true });
    return cleanup;
  });
})();
