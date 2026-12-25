(() => {
  'use strict';
  const web = ['https:', 'http:'].includes(location.protocol);
  const inherited = window !== window.top && ['about:', 'blob:'].includes(location.protocol) &&
    /^https?:/.test(location.ancestorOrigins?.[0] || '');
  if (!web && !inherited) return;
  // Scope the noise to the top origin and this browser run, without storing an ID.
  const ancestors = location.ancestorOrigins;
  const site = ancestors?.length ? ancestors[ancestors.length - 1] : location.origin;
  let seed = __BREEZE_SEED__;
  for (let i = 0; i < site.length; i++) seed = Math.imul(seed ^ site.charCodeAt(i), 16777619) >>> 0;
  const wrap = (proto, key, fn) => {
    const original = proto?.[key];
    if (typeof original !== 'function') return;
    Object.defineProperty(proto, key, {
      configurable: true, writable: true,
      value: new Proxy(original, { apply: fn })
    });
  };
  for (const [key, value] of [['hardwareConcurrency', 8], ['deviceMemory', 8], ['globalPrivacyControl', true]]) {
    if (key in navigator || key === 'globalPrivacyControl')
      Object.defineProperty(Navigator.prototype, key, { configurable: true, enumerable: true, get: () => value });
  }
  for (const context of [window.WebGLRenderingContext, window.WebGL2RenderingContext]) {
    wrap(context?.prototype, 'getParameter', (fn, obj, args) => {
      const result = Reflect.apply(fn, obj, args);
      if (result && args[0] === 0x9245) return 'WebKit';
      if (result && args[0] === 0x9246) return 'WebKit WebGL';
      return result;
    });
  }
  // Avoid disclosing local hardware names and the size of reserved desktop bars.
  function standardize(proto, key, value) {
    if (!proto) return;
    const descriptor = Object.getOwnPropertyDescriptor(proto, key);
    if (!descriptor?.configurable || !descriptor.get) return;
    const getter = new Proxy(descriptor.get, {
      apply(original, target, args) {
        Reflect.apply(original, target, args);
        return typeof value === 'function' ? value(target) : value;
      }
    });
    Object.defineProperty(proto, key, {...descriptor, get: getter});
  }
  for (const key of ['vendor', 'architecture', 'device', 'description']) {
    standardize(window.GPUAdapterInfo?.prototype, key, '');
  }
  standardize(window.Screen?.prototype, 'availWidth', screen => screen.width);
  standardize(window.Screen?.prototype, 'availHeight', screen => screen.height);
  for (const key of ['availTop','availLeft']) standardize(window.Screen?.prototype, key, 0);
  standardize(window.NetworkInformation?.prototype, 'rtt', 100);
  standardize(window.NetworkInformation?.prototype, 'downlink', 10);
  if (typeof window.queryLocalFonts === 'function') {
    wrap(window, 'queryLocalFonts', () => Promise.reject(new DOMException('Font access denied','NotAllowedError')));
  }
  // Suppress unique hardware identifiers before access has been granted.
  wrap(window.MediaDevices?.prototype, 'enumerateDevices', (fn, obj, args) =>
    Reflect.apply(fn, obj, args).then(devices => {
      if (devices.some(device => device.label)) return devices;
      const kinds = new Set();
      return devices.filter(device => {
        if (kinds.has(device.kind)) return false;
        kinds.add(device.kind);
        return true;
      });
    }));
  // Bucket disk capacity without modifying the site's actual allocation.
  wrap(window.StorageManager?.prototype, 'estimate', (fn, obj, args) =>
    Reflect.apply(fn, obj, args).then(estimate => {
      const unit = 1024 ** 3;
      if (Number.isFinite(estimate.quota) && estimate.quota >= unit) {
        const bucket = unit * 2 ** Math.floor(Math.log2(estimate.quota / unit));
        if (bucket >= (estimate.usage || 0)) estimate.quota = bucket;
      }
      return estimate;
    }));
  standardize(window.Performance?.prototype, 'memory', undefined);
  for (const [key, value] of Object.entries({charging:true, level:1, chargingTime:0, dischargingTime:Infinity})) standardize(window.BatteryManager?.prototype, key, value);
  // Limit high-entropy hints visible to page scripts.
  wrap(window.NavigatorUAData?.prototype, 'getHighEntropyValues', (fn, obj, args) =>
    Reflect.apply(fn, obj, args).then(values => {
      for (const key of ['architecture', 'bitness', 'model', 'platformVersion']) {
        if (key in values) values[key] = '';
      }
      if ('wow64' in values) values.wow64 = false;
      if ('formFactors' in values) values.formFactors = [navigator.userAgentData.mobile ? 'Mobile' : 'Desktop'];
      if ('uaFullVersion' in values) values.uaFullVersion = values.uaFullVersion.split('.')[0] + '.0.0.0';
      if (values.fullVersionList) values.fullVersionList = values.fullVersionList.map(({brand, version}) =>
        ({brand, version: version.split('.')[0] + '.0.0.0'}));
      return values;
    }));
  // Reduce the device specific graphics driver list while preserving the supported features.
  for (const gl of [window.WebGLRenderingContext, window.WebGL2RenderingContext]) {
    wrap(gl?.prototype, 'getSupportedExtensions', (fn,obj,args) => {
      const list = Reflect.apply(fn,obj,args);
      return list?.slice().sort() ?? list;
    });
  }
  standardize(window.Screen?.prototype, 'colorDepth', 24);
  standardize(window.Screen?.prototype, 'pixelDepth', 24);
  // Only adjust analysis readouts. Never modify a playback buffer.
  for (const key of ['getFloatFrequencyData','getFloatTimeDomainData']) {
    wrap(window.AnalyserNode?.prototype, key, (fn, node, args) => {
      const result = Reflect.apply(fn, node, args);
      const data = args[0];
      const length = Math.min(data.length, key === 'getFloatFrequencyData' ? node.frequencyBinCount : node.fftSize);
      const factor = 1 + ((seed % 401) - 200) / 100000000;
      for (let i = 0; i < length; i++) {
        if (Number.isFinite(data[i])) data[i] *= factor;
      }
      return result;
    });
  }
  // Perturb a few low bits on small readbacks only. Do not edit the source surface.
  function perturb(image) {
    const data = image.data;
    if (data.length < 64 || data.length > 4194304 || !(data instanceof Uint8ClampedArray)) return;
    let state = seed;
    for (let i = 0; i < 24; i++) {
      state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
      const pixel = (state % (data.length / 4)) * 4;
      if (data[pixel + 3]) data[pixel + i % 3] ^= 1;
    }
  }
  for (const context of [window.WebGLRenderingContext, window.WebGL2RenderingContext]) {
    wrap(context?.prototype, 'readPixels', (fn, obj, args) => {
      const result = Reflect.apply(fn, obj, args);
      const [, , width, height, format, type, data, offset = 0] = args;
      if (format === 0x1908 && type === 0x1401 && data instanceof Uint8Array &&
          width > 0 && height > 0 && width * height <= 1048576 && Number.isInteger(offset) &&
          offset >= 0 && data.length >= offset + width * height * 4) {
        perturb({data: new Uint8ClampedArray(data.buffer, data.byteOffset + offset, width * height * 4)});
      }
      return result;
    });
  }
  const read = CanvasRenderingContext2D.prototype.getImageData;
  const offscreenRead = window.OffscreenCanvasRenderingContext2D?.prototype.getImageData;
  wrap(window.OffscreenCanvas?.prototype, 'convertToBlob', (fn, canvas, args) => {
    const {width, height} = canvas;
    if (!offscreenRead || width * height < 16 || width * height > 1048576) return Reflect.apply(fn, canvas, args);
    try {
      const copy = new OffscreenCanvas(width, height);
      const ctx = copy.getContext('2d');
      ctx.drawImage(canvas, 0, 0);
      const image = Reflect.apply(offscreenRead, ctx, [0, 0, width, height]);
      perturb(image);
      ctx.putImageData(image, 0, 0);
      return Reflect.apply(fn, copy, args);
    } catch { return Reflect.apply(fn, canvas, args); }
  });
  for (const type of [window.CanvasRenderingContext2D, window.OffscreenCanvasRenderingContext2D]) {
    wrap(type?.prototype, 'getImageData', (fn, obj, args) => {
      const image = Reflect.apply(fn, obj, args);
      perturb(image);
      return image;
    });
  }
  for (const method of ['toDataURL', 'toBlob']) {
    wrap(HTMLCanvasElement.prototype, method, (fn, canvas, args) => {
      const {width, height} = canvas;
      if (width * height < 16 || width * height > 1048576) return Reflect.apply(fn, canvas, args);
      const copy = document.createElement('canvas');
      copy.width = width;
      copy.height = height;
      const ctx = copy.getContext('2d');
      if (!ctx) return Reflect.apply(fn, canvas, args);
      ctx.drawImage(canvas, 0, 0);
      const image = Reflect.apply(read, ctx, [0, 0, width, height]);
      perturb(image);
      ctx.putImageData(image, 0, 0);
      return Reflect.apply(fn, copy, args);
    });
  }
})();
