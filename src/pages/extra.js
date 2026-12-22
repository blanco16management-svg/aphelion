(()=>{const post=(a,v)=>(%POST%)('pc',a,String(v));
addEventListener('mousedown',e=>{if(e.isTrusted)post('down',e.button)},true);
if(top!==window)return;
// The color a site picks for its bar.
let was='';const tint=()=>{const m=[...document.querySelectorAll('meta[name=theme-color]')].find(m=>!m.media||matchMedia(m.media).matches);let c='';if(m){const x=document.createElement('canvas').getContext('2d');x.fillStyle='#010203';x.fillStyle=m.content;c=x.fillStyle}if(c!==was){was=c;post('tint',c)}};
document.addEventListener('DOMContentLoaded',()=>{tint();if(document.head)new MutationObserver(tint).observe(document.head,{childList:true,subtree:true,attributes:true,attributeFilter:['content']})});
// Empty ad boxes. Aphelion gets the names used on the page and answers with the ones to hide.
const known=new Set();let names=[[],[]],timer=0,on=false;
const see=e=>{if(known.size>6000)return;if(e.id&&!known.has('#'+e.id)){known.add('#'+e.id);names[1].push(e.id)}for(const c of e.classList||[])if(!known.has('.'+c)){known.add('.'+c);names[0].push(c)}};
const tell=()=>{if(timer||!(names[0].length||names[1].length))return;timer=setTimeout(()=>{timer=0;post('names',JSON.stringify(names));names=[[],[]]},100)};
const scan=r=>{see(r);for(const e of r.querySelectorAll('[id],[class]'))see(e)};
globalThis.__aphelionhide=(css,more)=>{const s=new CSSStyleSheet();s.replaceSync(css);document.adoptedStyleSheets=[...document.adoptedStyleSheets,s];if(!more||on)return;on=true;
new MutationObserver(l=>{for(const m of l){if(m.type==='attributes')see(m.target);else for(const n of m.addedNodes)if(n.nodeType===1)scan(n)}tell()}).observe(document,{childList:true,subtree:true,attributes:true,attributeFilter:['class','id']});
if(document.documentElement)scan(document.documentElement);tell()};
})()
