// Numbers that roll.
const CALM=matchMedia('(prefers-reduced-motion:reduce)').matches;
// Every digit is a wheel. The last one turns freely, and the ones before it only move along while it goes from 9 to 0,
// like the counter in a car. So the number is right at every moment, also on the way.
const dials=new Set;let turning=0,then=0;
function dial(box,whole){const wheels=[],digit=t=>{const b=document.createElement('b');b.textContent=t;return b},make=e=>{const s=document.createElement('span'),i=document.createElement('i');if(e===null)i.append(digit('.'));else for(let d=0;d<=10;d++)i.append(digit(d%10));s.append(i);box.append(s);const w={e,s,i,at:0,show:0,vs:0,wide:0};wheels.push(w);return w};
box.classList.add('dial');for(const e of[4,3,2,1,0,null,-1,-2])if(!whole||e>=0)make(e);
const D={x:0,v:0,goal:0,low:0,soft:7,
fit(){for(const w of wheels){w.i.style.width='auto';w.wide=w.i.getBoundingClientRect().width/(w.i.getBoundingClientRect().height/w.i.offsetHeight||1);w.i.style.width=w.wide+'px'}},
set(v,soft=7){const low=whole||v>=9.95?0:v>=.995?-1:v>0?-2:0;D.soft=soft;D.low=low;D.goal=Math.round(v*10**-low)/10**-low;box.setAttribute('aria-label',D.goal.toFixed(-low));if(CALM){D.x=D.goal;D.v=0;D.step(9)}dials.add(D);roll()},
jump(v){D.x=v;D.v=0;D.set(v);for(const w of wheels)w.show=w.want?1:0},
step(dt){const k=D.soft,e=Math.exp(-k*dt),d=D.x-D.goal,t=(D.v+k*d)*dt,was=D.x;D.x=D.goal+(d+t)*e;D.v=(D.v-k*t)*e;const unit=10**D.low,still=Math.abs(D.x-D.goal)<unit*.004&&Math.abs(D.v)<unit*.05;if(still){D.x=D.goal;D.v=0}
let moving=!still;const x=Math.max(0,D.x);
for(const w of wheels){const on=w.e===null?D.low<0:w.e<=0?w.e>=D.low||w.e===0:Math.max(x,D.goal)>=10**w.e-unit*.5&&(x>=10**w.e*.72||D.goal<10**w.e);w.want=on&&(w.e===null||w.e<=0||x>=10**w.e*.72);
const to=w.want?1:0,q=Math.exp(-13*dt),a=w.show-to,b=(w.vs+13*a)*dt;w.show=to+(a+b)*q;w.vs=(w.vs-13*b)*q;if(Math.abs(w.show-to)<.002&&Math.abs(w.vs)<.02){w.show=to;w.vs=0}else moving=true;
const o=Math.min(1,Math.max(0,w.show));w.s.style.width=(w.wide*o).toFixed(2)+'px';let faint=1;
if(w.e!==null){const p=x/10**w.e+1e-9,n=Math.floor(p),f=p-n,small=10**(D.low-w.e),at=w.e<=D.low?p:n+Math.max(0,(f-1+small)/small),fast=dt>0&&dt<1?Math.abs(at-w.at)/dt:0;w.at=at;faint=1-Math.min(.42,Math.max(0,fast-7)*.018);w.i.style.transform=`translateY(${(-(at%10)*1.16).toFixed(4)}em)`}
w.s.style.opacity=(o*o*faint).toFixed(3)}
return moving}};D.fit();D.step(0);return D}
function roll(){if(turning)return;then=performance.now();const go=t=>{const dt=Math.min(.05,Math.max(.001,(t-then)/1000));then=t;for(const d of dials)if(!d.step(dt))dials.delete(d);turning=dials.size?requestAnimationFrame(go):0};turning=requestAnimationFrame(go)}
