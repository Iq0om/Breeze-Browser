(() => {
  'use strict';
  if (self !== top || location.protocol !== 'chrome-extension:' ||
      location.hostname !== '__EXT_ID__' || globalThis.chrome?.runtime?.id !== '__EXT_ID__') return;
  const tabs = chrome.tabs;
  if (!tabs?.query || !chrome.runtime.getManifest().permissions?.includes('tabs')) return;
  const native = tabs.query.bind(tabs);
  const enc = new TextEncoder();
  async function matches(tab) {
    if (tab.incognito || !/^https?:\/\//.test(tab.url || '')) return false;
    const data = await crypto.subtle.digest('SHA-256',enc.encode(tab.url));
    return Array.from(new Uint8Array(data), b=>b.toString(16).padStart(2,'0')).join('') === '__TARGET_HASH__';
  }
  // Only select from native results already available to this extension.
  const query = function(info,callback) {
    if (!info || info.active !== true || !(info.currentWindow === true || info.lastFocusedWindow === true) ||
        !Object.keys(info).every(k=>['active','currentWindow','lastFocusedWindow'].includes(k)) ||
        info.currentWindow === false || info.lastFocusedWindow === false) return native(...arguments);
    const result = native({active:true}).then(async candidates => {
      const ok = await Promise.all(candidates.map(matches));
      const selected = candidates.filter((_,i)=>ok[i]);
      return selected.length === 1 ? selected : native(info);
    });
    if (typeof callback !== 'function') return result;
    result.then(callback,()=>native(info,callback));
  };
  Object.defineProperty(tabs,'query',{value:query,writable:true,configurable:true,enumerable:true});
})();
