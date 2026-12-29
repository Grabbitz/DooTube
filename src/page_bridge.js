(function(MESSAGE_HANDLER, initialPrefs, youtubeCss, musicCss) {
  const host = location.hostname;
  const css = host === "music.youtube.com" ? musicCss
    : ["www.youtube.com", "youtube.com", "m.youtube.com"].includes(host) ? youtubeCss : null;
  if (css) {
    const style = document.createElement("style");
    style.textContent = css;
    document.documentElement.appendChild(style);
  }
  const post = (message) => window.webkit.messageHandlers[MESSAGE_HANDLER].postMessage(JSON.stringify(message));
  let prefs = initialPrefs;
  let loops = new WeakMap();
  const applyPrefs = () => {
    document.documentElement.toggleAttribute("data-dootube-focus", prefs.focus);
    document.documentElement.toggleAttribute("data-dootube-hide-shorts", prefs.hide_shorts);
    document.documentElement.toggleAttribute("data-dootube-audio-only", prefs.audio_only);
  };
  window.__dootubeSetPrefs = (next) => {
    if (!next.ab_loop) loops = new WeakMap();
    const audioChanged = prefs.audio_only !== next.audio_only;
    prefs = next;
    applyPrefs();
    if (audioChanged) {
      const player = document.querySelector("#movie_player");
      if (prefs.audio_only && player && !player.classList.contains("ad-showing")) {
        player.setPlaybackQualityRange?.("tiny", "small");
      }
    }
  };
  applyPrefs();
  const report = (event) => {
    const media = event.target;
    if (!(media instanceof HTMLMediaElement) || media.paused || media.muted || media.volume === 0) return;
    const meta = navigator.mediaSession && navigator.mediaSession.metadata;
    post({ type: "audible", title: meta ? meta.title : "" });
  };
  document.addEventListener("playing", report, true);
  document.addEventListener("volumechange", report, true);
  // Keeps the speed chosen with DooTube's Speed Up / Slow Down once YouTube loads the next video.
  let rateSource = "";
  document.addEventListener("playing", (event) => {
    const media = event.target;
    if (prefs.default_speed && host === "www.youtube.com" && location.pathname === "/watch") return;
    const rate = Number(localStorage.getItem("dootubeRate"));
    if (!(media instanceof HTMLMediaElement) || !rate || media.currentSrc === rateSource) return;
    rateSource = media.currentSrc;
    media.playbackRate = rate;
  }, true);
  // Tells DooTube which link a right-click is on, so its context menu can offer Up Next.
  document.addEventListener("contextmenu", (event) => {
    const link = event.target instanceof Element ? event.target.closest("a[href]") : null;
    const card = link && link.closest("ytd-rich-item-renderer, ytd-video-renderer, ytd-compact-video-renderer, ytd-grid-video-renderer, ytd-playlist-video-renderer, yt-lockup-view-model, ytmusic-responsive-list-item-renderer, ytmusic-two-row-item-renderer");
    const heading = card && card.querySelector("#video-title, h3, .title");
    const title = (heading && heading.textContent || link && link.getAttribute("title") || "").trim().slice(0, 200);
    post({ type: "contextlink", url: link ? link.href : "", title });
  }, true);
  // A–B loop (Settings → Playback): `a` marks the start, `b` the end, `clear` stops. The loop
  // belongs to the playing element and ends when it loads another video.
  window.__dootubeLoop = (command) => {
    if (!prefs.ab_loop) return "none";
    const videos = [...document.querySelectorAll("video")].filter((video) => video.readyState > 0);
    const video = videos.find((video) => !video.paused) || videos[0];
    if (!video) return "none";
    if (command === "clear") { loops.delete(video); return "clear"; }
    const loop = loops.get(video) || { a: null, b: null };
    if (command === "a") {
      loops.set(video, loop);
      loop.a = video.currentTime;
      if (loop.b !== null && loop.b <= loop.a) loop.b = null;
      return "a:" + loop.a;
    }
    if (loop.a === null || video.currentTime <= loop.a + 0.5) return "needa";
    loop.b = video.currentTime;
    video.currentTime = loop.a;
    return "b:" + loop.a + ":" + loop.b;
  };
  document.addEventListener("timeupdate", (event) => {
    const video = event.target, loop = loops.get(video);
    if (loop && loop.b !== null && video.currentTime >= loop.b) video.currentTime = loop.a;
  }, true);
  document.addEventListener("loadstart", (event) => loops.delete(event.target), true);
  document.addEventListener("enterpictureinpicture", () => post({ type: "pip", active: true }), true);
  document.addEventListener("leavepictureinpicture", () => post({ type: "pip", active: false }), true);
  if (["www.youtube.com", "youtube.com", "m.youtube.com"].includes(host)) {
    // Where every watched video was left, by video ID, most recent last (at most 300). Kept in
    // the page's own storage, so in-page navigation resumes too; saved Up Next videos also
    // keep their position in DooTube's queue.
    const resumeKey = "dootubeResume";
    const resumeTimes = () => {
      try { return JSON.parse(localStorage.getItem(resumeKey)) || {}; } catch (_) { return {}; }
    };
    const remember = (id, seconds, duration) => {
      const times = resumeTimes();
      delete times[id];
      // The same rule as `core::resume_point`: not near the start or the end screen.
      if (seconds >= 10 && duration - seconds >= 20) times[id] = Math.floor(seconds);
      const ids = Object.keys(times);
      for (const old of ids.slice(0, Math.max(0, ids.length - 300))) delete times[old];
      try { localStorage.setItem(resumeKey, JSON.stringify(times)); } catch (_) {}
    };
    const watchId = () => location.pathname === "/watch" ? new URL(location.href).searchParams.get("v") : null;
    const mainVideo = () => {
      const player = document.querySelector("#movie_player");
      const video = player && player.querySelector("video");
      return video && !player.classList.contains("ad-showing") ? { player, video } : null;
    };
    // Where the watch page's video is, so a saved video can resume there. Ads are skipped.
    let lastProgress = 0;
    const progress = (now) => {
      if (location.pathname !== "/watch") return;
      const main = mainVideo();
      if (!main) return;
      const { player, video } = main;
      if (!Number.isFinite(video.duration) || video.duration <= 0) return;
      if (!now && Date.now() - lastProgress < 15000) return;
      lastProgress = Date.now();
      post({ type: "progress", url: location.href, seconds: video.currentTime, duration: video.duration });
      const id = watchId();
      const live = player.getPlayerResponse?.()?.videoDetails?.isLiveContent !== false;
      if (prefs.resume && id && !live) remember(id, video.currentTime, video.duration);
    };
    // Starts a video where it was left, unless its link names a time.
    let resumed = "";
    document.addEventListener("playing", (event) => {
      const main = mainVideo();
      const id = watchId();
      if (!prefs.resume || !main || event.target !== main.video || !id || id === resumed) return;
      resumed = id;
      const params = new URL(location.href).searchParams;
      if (params.has("t") || params.has("start") || main.video.currentTime > 5) return;
      const at = resumeTimes()[id];
      if (at && at < main.video.duration - 20) main.video.currentTime = at;
    }, true);
    // SponsorBlock (Settings → Playback): DooTube fetches a video's segments when it starts; each
    // is skipped once, outside ads.
    let segmentsAsked = "", segmentsFor = "", segments = [], skipped = new Set();
    window.__dootubeSegments = (id, list) => {
      if (id !== watchId()) return;
      segmentsFor = id;
      segments = list;
      skipped = new Set();
    };
    document.addEventListener("playing", () => {
      const id = watchId();
      if (!prefs.sponsorblock || !mainVideo() || !id || id === segmentsAsked) return;
      segmentsAsked = id;
      segments = [];
      post({ type: "segments", id });
    }, true);
    document.addEventListener("timeupdate", (event) => {
      if (!prefs.sponsorblock || !segments.length || segmentsFor !== watchId()) return;
      const main = mainVideo();
      if (!main || event.target !== main.video) return;
      const now = main.video.currentTime;
      const index = segments.findIndex(([start, end], index) => !skipped.has(index) && now >= start && now < end - 0.5);
      if (index < 0) return;
      skipped.add(index);
      const [start, end] = segments[index];
      main.video.currentTime = end;
      post({ type: "skipped", seconds: end - Math.max(start, now) });
    }, true);
    // Picks the chosen quality (or the best below it) once per video.
    const levels = ["highres", "hd2880", "hd2160", "hd1440", "hd1080", "hd720", "large", "medium", "small", "tiny"];
    let qualityFor = "";
    document.addEventListener("playing", () => {
      const main = mainVideo();
      const id = watchId();
      if (!main || !id) return;
      if (prefs.audio_only) {
        qualityFor = id;
        main.player.setPlaybackQualityRange?.("tiny", "small");
        return;
      }
      if (!prefs.quality || id === qualityFor) return;
      const player = main.player;
      const offered = player.getAvailableQualityLevels?.() || [];
      const wanted = levels.indexOf(prefs.quality);
      const level = offered.find((level) => levels.indexOf(level) >= wanted);
      if (!level) return;
      qualityFor = id;
      player.setPlaybackQualityRange?.(level, level);
      player.setPlaybackQuality?.(level);
    }, true);
    let lastYtReport = 0;
    let lastYtKey = "";
    const reportYouTube = (force) => {
      const id = watchId();
      const main = id ? mainVideo() : null;
      if (!id || !main) {
        if (lastYtKey !== "") {
          lastYtKey = "";
          post({ type: "youtubenowplaying", videoId: "", title: "", channel: "", playing: false, position: 0, duration: 0, rate: 1 });
        }
        return;
      }
      const { player, video } = main;
      if (!force && Date.now() - lastYtReport < 1000) return;
      lastYtReport = Date.now();
      const details = player.getPlayerResponse?.()?.videoDetails;
      const title = (details?.videoId === id ? details?.title : "") || document.title.replace(/ - YouTube$/, "").trim();
      const channel = (details?.videoId === id ? details?.author : "") || "";
      const playing = !video.paused && !video.ended;
      const position = Number.isFinite(video.currentTime) ? video.currentTime : 0;
      const duration = Number.isFinite(video.duration) ? video.duration : 0;
      const rate = Number.isFinite(video.playbackRate) && video.playbackRate > 0 ? video.playbackRate : 1;
      const key = `${id}|${title}|${channel}|${playing}|${Math.floor(position)}|${Math.floor(duration)}|${rate}`;
      if (!force && key === lastYtKey) return;
      lastYtKey = key;
      post({ type: "youtubenowplaying", videoId: id, title, channel, playing, position, duration, rate });
    };
    window.__dootubeYouTubeControl = (action) => {
      const main = mainVideo();
      if (!main) return 0;
      if (action === "playpause") main.video.paused ? main.video.play() : main.video.pause();
      else if (action === "next") document.querySelector(".ytp-next-button")?.click();
      else if (action === "previous" || action === "rewind15") main.video.currentTime = Math.max(0, main.video.currentTime - 15);
      else if (action === "forward15") {
        const max = Number.isFinite(main.video.duration) ? main.video.duration : main.video.currentTime + 15;
        main.video.currentTime = Math.min(max, main.video.currentTime + 15);
      } else if (action === "speed") {
        const steps = [1, 1.25, 1.5, 2];
        const cur = Number.isFinite(main.video.playbackRate) ? main.video.playbackRate : 1;
        const next = steps.find(s => s > cur + 0.01) ?? 1;
        main.video.playbackRate = next;
        if (next === 1) localStorage.removeItem("dootubeRate");
        else localStorage.setItem("dootubeRate", next);
        reportYouTube(true);
        return next;
      }
      reportYouTube(true);
      return main.video.playbackRate || 1;
    };
    window.__dootubeYouTubeSeek = (fraction) => {
      const main = mainVideo();
      if (main && Number.isFinite(main.video.duration) && main.video.duration > 0) {
        main.video.currentTime = Math.max(0, Math.min(1, fraction)) * main.video.duration;
        reportYouTube(true);
      }
    };
    document.addEventListener("timeupdate", () => { progress(false); reportYouTube(false); }, true);
    for (const name of ["play", "pause", "playing", "loadedmetadata"]) document.addEventListener(name, () => reportYouTube(true), true);
    for (const name of ["pause", "ended"]) document.addEventListener(name, () => progress(true), true);
    document.addEventListener("ended", (event) => {
      if (location.pathname !== "/watch") return;
      const player = document.querySelector("#movie_player");
      const video = player && player.querySelector("video");
      if (!video || event.target !== video || player.classList.contains("ad-showing")) return;
      if (!Number.isFinite(video.duration) || video.duration <= 0) return;
      const details = player.getPlayerResponse?.()?.videoDetails;
      if (!details || details.isLiveContent !== false) return;
      post({ type: "video_ended", url: location.href });
    }, true);
    document.addEventListener("yt-navigate-start", () => progress(true), true);
    window.addEventListener("pagehide", () => progress(true));
  }
})
