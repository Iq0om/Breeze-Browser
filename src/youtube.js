(() => {
  'use strict';
  if (!['www.youtube.com', 'youtube.com', 'm.youtube.com', 'www.youtube-nocookie.com'].includes(location.hostname)) return;
  const css = [
    'ytm-promoted-sparkles-web-renderer','ytd-promoted-video-renderer','yt-ad-slot-renderer',
    'ytd-rich-section-renderer:has(ytd-in-feed-ad-layout-renderer)', 'ytd-ad-slot-renderer','ytd-promoted-sparkles-web-renderer','ytm-promoted-video-renderer','ytd-compact-promoted-video-renderer','ytd-promoted-sparkles-text-search-renderer','ytd-rich-item-renderer:has(ytd-in-feed-ad-layout-renderer)','ytm-companion-ad-renderer','ytd-display-ad-renderer', 'ytd-promoted-video-renderer',
    'ytd-promoted-sparkles-web-renderer','ytd-promoted-sparkles-text-search-renderer',
    'ytd-in-feed-ad-layout-renderer', 'ytd-banner-promo-renderer', 'ytd-action-companion-ad-renderer',
    'ytd-rich-item-renderer:has(ytd-ad-slot-renderer)', 'ytm-ad-slot-renderer',
    'ytd-companion-slot-renderer', 'ytd-player-legacy-desktop-watch-ads-renderer',
    'ytd-search-pyv-renderer', '#masthead-ad', '#player-ads', '#panels ytd-engagement-panel-section-list-renderer[target-id="engagement-panel-ads"]',
    '.ytp-ad-overlay-container', '.ytp-ad-image-overlay', '.ytp-ad-text-overlay'
  ].join(',') + '{display:none!important}';
  const installStyle = () => {
    const sheet = document.createElement('style');
    sheet.textContent = css;
    (document.head || document.documentElement).appendChild(sheet);
  };
  if (document.documentElement) installStyle();
  else document.addEventListener('DOMContentLoaded', installStyle, {once:true});
  const parse = JSON.parse;
  function clean(player) {
    if (!player || typeof player !== 'object') return player;
    for (const key of ['adPlacements', 'playerAds', 'adSlots', 'adBreakHeartbeatParams', 'adBreakParams', 'adBreaks', 'adSlotMetadata', 'adPlaybackContext', 'adBreakServiceRenderer', 'adBreakMetadata', 'adSafetyReason']) {
      if (Object.hasOwn(player, key)) Reflect.deleteProperty(player, key);
    }
    return player;
  }
  let initial = sanitize(window.ytInitialPlayerResponse);
  Object.defineProperty(window, 'ytInitialPlayerResponse', {
    configurable: true, enumerable: true,
    get: () => initial, set: value => {initial = sanitize(value);}
  });
  // Some player paths parse a stream directly instead of calling Response.json().
  JSON.parse = new Proxy(parse, {apply(fn, receiver, args) {
    const obj = Reflect.apply(fn, receiver, args);
    if (obj && typeof obj === 'object' && (obj.videoDetails || obj.playabilityStatus ||
        obj.playerResponse || obj.response?.playerResponse || obj.player?.videoDetails || obj.player?.args || obj.args?.raw_player_response || obj.args?.player_response)) return sanitize(obj);
    return obj;
  }});
  const isPlayer = url => {
    if (!url) return false;
    try {
      const u = new URL(url);
      return (u.origin === location.origin || u.hostname === 'youtubei.googleapis.com') &&
        ['/youtubei/v1/player', '/youtubei/v1/next', '/youtubei/v1/player/ad_break', '/youtubei/v1/get_midroll_info', '/youtubei/v1/reel/reel_item_watch'].includes(u.pathname.replace(/\/$/,''));
    } catch {return false;}
  };
  function sanitize(data) {
    if (typeof data === 'string') {
      if (!/"(adPlacements|playerAds|adSlots|adBreakHeartbeatParams|adBreakParams|adBreaks|adSlotMetadata|adPlaybackContext|adBreakServiceRenderer|adBreakMetadata)"/.test(data)) return data;
      try {return JSON.stringify(sanitize(parse(data)));} catch {return data;}
    }
    if (Array.isArray(data)) return data.map(sanitize);
    if (!data || typeof data !== 'object') return data;
    for (const container of [data, data.response, data.player, data.playerResponse, data.response?.playerResponse]) {
      if (!container || typeof container !== 'object') continue;
      clean(container);
      if (typeof container.playerResponse === 'string') container.playerResponse = sanitize(container.playerResponse);
      else if (container.playerResponse) clean(container.playerResponse);
      if (container.playbackTracking) clean(container.playbackTracking);
    }
    for (const path of [data?.player?.args, data?.args, data?.playerConfig?.args]) {
      if(!path)continue;
      for(const name of ['raw_player_response','player_response']){
        if(typeof path[name]==='string') path[name]=sanitize(path[name]);
        else clean(path[name]);
      }
    }
    if (data?.response?.playerResponse) clean(data.response.playerResponse);
    if (data?.player) clean(data.player);
    return clean(data);
  }
  for (const method of ['json','text']) {
    Response.prototype[method] = new Proxy(Response.prototype[method], {
      apply(fn, response, args) {
        const promise = Reflect.apply(fn, response, args);
        return isPlayer(response.url) ? promise.then(sanitize) : promise;
      }
    });
  }
  for (const key of ['response', 'responseText']) {
    const proto = XMLHttpRequest.prototype;
    const desc = Object.getOwnPropertyDescriptor(proto, key);
    if (!desc?.configurable || !desc.get) continue;
    Object.defineProperty(proto, key, {...desc, get() {
      const data = desc.get.call(this);
      return this.readyState === 4 && isPlayer(this.responseURL) ? sanitize(data) : data;
    }});
  }
  // A mid-roll can replace the ad controls without replacing the player.
  let player, watcher, timer;
  const buttonSelector = [
    'button.ytp-skip-ad-button', 'button.ytp-ad-skip-button',
    'button.ytp-ad-skip-button-modern', 'button.ytp-skip-ad-button-modern'
  ].join(',');
  let lastButton, lastClick = 0;
  function activeAd() {
    return player?.classList.contains('ad-showing') || player?.classList.contains('ad-interrupting');
  }
  function checkAd() {
    if (!activeAd()) {
      if (timer) clearInterval(timer);
      timer = undefined;
      lastButton = null;
      return;
    }
    if (!timer) timer = setInterval(checkAd, 200);
    const candidates = player.querySelectorAll?.(buttonSelector + ',.ytp-skip-ad-button button, .ytp-ad-skip-button-container button, .ytp-ad-skip-button-modern');
    const button = candidates ? Array.from(candidates).find(b => !b.disabled && b.getAttribute('aria-disabled') !== 'true' && b.getClientRects().length) : player.querySelector(buttonSelector);
    // A reused player must show both an ad overlay and a timeline that differs from the main video.
    const media=player.querySelector('video.html5-main-video');
    const original=Number(window.ytInitialPlayerResponse?.videoDetails?.lengthSeconds);
    const currentId=new URL(location.href).searchParams.get('v');
    if(!button && media && currentId && currentId===window.ytInitialPlayerResponse?.videoDetails?.videoId &&
       player.classList.contains('ad-showing') && !media.paused && !media.seeking &&
       original>0 && media.duration>1 && media.duration<180 && Math.abs(media.duration-original)>3 &&
       player.querySelector('.ytp-ad-preview-container,.ytp-ad-text,.ytp-ad-simple-ad-badge,.ytp-ad-player-overlay')?.getClientRects?.().length &&
       media.seekable?.length && media.seekable.end(media.seekable.length-1)>=media.duration-.2 && media.currentTime<media.duration-.35){
       try{media.currentTime=media.duration-.1}catch{}
    }
    if (!button || button.disabled || !button.getClientRects().length) {
      const ad = player.querySelector('.video-ads video, video.ytp-ad-video');
      if (ad && ad !== player.querySelector('video.html5-main-video') && !ad.paused &&
          Number.isFinite(ad.duration) && ad.duration > 0 && ad.currentTime + 0.3 < ad.duration &&
          ad.seekable?.length && ad.seekable.end(ad.seekable.length - 1) >= ad.duration - 0.2) {
        try { ad.currentTime = ad.duration - 0.1; } catch {}
      }
    }
    if (!button || (button === lastButton && Date.now() - lastClick < 1500) || button.disabled ||
        button.getAttribute('aria-disabled') === 'true' || !button.getClientRects().length) return;
    lastButton = button; lastClick = Date.now();
    button.click();
  }
  function observe() {
    const current = document.getElementById('movie_player') || document.querySelector?.('.html5-video-player');
    if (current !== player) {
      watcher?.disconnect();
      player = current;
      if (current) {
        watcher = new MutationObserver(checkAd);
        watcher.observe(current, {attributes:true, attributeFilter:['class']});
      }
    }
    checkAd();
  }
  document.addEventListener('yt-navigate-finish', observe);
  document.addEventListener('yt-player-updated', observe);
  document.addEventListener('yt-navigate-start', observe);
  document.addEventListener('durationchange', observe,true);
  document.addEventListener('loadeddata', observe,true);
  document.addEventListener('DOMContentLoaded', observe, {once:true});
  document.addEventListener('playing', observe, true);
  document.addEventListener('loadedmetadata', observe, true);
  document.addEventListener('yt-page-data-updated', observe);
  window.addEventListener('load', observe, {once:true});
  window.addEventListener('pageshow', observe);
  window.addEventListener('pagehide', () => {
    watcher?.disconnect();
    player = null;
    checkAd();
  });
})();
