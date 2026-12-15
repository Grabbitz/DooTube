// YouTube Music's player bar, bridged for DooTube's Now Playing card, Controls menu, and the
// system's media controls. Every action presses the site's own player-bar button.
(() => {
  if (location.hostname !== "music.youtube.com") return;
  const post = (message) => window.webkit.messageHandlers.__DOOTUBE_HANDLER__.postMessage(JSON.stringify(message));
  const buttons = {
    playpause: "ytmusic-player-bar #play-pause-button",
    next: "ytmusic-player-bar .next-button",
    previous: "ytmusic-player-bar .previous-button",
  };
  const press = (action) => {
    const button = buttons[action] && document.querySelector(buttons[action]);
    if (!button || button.disabled || button.hasAttribute("disabled")) return false;
    button.click();
    return true;
  };
  window.__dootubeControl = press;
  // Seeks the playing track to `fraction` (0…1) of its length, for the Mini Player.
  window.__dootubeSeek = (fraction) => {
    const media = document.querySelector("ytmusic-player video, video");
    if (media && Number.isFinite(media.duration)) media.currentTime = fraction * media.duration;
  };
  let lastProgress = 0;
  document.addEventListener("timeupdate", (event) => {
    const media = event.target;
    if (!(media instanceof HTMLMediaElement) || !Number.isFinite(media.duration)) return;
    if (Date.now() - lastProgress < 1000) return;
    lastProgress = Date.now();
    post({ type: "musicprogress", position: media.currentTime, duration: media.duration });
  }, true);

  let last = "";
  let lyricsTracked = false;
  let lastLyricsKey = "";
  let lyricsTimer = null;
  let lyricsObserver = null;
  let lyricsSyncTimer = null;

  const extractLyrics = () => {
    const timedNodes = Array.from(document.querySelectorAll(
      "ytmusic-lyrics-renderer yt-formatted-string[data-start-time], ytmusic-lyrics-renderer .lyrics-line, ytmusic-timed-lyrics-renderer .line, .ytmusic-lyrics-renderer .description-line"
    ));
    if (timedNodes.length >= 2) {
      const lines = [];
      let activeLine = null;
      for (const node of timedNodes) {
        const line = (node.textContent || "").replace(/\s+/g, " ").trim();
        if (!line) continue;
        const isActive = node.classList.contains("active") ||
          node.classList.contains("current") ||
          node.hasAttribute("active") ||
          node.getAttribute("aria-current") === "true" ||
          node.getAttribute("data-active") === "true";
        if (isActive) activeLine = lines.length;
        lines.push(line);
      }
      if (lines.length) {
        const shelf = document.querySelector("ytmusic-section-list-renderer ytmusic-description-shelf-renderer, ytmusic-lyrics-renderer");
        const source = (shelf?.querySelector(".footer, .source")?.textContent || "").trim();
        return { text: lines.join("\n"), source, synced: activeLine !== null, activeLine };
      }
    }
    const shelf = document.querySelector("ytmusic-section-list-renderer ytmusic-description-shelf-renderer, ytmusic-lyrics-renderer ytmusic-description-shelf-renderer");
    const desc = shelf?.querySelector(".non-expandable.description, yt-formatted-string.description, #description");
    const text = (desc?.textContent || "").trim();
    const source = (shelf?.querySelector(".footer, .source")?.textContent || "").trim();
    return { text, source, synced: false, activeLine: null };
  };

  const currentTrackInfo = () => {
    const meta = navigator.mediaSession && navigator.mediaSession.metadata;
    const media = document.querySelector("ytmusic-player video, video");
    const player = meta?.title && media?.closest("#movie_player, .html5-video-player");
    let videoId = "";
    if (player && !player.matches(".ad-showing, .ad-interrupting")) {
      try {
        videoId = player.getVideoData?.()?.video_id || "";
        if (!videoId) {
          const url = player.getVideoUrl?.();
          if (url) videoId = new URL(url, location.href).searchParams.get("v") || "";
        }
      } catch (_) {}
    }
    return {
      videoId,
      title: (meta && meta.title) || "",
      artist: (meta && meta.artist) || "",
    };
  };

  const postLyrics = (status) => {
    const info = currentTrackInfo();
    const { text, source, synced, activeLine } = extractLyrics();
    const resolvedStatus = text ? "ready" : status;
    const duration = document.querySelector("ytmusic-player video, video")?.duration;
    const payload = {
      type: "lyrics",
      duration: Number.isFinite(duration) && duration > 0 ? Math.round(duration) : 0,
      videoId: info.videoId,
      title: info.title,
      artist: info.artist,
      text,
      source,
      status: resolvedStatus,
      synced,
      activeLine,
    };
    const key = JSON.stringify(payload);
    if (key !== lastLyricsKey) {
      lastLyricsKey = key;
      post(payload);
    }
  };

  const watchLyricsContainer = () => {
    if (lyricsObserver) return;
    const target = document.querySelector("ytmusic-player-page");
    if (!target) return;
    lyricsObserver = new MutationObserver(() => {
      if (!lyricsTracked || lyricsSyncTimer) return;
      lyricsSyncTimer = setTimeout(() => {
        lyricsSyncTimer = null;
        const found = extractLyrics();
        if (found.text) postLyrics("ready");
      }, 250);
    });
    lyricsObserver.observe(target, {
      subtree: true,
      attributes: true,
      attributeFilter: ["class", "active", "aria-current", "data-active"],
      childList: true,
    });
  };

  const findLyricsTab = () => {
    const tabs = Array.from(document.querySelectorAll("ytmusic-player-page #tabsContent tp-yt-paper-tab, ytmusic-player-page tp-yt-paper-tab"));
    return tabs.find((tab) => /lyrics|เนื้อเพลง/i.test(tab.textContent || "")) || tabs[1] || null;
  };

  const tabDisabled = (tab) => !tab || tab.hasAttribute("disabled") || tab.getAttribute("aria-disabled") === "true";

  window.__dootubeRequestLyrics = (openTab) => {
    if (openTab) lastLyricsKey = "";
    lyricsTracked = true;
    watchLyricsContainer();
    clearTimeout(lyricsTimer);
    const { text } = extractLyrics();
    if (text) {
      postLyrics("ready");
      return;
    }
    const tab = findLyricsTab();
    if (tabDisabled(tab)) {
      postLyrics("unavailable");
      return;
    }
    if (openTab && tab.getAttribute("aria-selected") !== "true") {
      tab.click();
    }
    postLyrics("loading");
    let attempts = 0;
    const poll = () => {
      const found = extractLyrics();
      if (found.text) {
        postLyrics("ready");
        return;
      }
      attempts++;
      if (attempts >= 8 || tabDisabled(findLyricsTab())) {
        postLyrics("unavailable");
        return;
      }
      lyricsTimer = setTimeout(poll, 350);
    };
    lyricsTimer = setTimeout(poll, 300);
  };

  let lastTrackForLyrics = "";
  const report = () => {
    const meta = navigator.mediaSession && navigator.mediaSession.metadata;
    const media = document.querySelector("ytmusic-player video, video");
    const playing = !!media && !media.paused && !media.ended;
    const info = currentTrackInfo();
    const artwork = meta && meta.artwork && meta.artwork.length ? meta.artwork[meta.artwork.length - 1].src : "";
    const state = {
      type: "nowplaying",
      title: info.title,
      artist: info.artist,
      artwork,
      playing,
      videoId: info.videoId,
    };
    const key = JSON.stringify(state);
    if (key !== last) {
      last = key;
      post(state);
    }
    const trackKey = `${info.videoId}|${info.title}|${info.artist}`;
    if (lyricsTracked && info.title && trackKey !== lastTrackForLyrics) {
      lastTrackForLyrics = trackKey;
      window.__dootubeRequestLyrics(false);
    }
  };
  for (const name of ["play", "pause", "playing", "ended", "emptied", "loadedmetadata"]) {
    document.addEventListener(name, report, true);
  }
  if (window.MediaSession) {
    const metadata = Object.getOwnPropertyDescriptor(MediaSession.prototype, "metadata");
    if (metadata && metadata.set) {
      Object.defineProperty(MediaSession.prototype, "metadata", {
        configurable: true,
        get: metadata.get,
        set(value) {
          metadata.set.call(this, value);
          queueMicrotask(report);
        },
      });
    }
    // YouTube Music registers no next/previous handlers here, so the system's media keys and
    // Now Playing controls could only play and pause. Lend them the player bar's buttons
    // whenever the site has no handler of its own.
    const session = navigator.mediaSession;
    const setHandler = session.setActionHandler.bind(session);
    const fallbacks = {
      nexttrack: () => press("next"),
      previoustrack: () => press("previous"),
    };
    session.setActionHandler = (action, handler) => setHandler(action, handler || fallbacks[action] || null);
    for (const [action, handler] of Object.entries(fallbacks)) {
      try { setHandler(action, handler); } catch (_) {}
    }
  }
})();
