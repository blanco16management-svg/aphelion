// Two fingers to the side on a touchpad: the page moves along, and Aphelion shows the one before it below. On a Mac the engine does
// that by itself, on Windows it only tells the page. b1, b-1: it begins, back or forward. m.25: a quarter of the way. g and c with a
// speed: let go, and it leaves or comes back. What the page can scroll itself, or wants for itself, stays with the page.
if(top===window){let on=0,sum=0,off=false,at=0,end=0,peak=0,falls=0,was=0,speed=0;const QUIET=140,START=14,HALF=.5;
const post=v=>(%POST%)('aphelionwatch','drag',v),far=()=>Math.min(1,Math.max(0,sum*on-START)/innerWidth);
const takes=(path,d)=>{for(const e of path){if(!(e instanceof Element))continue;const c=getComputedStyle(e),root=e===document.scrollingElement;if(c.overscrollBehaviorX!=='auto')return true;
const room=e.scrollWidth-e.clientWidth;if(room<2||(root?/hidden|clip/:/visible|hidden|clip/).test(c.overflowX)||root&&document.body&&/hidden|clip/.test(getComputedStyle(document.body).overflowX))continue;const x=Math.abs(e.scrollLeft);if((d>0)!==(c.direction==='rtl')?x<room-1:x>1)return true}return false};
const stop=(how,v=0)=>{clearTimeout(end);if(on)post(how+v.toFixed(2));on=0;off=true};
// Nothing more comes. Fingers that lie still say nothing either, so it waits a little longer unless it was rolling out.
const rest=()=>stop(far()>=HALF?'g':'c');
addEventListener('wheel',e=>{const now=e.timeStamp,gap=now-at;at=now;if(gap>QUIET&&!on){sum=0;off=false;peak=falls=was=speed=0}if(off)return;
const dx=e.deltaX,dy=e.deltaY,big=Math.abs(dx);
// A wheel that tilts goes in big steps, and Shift or Ctrl mean something else.
if(!on&&(e.deltaMode||e.shiftKey||e.ctrlKey||big>=100&&big%20===0||Math.abs(dy)>big)){if(Math.abs(dy)>3||big>=100)off=true;return}
sum+=dx;speed+=((gap<QUIET&&gap>0?dx/gap:0)-speed)*.5;
if(!on){if(Math.abs(sum)<START)return;const way=Math.sign(sum),path=e.composedPath();if(takes(path,way)){off=true;return}
on=way;setTimeout(()=>{if(!on)return;if(e.defaultPrevented){on=0;off=true}else post('b'+-way)},0)}
else post('m'+far().toFixed(4));
// After the fingers are gone it rolls on by itself, slower and slower. A quick flick is enough then.
falls=big<was?falls+1:0;was=big;peak=Math.max(peak,Math.abs(speed));const out=speed*on*1000/innerWidth;
if(far()>=HALF&&out>.2)return stop('g',out);if(falls>=3&&peak>1.1&&out>.3&&far()>.08)return stop('g',out);if(falls>=6&&big<2&&far()<HALF)return stop('c',out);
clearTimeout(end);end=setTimeout(rest,falls>2?90:450)},{passive:true})}
