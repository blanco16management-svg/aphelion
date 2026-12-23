(()=>{const post=(a,v)=>(%POST%)('pc',a,String(v));
addEventListener('mousedown',e=>{if(e.isTrusted)post('down',e.button)},true);
if(top!==window)return;
// The color a site picks for its bar.
let was='';const tint=()=>{const m=[...document.querySelectorAll('meta[name=theme-color]')].find(m=>!m.media||matchMedia(m.media).matches);let c='';if(m){const x=document.createElement('canvas').getContext('2d');x.fillStyle='#010203';x.fillStyle=m.content;c=x.fillStyle}if(c!==was){was=c;post('tint',c)}};
document.addEventListener('DOMContentLoaded',()=>{tint();if(document.head)new MutationObserver(tint).observe(document.head,{childList:true,subtree:true,attributes:true,attributeFilter:['content']})});
})()
