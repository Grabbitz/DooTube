(() => {
  'use strict';

  DT.register('folders', (ctx) => {
    if (!ctx.settings.foldersEnabled) return;
    const { signal } = ctx;
    const path = location.pathname;
    const subscriptions = path === '/feed/subscriptions';
    const channelsPage = path === '/feed/channels';
    const feedPage = path === '/' || path.startsWith('/feed/') || path === '/results';
    if (!feedPage) return;

    let folders = Array.isArray(ctx.settings.folders) ? ctx.settings.folders.map((folder) => ({ name: folder.name, channels: Array.isArray(folder.channels) ? [...folder.channels] : [] })) : [];
    let activeFolder = typeof ctx.settings.activeFolder === 'string' ? ctx.settings.activeFolder : '';
    const marked = new Set();
    const controls = new Set();
    const barButtons = new Set();
    const style = document.createElement('style');
    style.textContent = `
      [data-dt-folder-hidden] { display:none !important; }
      @keyframes dt-toast-in { from { opacity:0; transform:translateY(10px) scale(0.97); } to { opacity:1; transform:translateY(0) scale(1); } }
      .dt-folder-bar { display:flex; flex-wrap:wrap; align-items:center; gap:8px; margin:12px 0 20px; color:var(--yt-spec-text-primary); font-size:14px; font-weight:500; line-height:1.4; }
      .dt-folder-bar label { font-weight:600; }
      .dt-folder-bar button, .dt-folder-bar input, .dt-folder-bar select, .dt-folder-membership { box-sizing:border-box; min-height:32px; padding:5px 10px; border:1px solid var(--yt-spec-10-percent-layer, #888); border-radius:16px; background:var(--yt-spec-base-background, #202020); color:var(--yt-spec-text-primary, inherit); font:inherit; transition:border-color 0.16s cubic-bezier(0.16, 1, 0.3, 1), background-color 0.16s cubic-bezier(0.16, 1, 0.3, 1), transform 0.14s cubic-bezier(0.16, 1, 0.3, 1); }
      .dt-folder-bar button:hover:not(:disabled), .dt-folder-bar select:hover, .dt-folder-membership:hover { border-color:rgb(var(--dootube-accent, 56 199 255) / 0.55); }
      .dt-folder-bar button:active:not(:disabled) { transform:scale(0.96); }
      .dt-folder-bar button, .dt-folder-bar select, .dt-folder-membership { cursor:pointer; }
      .dt-folder-bar input { width:160px; }
      .dt-folder-bar button:focus-visible, .dt-folder-bar input:focus-visible, .dt-folder-bar select:focus-visible, .dt-folder-membership:focus-visible { outline:2px solid rgb(var(--dootube-accent, 56 199 255)); outline-offset:2px; }
      .dt-folder-status { flex-basis:100%; color:var(--yt-spec-text-secondary); }
      .dt-folder-error { position:fixed; z-index:2200; bottom:24px; left:24px; padding:12px 16px; border:1px solid rgb(var(--dootube-accent, 56 199 255) / 0.28); border-radius:10px; background:#0d1320; color:#eaf3ff; font-size:14px; animation:dt-toast-in 0.22s cubic-bezier(0.16, 1, 0.3, 1) both; }
      .dt-folder-membership { display:block; max-width:100%; margin:8px 0; font-size:12px; }
      @media (prefers-reduced-motion: reduce) { .dt-folder-bar button, .dt-folder-bar input, .dt-folder-bar select, .dt-folder-membership, .dt-folder-error { animation-duration:0.01ms !important; transition-duration:0.01ms !important; } }
    `;
    document.documentElement.append(style);
    let bar;
    let activeSelect;
    let status;
    let error;
    let confirmingDelete = false;

    function channelPath(href) {
      if (!href) return null;
      let url;
      try { url = new URL(href, location.origin); } catch { return null; }
      if (!['youtube.com', 'www.youtube.com', 'm.youtube.com'].includes(url.hostname)) return null;
      const parts = url.pathname.split('/').filter(Boolean);
      if (parts.length === 1 && /^@[^/]+$/.test(parts[0])) return '/' + parts[0].toLowerCase();
      if (parts.length === 2 && /^(channel|c|user)$/.test(parts[0])) return '/' + parts[0] + '/' + (parts[0] === 'channel' ? parts[1] : parts[1].toLowerCase());
      return null;
    }

    function findChannel(card) {
      const links = card.querySelectorAll('ytd-channel-name a[href], #channel-name a[href], #text.ytd-channel-name a[href], a.yt-simple-endpoint[href], a[href^="/@"], a[href^="/channel/"], a[href^="/c/"], a[href^="/user/"]');
      for (const link of links) {
        const channel = channelPath(link.getAttribute('href'));
        if (channel) return channel;
      }
      return null;
    }

    function cloneFolders(list) {
      return list.map((folder) => ({ name: folder.name, channels: [...folder.channels] }));
    }

    function save(previous) {
      const snapshot = { folders: cloneFolders(folders), activeFolder };
      Promise.resolve().then(() => ctx.save(snapshot)).then(() => {
        if (error) { error.remove(); error = null; }
      }, () => {
        if (signal.aborted) return;
        if (previous) {
          folders = cloneFolders(previous.folders);
          activeFolder = previous.activeFolder;
          refresh();
        }
        if (!error) {
          error = document.createElement('div');
          error.className = 'dt-folder-error';
          error.setAttribute('role', 'alert');
          document.documentElement.append(error);
        }
        error.textContent = 'Could not save folders. Try again.';
      });
    }

    function button(text, action) {
      const element = document.createElement('button');
      element.type = 'button';
      element.textContent = text;
      element.dataset.action = action;
      barButtons.add(element);
      return element;
    }

    function renderBar() {
      if (!bar) return;
      bar.replaceChildren();
      barButtons.clear();
      const label = document.createElement('label');
      label.textContent = 'Subscription folder';
      const select = document.createElement('select');
      activeSelect = select;
      select.setAttribute('aria-label', 'Active subscription folder');
      select.dataset.action = 'active';
      select.add(new Option('All subscriptions', ''));
      for (const folder of folders) select.add(new Option(folder.name, folder.name));
      select.value = folders.some((folder) => folder.name === activeFolder) ? activeFolder : '';
      label.append(' ', select);
      const input = document.createElement('input');
      input.placeholder = 'Folder name';
      input.setAttribute('aria-label', 'Folder name');
      input.maxLength = 80;
      bar.append(label, input, button('Create', 'create'), button('Rename', 'rename'));
      if (confirmingDelete && activeFolder) {
        const prompt = document.createElement('span');
        prompt.textContent = `Delete “${activeFolder}”? Subscriptions will not be changed.`;
        bar.append(prompt, button('Confirm delete', 'confirm-delete'), button('Cancel', 'cancel-delete'));
      } else {
        bar.append(button('Delete', 'delete'));
      }
      status = document.createElement('span');
      status.className = 'dt-folder-status';
      status.setAttribute('role', 'status');
      const active = folders.find((folder) => folder.name === activeFolder);
      status.textContent = active && !active.channels.length
        ? 'This folder is empty. All subscriptions are shown so you can add channels using their folder menus.'
        : 'Use the folder menu on a channel or video to add or remove its channel.';
      bar.append(status);
    }

    function refresh() {
      for (const control of controls) control.remove();
      controls.clear();
      renderBar();
      scan([document.documentElement]);
    }

    function updateHidden(card, hide) {
      if (hide) {
        if (!card.hasAttribute('data-dt-folder-hidden')) card.setAttribute('data-dt-folder-hidden', '');
        marked.add(card);
      } else if (card.hasAttribute('data-dt-folder-hidden')) {
        card.removeAttribute('data-dt-folder-hidden');
        marked.delete(card);
      }
    }

    function scan(roots) {
      for (const card of marked) {
        if (!card.isConnected) {
          card.removeAttribute('data-dt-folder-hidden');
          marked.delete(card);
        }
      }
      for (const control of controls) {
        if (!control.isConnected) {
          control.remove();
          controls.delete(control);
        }
      }
      if ((subscriptions || channelsPage) && (!bar || !bar.isConnected)) {
        const anchor = document.querySelector('ytd-browse[page-subtype="subscriptions"] #primary, ytd-browse #primary, ytd-browse #contents');
        if (anchor) {
          bar = document.createElement('section');
          bar.className = 'dt-folder-bar';
          bar.setAttribute('aria-label', 'Subscription folders');
          anchor.prepend(bar);
          renderBar();
        }
      }
      const selector = 'ytd-rich-item-renderer, ytd-video-renderer, ytd-grid-video-renderer, ytd-channel-renderer, ytd-grid-channel-renderer, yt-lockup-view-model';
      const active = folders.find((folder) => folder.name === activeFolder);
      const candidates = new Set();
      for (const root of roots) {
        if (!(root instanceof Element) || root.closest('.dt-folder-bar, .dt-folder-membership')) continue;
        if (root.matches(selector)) candidates.add(root);
        for (let ancestor = root.parentElement?.closest(selector); ancestor; ancestor = ancestor.parentElement?.closest(selector)) candidates.add(ancestor);
        for (const card of root.querySelectorAll(selector)) candidates.add(card);
      }
      for (const card of candidates) {
        // Rich items wrap video renderers; act on the outermost visible item only.
        if (card.parentElement?.closest(selector)) continue;
        const channel = findChannel(card);
        updateHidden(card, !!(subscriptions && active && active.channels.length && (!channel || !active.channels.includes(channel))));
        let control = card.querySelector('.dt-folder-membership');
        if (!channel || folders.length === 0) {
          if (control) { control.remove(); controls.delete(control); }
          continue;
        }
        if (control && control.dataset.channel !== channel) {
          control.remove(); controls.delete(control); control = null;
        }
        if (!control) {
          control = document.createElement('select');
          control.className = 'dt-folder-membership';
          control.dataset.channel = channel;
          control.setAttribute('aria-label', 'Add or remove this channel from a folder');
          control.add(new Option('Folders…', ''));
          for (const folder of folders) control.add(new Option((folder.channels.includes(channel) ? '✓ ' : '+ ') + folder.name, folder.name));
          card.append(control);
          controls.add(control);
        }
      }
    }

    document.addEventListener('change', (event) => {
      if (!event.isTrusted) return;
      const target = event.target;
      if (target === activeSelect) {
        const previous = { folders: cloneFolders(folders), activeFolder };
        activeFolder = target.value;
        confirmingDelete = false;
        save(previous);
        refresh();
      } else if (target instanceof HTMLSelectElement && controls.has(target)) {
        const folder = folders.find((item) => item.name === target.value);
        if (!folder) return;
        const previous = { folders: cloneFolders(folders), activeFolder };
        const channel = target.dataset.channel;
        folder.channels = folder.channels.includes(channel) ? folder.channels.filter((item) => item !== channel) : [...folder.channels, channel];
        save(previous);
        refresh();
      }
    }, { signal });

    document.addEventListener('click', (event) => {
      if (!event.isTrusted) return;
      const target = event.target;
      if (!bar || target.parentElement !== bar || !barButtons.has(target)) return;
      const action = target.dataset.action;
      const input = bar.querySelector('input');
      const name = input.value.trim();
      const current = folders.find((folder) => folder.name === activeFolder);
      const previous = { folders: cloneFolders(folders), activeFolder };
      if (action === 'create' || action === 'rename') {
        if (!name) { status.textContent = 'Enter a folder name.'; return; }
        if (folders.some((folder) => folder.name.toLocaleLowerCase() === name.toLocaleLowerCase() && folder !== current)) { status.textContent = 'A folder with that name already exists.'; return; }
        if (action === 'create') {
          if (folders.some((folder) => folder.name.toLocaleLowerCase() === name.toLocaleLowerCase())) { status.textContent = 'A folder with that name already exists.'; return; }
          folders.push({ name, channels: [] });
          activeFolder = name;
        } else {
          if (!current) { status.textContent = 'Select a folder to rename.'; return; }
          current.name = name;
          activeFolder = name;
        }
      } else if (action === 'delete') {
        if (!current) { status.textContent = 'Select a folder to delete.'; return; }
        confirmingDelete = true;
        renderBar();
        return;
      } else if (action === 'cancel-delete') {
        confirmingDelete = false;
        renderBar();
        return;
      } else if (action === 'confirm-delete' && confirmingDelete && current) {
        folders = folders.filter((folder) => folder !== current);
        activeFolder = '';
        confirmingDelete = false;
      } else return;
      save(previous);
      refresh();
    }, { signal });

    ctx.onChange(scan);
    const cleanup = () => {
      style.remove();
      if (bar) bar.remove();
      if (error) error.remove();
      for (const control of controls) control.remove();
      for (const card of marked) card.removeAttribute('data-dt-folder-hidden');
      controls.clear(); marked.clear(); barButtons.clear();
    };
    signal.addEventListener('abort', cleanup, { once: true });
    return cleanup;
  });
})();
