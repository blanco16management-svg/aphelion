// The day, what you count down to and the weather, in one row on the home screen. Each says one thing large and one small, and
// a click opens the rest of it. `P` are the settings, `put` keeps one, and `moved` is called when the row takes more or less room.
const Widgets=(box,pop,put,moved)=>{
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
// ── the row ──
function one(id,big,small,icon){const b=btn(null,'w',e=>{at=b;show(open===id?'':id)}),t=mk('b');if(icon)t.append(icon);t.append(big);b.append(t,mk('span','',small));b.dataset.id=id;b.setAttribute('aria-expanded',open===id);return b}
function row(){const all=[],now=new Date();if(P.weather){const h=hours()[0];all.push(place?h?one('sky',deg(h[1]),place.name+', '+kind(h[2])[0].toLowerCase(),pic(h[2])):one('sky','–°',place.name):one('sky','Weather','Choose a city'))}
if(P.day){all.push(one('day',words(now,{day:'numeric',month:'long'}),words(now,{weekday:'long'})));for(const[d,name]of ahead().slice(0,3))all.push(one('day '+d,say(far(d)),name))}
const was=box.children.length>0;box.replaceChildren(...all);box.hidden=!all.length;at=[...box.children].find(b=>b.dataset.id===open)||null;if(was!==all.length>0)moved()}
// ── what opens ──
function show(id){open=id;for(const b of box.children)b.setAttribute('aria-expanded',b.dataset.id===id);if(!id){if(!pop.hidden){pop.classList.add('bye');setTimeout(()=>{if(!open)pop.hidden=true},130)}return}
if(id!=='sky'){chosen=id.slice(4);month=from(chosen||today());month.setDate(1)}pop.classList.remove('bye');pop.hidden=false;pop.style.animation='none';fill();void pop.offsetWidth;pop.style.animation='';pop.querySelector('input')?.focus()}
function fill(){if(!open)return;pop.replaceChildren(...(open==='sky'?weatherPart():dayPart()));if(!at)return;const r=at.getBoundingClientRect(),w=pop.offsetWidth,h=pop.offsetHeight,over=r.top-12-h;pop.style.left=Math.max(12,Math.min(innerWidth-w-12,r.left+r.width/2-w/2))+'px';pop.style.top=Math.max(12,over>=12?over:Math.min(r.bottom+12,innerHeight-h-12))+'px'}
function weatherPart(){if(!place)return search();const h=hours(),out=[],top=mk('div','bar');top.append(mk('h3','',place.name),btn('Change','quiet',()=>{const was=place;place=null;fill();place=was;pop.querySelector('input').focus()}));out.push(top);
if(!h.length){out.push(mk('p','dim','The weather isn’t here yet. Aphelion tries again by itself.'));return out}
const line=mk('div','hours');for(const x of h.filter((_,i)=>i%3===0).slice(0,6)){const c=mk('div');c.append(mk('span','',x===h[0]?'Now':P.h24?two(hourOf(x[0])):(hourOf(x[0])%12||12)+(hourOf(x[0])<12?' am':' pm')),pic(x[2]),mk('b','',deg(x[1])));line.append(c)}out.push(line);
const l=mk('div','days');for(const d of daysOf(h).slice(1,6)){const r=mk('div');r.append(mk('b','',there(d.at,{weekday:'long'})),pic(d.sign),mk('span','',deg(d.lo)),mk('em','',deg(d.hi)));l.append(r)}out.push(l);
const foot=mk('div','foot'),by=mk('a','','MET Norway, CC BY 4.0');by.href='https://creativecommons.org/licenses/by/4.0/';foot.append(by,btn(unit()==='C'?'Show °F':'Show °C','quiet',()=>{P.unit=unit()==='C'?'F':'C';put('weather_unit',P.unit);row();fill()}));out.push(foot);return out}
let found=()=>{};function search(){const i=mk('input'),l=mk('div','found'),lands=(()=>{try{return new Intl.DisplayNames(['en'],{type:'region'})}catch{return null}})();i.placeholder='Your city';i.setAttribute('aria-label','Your city');i.autocomplete='off';i.spellcheck=false;
const take=c=>{place=c;P.city=JSON.stringify(c);sky=null;put('weather_place',P.city);send('weather');row();fill()};let all=[];
found=(q,c)=>{if(q!==i.value)return;all=c;l.replaceChildren(...(c.length?c.map(x=>{const b=btn(null,'',()=>take(x));b.append(mk('b','',x.name),mk('span','',lands?.of(x.land)||x.land));return b}):q.trim()?[mk('p','dim','No city by that name. Try a larger one nearby.')]:[]));const r=pop.getBoundingClientRect();if(at&&r.bottom>innerHeight-12)pop.style.top=Math.max(12,innerHeight-12-r.height)+'px'};
i.oninput=()=>send('cities',i.value);i.onkeydown=e=>{if(e.key==='Enter'&&all[0])take(all[0])};return[i,l,mk('p','dim','Aphelion doesn’t ask where you are.')]}
function dayPart(){const out=[],top=mk('div','bar'),turn=n=>{month.setMonth(month.getMonth()+n);fill()},arrow=(n,t,i)=>{const b=btn(null,'turn',()=>turn(n));b.innerHTML=i;b.setAttribute('aria-label',t);return b};
top.append(mk('h3','',words(month,{month:'long',year:'numeric'})),arrow(-1,'Month before',`{{icon:back 16}}`),arrow(1,'Next month',`{{icon:forward 16}}`));out.push(top);
const g=mk('div','month');const first=D.week;for(let i=0;i<7;i++)g.append(mk('span','',words(new Date(2023,0,1+first+i),{weekday:'narrow'})));
const d=new Date(month);d.setDate(1-(d.getDay()-first+7)%7);for(let i=0;i<42;i++){const s=iso(d),b=btn(d.getDate(),(d.getMonth()===month.getMonth()?'':'out ')+(s===today()?'now ':'')+(s===chosen?'on ':'')+(dates.some(x=>x[0]===s)?'mark':''),()=>{chosen=s;const o=from(s);if(o.getMonth()!==month.getMonth()){month=o;month.setDate(1)}fill();pop.querySelector('input')?.focus()});b.setAttribute('aria-label',words(d,{day:'numeric',month:'long'}));g.append(b);d.setDate(d.getDate()+1)}out.push(g);
const keep=()=>{P.dates=JSON.stringify(dates);put('home_dates',P.dates);row();fill()};
if(chosen&&far(chosen)>=0&&!dates.some(x=>x[0]===chosen)){const f=mk('form'),i=mk('input'),b=mk('button','','Count down');i.placeholder='What happens on '+words(from(chosen),{day:'numeric',month:'long'})+'?';i.setAttribute('aria-label',i.placeholder);i.maxLength=30;i.autocomplete='off';f.append(i,b);f.onsubmit=e=>{e.preventDefault();const n=i.value.trim();if(!n)return;const next=[...dates.filter(x=>far(x[0])>=0),[chosen,n]];if(JSON.stringify(next).length>950)return;dates=next;keep()};out.push(f)}
const l=mk('div','list');for(const x of ahead()){const r=mk('div','row');r.append(mk('b','',x[1]),mk('span','',far(x[0])>1?'in '+say(far(x[0])):say(far(x[0])).toLowerCase()),btn('Remove','quiet',()=>{dates=dates.filter(y=>y!==x);chosen='';keep()}));l.append(r)}out.push(l.children.length?l:mk('p','dim','Click a day to count down to it.'));return out}
addEventListener('pointerdown',e=>{if(open&&!pop.contains(e.target)&&!box.contains(e.target))show('')});addEventListener('keydown',e=>{if(open&&e.key==='Escape'){at?.focus();show('')}});addEventListener('resize',()=>show(''));
window.weather=w=>{sky=w;if(P.weather){row();if(open==='sky'&&place&&!pop.querySelector('input'))fill()}};window.cities=(q,c)=>found(q,c);
// Aphelion knows how old the last forecast is, and only gets a new one when it is time.
const ask=()=>{if(P.weather&&place&&!document.hidden)send('weather')};setInterval(ask,300000);document.addEventListener('visibilitychange',ask);ask();row();
return{row,ask,tick(){if(day!==today()){day=today();row()}else if(P.weather&&sky)row()},close:()=>show('')}};
