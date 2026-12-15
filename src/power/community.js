(() => {
  'use strict';
  DT.register('community', ctx => {
    const { settings, signal } = ctx;
    if (!settings.dislikes) return;
    let id = '', generation = 0, text = '', notice = null;
    const currentId = () => {
      const url = new URL(location.href);
      return url.pathname === '/watch' ? (url.searchParams.get('v') || '') : '';
    };
    function render() {
      const player = document.querySelector('#movie_player');
      const owner = document.querySelector('ytd-watch-flexy');
      const anchor = document.querySelector('ytd-watch-metadata #top-level-buttons-computed, ytd-watch-flexy #top-level-buttons-computed, #below #actions');
      if (!text || !anchor || !player || player.classList.contains('ad-showing') || currentId() !== id || owner?.getAttribute('video-id') !== id) { notice?.remove(); return; }
      if (!notice) {
        notice = document.createElement('span');
        notice.className = 'dt-community-status';
        notice.setAttribute('role', 'status');
        notice.style.cssText = 'display:inline-block;margin:0 8px;color:var(--yt-spec-text-secondary,#aaa);font:12px/1.4 Arial,sans-serif;vertical-align:middle';
      }
      if (notice.textContent !== text) notice.textContent = text;
      if (notice.parentElement !== anchor) anchor.appendChild(notice);
    }
    function sync() {
      const next = currentId();
      if (next !== id) {
        id = next; text = ''; const requestId = id, requestGeneration = ++generation;
        if (/^[A-Za-z0-9_-]{11}$/.test(id)) ctx.request({ type: 'dislikes', id }).then(response => {
          if (signal.aborted || generation !== requestGeneration || currentId() !== requestId) return;
          text = response?.ok && Number.isSafeInteger(response.count) && response.count >= 0
            ? `Dislikes: ${new Intl.NumberFormat().format(response.count)}`
            : `Dislikes unavailable${response?.error ? ': ' + response.error : ''}`;
          render();
        }).catch(() => {
          if (signal.aborted || generation !== requestGeneration || currentId() !== requestId) return;
          text = 'Dislikes unavailable'; render();
        });
      }
      render();
    }
    ctx.onChange(sync);
    signal.addEventListener('abort', () => { generation++; notice?.remove(); }, { once: true });
  });
})();
