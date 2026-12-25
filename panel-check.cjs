const fs=require('node:fs'), vm=require('node:vm'), assert=require('node:assert/strict');
const {webcrypto,createHash}=require('node:crypto');
const target={id:1,url:'https://example.com/a?q=test',active:true}, own={id:2,url:'chrome-extension://test/popup.html',active:true};
function start(candidates,permissions=['tabs'],protocol='chrome-extension:'){
 const query=(q,cb)=>{const a=q.currentWindow||q.lastFocusedWindow?[own]:candidates;if(cb){cb(a);return}return Promise.resolve(a)};
 const env={chrome:{runtime:{id:'test',getManifest:()=>({permissions})},tabs:{query}},location:{protocol,hostname:'test'},TextEncoder,crypto:webcrypto};
 env.self=env.top=env;
 vm.runInNewContext(fs.readFileSync('src/panel-tabs.js','utf8').replaceAll('__EXT_ID__','test').replace('__TARGET_HASH__',createHash('sha256').update(target.url).digest('hex')),env);
 return env.chrome.tabs.query;
}
(async()=>{
 const info={active:true,currentWindow:true},ok=start([own,target]);
 assert.equal((await ok(info))[0],target);
 assert.equal((await new Promise(r=>ok({active:true,lastFocusedWindow:true},r)))[0],target);
 assert.equal((await ok({})).length,2);
 assert.equal((await ok({...info,pinned:true}))[0],own);
 for(const restricted of [start([own,target],[]),start([own,target],['tabs'],'https:'),start([own,{...target,incognito:true}]),start([own,target,{...target,id:3}]),start([own])]){
 assert.equal((await restricted(info))[0],own);
 }
 console.log('Verified active tab, callbacks, permissions, origin, ambiguous and private tab handling.');
})().catch(e=>{console.error(e);process.exitCode=1});
