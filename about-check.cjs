const fs = require('node:fs'), vm = require('node:vm'), assert = require('node:assert/strict');
const html = fs.readFileSync('src/about.html', 'utf8');
const link = {}, status = {}, note = {};
const context = {document:{body:{dataset:{}}, querySelector:id=>({'#status':status,'#action':link,'#note':note})[id]}};
vm.runInNewContext(html.split('<script>')[1].split('</script>')[0].replace('__STATE__','["idle","start"]'),context);
assert.equal(link.href,'https://hub.invalid/check');
for(const [state,action] of [['busy',null],['current','check'],['error','check'],['portable','release'],['ready','restart']]){
 context.render(state,state);
 assert.equal(status.textContent,state);
 assert.equal(link.hidden,!action);
 if(action) assert.equal(link.href,'https://hub.invalid/'+action);
}
assert.match(link.textContent,/إعادة التشغيل/);
console.log('About actions verified');