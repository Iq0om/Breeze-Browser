(()=>{
 if (!document.documentElement || !/^https?:$/.test(location.protocol)) return null;
 const key=Symbol.for('breeze.cosmetic.pending');
 if (!window[key]){
  const known=new Set(), classes=[],ids=[];
  function add(s,kind){
    if (!s || s.length>96 || known.size>=6000 || known.has(kind+s))return;
    known.add(kind+s);(kind==='#'?ids:classes).push(s);
  }
  function scan(el){
    if(el.nodeType!==1)return;
    add(el.id,'#');for(const c of el.classList)add(c,'.');
  }
  function subtree(el,limit){
    scan(el);
    const walk=document.createTreeWalker(el,1);
    while(limit-->0 && walk.nextNode())scan(walk.currentNode);
  }
  subtree(document.documentElement,5500);
  const changes=new MutationObserver(items=>{
    if(known.size>=6000){changes.disconnect();return}
    let remaining=250;
    for(const m of items){
      if(m.type==='attributes')scan(m.target);
      for(const node of m.addedNodes){
        if(--remaining<0)return;
        if(node.nodeType===1)subtree(node,24);
      }
    }
  });
  changes.observe(document.documentElement,{childList:true,subtree:true,attributes:true,attributeFilter:['id','class']});
  Object.defineProperty(window,key,{value:()=>classes.length||ids.length?[classes.splice(0,1800),ids.splice(0,900)]:null});
 }
 return window[key]();
})()
