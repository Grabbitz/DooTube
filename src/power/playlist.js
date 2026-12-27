(() => {
  DT.register('playlist', ctx => {
    if (!ctx.settings.playlistTools || location.pathname !== '/playlist') return;
    const playlistId = new URL(location.href).searchParams.get('list');
    if (!playlistId) return;
    const controller = new AbortController();
    const rows = new Map();
    let running = false;
    let connecting = false;
    let cancelled = false;
    let sourceMayHaveChanged = false;
    let pending = null;
    const rowSelector = 'ytd-playlist-video-renderer, yt-lockup-view-model';

    const host = document.createElement('div');
    host.style.cssText = 'position:fixed;right:16px;bottom:16px;z-index:2147483646';
    const root = host.attachShadow({ mode: 'closed' });
    root.innerHTML = `<style>
      :host{color-scheme:light dark;font:13px system-ui,sans-serif;font-family:var(--dootube-content-font,system-ui,sans-serif);--accent:var(--dootube-accent, 56 199 255);--dt-ease:cubic-bezier(0.16,1,0.3,1)}
      @keyframes dt-panel-in{from{opacity:0;transform:translateY(10px) scale(0.97)}to{opacity:1;transform:translateY(0) scale(1)}}
      @keyframes dt-reveal{from{opacity:0;transform:translateY(4px)}to{opacity:1;transform:translateY(0)}}
      .panel{width:280px;max-width:calc(100vw - 32px);background:#0d1320;color:#eaf3ff;border:1px solid rgb(var(--accent) / 0.25);border-radius:12px;padding:12px;box-shadow:0 8px 28px #000a;box-sizing:border-box;animation:dt-panel-in 0.26s var(--dt-ease) both}
      h2{font-size:15px;margin:0 0 8px} input{box-sizing:border-box;width:100%;margin:4px 0;padding:7px;background:#141f33;color:#eff6ff;border:1px solid #283b56;border-radius:6px;transition:border-color 0.18s var(--dt-ease)}
      input:focus{border-color:rgb(var(--accent) / 0.7)}
      input:focus-visible,button:focus-visible{outline:2px solid rgb(var(--accent));outline-offset:2px}
      button{font-family:var(--dootube-content-font,revert)}
      button{margin:3px 3px 3px 0;padding:6px 8px;background:#1a2942;color:#eaf3ff;border:1px solid #283b56;border-radius:6px;cursor:pointer;transition:background-color 0.16s var(--dt-ease),border-color 0.16s var(--dt-ease),transform 0.14s var(--dt-ease),opacity 0.16s var(--dt-ease)}
      button:hover:not(:disabled){background:rgb(var(--accent) / 0.16);border-color:rgb(var(--accent) / 0.45)}
      button:active:not(:disabled){transform:scale(0.97)}
      .confirmation:not([hidden]){animation:dt-reveal 0.2s var(--dt-ease) both}
      p{margin:6px 0;line-height:1.35} .status{overflow-wrap:anywhere} small{color:#9eb2cc}
      @media (prefers-reduced-motion: reduce){*,*::before,*::after{animation-duration:0.01ms !important;animation-iteration-count:1 !important;transition-duration:0.01ms !important}}
    </style><section class="panel" aria-label="Playlist tools"><h2>Playlist tools</h2>
      <input type="search" aria-label="Search loaded playlist videos" placeholder="Search loaded videos">
      <p class="count"></p><div><button data-action="all">Select visible</button><button data-action="clear">Clear selection</button></div>
      <input class="destination" aria-label="Destination playlist URL or ID" placeholder="Destination playlist URL or ID">
      <div><button data-action="move">Move</button><button data-action="remove">Remove</button><button data-action="top">Move to top</button><button data-action="bottom">Move to bottom</button></div>
      <div><button data-action="connect">Connect Google</button><button data-action="disconnect">Disconnect</button><button data-action="cancel" disabled>Cancel operation</button></div>
      <div class="confirmation" hidden><p class="confirmation-text"></p><button data-action="confirm">Confirm</button><button data-action="dismiss">Go back</button></div>
      <p class="status" role="status" aria-live="polite">Search works on loaded rows. Connect Google for changes.</p><small>Scroll to load more. Changes use the connected Google account, which may differ from this page. Refresh to see changes.</small></section>`;
    document.body.append(host);
    const search = root.querySelector('input[type=search]');
    const destination = root.querySelector('.destination');
    const status = root.querySelector('.status');
    const count = root.querySelector('.count');
    const cancelButton = root.querySelector('[data-action=cancel]');
    const confirmation = root.querySelector('.confirmation');
    const confirmationText = root.querySelector('.confirmation-text');
    const api = async (action, data = {}) => {
      const response = await ctx.request({ type: `playlist:${action}`, playlistId, data });
      if (!response?.ok) throw new Error(response?.error || 'Playlist service unavailable.');
      return response.data;
    };
    const update = () => {
      let selected = 0, visible = 0;
      const query = search.value.trim().toLocaleLowerCase();
      for (const [row, entry] of rows) {
        if (!row.isConnected) { rows.delete(row); continue; }
        const match = !query || row.textContent.toLocaleLowerCase().includes(query);
        const display = match ? entry.display : 'none';
        if (row.style.display !== display) row.style.display = display;
        if (match) visible++;
        if (entry.box.checked) selected++;
      }
      count.textContent = `${selected} selected · ${visible} matching loaded videos`;
    };
    function rowData(row) {
      const href = row.querySelector('a[href*="/watch?"]')?.href;
      if (!href) return { videoId: null, position: -1 };
      const url = new URL(href, location.href);
      const index = url.searchParams.get('index') || row.querySelector('#index')?.textContent.trim();
      return { videoId: url.searchParams.get('v'), position: /^\d+$/.test(index || '') ? Number(index) - 1 : -1,
        list: url.searchParams.get('list') };
    }
    function identity(row) {
      const data = rowData(row);
      return `${data.videoId}|${data.position}|${data.list}`;
    }
    const checkboxStyle = document.createElement('style');
    checkboxStyle.textContent = `
      input.dt-playlist-check{appearance:none;-webkit-appearance:none;position:relative;z-index:1;flex:none;width:20px;height:20px;margin:8px;border-radius:6px;border:1.5px solid rgb(var(--dootube-accent,56 199 255) / 0.48);background:#0f1728;cursor:pointer;vertical-align:middle;transition:background-color 0.18s cubic-bezier(0.16,1,0.3,1),border-color 0.18s cubic-bezier(0.16,1,0.3,1),box-shadow 0.2s cubic-bezier(0.16,1,0.3,1),transform 0.15s cubic-bezier(0.16,1,0.3,1)}
      input.dt-playlist-check:hover{border-color:rgb(var(--dootube-accent,56 199 255) / 0.85);transform:scale(1.06)}
      input.dt-playlist-check:active{transform:scale(0.9)}
      input.dt-playlist-check:checked{background:rgb(var(--dootube-accent,56 199 255));border-color:rgb(var(--dootube-accent,56 199 255));box-shadow:0 0 0 3px rgb(var(--dootube-accent,56 199 255) / 0.22)}
      input.dt-playlist-check::after{content:'';position:absolute;left:5.5px;top:2px;width:5px;height:10px;border:solid #08101c;border-width:0 2.2px 2.2px 0;transform:rotate(45deg) scale(0);opacity:0;transition:transform 0.2s cubic-bezier(0.16,1,0.3,1),opacity 0.14s ease}
      input.dt-playlist-check:checked::after{transform:rotate(45deg) scale(1);opacity:1}
      input.dt-playlist-check:focus-visible{outline:2px solid rgb(var(--dootube-accent,56 199 255));outline-offset:2px}
      @media (prefers-reduced-motion: reduce){input.dt-playlist-check,input.dt-playlist-check::after{transition-duration:0.01ms !important}}
    `;
    document.head?.append(checkboxStyle);
    function add(row) {
      if (!row.matches('ytd-playlist-video-renderer') &&
          (row.closest('ytd-playlist-video-renderer') || !row.closest('ytd-playlist-video-list-renderer, ytd-playlist-panel-renderer, yt-playlist-view-model'))) return;
      const previous = rows.get(row);
      if (previous) {
        const current = identity(row);
        if (current !== previous.identity) { previous.box.checked = false; previous.identity = current; }
        return;
      }
      const box = document.createElement('input');
      box.type = 'checkbox';
      box.className = 'dt-playlist-check';
      box.setAttribute('aria-label', 'Select playlist video');
      rows.set(row, { box, display: row.style.display, identity: identity(row) });
      row.prepend(box);
    }
    document.addEventListener('change', event => {
      const row = event.target.closest?.(rowSelector);
      if (row && rows.get(row)?.box === event.target) update();
    }, { signal: controller.signal });
    ctx.onChange(roots => {
      let changed = false;
      for (const node of roots) {
        if (!(node instanceof Element)) continue;
        const row = node.closest(rowSelector);
        if (row) { add(row); changed = true; }
        if (node.closest('ytd-playlist-video-list-renderer')) changed = true;
        const nested = node.querySelectorAll(rowSelector);
        if (nested.length) { nested.forEach(add); changed = true; }
      }
      if (changed) update();
    });
    search.addEventListener('input', update, { signal: controller.signal });
    function selectedRows() {
      return Array.from(rows, ([row, entry]) => ({ row, box: entry.box })).filter(entry => entry.row.isConnected && entry.box.checked).map(({ row }) => rowData(row));
    }
    function destinationId(value) {
      const input = value.trim();
      if (!input) return '';
      try { return new URL(input).searchParams.get('list') || ''; } catch { return input; }
    }
    const stopped = () => cancelled || controller.signal.aborted;
    async function loadItems() {
      let pageToken;
      const items = [];
      do {
        if (stopped()) throw new Error('Cancelled before making changes.');
        const page = await api('list', { playlistId, pageToken });
        items.push(...(page.items || []));
        pageToken = page.nextPageToken;
      } while (pageToken);
      return items;
    }
    function prepare(action) {
      if (sourceMayHaveChanged) throw new Error('Refresh this playlist before making more changes.');
      const selected = selectedRows();
      if (!selected.length) throw new Error('Select at least one loaded video.');
      if (selected.some(item => !item.videoId || item.position < 0 || (item.list && item.list !== playlistId))) throw new Error('Some selected rows have no readable video ID or position. Reload the playlist and try again.');
      const target = destinationId(destination.value);
      if (action === 'move' && (!target || target === playlistId)) throw new Error('Enter a different destination playlist URL or ID.');
      const description = action === 'move' ? `Move ${selected.length} selected videos from playlist ${playlistId} to playlist ${target}? If copying fails or is cancelled, copies already made may remain but originals will not be removed.` : action === 'remove' ? `Remove ${selected.length} selected videos from playlist ${playlistId}?` : `Move ${selected.length} selected videos to the ${action} of playlist ${playlistId}?`;
      pending = { action, selected, target };
      confirmationText.textContent = description;
      confirmation.hidden = false;
    }
    async function mutate({ action, selected, target }) {
      status.textContent = 'Checking playlist items…';
      const all = await loadItems();
      const byPosition = new Map(all.map(item => [item.snippet?.position, item]));
      const items = selected.map(row => {
        const item = byPosition.get(row.position);
        if (!item?.id || item.snippet?.resourceId?.videoId !== row.videoId) throw new Error('The playlist changed or a row could not be matched. Refresh and select again; nothing was changed.');
        return { itemId: item.id, videoId: row.videoId, position: row.position };
      }).sort((a, b) => a.position - b.position);
      if (new Set(items.map(item => item.itemId)).size !== items.length) throw new Error('Selected rows could not be uniquely matched; nothing was changed.');
      let completed = 0;
      try {
        if (action === 'move') {
          for (const item of items) {
            if (stopped()) throw new Error('Cancelled; originals were kept.');
            status.textContent = `Copying ${completed + 1} of ${items.length}…`;
            const result = await api('insert', { playlistId: target, videoId: item.videoId });
            if (!result?.id || result.snippet?.playlistId !== target || result.snippet?.resourceId?.videoId !== item.videoId) throw new Error('YouTube did not confirm the copy; originals were kept.');
            completed++;
          }
          if (stopped()) throw new Error('Cancelled after copying; originals were kept.');
          completed = 0;
          for (const item of items) {
            if (stopped()) throw new Error('Cancelled while removing originals.');
            status.textContent = `Removing original ${completed + 1} of ${items.length}…`;
            sourceMayHaveChanged = true;
            await api('remove', { itemId: item.itemId });
            completed++;
          }
        } else if (action === 'remove') {
          for (const item of items) {
            if (stopped()) throw new Error('Cancelled.');
            status.textContent = `Removing ${completed + 1} of ${items.length}…`;
            sourceMayHaveChanged = true;
            await api('remove', { itemId: item.itemId });
            completed++;
          }
        } else {
          const ordered = action === 'top' ? [...items].reverse() : items;
          for (const item of ordered) {
            if (stopped()) throw new Error('Cancelled.');
            status.textContent = `Reordering ${completed + 1} of ${items.length}…`;
            sourceMayHaveChanged = true;
            await api('reorder', { playlistId, itemId: item.itemId, videoId: item.videoId, position: action === 'top' ? 0 : all.length - 1 });
            completed++;
          }
        }
        status.textContent = `Completed ${completed} of ${items.length}. Refresh the playlist to see changes.`;
      } catch (error) {
        status.textContent = `${error.message} ${completed} of ${items.length} requests in the current phase completed. The last request may have taken effect if its response was lost; check both playlists before retrying.`;
      }
    }
    root.addEventListener('click', async event => {
      const action = event.target.dataset.action;
      if (!action || !event.isTrusted) return;
      if (action === 'cancel') {
        cancelled = true;
        if (connecting) {
          status.textContent = 'Cancelling Google connection…';
          api('disconnect').catch(() => {});
        } else {
          status.textContent = 'Stopping after the current request…';
        }
        return;
      }
      if (running) return;
      if (action === 'dismiss') { pending = null; confirmation.hidden = true; return; }
      if (action === 'confirm' && !pending) return;
      if (action !== 'confirm') { pending = null; confirmation.hidden = true; }
      if (action === 'all' || action === 'clear') {
        for (const [row, entry] of rows) if (action === 'clear' || row.style.display !== 'none') entry.box.checked = action === 'all';
        update();
        return;
      }
      if (['move', 'remove', 'top', 'bottom'].includes(action)) {
        try { prepare(action); } catch (error) { status.textContent = error.message; }
        return;
      }
      const operation = pending;
      pending = null;
      confirmation.hidden = true;
      running = true;
      connecting = action === 'connect';
      cancelled = false;
      cancelButton.disabled = action !== 'confirm' && action !== 'connect';
      try {
        if (action === 'connect') { await api('connect'); status.textContent = 'Google connected for this app session.'; }
        else if (action === 'disconnect') { await api('disconnect'); status.textContent = 'Disconnected locally. Google access can also be revoked in your Google account.'; }
        else if (action === 'confirm') await mutate(operation);
      } catch (error) { status.textContent = error.message || 'Playlist operation failed.'; }
      finally { running = false; connecting = false; cancelButton.disabled = true; }
    }, { signal: controller.signal });
    const cleanup = () => {
      cancelled = true;
      controller.abort();
      for (const [row, entry] of rows) { row.style.display = entry.display; entry.box.remove(); }
      rows.clear();
      checkboxStyle.remove();
      host.remove();
    };
    ctx.signal.addEventListener('abort', cleanup, { once: true });
    return cleanup;
  });
})();
