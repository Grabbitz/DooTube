(() => {
  'use strict';

  const segmentSelector = 'ytd-transcript-segment-renderer, yt-transcript-segment-view-model, transcript-segment-view-model';
  const timeSelector = '.segment-timestamp, .ytTranscriptSegmentViewModelTimestamp, .ytwTranscriptSegmentViewModelTimestamp';
  const textSelector = '.segment-text, .ytTranscriptSegmentViewModelText, .ytAttributedStringHost[role="text"]';
  const panelSelector = 'ytd-engagement-panel-section-list-renderer[target-id="engagement-panel-searchable-transcript"], ytd-transcript-renderer, ytd-transcript-search-panel-renderer';
  const relevantSelector = `${panelSelector}, ${segmentSelector}, #description, ytd-video-description-transcript-section-renderer`;
  const knownPanels = new WeakMap();

  function parseTime(value) {
    const parts = value.trim().split(':');
    if (parts.length < 2 || parts.length > 3 || parts.some(part => !/^\d+$/.test(part))) return null;
    const numbers = parts.map(Number);
    if (numbers.slice(1).some(number => number >= 60)) return null;
    return numbers.reduce((total, number) => total * 60 + number, 0);
  }

  function videoId() {
    const url = new URL(location.href);
    return url.pathname === '/watch' ? url.searchParams.get('v') : null;
  }

  function readSegments() {
    return Array.from(document.querySelectorAll(segmentSelector), row => {
      if (row.closest('[hidden], [aria-hidden="true"], [visibility="ENGAGEMENT_PANEL_VISIBILITY_HIDDEN"]')) return null;
      const timestamp = row.querySelector(timeSelector)?.textContent.trim();
      const text = row.querySelector(textSelector)?.textContent.replace(/\s+/g, ' ').trim();
      const seconds = timestamp ? parseTime(timestamp) : null;
      return text && seconds !== null ? { timestamp, text, seconds } : null;
    }).filter(Boolean);
  }

  globalThis.DT.register('transcript', ctx => {
    const id = videoId();
    if (!ctx.settings.transcriptEnabled || !id) return;
    const signal = ctx.signal;
    const current = () => !signal.aborted && videoId() === id;
    const panel = () => document.querySelector(panelSelector);
    const initialPanel = panel();
    const initial = readSegments();
    const signature = segments => JSON.stringify(segments.map(({ timestamp, text }) => [timestamp, text]));
    const verifiedPanel = initialPanel && (knownPanels.get(initialPanel) === id ||
      initialPanel.getAttribute('video-id') === id || initialPanel.getAttribute('data-video-id') === id);
    let waitingForFresh = initial.length > 0 && !verifiedPanel;
    let entries = [];
    let lastSignature = '';
    let requestPending = false;
    let page = 0;
    let observedPanel = initialPanel;

    const host = document.createElement('aside');
    host.setAttribute('aria-label', 'Transcript tools');
    const shadow = host.attachShadow({ mode: 'open' });
    const style = document.createElement('style');
    style.textContent = `
      :host { position: fixed; right: 18px; bottom: 24px; z-index: 2000; color-scheme: dark; font: 13px/1.45 system-ui, sans-serif; font-family: var(--dootube-content-font, system-ui, sans-serif); color: #eaf3ff; --accent: var(--dootube-accent, 56 199 255); --dt-ease: cubic-bezier(0.16, 1, 0.3, 1); }
      * { box-sizing: border-box; }
      @keyframes dt-panel-in { from { opacity: 0; transform: translateY(10px) scale(0.97); } to { opacity: 1; transform: translateY(0) scale(1); } }
      @keyframes dt-reveal { from { opacity: 0; transform: translateY(6px); } to { opacity: 1; transform: translateY(0); } }
      details { width: min(370px, calc(100vw - 36px)); background: #0d1320; border: 1px solid rgb(var(--accent) / 0.25); border-radius: 12px; box-shadow: 0 12px 35px #000a; overflow: hidden; animation: dt-panel-in 0.28s var(--dt-ease) both; transition: border-color 0.2s var(--dt-ease); }
      details[open] { border-color: rgb(var(--accent) / 0.42); }
      details[open] .body { animation: dt-reveal 0.22s var(--dt-ease) both; }
      summary { cursor: pointer; padding: 12px 15px; font-weight: 700; letter-spacing: .03em; transition: background-color 0.16s var(--dt-ease), color 0.16s var(--dt-ease); }
      summary:hover { background: rgb(var(--accent) / 0.08); }
      .body { padding: 0 15px 15px; }
      p { color: #9eb2cc; margin: 0 0 10px; }
      input { width: 100%; background: #141f33; border: 1px solid #283b56; border-radius: 6px; color: #eff6ff; padding: 8px; font: inherit; transition: border-color 0.18s var(--dt-ease), background-color 0.18s var(--dt-ease); }
      input:focus { border-color: rgb(var(--accent) / 0.7); }
      .actions { display: flex; gap: 6px; flex-wrap: wrap; margin: 9px 0; }
      button { background: #1a2942; color: #eaf3ff; border: 1px solid #283b56; border-radius: 6px; padding: 6px 9px; font: inherit; cursor: pointer; transition: background-color 0.16s var(--dt-ease), border-color 0.16s var(--dt-ease), transform 0.14s var(--dt-ease), opacity 0.16s var(--dt-ease); }
      button:hover:not(:disabled) { background: rgb(var(--accent) / 0.16); border-color: rgb(var(--accent) / 0.45); }
      button:active:not(:disabled) { transform: scale(0.97); }
      button:focus-visible, input:focus-visible, summary:focus-visible { outline: 2px solid rgb(var(--accent)); outline-offset: 2px; }
      button:disabled { opacity: .5; cursor: default; }
      .results { max-height: min(38vh, 300px); overflow-y: auto; }
      .row { display: flex; width: 100%; text-align: left; align-items: baseline; gap: 10px; border: 0; border-radius: 6px; border-top: 1px solid #1e2d45; background: none; padding: 8px 4px; transition: background-color 0.15s var(--dt-ease), transform 0.16s var(--dt-ease); }
      .row:hover:not(:disabled) { background: rgb(var(--accent) / 0.1); transform: translateX(3px); }
      .row:active:not(:disabled) { transform: translateX(1px) scale(0.99); }
      .time { color: rgb(var(--accent)); font-variant-numeric: tabular-nums; flex: none; transition: color 0.15s var(--dt-ease); }
      .row:hover .time { color: inherit; }
      .status { min-height: 1.4em; margin: 8px 0 0; white-space: pre-wrap; overflow-wrap: anywhere; }
      .summary-text { max-height: 180px; overflow: auto; white-space: pre-wrap; overflow-wrap: anywhere; margin: 8px 0 0; animation: dt-reveal 0.24s var(--dt-ease) both; }
      @media (prefers-reduced-motion: reduce) {
        *, *::before, *::after { animation-duration: 0.01ms !important; animation-iteration-count: 1 !important; transition-duration: 0.01ms !important; }
      }
    `;
    shadow.append(style);
    const details = document.createElement('details');
    const heading = document.createElement('summary');
    heading.textContent = 'Transcript tools';
    const body = document.createElement('div');
    body.className = 'body';
    const help = document.createElement('p');
    help.textContent = 'Open YouTube’s “Show transcript” panel below the video. Transcript text appears here when available.';
    const search = document.createElement('input');
    search.type = 'search';
    search.placeholder = 'Search transcript';
    search.setAttribute('aria-label', 'Search transcript');
    const actions = document.createElement('div');
    actions.className = 'actions';
    const button = label => {
      const element = document.createElement('button');
      element.type = 'button';
      element.textContent = label;
      actions.append(element);
      return element;
    };
    const openNative = button('Open YouTube transcript');
    const copyPlain = button('Copy transcript');
    const copyTimed = button('Copy transcript with times');
    const summarize = ctx.settings.summaryEnabled ? button('Summarize…') : null;
    const results = document.createElement('div');
    results.className = 'results';
    const previous = document.createElement('button');
    previous.type = 'button';
    previous.textContent = 'Previous lines';
    const more = document.createElement('button');
    more.type = 'button';
    more.textContent = 'Next lines';
    const status = document.createElement('p');
    status.className = 'status';
    status.setAttribute('role', 'status');
    const summaryText = document.createElement('div');
    summaryText.className = 'summary-text';
    body.append(help, search, actions, results, previous, more, status, summaryText);
    details.append(heading, body);
    shadow.append(details);
    document.documentElement.append(host);

    function findNativeButton() {
      const buttons = Array.from(document.querySelectorAll('button, ytd-button-renderer'));
      return buttons.find(element => element.closest?.('ytd-video-description-transcript-section-renderer')) ||
        buttons.find(element => {
          const label = (element.getAttribute('aria-label') || element.textContent || '').trim();
          return /^(show transcript|แสดงข้อความถอดเสียง|แสดงทรานสคริปต์)$/i.test(label);
        });
    }
    function setEnabled() {
      copyPlain.disabled = !entries.length;
      copyTimed.disabled = !entries.length;
      if (summarize) summarize.disabled = !entries.length || requestPending;
    }
    function render() {
      results.replaceChildren();
      const query = search.value.trim().toLocaleLowerCase();
      let matches = 0;
      for (let index = 0; index < entries.length; index++) {
        const entry = entries[index];
        if (!entry.text.toLocaleLowerCase().includes(query)) continue;
        matches++;
        if (matches <= page * 100 || matches > (page + 1) * 100) continue;
        const row = document.createElement('button');
        row.type = 'button';
        row.className = 'row';
        row.dataset.index = String(index);
        const time = document.createElement('span');
        time.className = 'time';
        time.textContent = entry.timestamp;
        const text = document.createElement('span');
        text.textContent = entry.text;
        row.append(time, text);
        results.append(row);
      }
      previous.hidden = page === 0;
      more.hidden = matches <= (page + 1) * 100;
      if (entries.length && !matches) status.textContent = 'No matching transcript lines.';
      setEnabled();
    }
    function refresh(roots) {
      if (!current()) return;
      if (roots && !roots.some(root => root === document.documentElement ||
        root.matches?.(relevantSelector) || root.closest?.(relevantSelector) ||
        root.querySelector?.(relevantSelector) || root === observedPanel?.parentElement)) return;
      openNative.hidden = !findNativeButton();
      const next = readSegments();
      const nextSignature = signature(next);
      if (waitingForFresh) {
        if (next.length) {
          status.textContent = 'Close and reopen YouTube’s transcript panel to load it for this video.';
          return;
        }
        waitingForFresh = false;
      }
      if (nextSignature === lastSignature) return;
      entries = next;
      observedPanel = panel();
      if (entries.length && observedPanel) knownPanels.set(observedPanel, id);
      lastSignature = nextSignature;
      page = 0;
      summaryText.textContent = '';
      status.textContent = entries.length ? `${entries.length} transcript lines loaded.` : 'Transcript not available yet. Open or reopen YouTube’s transcript panel.';
      render();
    }
    results.addEventListener('click', event => {
      const row = event.target.closest('.row');
      if (!row || !results.contains(row) || !current()) return;
      const entry = entries[Number(row.dataset.index)];
      if (!entry) return;
      const player = document.querySelector('#movie_player');
      if (player && (player.classList?.contains('ad-showing') || player.classList?.contains('ad-interrupting'))) {
        status.textContent = 'Cannot seek during an ad.';
        return;
      }
      const video = document.querySelector('video.html5-main-video');
      if (!video) {
        status.textContent = 'Video player is not available yet.';
        return;
      }
      video.currentTime = entry.seconds;
      status.textContent = `Jumped to ${entry.timestamp}.`;
    }, { signal });
    previous.addEventListener('click', () => {
      if (page > 0) page--;
      render();
    }, { signal });
    more.addEventListener('click', () => {
      page++;
      render();
    }, { signal });
    openNative.addEventListener('click', () => {
      if (!current()) return;
      const nativeButton = findNativeButton();
      if (nativeButton) (nativeButton.querySelector('button') || nativeButton).click();
      else status.textContent = 'YouTube’s Show transcript button is not available yet.';
    }, { signal });
    search.addEventListener('input', () => {
      page = 0;
      status.textContent = '';
      render();
    }, { signal });
    async function copy(event, withTimes) {
      if (!event.isTrusted || !current() || !entries.length) return;
      const text = entries.map(entry => withTimes ? `${entry.timestamp} ${entry.text}` : entry.text).join('\n');
      try {
        const response = await ctx.request({ type: 'copy', id, text });
        if (current()) status.textContent = response?.ok ? 'Copied to clipboard.' : `Copy failed: ${response?.error || 'Clipboard unavailable.'}`;
      } catch (error) {
        if (current()) status.textContent = `Copy failed: ${error.message || 'Clipboard unavailable.'}`;
      }
    }
    copyPlain.addEventListener('click', event => copy(event, false), { signal });
    copyTimed.addEventListener('click', event => copy(event, true), { signal });
    if (summarize) summarize.addEventListener('click', async event => {
      if (!event.isTrusted || !current() || !entries.length || requestPending) return;
      const endpoint = String(ctx.settings.endpoint || '').trim();
      const model = String(ctx.settings.model || '').trim();
      if (!endpoint || !model) {
        status.textContent = 'Configure a summary endpoint and model in DooTube settings first.';
        return;
      }
      const transcript = entries.map(entry => `${entry.timestamp} ${entry.text}`).join('\n');
      requestPending = true;
      setEnabled();
      summaryText.textContent = '';
      status.textContent = 'Requesting summary…';
      try {
        const response = await ctx.request({ type: 'summary', transcript, endpoint, id });
        if (!current()) return;
        if (response?.ok && typeof response.text === 'string') {
          summaryText.textContent = response.text;
          status.textContent = 'Summary ready.';
        } else {
          status.textContent = `Summary failed: ${response?.error || 'No response from DooTube.'}`;
        }
      } catch (error) {
        if (current()) status.textContent = `Summary failed: ${error.message || 'DooTube unavailable.'}`;
      } finally {
        requestPending = false;
        if (current()) setEnabled();
      }
    }, { signal });
    setEnabled();
    status.textContent = waitingForFresh ? 'Reopen YouTube’s transcript panel to load it for this video.' : 'Transcript not available yet. Open YouTube’s transcript panel.';
    ctx.onChange(refresh);
    const cleanup = () => host.remove();
    signal.addEventListener('abort', cleanup, { once: true });
    return cleanup;
  });
})();
