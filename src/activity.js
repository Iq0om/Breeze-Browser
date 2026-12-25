(() => {
  if (window !== window.top || !['http:', 'https:'].includes(location.protocol)) return;
  // Only remember whether the page was edited. Never inspect user keystrokes.
  let edited = false;
  function mark(event) {
    if (event.isTrusted) edited = true;
  }
  for (const type of ['beforeinput','input','change','drop','paste','submit']) {
    document.addEventListener(type, mark, {capture: true, passive: true});
  }
  document.addEventListener('breeze:idle-query', event => {
    if (!edited) event.preventDefault();
  }, true);
})();
