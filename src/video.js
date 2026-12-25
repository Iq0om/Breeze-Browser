(() => {
  'use strict';
  if (!/^https?:$/.test(location.protocol)) return;
  const openVideo=window.open.bind(window);
  const yt = ['www.youtube.com','youtube.com','m.youtube.com','www.youtube-nocookie.com'].includes(location.hostname);
  let current, host, button, animation, hide;
  function close() {
    clearTimeout(hide);
    current = null;
    host?.remove();
    observer?.disconnect();
  }
  const observer = new ResizeObserver(position);
  function position() {
    if (!current) return;
    if (current.mediaKeys || current.closest('.ad-showing,.ad-interrupting')) {close();return;}
    const box = current.getBoundingClientRect();
    if (!current.isConnected || box.width < 200 || box.height < 110 ||
        box.bottom < 60 || box.top > innerHeight || box.right < 130 || box.left > innerWidth) {
      close();
      return;
    }
    const root = document.fullscreenElement || document.documentElement;
    if (host.parentNode !== root) root.append(host);
    host.style.setProperty('left', Math.min(innerWidth - 188, Math.max(6, box.right - 188)) + 'px', 'important');
    host.style.setProperty('top', Math.max(yt && !document.fullscreenElement ? 72 : 8, box.top + 12) + 'px', 'important');
  }
  function makeButton() {
    host = document.createElement('div');
    host.style.cssText = 'all:initial!important;position:fixed!important;z-index:2147483647!important;display:block!important;width:max-content!important;height:max-content!important';
    const shadow = host.attachShadow({mode:'closed'});
    button = document.createElement('button');
    button.type = 'button';
    button.dir = 'rtl';
    button.textContent = yt ? '↓  تحميل  ▾  الجودة' : '↓  تحميل الفيديو';
    button.title = 'Mister Download Manager';
    button.style.cssText = 'padding:8px 16px;border-radius:18px;background:#62e5ca;color:#092624;border:1px solid #89f5df;font:600 14px "Segoe UI",sans-serif;cursor:pointer;box-shadow:0 2px 12px #0006';
    button.addEventListener('click', event => {
      if (!event.isTrusted || !current || current.mediaKeys || current.closest('.ad-showing,.ad-interrupting')) return;
      event.stopPropagation();
      event.preventDefault();
      const src = current.currentSrc || current.src;
      const direct = /^https?:\/\//.test(src) && !/\.(m3u8|mpd)([?#]|$)/i.test(src);
      const address = !yt && direct ? src : location.href;
      if (yt) {
        button.textContent='جارٍ جلب الجودات…';
        setTimeout(()=>{button.textContent='↓  تحميل  ▾  الجودة'},4500);
      }
      openVideo('https://video.breeze.invalid/#__VIDEO_KEY__/' + encodeURIComponent(address), '_blank');
    });
    shadow.append(button);
  }
  function show(video) {
    if (!video || video.mediaKeys || video.closest('.ad-showing')) return;
    if (!host) makeButton();
    if (video !== current) {
      observer.disconnect();
      current = video;
      observer.observe(video);
    }
    position();
    clearTimeout(hide);
    if (!yt) hide = setTimeout(close, 4500);
  }
  const videos = document.getElementsByTagName("video");
  function handlePointer(event) {
    if (animation || !event.isTrusted) return;
    if (event.target === host) {clearTimeout(hide); return;}
    if (!videos.length) return;
    if (yt && current && current.isConnected && !current.closest('.ad-showing,.ad-interrupting')) return;
    const x=event.clientX, y=event.clientY;
    animation = requestAnimationFrame(() => {
      animation = 0;
      for (const v of videos) {
        const r = v.getBoundingClientRect();
        if (r.width >= 200 && x >= r.left && x < r.right &&
            y >= r.top && y < r.bottom) {
          show(v);
          return;
        }
      }
    });
  }
  document.addEventListener('playing', event => {
    if (event.target instanceof HTMLVideoElement) show(event.target);
  }, true);
  if (yt) {
    const refresh = () => {
      const main = document.querySelector('#movie_player video.html5-main-video');
      if (!main || main.closest('.ad-showing,.ad-interrupting') || main.mediaKeys) close();
      else if (main.getBoundingClientRect().width >= 200) show(main);
    };
    for (const name of ['loadeddata','yt-navigate-finish','yt-player-updated','canplay','resize']) document.addEventListener(name,refresh,true);
    document.addEventListener('visibilitychange',()=>{if(!document.hidden)refresh()});
  }
  document.addEventListener('pointermove', handlePointer, {capture:true, passive:true});
  document.addEventListener('pointerdown', handlePointer, {capture:true, passive:true});
  document.addEventListener('scroll', position, {capture:true, passive:true});
  window.addEventListener('resize', position);
  document.addEventListener('fullscreenchange', position);
  document.addEventListener('visibilitychange', () => {if(document.hidden)close()});
  window.addEventListener('pagehide', close);
})();
