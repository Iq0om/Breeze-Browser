const vm=require('node:vm'),fs=require('node:fs'),assert=require('node:assert/strict');
const check=fs.readFileSync('src/idle.js','utf8');
function eligible({active=false,editor=false,inputs=[],media=[]}) {
  return vm.runInNewContext(check,{navigator:{userActivation:{hasBeenActive:active}},Event:class{},document:{dispatchEvent:()=>active,
    querySelector:()=>editor,querySelectorAll:type=>type==='input,textarea'?inputs:type==='video,audio'?media:[]
  }});
}
assert(eligible({}));
assert(!eligible({active:true}));
assert(!eligible({editor:true}));
assert(!eligible({inputs:[{value:'unsaved',defaultValue:''}]}));
assert(!eligible({media:[{paused:false}]}));
assert(!eligible({media:[{paused:true,currentTime:300}]}));
console.log('Idle guard verified for editing, forms, interaction and media.');

