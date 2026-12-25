const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const listeners = {};
class FakeXHR {
  get responseURL(){return 'https://www.youtube.com/youtubei/v1/player?key=dummy'}
  get readyState(){return 4}
  get responseText(){return JSON.stringify({playerAds:[12],videoDetails:{title:'real'}})}
  get response(){return {adSlots:[123], streamingData:{formats:[1]}}}
}
class FakeResponse {
 constructor(url){this.url=url}
 async json(){return {adPlacements:[2],streamingData:{formats:[1]}}}
 async text(){return JSON.stringify({playerResponse:await this.json()})}
}
let clicked=0, showing=false, css='';
let timer, button, observeClass;
const player={classList:{contains:()=>showing},querySelector:()=>button};
const context={location:new URL('https://www.youtube.com/watch?v=dummy'),URL,Response:FakeResponse,XMLHttpRequest:FakeXHR,
 setInterval:fn=>{timer=fn;return 1},clearInterval:()=>{timer=null},
 MutationObserver:class{constructor(fn){observeClass=fn} observe(){} disconnect(){}}, document:{documentElement:{appendChild:s=>css=s.textContent},createElement:()=>({}),getElementById:()=>player,addEventListener:(name,fn)=>listeners[name]=fn},
 addEventListener:()=>{}};
context.window=context;
vm.runInNewContext(fs.readFileSync('src/youtube.js','utf8'),context);
context.ytInitialPlayerResponse={adPlacements:[1],playerAds:[1],adSlots:[1],videoDetails:{title:'preserve'}};
assert.deepEqual(context.ytInitialPlayerResponse,{videoDetails:{title:'preserve'}});
assert.equal(new FakeXHR().response.adSlots,undefined);
assert.equal(JSON.parse(new FakeXHR().responseText).videoDetails.title,'real');
assert.equal(JSON.parse(new FakeXHR().responseText).playerAds,undefined);
assert(css.includes('ytd-ad-slot-renderer'));
listeners.DOMContentLoaded();
assert.equal(clicked,0);
showing=true;
observeClass();
assert.equal(clicked,0);
button={disabled:true,getAttribute:()=>null,getClientRects:()=>[1],click:()=>clicked++};
timer();
assert.equal(clicked,0);
button.disabled=false;
timer();
timer();
assert.equal(clicked,1);
showing=false;
observeClass();
assert.equal(timer,null);
console.log("Delayed mid-roll skip appeared, activated once, timer stopped");
(async()=>{
// Encoded responses and separated ad media must not alter the main timeline.
const parsed=vm.runInNewContext('JSON.parse(\'{"videoDetails":{"title":"ok"},"adSlots":[1],"playbackTracking":{"adBreaks":[2],"watchtime":5}}\')',context);
assert.equal(parsed.adSlots,undefined);
assert.equal(parsed.playbackTracking.watchtime,5);
assert.equal(parsed.playbackTracking.adBreaks,undefined);
const embedded=new FakeResponse('https://www.youtube.com/youtubei/v1/player/');

const oldQuery=player.querySelector;
const main={duration:150,currentTime:72};
const ad={duration:15,currentTime:0,paused:false,seekable:{length:1,end(){return 15}}};
player.querySelector=sel=>sel.startsWith('.video-ads')?ad:sel==='video.html5-main-video'?main:null;
showing=true;observeClass();assert(ad.currentTime>14);assert.equal(main.currentTime,72);
player.querySelector=sel=>sel.startsWith('.video-ads')||sel==='video.html5-main-video'?main:null;
timer();assert.equal(main.currentTime,72);
context.ytInitialPlayerResponse={videoDetails:{videoId:'dummy',lengthSeconds:'150'}};
const reused={duration:15,currentTime:0,paused:false,seekable:{length:1,end(){return 15}}};
player.querySelector=sel=>sel==='video.html5-main-video'?reused:sel.startsWith('.ytp-ad-preview-container')?{getClientRects:()=>[1]}:null;
timer();assert(reused.currentTime>14);
reused.currentTime=12;reused.duration=150;reused.seekable.end=()=>150;timer();assert.equal(reused.currentTime,12);
showing=false;observeClass();player.querySelector=oldQuery;
assert.equal((await embedded.json()).adPlacements,undefined);
console.log('Stream parsing, nested playback data and separate ad video verified');
const midroll=new FakeResponse('https://www.youtube.com/youtubei/v1/player/ad_break');
assert.deepEqual(await midroll.json(),{streamingData:{formats:[1]}});
const response=new FakeResponse('https://www.youtube.com/youtubei/v1/player');
assert.deepEqual(await response.json(),{streamingData:{formats:[1]}});
assert.deepEqual(JSON.parse(await response.text()),{playerResponse:{streamingData:{formats:[1]}}});
assert.deepEqual((await new FakeResponse('https://example.org/watch').json()).adPlacements,[2]);
console.log('Passed player bootstrap, CSS, XHR, fetch text/JSON, playback data, unrelated response, non-ad playback');
})();
