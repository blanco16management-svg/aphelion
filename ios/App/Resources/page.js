// Runs next to every page, in a world of its own that the page can't see.
(()=>{const post=(k,v)=>webkit.messageHandlers.aphelion.postMessage([k,v]);
// Failed loads, so blocked trackers can be counted.
let q=[],t=0;addEventListener('error',e=>{const u=e.target&&(e.target.src||e.target.href);if(typeof u!=='string'||!u.startsWith('http'))return;try{q.push(new URL(u).hostname)}catch{}clearTimeout(t);t=setTimeout(()=>post('failed',q.splice(0).slice(0,200)),300)},true);
if(top!==window)return;
// The color at the very top of the page, so the strip behind the clock and battery can match it.
// Everything that lies there is painted on top of each other, so a header under a dimmed layer gets the right color too.
let was=null,w=0,pen;const top1=()=>{w=0;const all=[];let solid=false;for(const e of document.elementsFromPoint(innerWidth/2,1)){const b=getComputedStyle(e).backgroundColor;if(/transparent|,\s*0\)$/.test(b))continue;all.unshift(b);if(!/^rgba|\//.test(b)){solid=true;break}}
let c='';if(solid){pen??=new OffscreenCanvas(1,1).getContext('2d',{willReadFrequently:true});for(const b of all){pen.fillStyle=b;pen.fillRect(0,0,1,1)}const d=pen.getImageData(0,0,1,1).data;c=`rgb(${d[0]}, ${d[1]}, ${d[2]})`}
if(c!==was){was=c;post('top',c)}};
const soon=()=>{if(!w)w=setTimeout(top1,120)};
document.addEventListener('DOMContentLoaded',top1);addEventListener('load',()=>{top1();setTimeout(top1,600)});addEventListener('scroll',soon,{passive:true,capture:true});addEventListener('resize',soon);addEventListener('pageshow',()=>{was=null;soon()});
// The first words or pictures are on the page: now it can be shown.
try{new PerformanceObserver((l,o)=>{if(l.getEntriesByName('first-contentful-paint').length){o.disconnect();top1();post('seen','')}}).observe({type:'paint',buffered:true})}catch{}})()
