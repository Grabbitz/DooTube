(() => {
  'use strict';
  DT.register('playback', (ctx) => {
    if (location.pathname !== '/watch') return;
    const { settings, signal } = ctx;
    let video = null, wasAd = false;
    let speed = Number(settings.speed);
    if (!Number.isFinite(speed) || speed < 0.3 || speed > 4) speed = 1;
    speed = Math.round(speed * 10) / 10;
    const player = () => document.querySelector('#movie_player');
    const isAd = () => player()?.classList.contains('ad-showing');
    const editable = target => target instanceof Element && !!target.closest('input, textarea, select, [contenteditable]:not([contenteditable="false"]), [role="textbox"]');
    function mediaReady() {
      if (!isAd() && settings.speedEnabled && video && Number.isFinite(video.duration) && video.duration > 0 && video.playbackRate !== speed) video.playbackRate = speed;
    }
    function sync() {
      const next = player()?.querySelector('video.html5-main-video') || null;
      if (next !== video) {
        if (video) video.removeEventListener('loadedmetadata', mediaReady);
        video = next;
        if (video) { video.addEventListener('loadedmetadata', mediaReady); mediaReady(); }
      }
      const ad = !!isAd();
      if (wasAd && !ad) mediaReady();
      wasAd = ad;
    }
    if (settings.speedEnabled) document.addEventListener('keydown', event => {
      if (!event.isTrusted || event.defaultPrevented || event.repeat || event.isComposing || event.ctrlKey || event.metaKey || event.altKey || !event.shiftKey || editable(event.target) || !video || !Number.isFinite(video.duration) || video.duration <= 0 || isAd()) return;
      if (event.target instanceof Element && event.target.closest('button, [role="button"], [role="menu"], [role="dialog"]')) return;
      if (event.key !== '<' && event.key !== '>') return;
      speed = Math.min(4, Math.max(0.3, Math.round((video.playbackRate + (event.key === '>' ? 0.1 : -0.1)) * 10) / 10));
      video.playbackRate = speed;
      ctx.save({ speed }).catch(() => {});
      event.preventDefault();
      event.stopPropagation();
    }, { capture: true, signal });
    if (settings.scrollVolume) document.addEventListener('wheel', event => {
      if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey || event.shiftKey || !event.deltaY || !video || isAd() || editable(event.target)) return;
      const target = event.target;
      if (!(target instanceof Element) || !target.closest('#movie_player') || target.closest('.ytp-settings-menu, .ytp-popup, .ytp-volume-panel')) return;
      video.volume = Math.min(1, Math.max(0, Math.round((video.volume + (event.deltaY < 0 ? 0.05 : -0.05)) * 100) / 100));
      if (video.volume > 0) video.muted = false;
      event.preventDefault();
    }, { passive: false, signal });
    if (settings.speedEnabled || settings.scrollVolume) ctx.onChange(sync);
    signal.addEventListener('abort', () => { if (video) video.removeEventListener('loadedmetadata', mediaReady); }, { once: true });
  });
})();
