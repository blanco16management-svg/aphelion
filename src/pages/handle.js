// Choosing your @handle takes the whole screen. Every letter is a wheel that rolls past the ones before it and clicks into place.
// You hold a button until the name is yours: then all of them spin, lock one after the other, and your member number rolls up.
//   const H=handle(box,G,{by,name,invited,rare,seat,over})   by: who invited you. name: the one you have now, when you only change it
//   H.open() comes in. over('mine'|'later') when it is finished. The page hands on what Aphelion answers: H.me(d,what,r) and H.named(n,r)
const HIGH_=1.28,GREY=[128,133,143],DARK=[62,65,72],WHITE=[255,255,255],RED=[255,99,105],GOLD=[246,208,132],ROWS=['abcdefghijklmnopqrstuvwxyz','ABCDEFGHIJKLMNOPQRSTUVWXYZ','0123456789'];
// A small mechanical click: a tap of noise, and a little body under it. The only sound Aphelion makes by itself.
let hears=null,hushed=0,clicked=0;function click(hard=1){const t0=performance.now();if(t0-clicked<20)return;clicked=t0;try{hears??=new AudioContext;if(hears.state==='suspended')hears.resume();clearTimeout(hushed);hushed=setTimeout(()=>hears.suspend(),1500);
const t=hears.currentTime,n=hears.createBufferSource(),b=click.noise??=(()=>{const b=hears.createBuffer(1,hears.sampleRate*.02,hears.sampleRate),d=b.getChannelData(0);for(let i=0;i<d.length;i++)d[i]=(Math.random()*2-1)*Math.exp(-i/d.length*7);return b})(),f=hears.createBiquadFilter(),g=hears.createGain(),o=hears.createOscillator(),h=hears.createGain();
n.buffer=b;f.type='bandpass';f.frequency.value=2500+Math.random()*500;f.Q.value=.9;g.gain.value=.16*hard;n.connect(f).connect(g).connect(hears.destination);n.start(t);
o.type='triangle';o.frequency.setValueAtTime(210+Math.random()*24,t);o.frequency.exponentialRampToValueAtTime(92,t+.035);h.gain.setValueAtTime(.13*hard,t);h.gain.exponentialRampToValueAtTime(.0008,t+.05);o.connect(h).connect(hears.destination);o.start(t);o.stop(t+.06)}catch{}}
/// The row of letters. set(text) rolls to it, tint(color) goes through it from left to right, and spin() lets go of all of them until lock().
function reel(box){const el=(t,c)=>{const e=document.createElement(t);if(c)e.className=c;return e},R=el('div','reel'),caret=el('u'),ink=document.createElement('canvas').getContext('2d');R.setAttribute('aria-hidden','true');R.append(caret);box.append(R);
const known=new Map,wide=c=>{if(!document.fonts.check('590 100px Aphelion')){ink.font='590 100px Aphelion';return ink.measureText(c).width/100-.018}if(!known.size)ink.font='590 100px Aphelion';let v=known.get(c);if(v===undefined)known.set(c,v=ink.measureText(c).width/100-.018);return v},row=c=>ROWS.find(r=>r.includes(c)),back=(c,n)=>{const r=row(c)||'wxyz'+c,k=r.indexOf(c);return Array.from({length:n+1},(_,i)=>r[(k-n+i+r.length*3)%r.length])},next=c=>{const r=row(c);return r?r[(r.indexOf(c)+1)%r.length]:c};
let all=[],F=100,fit=1,vf=0,goal=1,lift=0,vl=0,up=0,jolt=0,vj=0,at=0,cx=0,shake=0,raf=0,then=0,room=1,heard=()=>{};
const at_=(s,y)=>s.i.style.transform=`translate3d(0,${(-y*HIGH_).toFixed(4)}em,0)`;
const put=(s,l,y=0)=>{s.i.replaceChildren(...l.map(c=>{const b=el('b');b.textContent=c;return b}));s.n=l.length;s.y=y;s.goal=l.length-2;at_(s,y)};
const make=(c,wait,fixed)=>{const s={s:el('span'),i:el('i'),c,fixed,v:0,w:0,vw:0,wide:wide(c),x:0,vx:0,now:[...GREY],to:GREY,later:0,wait,done:false,spin:0,out:false,lock:-1};s.s.append(s.i);if(fixed)s.s.className='still';fixed?put(s,[c,c]):put(s,[...back(c,5),next(c)]);if(fixed)s.done=true;return s};
const roll=(s,c,wait)=>{const from=s.c,r=row(c),near=Math.round(s.y),seen=s.i.children[Math.min(s.n-1,Math.max(0,near))]?.textContent||from,l=[seen,...back(c,4),next(c)];if(l[1]===seen)l.shift();s.c=c;s.wide=wide(c);s.wait=wait;s.done=false;put(s,l,Math.max(0,Math.min(1,s.y-near)))};
const live=()=>all.filter(s=>!s.out);
function wake(){if(!raf){then=performance.now();raf=requestAnimationFrame(go)}}
function go(t){const dt=Math.min(.04,Math.max(.001,(t-then)/1000));then=t;raf=step(dt)?requestAnimationFrame(go):0}
const spring=(x,v,to,k,z,dt)=>{const n=3,h=dt/n;for(let i=0;i<n;i++){v+=(-k*k*(x-to)-2*z*k*v)*h;x+=v*h}return[x,v]};
function step(dt){let on=false;for(const s of all){
if(s.wait>0){s.wait-=dt;on=true}else if(s.spin){on=true;s.y+=s.spin*dt;if(s.lock>=0&&(s.lock-=dt)<0){// It has been let go long enough: the next time its own letter comes by, it stays.
const n=s.n-1,k=[...s.i.children].findIndex(b=>b.textContent===s.c);let to=k;while(to<s.y+3)to+=n;s.goal=to;s.v=s.spin;s.spin=0;s.loop=n;s.done=false;s.hard=1.35}}
else if(!s.done||s.v||s.y!==s.goal){const was=s.y;[s.y,s.v]=spring(s.y,s.v,s.goal,s.loop?25:27,.80,dt);if(!s.done&&s.y>=s.goal-.06){s.done=true;if(!s.out&&!s.fixed){click(s.hard||1);s.hard=0;vj+=(s.loop?150:72)*(CALM_?0:1);heard(s)}}if(Math.abs(s.y-s.goal)<.002&&Math.abs(s.v)<.03){s.y=s.goal;s.v=0}else on=true}
const to=s.out||s.wait>0?0:s.wide;if(s.w!==to){[s.w,s.vw]=spring(s.w,s.vw,to,24,1,dt);if(Math.abs(s.w-to)<.0008&&Math.abs(s.vw)<.01){s.w=to;s.vw=0}on=true}
if(s.x||s.vx){[s.x,s.vx]=spring(s.x,s.vx,0,34,.24,dt);if(Math.abs(s.x)<.0006&&Math.abs(s.vx)<.02)s.x=s.vx=0;on=true}
if(s.later>0){s.later-=dt;on=true}else if(s.to.some((v,i)=>Math.abs(v-s.now[i])>.6)){const q=1-Math.exp(-dt*17);s.now=s.now.map((v,i)=>v+(s.to[i]-v)*q);on=true}else s.now=[...s.to];
const f=Math.min(1,Math.max(0,s.w/(s.wide||1))),y=s.loop||s.spin?s.y%(s.n-1):s.y,fast=Math.abs(s.spin||s.v);s.s.style.width=Math.max(0,s.w).toFixed(4)+'em';at_(s,y);s.s.style.transform=s.x?`translateX(${s.x.toFixed(4)}em)`:'';s.s.style.opacity=(f*(1-Math.min(.36,Math.max(0,fast-9)*.012))).toFixed(3);s.s.style.color=`rgb(${s.now.map(Math.round)})`}
for(const s of all)if(s.out&&s.w===0)s.s.remove();all=all.filter(s=>!(s.out&&s.w===0));
const sum=all.reduce((a,s)=>a+(s.out?0:s.wide),0);goal=Math.min(1,room/(Math.max(.4,sum)*F))*(up?up:1);[fit,vf]=spring(fit,vf,goal,15,.92,dt);if(Math.abs(fit-goal)<.0004&&Math.abs(vf)<.002){fit=goal;vf=0}else on=true;
const L=up?liftTo:0;[lift,vl]=spring(lift,vl,L,13,.86,dt);if(Math.abs(lift-L)<.1&&Math.abs(vl)<1){lift=L;vl=0}else on=true;
[jolt,vj]=spring(jolt,vj,0,46,.42,dt);if(Math.abs(jolt)<.03&&Math.abs(vj)<2)jolt=vj=0;else on=true;
// Held, it trembles, more and more.
const a=shake*shake*2.4,q=shake?[Math.sin(then*.071)*a+Math.sin(then*.113)*a*.6,Math.cos(then*.083)*a]:[0,0];if(shake)on=true;
let c=0,k=0;for(const s of all)if(!s.out){if(s.fixed||k<at)c+=s.w;if(!s.fixed)k++}cx=c;caret.style.left=cx.toFixed(4)+'em';
R.style.transform=`translate(-50%,-50%) translate(${q[0].toFixed(2)}px,${(lift+jolt+q[1]).toFixed(2)}px) scale(${(fit*(1+shake*.035)).toFixed(5)})`;return on}
let liftTo=0;
return{el:R,get text(){return live().filter(s=>!s.fixed).map(s=>s.c).join('')},size(f,r){F=f;room=r;R.style.fontSize=f+'px';for(const s of all)s.wide=wide(s.c);wake()},
sign(y){const s=all.find(s=>s.fixed&&!s.out);if(!!s===y)return;if(y){const n=make('@',0,true);all.unshift(n);R.prepend(n.s)}else s.out=true;wake()},
caret(n){at=n;wake()},shake(v){shake=CALM_?0:v;wake()},
set(t,slow=.022){const l=live().filter(s=>!s.fixed),old=l.map(s=>s.c);let a=0,z=0;while(a<old.length&&a<t.length&&old[a]===t[a])a++;while(z<old.length-a&&z<t.length-a&&old[old.length-1-z]===t[t.length-1-z])z++;
const mid=l.slice(a,old.length-z),want=[...t.slice(a,t.length-z)],after=l[old.length-z];want.forEach((c,k)=>{if(mid[k])return roll(mid[k],c,k*slow);const s=make(c,k*slow),i=after?all.indexOf(after):all.length;all.splice(i,0,s);R.insertBefore(s.s,after?after.s:caret);if(CALM_){s.y=s.goal;s.w=s.wide;s.wait=0}});
for(const s of mid.slice(want.length)){s.out=true;s.goal=Math.max(0,s.goal-1);s.done=true;s.wait=0}wake()},
tint(c,gap=.045){let k=0;for(const s of live())if(s.to!==c){s.to=c;s.later=CALM_?0:gap*k++}wake()},
/// Held, they go dark and fill with light from the left. `p` is how far.
fill(p,c){const l=live(),n=l.length;l.forEach((s,k)=>{const q=Math.min(1,Math.max(0,p*(n+.5)-k)),e=q*q*(3-2*q);s.later=0;s.to=DARK.map((v,i)=>v+(c[i]-v)*e)});wake()},
/// They run into each other and spring back.
bump(){if(CALM_)return;const l=live(),m=(l.length-1)/2;l.forEach((s,k)=>s.vx+=(m-k)/(m||1)*4.4+(k%2?-.9:.9));vj+=120;click(1.2);wake()},
spin(){for(const s of live())if(!s.fixed){const r=row(s.c)||'wxyz'+s.c,k=r.indexOf(s.c);s.i.replaceChildren(...[...r,r[0]].map(c=>{const b=el('b');b.textContent=c;return b}));s.n=r.length+1;s.y=k;at_(s,k);s.loop=r.length;s.done=true;s.wait=0;s.spin=30+Math.random()*9;s.lock=-1}wake()},
/// One after the other, from the left. `t`: the name they stop at.
lock(t,gap){return new Promise(ok=>{const l=live().filter(s=>!s.fixed);if(t!==l.map(s=>s.c).join('')){for(const s of l)s.spin=0;this.set(t);return setTimeout(ok,420)}if(CALM_||!l.length){for(const s of l){s.spin=0;s.loop=0;put(s,[s.c,s.c])}wake();return ok()}let left=l.length;heard=()=>{if(!--left){heard=()=>{};ok()}};l.forEach((s,k)=>s.lock=.01+k*gap)})},
rise(scale,y){up=scale;liftTo=y;wake()},fade(){R.style.transition='opacity .7s';R.style.opacity=0},stop(){cancelAnimationFrame(raf);R.remove()}}}
/// The galaxy lies behind the letters, large and a little dark where they stand. A step to the side when the next screen comes.
function handleSeat(phase){const w=innerWidth,h=innerHeight,u=Math.min(w*.62,h*.72),low=h<620;return{...seats(w,h).home,above:phase==='code'?.50:.40,around:phase==='code'?3.2:4.5,roll:phase==='code'?.12:-.14,far:150,zoom:u*.0074,sx:w/2,sy:h*(low?.12:.165),wx:w/2,wy:h*.66,ww:Math.min(w,1500),wh:h*.68,calm:.92,gas:.85}}
const CALM_=matchMedia('(prefers-reduced-motion:reduce)').matches;
function handle(box,G,{by='',name:had='',invited=0,rare=false,seat,over,grains=null,last='Start browsing'}){
const el=(t,c,x)=>{const e=document.createElement(t);if(c)e.className=c;if(x!=null)e.textContent=x;return e},nap=s=>new Promise(r=>setTimeout(r,s*1000));
box.className='hs';const h=el('h1'),p=el('p'),line=el('div','letters'),i=el('input'),says=el('div','says'),ideas=el('div','ideas'),act=el('div','do'),hold=el('button','hold'),go=el('button','primary go','Continue'),no=el('button','quiet','Not now'),deal=el('div','deal'),yes=el('button','tick'),paper=el('dialog','paper'),nr=el('div','no'),nrs=el('div'),dig=el('div'),keep=el('div','keep');
hold.append(el('span','','Hold to claim'),el('span','','Hold to claim'));hold.lastChild.setAttribute('aria-hidden','true');for(const b of[hold,go,no])b.type='button';i.autocomplete='off';i.autocapitalize='off';i.spellcheck=false;says.setAttribute('role','status');
nrs.append(el('small','','No.'),dig);nr.append(nrs);keep.hidden=true;act.append(deal,hold,go,no);
// Nobody gets a name without knowing what it means. It is never ticked from the start.
yes.type='button';yes.setAttribute('role','checkbox');yes.setAttribute('aria-checked','false');yes.innerHTML='<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M4.6 10.6 8.3 14.3 15.6 6.2"/></svg>';const read=el('button','link','privacy policy'),words_=el('span');read.type='button';words_.append('I understand that anyone can see my @handle, and I have read the ',read,'.');deal.append(yes,words_);yes.setAttribute('aria-label','I understand that anyone can see my @handle, and I have read the privacy policy');
const agree=y=>{yes.setAttribute('aria-checked',y);click(1.1);deal.classList.remove('miss');if(y&&ok)say(isFree())};yes.onclick=()=>{agree(yes.getAttribute('aria-checked')!=='true');i.focus()};words_.onclick=e=>{if(e.target!==read)yes.click()};read.onclick=()=>paper.showModal();
{const all=el('button','quiet','Read all of it'),ok_=el('button','primary','Close');all.type=ok_.type='button';all.onclick=()=>send('policy');ok_.onclick=()=>paper.close();const ul=el('ul');for(const t of['Your @handle, your member number and how many friends you invited. Anyone can see these on your page.','The picture and badges you choose, if you choose any. They are on your page too.','The month you joined. Only you see it.','If you used a rare code, that you did. Your page shows it.','Codes that can’t be turned back into anything: one for your recovery code, and one for each computer you use your @handle on.','That your computer has chosen an @handle once, so that it counts as one friend. Not whose computer it is.'])ul.append(el('li','',t));
const row=el('div');row.append(all,ok_);paper.append(el('h2','','What Aphelion’s server keeps'),ul,el('p','','It never gets your name, your email, your IP address in its records, or anything about the pages you visit. You can delete your @handle at any time on your profile page, and all of this goes with it, except that your computer has chosen one.'),row);paper.onclose=()=>i.focus()}
line.append(i);box.append(h,p,line,says,ideas,nr,keep,act,paper);
const W=reel(line);let phase='',busy=false,ok=false,ticket='',friend='',t=0,F=120,gold=false,N=null,asked='',want=0,gone=false,mine_='';
const size=()=>{F=Math.round(Math.max(76,Math.min(innerHeight*.235,innerWidth*.17,208)));box.style.setProperty('--f',F+'px');W.size(F,Math.min(innerWidth-(innerWidth<700?56:140),1280))};
const say=(text,kind='')=>{const was=says.querySelector('span:not(.gone)');if(was?.textContent===text&&was.classList.contains(kind||'x_')===!!kind)return;if(was){was.classList.add('gone');setTimeout(()=>was.remove(),240)}if(text)says.append(el('span',kind,text))};
const plain=()=>gold&&phase==='name'?GOLD:WHITE,spin=(v,s=0)=>{if(G){G.spin=-v;G.wake()}};
const view=()=>seat?seat(phase):null,fly=(s=1.7)=>{if(G&&!CALM_)G.go(view(),s);else G?.sit?.(view())};
// ── what you type ──
const isCode=t=>/-/.test(t)||t.replace(/[^0-9A-Za-z]/g,'').length===16&&/\d/.test(t)&&/[A-Z]/.test(t);
const clean=v=>{if(phase==='code'){v=v.trimStart().replace(/^@/,'').replace(/[^0-9A-Za-z_-]/g,'').slice(0,20);return isCode(v)?v.toUpperCase():v.toLowerCase()}return v.toLowerCase().replace(/[^a-z0-9_]/g,'').slice(0,20)};
function type(v,quiet){i.value=v;if(!quiet)i.setSelectionRange(v.length,v.length);typed()}
function typed(){if(busy)return;const v=clean(i.value),from=i.value.length-(i.selectionEnd??i.value.length);if(v!==i.value){i.value=v;const c=Math.max(0,v.length-from);i.setSelectionRange(c,c)}W.set(v);W.caret(i.selectionStart??v.length);box.classList.toggle('typing',!!v);W.sign(!(phase==='code'&&isCode(v)));clearTimeout(t);ok=false;hold.disabled=true;ideas.replaceChildren();
if(phase==='code'){go.disabled=!v;say('');W.tint(WHITE,.0);return}
W.tint(GREY,0);if(!v)return say('');if(!nameOk(v))return say(/^_|_$|__/.test(v)?'_ goes between letters, one at a time.':'');const need=v.length<4&&!rare&&!gold;if(need&&(NEED[v.length]||0)>invited){say('');t=setTimeout(()=>say(why('short',v)),650);return}
t=setTimeout(()=>{asked=v;send('me',JSON.stringify(['check',v]));t=setTimeout(()=>{if(asked===v&&!ok&&i.value===v)say('Checking…')},700)},150)}
function named(n,r){if(phase!=='name'||busy||n!==i.value)return;clearTimeout(t);asked='';if(r.error)return say(why(r.error,n),'bad');if(n===had){W.tint(plain());return say('@'+n+' is already yours.')}
if(!r.free&&n!==mine_){W.tint(RED,.012);W.bump();say('@'+n+' is taken.','bad');ideas.replaceChildren(...(r.ideas||[]).map((x,k)=>{const b=el('button','','@'+x);b.type='button';b.style.setProperty('--n',k);b.onclick=()=>{type(x);i.focus()};return b}));return}
ok=true;hold.disabled=false;W.tint(plain());G?.ring(.9);say(isFree(),gold?'gold':'')}
const isFree=()=>'@'+i.value+' is free.';
i.oninput=typed;document.addEventListener('selectionchange',()=>{if(document.activeElement===i)W.caret(i.selectionStart??i.value.length)});
// ── a friend, or a rare code ──
function enter(){const v=i.value;if(busy||!v)return;busy=true;go.disabled=true;send('me',JSON.stringify(['enter',v]))}
async function entered(r){busy=false;const v=i.value;if(r.error){W.tint(RED,.012);W.bump();say(why(r.error,v,v),'bad');go.disabled=false;return}
busy=true;act.classList.add('away');if(r.friend){friend=r.friend;W.tint(WHITE);G?.ring(1);say('@'+friend+' invited you.');await nap(1.15)}
else{ticket=v;W.tint(GOLD,.05);for(let k=0;k<v.length;k++)setTimeout(()=>click(.8),k*50);say('A rare code. Any free name can be yours, down to one character.','gold');await gild();await nap(1.3)}
busy=false;mine_=r.name||'';toName(r.name)}
/// The light goes out, and comes back in gold.
async function gild(){gold=true;box.classList.add('rare');if(!G)return;const dim=(to,s)=>new Promise(ok=>{const a=G.light,t0=performance.now();if(CALM_){G.light=to;G.wake();return ok()}(function f(t){const k=Math.min(1,Math.max(0,(t-t0)/s/1000));G.light=a+(to-a)*k*k*(3-2*k);G.wake();k<1?requestAnimationFrame(f):ok()})(t0)});
if(!G.next){const c=box.ownerDocument.getElementById('g');c.style.transition='filter .9s';c.style.filter='sepia(1) saturate(2.1) hue-rotate(-8deg)';return}
await Promise.all([dim(.04,.55),Promise.race([new Promise(r=>G.next({...SHAPE,ink:INKS.gold},r,true)),nap(5)])]);G.swap();dim(1,.7);G.ring(1.7);await nap(.5)}
// ── the screens ──
const title=(a,b)=>{spell(h,a);p.textContent=b;for(const e of[p]){e.style.animation='none';e.offsetWidth;e.style.animation=''}};
function toCode(){phase='code';title('Were you invited?','Type your friend’s @handle, or a rare code.');i.setAttribute('aria-label','Your friend’s @handle, or a rare code');i.maxLength=24;deal.hidden=true;hold.hidden=true;go.hidden=false;go.disabled=true;no.textContent='Skip';fly();if(by)setTimeout(()=>{if(phase==='code'&&!i.value)type(by)},700)}
function toName(give){phase='name';type('');act.classList.remove('away');box.classList.remove('typing');title(had?'Choose a new @handle':'Choose your @handle',had?'@'+had+' is free for others as soon as you change it.':'It’s your name in Aphelion, with a page anyone can see. No email and no password.');i.setAttribute('aria-label','Your @handle');i.maxLength=24;deal.hidden=!!had;hold.hidden=false;hold.disabled=true;go.hidden=true;no.textContent=had?'Cancel':'Not now';say('');fly();i.focus();if(give)setTimeout(()=>type(give),500)}
// ── holding it ──
const agreed=()=>!!had||yes.getAttribute('aria-checked')==='true';let down=0,part=0,held=0;const NEEDS=.95;
function press(){if(!ok||busy||down)return;if(!agreed()){deal.classList.remove('miss');deal.offsetWidth;deal.classList.add('miss');click(1.2);return say('Tick the box first.')}down=1;hold.classList.add('down');box.classList.add('pressed');held=performance.now();requestAnimationFrame(pull);if(G&&!CALM_){const v=view();G.go({...v,far:v.far*.80,zoom:v.zoom*1.16},1.1)}}
function let_(){if(!down)return;down=0;hold.classList.remove('down');box.classList.remove('pressed');if(part<1)W.tint(plain(),.012);if(part<1){if(part<.3)say('Keep holding.');requestAnimationFrame(pull);fly(2.4)}}
function pull(t){const dt=Math.min(.05,Math.max(0,(t-held)/1000));held=t;if(busy)return;part=down?Math.min(1,part+dt/NEEDS):Math.max(0,part-dt/.28);hold.style.setProperty('--p',part);if(down)W.fill(part,plain());W.shake(part);spin(.016+2.4*part*part);if(part>=1)return claim();if(part>0||down)requestAnimationFrame(pull);else{W.shake(0);spin(.016)}}
hold.onpointerdown=e=>{if(e.button)return;e.preventDefault();try{hold.setPointerCapture(e.pointerId)}catch{}press()};hold.onpointerup=hold.onpointercancel=let_;hold.oncontextmenu=e=>e.preventDefault();
// A screen reader can't hold. Its click comes without a pointer.
hold.onclick=e=>{if(!e.detail&&!down&&ok&&!busy)agreed()?claim():press()};
i.onkeydown=e=>{if(e.key==='Enter'){e.preventDefault();if(e.repeat)return;phase==='code'?enter():press()}else if(e.key==='Escape'){e.preventDefault();e.stopPropagation();later()}};i.onkeyup=e=>{if(e.key==='Enter')let_()};i.onblur=()=>let_();addEventListener('blur',let_);
function claim(){busy=true;down=0;part=1;const v=i.value;hold.classList.remove('down');box.classList.remove('pressed');act.classList.add('away');box.classList.add('held');W.shake(0);W.tint(plain(),0);W.spin();G?.ring(1.1);spin(2.6);say('');want=performance.now();send('me',JSON.stringify(had?['name',v]:['make',v,friend,ticket]))}
async function back(why_,bump=true){await nap(Math.max(0,.45-(performance.now()-want)/1000));await W.lock(i.value,.03);busy=false;ok=false;part=0;hold.style.setProperty('--p',0);hold.disabled=true;act.classList.remove('away');box.classList.remove('held');spin(.016);fly();W.tint(bump?RED:plain(),.012);if(bump)W.bump();say(why_,'bad');i.focus()}
async function mine(d,r){const m=d.me;await nap(Math.max(0,.7-(performance.now()-want)/1000));i.disabled=true;box.classList.add('mine');W.tint(gold?GOLD:WHITE,.0);await W.lock(m.name,.115);await nap(.06);G?.ring(1.8);click(1.4);spin(.5);if(G?.build)G.build.all=1;setTimeout(()=>spin(.05),900);setTimeout(()=>spin(.016),1900);
if(had){say('@'+m.name+' is yours.',gold?'gold':'');finish('Done');return}
await nap(.55);const small=m.name.length<4?.72:.6;W.rise(small,-innerHeight*.19);say('');if(m.rare)setTimeout(()=>stardust('@'+m.name),620);
N=dial(dig,true);N.fit();N.jump(0);nr.classList.add('on');await nap(.12);N.set(m.no,4.4);let last_=0;const ticks=setInterval(()=>{const v=Math.floor(N.x);if(v!==last_){last_=v;click(.55)}if(N.x===N.goal)clearInterval(ticks)},34);setTimeout(()=>clearInterval(ticks),2600);
await nap(m.no>9?1.5:.8);say((r.had?'This computer already had an @handle. ':'')+(r.uncounted?'This computer has already counted as someone’s friend. ':'')+'You are member No. '+m.no.toLocaleString('en')+'.',gold?'gold':'');
if(r.code){const row=el('div'),c=el('b','',r.code),b=el('button','','Copy');b.type='button';b.onclick=()=>copyTo(b,()=>r.code);row.append(c,b);keep.replaceChildren(row,el('p','','This code brings your @handle to another computer. Keep it somewhere safe.'));keep.hidden=false}
await nap(.35);finish(last)}
function finish(text){deal.hidden=true;hold.hidden=true;go.hidden=false;go.disabled=false;go.textContent=text;no.hidden=true;act.classList.remove('away');busy=false;go.onclick=()=>leave('mine');go.focus({preventScroll:true,focusVisible:false})}
/// A rare name is made of stardust in the end. The letters give way to it where they stand.
let dust=null;function stardust(text){dust=grains||(typeof words==='function'&&!CALM_?words():null);if(!dust)return;const e=el('h1','dusted',text),r=W.el.getBoundingClientRect(),k=r.height/HIGH_;e.style.fontSize=k+'px';e.style.left=r.left+'px';e.style.right='auto';e.style.top=r.top+'px';box.append(e);const w=e.getBoundingClientRect().width;e.style.left=r.left+(r.width-w)/2+'px';const mid=()=>{const v=view();return[v.sx,v.sy]};dust.show(e,true,mid,mid,1);setTimeout(()=>W.fade(),420)}
const later=()=>{if(busy||gone)return;if(phase==='code'){by='';return toName()}leave('later')};go.onclick=enter;no.onclick=later;
function leave(how){if(gone)return;gone=true;box.style.transition='opacity .35s';box.style.opacity=0;const d=box.ownerDocument.getElementById('dust');if(d){d.style.transition='opacity .35s';d.style.opacity=0}setTimeout(()=>{box.classList.remove('on');W.stop();over(how)},300)}
size();addEventListener('resize',()=>{size()});
return{open(){box.classList.add('on');document.fonts.load('590 100px Aphelion').then(size);W.sign(true);if(had||rare)toName();else toCode();setTimeout(()=>i.focus(),60)},named,get on(){return box.classList.contains('on')},
me(d,what,r){if(what==='enter')return entered(r);if(what==='by'){if(phase==='code'&&!busy&&d.by&&!d.me)type(d.by);return}if(what!=='make'&&what!=='name'||!busy)return;if(r.error)back(why(r.error,i.value,friend),r.error!=='away'&&r.error!=='slow');else mine(d,r)}}}
