(function(MESSAGE_HANDLER) {
  if (!["www.youtube.com", "youtube.com", "m.youtube.com", "music.youtube.com"].includes(location.hostname)) return;
  const post = (active, rect) => window.webkit.messageHandlers[MESSAGE_HANDLER].postMessage(JSON.stringify({ type: "fullscreen", active, rect, id: session }));
  const style = document.createElement("style");
  style.textContent = `
    .dootube-fullscreen-element {
      position: fixed !important;
      inset: 0 !important;
      width: 100vw !important;
      height: 100vh !important;
      max-width: none !important;
      max-height: none !important;
      z-index: 2147483647 !important;
      background: #000 !important;
    }
    /* One seamless black field around the picture: the page's #0f0f0f and the ambient-mode
       glow would otherwise show as grey bands above and below a letterboxed video. */
    :root.dootube-fullscreen, :root.dootube-fullscreen body, :root.dootube-fullscreen ytd-app,
    :root.dootube-fullscreen #full-bleed-container, :root.dootube-fullscreen #player-full-bleed-container,
    :root.dootube-fullscreen .html5-video-player, :root.dootube-fullscreen .html5-video-container {
      background: #000 !important;
    }
    :root.dootube-fullscreen #cinematics, :root.dootube-fullscreen #cinematics-container {
      display: none !important;
    }
    :root.dootube-fullscreen, :root.dootube-fullscreen body {
      overflow: hidden !important;
      scrollbar-width: none !important;
    }
    :root.dootube-fullscreen::-webkit-scrollbar,
    :root.dootube-fullscreen body::-webkit-scrollbar { display: none !important; }
  `;
  document.documentElement.appendChild(style);
  let activeElement = null;
  // Each request is a session; the app tags its replies with it so late ones are ignored.
  let session = 0;
  let pending = null;
  let exiting = null;
  const dispatch = (target, name) => {
    const event = new Event(name, { bubbles: true });
    target.dispatchEvent(event);
  };
  const notify = (element) => {
    dispatch(element, "fullscreenchange");
    dispatch(element, "webkitfullscreenchange");
    dispatch(document, "fullscreenchange");
    dispatch(document, "webkitfullscreenchange");
  };
  // The app zooms the video out from this rect, then calls __dootubeApplyFullscreen.
  const enter = (element) => {
    if (!(element instanceof Element)) return Promise.reject(new TypeError("Fullscreen target must be an Element"));
    if (activeElement || pending || exiting) return Promise.resolve();
    // YouTube requests fullscreen on <html>; the zoom starts from the player inside it.
    const page = element === document.documentElement || element === document.body || element.localName === "ytd-app";
    const r = ((page && document.querySelector("#movie_player")) || element).getBoundingClientRect();
    // The page reads as full screen at once, so a quick second toggle becomes an exit that
    // cancels this request instead of being lost while the app prepares the zoom.
    activeElement = element;
    session += 1;
    return new Promise((resolve) => {
      pending = { element, resolve, id: session };
      post(true, { x: r.left, y: r.top, width: r.width, height: r.height });
    });
  };
  window.__dootubeApplyFullscreen = (ok, id) => {
    const request = pending;
    if (!request || request.id !== id) return;
    pending = null;
    if (!ok && activeElement === request.element) activeElement = null;
    if (ok && activeElement === request.element) {
      activeElement.classList.add("dootube-fullscreen-element");
      activeElement.setAttribute("data-dootube-fullscreen", "");
      document.documentElement.classList.add("dootube-fullscreen");
      document.documentElement.setAttribute("data-dootube-fullscreen", "");
      notify(activeElement);
    }
    request.resolve();
  };
  // The app zooms back first, then calls __dootubeExitFullscreen to restore the page.
  const exit = () => {
    if (!activeElement) return Promise.resolve();
    // Toggled off before the zoom began: drop the request; the app stops preparing.
    if (pending) {
      pending.resolve();
      pending = null;
      activeElement = null;
      post(false);
      return Promise.resolve();
    }
    if (exiting) return exiting.promise;
    let resolve;
    const promise = new Promise((r) => { resolve = r; });
    exiting = { promise, resolve };
    post(false);
    return promise;
  };
  window.__dootubeExitFullscreen = (id) => {
    if (id !== session) return;
    const done = exiting;
    exiting = null;
    const element = activeElement;
    activeElement = null;
    if (element) {
      element.classList.remove("dootube-fullscreen-element");
      element.removeAttribute("data-dootube-fullscreen");
      document.documentElement.classList.remove("dootube-fullscreen");
      document.documentElement.removeAttribute("data-dootube-fullscreen");
      notify(element);
    }
    if (done) done.resolve();
  };
  const elementProto = Element.prototype;
  elementProto.requestFullscreen = function() { return enter(this); };
  elementProto.webkitRequestFullscreen = elementProto.requestFullscreen;
  elementProto.webkitRequestFullScreen = elementProto.requestFullscreen;
  const docProto = Document.prototype;
  docProto.exitFullscreen = exit;
  docProto.webkitExitFullscreen = exit;
  docProto.webkitCancelFullScreen = exit;
  for (const key of ["fullscreenElement", "webkitFullscreenElement", "webkitCurrentFullScreenElement"]) {
    Object.defineProperty(docProto, key, { configurable: true, get: () => activeElement });
  }
  // With WebKit's own fullscreen disabled these handler properties are gone, and YouTube only
  // listens for fullscreenchange when `"onfullscreenchange" in document`.
  for (const proto of [docProto, elementProto]) {
    for (const name of ["onfullscreenchange", "onwebkitfullscreenchange", "onfullscreenerror", "onwebkitfullscreenerror"]) {
      if (name in proto) continue;
      const handlers = new WeakMap();
      Object.defineProperty(proto, name, {
        configurable: true,
        get() { return handlers.get(this) || null; },
        set(handler) {
          const old = handlers.get(this);
          if (old) this.removeEventListener(name.slice(2), old);
          if (typeof handler === "function") {
            handlers.set(this, handler);
            this.addEventListener(name.slice(2), handler);
          } else {
            handlers.delete(this);
          }
        },
      });
    }
  }
  for (const key of ["webkitIsFullScreen"]) {
    Object.defineProperty(docProto, key, { configurable: true, get: () => activeElement !== null });
  }
  for (const key of ["fullscreenEnabled", "webkitFullscreenEnabled"]) {
    Object.defineProperty(docProto, key, { configurable: true, get: () => true });
  }
  // F toggles from DooTube's own state rather than YouTube's, which only catches up after the
  // zoom, so quick repeated presses reverse the zoom instead of being dropped.
  const toggle = () => {
    if (exiting) {
      exiting.resolve();
      exiting = null;
      post(true);
    } else if (activeElement) {
      exit();
    } else {
      enter(document.documentElement);
    }
  };
  window.addEventListener("keydown", (event) => {
    if (event.key !== "f" && event.key !== "F") return;
    if (event.metaKey || event.ctrlKey || event.altKey || event.repeat) return;
    const target = event.composedPath()[0];
    if (target instanceof Element && target.closest("input, textarea, select, [contenteditable]:not([contenteditable=false])")) return;
    if (!document.querySelector("#movie_player video")) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    toggle();
  }, true);
  document.addEventListener("keydown", (event) => {
    if (!activeElement || (event.key !== "Escape" && event.key !== "Esc")) return;
    setTimeout(() => {
      if (event.defaultPrevented || !activeElement) return;
      const menu = Array.from(document.querySelectorAll(".ytp-contextmenu, .ytp-popup, [role=dialog]"))
        .some((element) => element.getClientRects().length > 0);
      if (!menu) exit();
    }, 0);
  }, true);
})
