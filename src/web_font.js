// Installed in DooTube's isolated world, in the main frame only.
([hosts, authRoutes], initial) => {
  const page = new URL(location.href);
  if (page.protocol !== "https:" || page.port || page.username || page.password ||
      !hosts.includes(page.hostname) || authRoutes.includes(page.pathname.split("/", 2)[1].toLowerCase())) return;

  // Target visible text roles, not the page root: global inheritance reaches player UI and icons.
  const text = `:is(
    :where(ytd-app, ytm-app, ytmusic-app) :is(
      h1, h2, h3, h4, h5, h6, p, yt-formatted-string, yt-attributed-string,
      #title, #subtitle, #video-title, #video-title-link, .yt-core-attributed-string,
      ytd-guide-entry-renderer #endpoint .title, ytd-mini-guide-entry-renderer .title,
      ytmusic-guide-entry-renderer :is(.title, .label, #text),
      ytmusic-guide-section-renderer :is(.title, .section-title),
      ytmusic-pivot-bar-item-renderer .pivot-bar-item-title,
      yt-chip-cloud-chip-renderer :is(#chip-text, #text, .chip-text),
      #metadata-line :is(span, a), .yt-content-metadata-view-model__metadata-row,
      .yt-lockup-metadata-view-model__title, .yt-lockup-metadata-view-model__metadata,
      :is(ytd-comment-renderer, ytd-comment-view-model) :is(#content-text, #author-text, #published-time-text),
      .yt-spec-button-shape-next__button-text-content, ytd-button-renderer #text,
      ytmusic-toggle-button-renderer :is(#text, .button-text),
      ytmusic-player-bar :is(.title, .byline),
      ytmusic-lyrics-renderer .lyrics-line, ytmusic-timed-lyrics-renderer .line,
      .ytmusic-lyrics-renderer .description-line
    ),
    .dt-newest-videos, .dt-folder-bar > :is(button, label, span),
    .dt-folder-membership, .dt-folder-error, .dt-community-status
  )`;
  const protectedText = `
    #movie_player, .html5-video-player, .ytp-caption-window-container, .caption-window,
    ytmusic-player, ytmusic-player-bar .time-info, [role="slider"],
    video, audio, iframe, input, textarea, select, [contenteditable], code, pre, kbd, samp, tt,
    svg, math, yt-icon, yt-icon-shape, tp-yt-iron-icon, iron-icon, .material-icons, .material-symbols,
    [class*="material-icons-"], [class*="material-symbols-"], [class*="icon-font"],
    [style*="material icons" i], [style*="material symbols" i]
  `;
  const selector = `${text}:not(:where(${protectedText}, :is(${protectedText}) *))`;

  // Escape a CSS string, not an identifier: installed names can contain spaces and punctuation.
  const quote = (name) => '"' + name.replace(/["\\<>\x00-\x1f\x7f]/g, (ch) =>
    `\\${ch.charCodeAt(0).toString(16)} `) + '"';

  function stack(value) {
    if (value === "rounded") return 'ui-rounded, "Arial Rounded MT Bold", system-ui, sans-serif';
    if (value === "serif") return "ui-serif, Georgia, serif";
    if (!value?.startsWith("family:") || value.length === 7) return null;
    const family = quote(value.slice(7));
    // FontFaceSet.check() also succeeds for unknown families. Test only the selected face,
    // through WebKit's ordinary font matching; do not request fonts or relax local-font privacy.
    const context = document.createElement("canvas").getContext("2d");
    if (!context) return null;
    const sample = "Wim09 ไทย汉字かな한글 العربية हिन्दी אבג Кириллица";
    for (const fallback of ["serif", "monospace"]) {
      context.font = `48px ${fallback}`;
      const width = context.measureText(sample).width;
      context.font = `48px ${family}, ${fallback}`;
      if (context.measureText(sample).width !== width) return `${family}, Roboto, Arial, sans-serif`;
    }
    return null;
  }

  let current = null;
  let style;
  const apply = (value) => {
    if (value === current) return;
    current = value;
    const fonts = stack(value);
    if (!fonts) {
      style?.remove();
      style = undefined;
      return;
    }
    style ??= document.createElement("style");
    // The power panels also opt into this property across their shadow boundaries.
    style.textContent = `:root{--dootube-content-font:${fonts}}
      ${selector}{font-family:var(--dootube-content-font) !important}`;
    if (!style.isConnected) document.documentElement.appendChild(style);
  };
  globalThis.__dootubeSetWebFont = apply;
  apply(initial);
  // Reconcile a load already in flight during a font change, and documents restored from
  // WebKit's back-forward cache. Native always replies with the current preference.
  window.addEventListener("pageshow", (event) => {
    if (event.isTrusted) window.webkit.messageHandlers.dootubeTools.postMessage("webFont");
  });
}
