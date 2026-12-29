// The galaxy of the home screen stands still, so it is a picture: drawn once by the real one, finer than anything that moves could be,
// and kept on this computer. From then on the home screen needs no graphics engine at all. It answers like galaxy() does, so whoever
// uses it doesn't have to know. `box` is an element over the whole page. none(): this computer can't draw one.
const SHOTS=(()=>{let db=null;const open=()=>db??=new Promise((yes,no)=>{const r=indexedDB.open('galaxy',1);r.onupgradeneeded=()=>r.result.createObjectStore('shots');r.onsuccess=()=>yes(r.result);r.onerror=()=>no(r.error)}),
ask=async(how,f)=>{try{const d=await open();return await new Promise((yes,no)=>{const r=f(d.transaction('shots',how).objectStore('shots'));r.onsuccess=()=>yes(r.result);r.onerror=()=>no(r.error)})}catch{return null}};
return{get:()=>ask('readonly',s=>s.get('home')),keep:v=>ask('readwrite',s=>s.put(v,'home'))}})();
function shot(box,{shape=SHAPE,ready=()=>{},none=()=>{}}={}){
// It lies there the way the real one begins, so one can take the place of the other. Another LOOK draws all of them again. MOST: so many points at most, which is a little more than a large laptop has.
const LOOK=2,MOST=9.5e6,name=k=>JSON.stringify([LOOK,shade(),k]),mk=(t,to)=>{const e=document.createElement(t);to.append(e);return e},pan=mk('div',box),lit=mk('div',pan),veil=mk('canvas',pan);
let W=1,H=1,K=1,at=null,base=null,now=null,made=null,Q=null,qk='',qc=null,bye=0,soon=0,dead=false,jobs=Promise.resolve();
for(const e of[pan,lit])e.style.cssText='position:absolute;inset:0';
// The picture and the soft spot are on pure black, and lie over the color of the page like light, the way the stars do in the real one. A JPEG can't
// hold that color, it comes out bluer than the bar above, and see-through it turns into rings around the words. Black stays black.
box.style.background='#08090a';pan.style.mixBlendMode='screen';
// Behind the words it is darker, the same way the real one does it. Drawn once and small: it is only a soft spot.
{const n=96,x=veil.getContext('2d');veil.width=veil.height=n;const d=x.createImageData(n,n);for(let i=0;i<n*n;i++){const a=((i%n+.5)/n*2-1)*1.4,b=((i/n|0)+.5)/n*2.8-1.4,t=Math.min(1,Math.max(0,(Math.hypot(a*a,b*b)-.25)/1.65));d.data.set([0,0,0,255*(1-t*t*(3-2*t))],i*4)}x.putImageData(d,0,0);veil.style.position='absolute'}
// Where a picture has to lie, to be seen from this seat.
const pose=(p,s,how)=>{const f=s.zoom/p.zoom,r=v=>Math.round(v*K)/K;p.img.style.transition=how?`transform ${how}s var(--calm)`:'none';p.img.style.transform=`translate(${r(s.sx-p.cx*f)}px,${r(s.sy-p.cy*f)}px) scale(${f})`};
const settle=how=>{if(!at)return;if(now)pose(now,at,how);pan.style.transition=how?`opacity ${how*.6}s ease-out`:'none';pan.style.opacity=.03+.97*Math.min(1,at.stars);const a=at.ww*.7,b=at.wh*.7;veil.style.cssText+=`;left:${at.wx-a}px;top:${at.wy-b}px;width:${a*2}px;height:${b*2}px;opacity:${hush(at.calm)}`};
// Enough of it for this window, and sharp enough?
const fits=(p,s)=>{const f=s.zoom/p.zoom;return p.cx*f>s.sx-1&&p.cy*f>s.sy-1&&(p.w-p.cx)*f>W-s.sx-1&&(p.h-p.cy)*f>H-s.sy-1&&(p.most||p.k/f>=K*.85)};
// The real one, for as long as somebody still changes something.
const engine=k=>new Promise(yes=>{clearTimeout(bye);const key=name(k);if(Q&&qk===key)return yes(Q);if(Q)return Q.next(k,()=>{Q.swap();qk=key;yes(Q)},true);if(!chip())return yes(null);qk=key;qc=document.createElement('canvas');
Q=galaxy(qc,{shape:k,part:.3,fine:1024,gasAt:2,keep:true,black:true,least:0,key:'',ready(){setTimeout(()=>yes(Q))}});if(!Q)return yes(null);Q.still=true;Q.motes=.2;setTimeout(()=>yes(null),12000)});
const draw=async(k,s,old)=>{const q=await engine(k);if(!q||dead)return null;let l=s.sx*1.02,t=s.sy*1.02,r=(W-s.sx)*1.02,b=(H-s.sy)*1.02;
// What another window needed stays in it, so two windows of different sizes don't take turns.
if(old){const f=s.zoom/old.zoom,o=[Math.max(l,old.cx*f),Math.max(t,old.cy*f),Math.max(r,(old.w-old.cx)*f),Math.max(b,(old.h-old.cy)*f)];if((o[0]+o[2])*(o[1]+o[3])*K*K<MOST)[l,t,r,b]=o}
const w=Math.ceil(l+r),h=Math.ceil(t+b),fine=Math.sqrt(MOST/(w*h)),e=Math.min(K,fine);l=Math.round(l);t=Math.round(t);q.size(w,h,e);q.sit({...s,sx:l,sy:t,calm:0});
const blob=await new Promise(yes=>qc.toBlob(yes,'image/jpeg',.96));bye=setTimeout(()=>{Q?.stop();Q=null},6000);return blob&&{key:name(k),blob,w,h,cx:l,cy:t,zoom:s.zoom,k:e,most:fine<K}};
const show=async p=>{const i=new Image(),u=URL.createObjectURL(p.blob);i.src=u;try{await i.decode()}catch{return false}finally{URL.revokeObjectURL(u)}if(dead)return false;const was=now;i.alt='';i.style.cssText=`position:absolute;left:0;top:0;width:${p.w}px;height:${p.h}px;max-width:none;transform-origin:0 0`;
now={...p,img:i,blob:null};pose(now,at,0);lit.append(i);if(was){i.animate([{opacity:0},{opacity:1}],{duration:320,easing:'ease-out'}).finished.catch(()=>{}).then(()=>was.img.remove())}else ready();return true};
const keep=p=>{SHOTS.keep(p);return p};
// One after the other: a new shape and a new size may come at the same time.
const next=f=>jobs=jobs.then(f).catch(e=>console.error('shot',e));
const check=()=>next(async()=>{if(dead||now&&fits(now,base)||now&&now.key!==name(shape))return;const p=await draw(shape,base,now);if(p){keep(p);await show(p)}else if(!now&&!dead)none()});
next(async()=>{const p=await SHOTS.get();if(!dead&&p&&p.key===name(shape))await show(p)}).then(check);
const sit=(s,how=0)=>{at=s;if(s.stars>.9&&s.far>150)base=s;settle(how)},no=()=>{};
const me={still:true,angle:.4,energy:0,light:1,spin:0,small:1,motes:0,music:null,sit,place:sit,go:(s,v=3.2)=>sit(s,3/v),pour:s=>sit(s),spot:()=>[at.sx,at.sy],ring:no,lean:no,turn:no,at:no,touch:no,release:no,step:no,
size(w,h,r){const first=W===1;W=w;H=h;K=r;if(!first){clearTimeout(soon);soon=setTimeout(check,350)}},wake(){lit.style.opacity=me.light},draw(){me.wake()},
next(k,then){next(async()=>{const p=await draw(k,base,now);if(p){shape=k;made=p}then?.()})},swap(){const p=made;if(!p)return false;made=null;keep(p);show(p);return true},
stop(){dead=true;clearTimeout(soon);clearTimeout(bye);Q?.stop();Q=null}};return me}
