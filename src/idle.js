(() => {
  if (document.dispatchEvent(new Event('breeze:idle-query', {cancelable: true})) || document.designMode === 'on') return false;
  if (document.querySelector('[contenteditable=true]:focus, iframe:focus')) return false;
  for (const media of document.querySelectorAll('video,audio')) {
    if (!media.paused || media.currentTime > 0 || media.srcObject) return false;
  }
  for (const input of document.querySelectorAll('input,textarea')) {
    if (['hidden', 'radio', 'checkbox'].includes(input.type)) continue;
    if (input.files?.length) return false;
    if (input.value !== input.defaultValue || input.checked !== input.defaultChecked) return false;
  }
  for (const list of document.querySelectorAll('select')) {
    if ([...list.options].some(option => option.defaultSelected && !option.selected)) return false;
  }
  return true;
})()
