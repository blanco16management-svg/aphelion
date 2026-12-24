// The day, what you count down to, the weather and your numbers, in one row on the home screen. Each says one thing large and one
// small, has three sizes, and a click opens the rest of it. `P` are the settings, `put` keeps one, `moved` is called when the row
// takes more or less room, and `choose` shows a small menu.
const Widgets=(box,pop,put,moved,choose)=>{
const two=x=>String(x).padStart(2,'0'),iso=d=>d.getFullYear()+'-'+two(d.getMonth()+1)+'-'+two(d.getDate()),from=s=>{const[y,m,d]=s.split('-').map(Number);return new Date(y,m-1,d)},today=()=>iso(new Date()),
mk=(t,c,x)=>{const e=document.createElement(t);if(c)e.className=c;if(x!=null)e.textContent=x;return e},btn=(x,c,f)=>{const b=mk('button',c,x);b.type='button';b.onclick=f;return b},words=(d,o)=>d.toLocaleDateString(undefined,o);
let sky=D.weather,open='',at=null,month=null,chosen='',day=today(),dates=[],place=null;
try{dates=JSON.parse(P.dates).filter(d=>Array.isArray(d)&&/^\d{4}-\d\d-\d\d$/.test(d[0])&&typeof d[1]==='string')}catch{}try{place=JSON.parse(P.city)}catch{}
const far=s=>Math.round((from(s)-from(today()))/864e5),say=n=>n===0?'Today':n===1?'Tomorrow':n+' days',ahead=()=>dates.filter(d=>far(d[0])>=0).sort((a,b)=>a[0]<b[0]?-1:1);
// ── the weather in words and pictures ──
const PIC={sun:`{{icon:sun 20}}`,moon:`{{icon:moon 20}}`,cloud:`{{icon:cloud 20}}`,partly:`{{icon:partly 20}}`,partlynight:`{{icon:partlynight 20}}`,rain:`{{icon:rain 20}}`,snow:`{{icon:snow 20}}`,sleet:`{{icon:sleet 20}}`,thunder:`{{icon:thunder 20}}`,fog:`{{icon:fog 20}}`};
const kind=c=>{const night=/_(night|polartwilight)/.test(c),b=String(c).split('_')[0],how=/^heavy/.test(b)?'Heavy ':/^light/.test(b)?'Light ':'',cap=s=>s[0].toUpperCase()+s.slice(1);
if(/thunder/.test(b))return['Thunder','thunder'];for(const k of['sleet','snow','rain'])if(b.includes(k))return[cap((how+k+(/showers/.test(b)?' showers':'')).toLowerCase()),k];
return{clearsky:['Clear',night?'moon':'sun'],fair:['Mostly clear',night?'moon':'sun'],partlycloudy:['Partly cloudy',night?'partlynight':'partly'],fog:['Fog','fog']}[b]||['Cloudy','cloud']};
const pic=c=>{const i=mk('i');i.innerHTML=PIC[kind(c)[1]];return i},unit=()=>P.unit||(/^(US|LR|BS|BZ|KY|PW|FM|MH)$/.test(place?.land)?'F':'C'),deg=t=>Math.round(unit()==='F'?t*1.8+32:t)+0+'°';
// Hours and days are those of the city, not of this computer.
const there=(t,o)=>{try{return new Intl.DateTimeFormat(undefined,{...o,timeZone:place?.tz}).format(t*1000)}catch{return new Intl.DateTimeFormat(undefined,o).format(t*1000)}},hourOf=t=>+there(t,{hour:'2-digit',hourCycle:'h23'}).replace(/\D/g,'');
const hours=()=>{const n=Date.now()/1000,h=sky?.hours||[];let i=0;while(i+1<h.length&&h[i+1][0]<=n)i++;return h.slice(i)};
const daysOf=h=>{const m=new Map;for(const x of h){const k=there(x[0],{year:'numeric',month:'2-digit',day:'2-digit'});if(!m.has(k))m.set(k,[]);m.get(k).push(x)}return[...m.values()].map(l=>({at:l[0][0],lo:Math.min(...l.map(x=>x[1])),hi:Math.max(...l.map(x=>x[1])),sign:l.reduce((a,b)=>Math.abs(hourOf(b[0])-13)<Math.abs(hourOf(a[0])-13)?b:a)[2]}))};
// ── how large each one is ──
const sizes=(()=>{try{return JSON.parse(P.sizes)||{}}catch{return{}}})(),HIGH={s:50,m:116,l:210},sizeOf=k=>HIGH[sizes[k]]?sizes[k]:'s',resize=(k,v)=>{sizes[k]=v;P.sizes=JSON.stringify(sizes);put('home_sizes',P.sizes);row()};
// ── numbers that roll on from what they said the last time ──
const said=(()=>{try{return JSON.parse(localStorage.numbers)||{}}catch{return{}}})(),lies=matchMedia('(prefers-reduced-motion:reduce)').matches;
function rolls(v,key){const e=mk('b'),t=Math.max(0,v|0).toLocaleString('en'),n=t.replace(/\D/g,'').length,was=String(Math.max(0,said[key]|0)).padStart(n,'0').slice(-n),put_=[];r=mk('em','rolls');e.append(r);e.setAttribute('role','img');e.setAttribute('aria-label',t);r.setAttribute('aria-hidden',true);let i=0;
for(const c of t){if(!/\d/.test(c)){r.append(mk('i','',c));continue}const s=mk('i','rl'),w=mk('s');for(let k=0;k<10;k++)w.append(mk('u','',k));w.style.transform=`translateY(${-was[i]*1.16}em)`;w.style.transitionDelay=(n-1-i)*50+'ms';s.append(w);r.append(s);if(was[i]!==c)put_.push([w,c]);i++}
if(put_.length){const go=()=>{for(const[w,c]of put_)w.style.transform=`translateY(${-c*1.16}em)`};lies?go():requestAnimationFrame(()=>requestAnimationFrame(go))}said[key]=v;try{localStorage.numbers=JSON.stringify(said)}catch{}return e}
// ── the row ──
function one(id,kind,big,small,icon,more){const z=sizeOf(kind),b=mk('div','w '+z);b.tabIndex=0;b.setAttribute('role','button');b.onclick=()=>{at=b;show(open===id?'':id)};b.onkeydown=e=>{if(e.target===b&&(e.key==='Enter'||e.key===' ')){e.preventDefault();b.click()}};
b.oncontextmenu=e=>{e.preventDefault();choose(e,[['s','Small'],['m','Medium'],['l','Large']].filter(x=>x[0]!==z).map(([v,n])=>[n,()=>resize(kind,v)]))};
if(big!=null){const t=big instanceof Element?big:mk('b');if(t!==big){if(icon)t.append(icon);t.append(big)}b.append(t,mk('span','',small))}if(z!=='s'&&more)b.append(...[more(z)].flat().filter(Boolean));b.dataset.id=id;b.setAttribute('aria-expanded',open===id);return b}
// Its hours, and with more room the next days.
const hourly=(h,n)=>{const l=mk('div','strip');for(const x of h.filter((_,i)=>i%3===0).slice(0,n)){const c=mk('div',x===h[0]?'now':'');c.append(mk('span','',x===h[0]?'Now':clockOf(x[0])),pic(x[2]),mk('em','',deg(x[1])));l.append(c)}return l},
daily=(h,n)=>{const l=mk('div','days');for(const d of daysOf(h).slice(1,n+1)){const r=mk('div');r.append(mk('b','',there(d.at,{weekday:'long'})),pic(d.sign),mk('span','',deg(d.lo)),mk('em','',deg(d.hi)));l.append(r)}return l},
clockOf=t=>P.h24?two(hourOf(t)):(hourOf(t)%12||12)+(hourOf(t)<12?' am':' pm');
// This week, or the whole month. A click on a day opens it.
function week(){const l=mk('div','strip'),n=new Date();n.setDate(n.getDate()-(n.getDay()-D.week+7)%7);for(let i=0;i<7;i++){const c=mk('div',iso(n)===today()?'now':'');c.append(mk('span','',words(n,{weekday:'narrow'})),mk('em','',n.getDate()));l.append(c);n.setDate(n.getDate()+1)}return l}
function grid(m,pick){const g=mk('div','month'),first=D.week,d=new Date(m);for(let i=0;i<7;i++)g.append(mk('span','',words(new Date(2023,0,1+first+i),{weekday:'narrow'})));d.setDate(1);d.setDate(1-(d.getDay()-first+7)%7);
for(let i=0;i<42;i++){if(i===35&&pick.short&&d.getMonth()!==m.getMonth())break;const s=iso(d),b=btn(d.getDate(),(d.getMonth()===m.getMonth()?'':'out ')+(s===today()?'now ':'')+(s===chosen&&!pick.short?'on ':'')+(dates.some(x=>x[0]===s)?'mark':''),e=>pick(s,e));b.setAttribute('aria-label',words(d,{day:'numeric',month:'long'}));g.append(b);d.setDate(d.getDate()+1)}return g}
const here=Object.assign((s,e)=>{e.stopPropagation();at=e.currentTarget.closest('.w');show('day '+s)},{short:true});
// A dot for every day that is left. Too many for that: one for every week.
const dots=(n,z)=>{const most=z==='l'?63:42,k=n<=most?n:Math.ceil(n/7);if(k>most||k<1)return null;const l=mk('div','dots '+z);l.title=k===n?'One dot is one day':'One dot is one week';for(let i=0;i<k;i++)l.append(mk('i'));return l};
// What Aphelion stopped, day by day, and the friends you brought.
let N=D.nums;const total=()=>N.days.reduce((a,b)=>a+b,0),friends=()=>D.you?.me?D.you.me.invited|0:null;
function numbers(){const z=sizeOf('nums'),n=N.days[N.days.length-1],f=friends();if(z==='s')return one('nums','nums',rolls(n,'day'),'ads and trackers today');
const b=one('nums','nums',null,'',null,()=>{const p=mk('div','pair'),a=mk('div');a.append(rolls(n,'day'),mk('span','','ads and trackers today'));p.append(a);if(f!=null){const c=mk('div');c.append(rolls(f,'friends'),mk('span','',f===1?'friend invited':'friends invited'));p.append(c)}
const l=mk('div','bars'),top=Math.max(1,...N.days),high=z==='l'?96:24,d=new Date();d.setDate(d.getDate()-N.days.length+1);for(const v of N.days){const c=mk('div',iso(d)===today()?'now':''),i=mk('i');i.style.height=Math.max(6,Math.round(v/top*high))+'px';c.title=v.toLocaleString('en');c.append(i,mk('span','',words(d,{weekday:'narrow'})));l.append(c);d.setDate(d.getDate()+1)}return[p,l]});return b}
function row(){const all=[],now=new Date();if(P.weather){const h=hours()[0];all.push(place?h?one('sky','sky',deg(h[1]),place.name+', '+kind(h[2])[0].toLowerCase(),pic(h[2]),z=>[hourly(hours(),z==='l'?6:5),z==='l'&&daily(hours(),3)]):one('sky','sky','–°',place.name):one('sky','sky','Weather','Choose a city'))}
if(P.day){const z=sizeOf('day');all.push(z==='s'?one('day','day',words(now,{day:'numeric',month:'long'}),words(now,{weekday:'long'})):one('day','day',String(now.getDate()),words(now,{weekday:'long'})+', '+words(now,{month:'long'}),null,()=>z==='l'?grid(now,here):week()));
for(const[d,name]of ahead().slice(0,3)){const n=far(d);all.push(one('day '+d,'date',sizeOf('date')==='s'||n<2?say(n):String(n),sizeOf('date')==='s'||n<2?name:'days until '+name,null,z=>dots(n,z)))}}
if(P.nums)all.push(numbers());
const was=box.children.length?box.high:0,high=Math.max(0,...all.map(b=>HIGH[b.classList[1]]));box.replaceChildren(...all);box.hidden=!all.length;box.high=high;box.classList.toggle('big',high>50);at=[...box.children].find(b=>b.dataset.id===open)||null;if(was!==high)moved()}
// ── what opens ──
function show(id){open=id;for(const b of box.children)b.setAttribute('aria-expanded',b.dataset.id===id);if(!id){if(!pop.hidden){pop.classList.add('bye');setTimeout(()=>{if(!open)pop.hidden=true},130)}return}
if(id.startsWith('day')){chosen=id.slice(4);month=from(chosen||today());month.setDate(1)}pop.classList.remove('bye');pop.hidden=false;pop.style.animation='none';fill();void pop.offsetWidth;pop.style.animation='';pop.querySelector('input')?.focus()}
function fill(){if(!open)return;pop.replaceChildren(...(open==='sky'?weatherPart():open==='nums'?numberPart():dayPart()));if(!at)return;const r=at.getBoundingClientRect(),w=pop.offsetWidth,h=pop.offsetHeight,over=r.top-12-h;pop.style.left=Math.max(12,Math.min(innerWidth-w-12,r.left+r.width/2-w/2))+'px';pop.style.top=Math.max(12,over>=12?over:Math.min(r.bottom+12,innerHeight-h-12))+'px'}
function weatherPart(){if(!place)return search();const h=hours(),out=[],top=mk('div','bar');top.append(mk('h3','',place.name),btn('Change','quiet',()=>{const was=place;place=null;fill();place=was;pop.querySelector('input').focus()}));out.push(top);
if(!h.length){out.push(mk('p','dim','The weather isn’t here yet. Aphelion tries again by itself.'));return out}
const line=mk('div','hours');for(const x of h.filter((_,i)=>i%3===0).slice(0,6)){const c=mk('div');c.append(mk('span','',x===h[0]?'Now':clockOf(x[0])),pic(x[2]),mk('b','',deg(x[1])));line.append(c)}out.push(line,daily(h,5));
const foot=mk('div','foot'),by=mk('a','','MET Norway, CC BY 4.0');by.href='https://creativecommons.org/licenses/by/4.0/';foot.append(by,btn(unit()==='C'?'Show °F':'Show °C','quiet',()=>{P.unit=unit()==='C'?'F':'C';put('weather_unit',P.unit);row();fill()}));out.push(foot);return out}
let found=()=>{};function search(){const i=mk('input'),l=mk('div','found'),lands=(()=>{try{return new Intl.DisplayNames(['en'],{type:'region'})}catch{return null}})();i.placeholder='Your city';i.setAttribute('aria-label','Your city');i.autocomplete='off';i.spellcheck=false;
const take=c=>{place=c;P.city=JSON.stringify(c);sky=null;put('weather_place',P.city);send('weather');row();fill()};let all=[];
found=(q,c)=>{if(q!==i.value)return;all=c;l.replaceChildren(...(c.length?c.map(x=>{const b=btn(null,'',()=>take(x));b.append(mk('b','',x.name),mk('span','',lands?.of(x.land)||x.land));return b}):q.trim()?[mk('p','dim','No city by that name. Try a larger one nearby.')]:[]));const r=pop.getBoundingClientRect();if(at&&r.bottom>innerHeight-12)pop.style.top=Math.max(12,innerHeight-12-r.height)+'px'};
i.oninput=()=>send('cities',i.value);i.onkeydown=e=>{if(e.key==='Enter'&&all[0])take(all[0])};return[i,l,mk('p','dim','Aphelion doesn’t ask where you are.')]}
function dayPart(){const out=[],top=mk('div','bar'),turn=n=>{month.setMonth(month.getMonth()+n);fill()},arrow=(n,t,i)=>{const b=btn(null,'turn',()=>turn(n));b.innerHTML=i;b.setAttribute('aria-label',t);return b};
top.append(mk('h3','',words(month,{month:'long',year:'numeric'})),arrow(-1,'Month before',`{{icon:back 16}}`),arrow(1,'Next month',`{{icon:forward 16}}`));out.push(top);
out.push(grid(month,s=>{chosen=s;const o=from(s);if(o.getMonth()!==month.getMonth()){month=o;month.setDate(1)}fill();pop.querySelector('input')?.focus()}));
const keep=()=>{P.dates=JSON.stringify(dates);put('home_dates',P.dates);row();fill()};
if(chosen&&far(chosen)>=0&&!dates.some(x=>x[0]===chosen)){const f=mk('form'),i=mk('input'),b=mk('button','','Count down');i.placeholder='What happens on '+words(from(chosen),{day:'numeric',month:'long'})+'?';i.setAttribute('aria-label',i.placeholder);i.maxLength=30;i.autocomplete='off';f.append(i,b);f.onsubmit=e=>{e.preventDefault();const n=i.value.trim();if(!n)return;const next=[...dates.filter(x=>far(x[0])>=0),[chosen,n]];if(JSON.stringify(next).length>950)return;dates=next;keep()};out.push(f)}
const l=mk('div','list');for(const x of ahead()){const r=mk('div','row');r.append(mk('b','',x[1]),mk('span','',far(x[0])>1?'in '+say(far(x[0])):say(far(x[0])).toLowerCase()),btn('Remove','quiet',()=>{dates=dates.filter(y=>y!==x);chosen='';keep()}));l.append(r)}out.push(l.children.length?l:mk('p','dim','Click a day to count down to it.'));return out}
function numberPart(){const l=mk('div','all'),add=(t,v)=>{const r=mk('div');r.append(mk('b','',t),mk('span','',v.toLocaleString('en')));l.append(r)},top=mk('div','bar'),f=friends(),n=N.days[N.days.length-1];top.append(mk('h3','','Ads and trackers stopped'));add('Today',n);add('Last 7 days',total());if(N.all>total())add('Since '+words(new Date(N.since*864e5),{day:'numeric',month:'long',year:'numeric'}),N.all);
if(f==null)return[top,l];const t2=mk('div','bar'),l2=mk('div','all'),r=mk('div');t2.style.marginTop='14px';t2.append(mk('h3','','Friends'));r.append(mk('b','',f===1?'1 friend invited':f+' friends invited'),btn('Invite','quiet',()=>send('open','profile')));l2.append(r);return[top,l,t2,l2]}
addEventListener('pointerdown',e=>{if(open&&!pop.contains(e.target)&&!box.contains(e.target))show('')});addEventListener('keydown',e=>{if(open&&e.key==='Escape'){at?.focus();show('')}});addEventListener('resize',()=>show(''));
window.weather=w=>{sky=w;if(P.weather){row();if(open==='sky'&&place&&!pop.querySelector('input'))fill()}};window.cities=(q,c)=>found(q,c);
// Aphelion knows how old the last forecast is, and only gets a new one when it is time.
window.nums=n=>{N=n;if(P.nums&&!document.hidden){row();if(open==='nums')fill()}};document.addEventListener('visibilitychange',()=>{if(P.nums&&!document.hidden)send('nums')});
const ask=()=>{if(P.weather&&place&&!document.hidden)send('weather')};setInterval(ask,300000);document.addEventListener('visibilitychange',ask);ask();row();
return{row,ask,tick(){if(day!==today()){day=today();if(P.nums)send('nums');row()}else if(P.weather&&sky)row()},close:()=>open&&show(''),size(k,v){if(v)resize(k,v);return sizeOf(k)}}};
