// What is left of ads on a page: empty boxes, and boxes full of someone else's things. Aphelion says which ones the lists mean.
// Standard leaves a box alone when it holds something of the site itself, unless the rule was written for this very site. Strict hides all of
// them. Part of own.js.
if(/^https?:$/.test(location.protocol)&&!document.contentType.startsWith('image/')){
const ask=(k,v)=>post(k,JSON.stringify(v)),here=location.href.split('#')[0],all=new Map(),acts=[];let sheet=null,strict=true,site='',more=false,on=false,timer=0,wait=60,names=[[],[]],extra='';
// YouTube's wall instead of the video: "Ad blockers violate YouTube's Terms of Service". Or an ad before it, although they are blocked.
// Aphelion hears it once, and looks for newer lists. Not with an ad in the middle: the page is loaded again, and you would lose your place.
let wall=top!==window||location.hostname!=='www.youtube.com',seen='';const walled=()=>{const e=document.querySelector('ytd-enforcement-message-view-model'),p=document.getElementById('movie_player'),ad=p?.classList.contains('ad-showing');
if(p&&!ad&&p.querySelector('video')?.currentTime>5)seen=location.search;if(e?.offsetHeight||ad&&location.pathname==='/watch'&&seen!==location.search){wall=true;ask('wall',here)}};
const known=new Set(),see=e=>{if(known.size>8000)return;if(e.id&&typeof e.id==='string'&&!known.has('#'+e.id)){known.add('#'+e.id);names[1].push(e.id)}for(const c of e.classList||[])if(!known.has('.'+c)){known.add('.'+c);names[0].push(c)}};
const scan=r=>{see(r);for(const e of r.querySelectorAll('[id],[class]'))see(e)};
// One rule each: what the engine can't read can't take the others with it.
const paint=()=>{if(!sheet)sheet=new CSSStyleSheet();let t=extra;for(const[s,hid]of all)if(hid)t+=s+'{display:none!important}\n';sheet.replaceSync(t);stay()};
const stay=()=>{if(sheet&&!document.adoptedStyleSheets.includes(sheet))document.adoptedStyleSheets=[...document.adoptedStyleSheets,sheet]};
const fresh=[],test=document.createDocumentFragment(),add=l=>{let n=0;for(const s of l)if(!all.has(s)){try{test.querySelector(s)}catch{continue}all.set(s,true);fresh.push(s);n++}return n};
// Whose is it? 1: the site's own, -1: someone else's, 0: neither.
const whose=u=>{if(!u||!/^(https?:)?\/\/|^[^:]*$/.test(u))return 0;try{const h=new URL(u,location.href).hostname;return h===site||h.endsWith('.'+site)||h===location.hostname?1:-1}catch{return 0}};
const MEDIA='img,video,audio,source,iframe,embed,object,image',BARE=/^(SCRIPT|STYLE|NOSCRIPT|TEMPLATE|IFRAME|OBJECT|LINK|META)$/;
const words=e=>{let t='',n=0;const go=x=>{for(let c=x.firstChild;c&&t.length<400&&n<800;c=c.nextSibling){n++;if(c.nodeType===3)t+=c.data+' ';else if(c.nodeType===1&&!BARE.test(c.tagName))go(c)}};go(e);t=t.replace(/\s+/g,' ').trim();return t.length>=30&&t.split(' ').length>=5};
const its=e=>{if(/^(google_ads_iframe_|div-gpt-ad|adfox_|taboola-|outbrain)/.test(e.id)||e.matches('ins.adsbygoogle'))return false;let other=false;const l=e.querySelectorAll(MEDIA);
for(let i=-1;i<l.length&&i<60;i++){const m=i<0?e:l[i];if(i<0&&!m.matches(MEDIA))continue;if(m.getAttribute('width')==='1'||m.getAttribute('height')==='1')continue;const w=whose(m.getAttribute('src')||m.getAttribute('data-src')||(m.getAttribute('srcset')||'').trim().split(/\s/)[0]);if(w>0)return true;if(w<0)other=true}
return!other&&words(e)};
// Looks only at what is new since the last time: rules, elements, and boxes it hid where something changed inside. To go through all of
// a big page with some hundred rules takes long, and a lively page would pay for that again and again. So all of it only now and then.
const parts=new Set(),spots=new Set(),held=new Set();let whole=false,full=0;
const note=l=>{for(const m of l){spots.add(m.target);if(whole)continue;if(m.type==='attributes')parts.add(m.target);else for(const n of m.addedNodes)if(n.nodeType===1)parts.add(n);if(parts.size>2500)whole=true}};
const judge=()=>{const live=[],found=new Set(),now=performance.now(),q=(r,s)=>{for(const e of r.querySelectorAll(s))found.add(e)};for(const[s,hid]of all)if(hid)live.push(s);
if(live.length)try{const every=live.join(',');if(whole||now-full>1e4){q(document,every);full=now}else{const f=fresh.filter(s=>all.get(s)).join(',');if(f)q(document,f);
for(const r of parts){let p=r.parentNode;while(p&&!parts.has(p))p=p.parentNode;if(p||!r.isConnected)continue;if(r.matches(every))found.add(r);if(r.firstElementChild)q(r,every)}}
for(const s of spots)for(let p=s;p;p=p.parentNode)if(held.has(p))found.add(p)}catch{}
fresh.length=0;parts.clear();spots.clear();whole=false;for(const e of held)if(!e.isConnected)held.delete(e);let n=0,back=false;
for(const e of found){if(++n>400){parts.add(e);continue}if(!its(e))held.add(e);else for(const s of live)if(all.get(s)&&e.matches(s)){all.set(s,false);back=true}}if(back)paint()};
const like=p=>{const m=/^\/(.+)\/([gimsu]*)$/.exec(p);if(m)try{const r=new RegExp(m[1],m[2].replace('g',''));return s=>r.test(s)}catch{return()=>false}return s=>s.includes(p)},bare=s=>s.replace(/^(["'])(.*)\1$/s,'$2');
const css=(l,a,p)=>{const i=a.indexOf(':'),k=a.slice(0,i).trim(),t=like(a.slice(i+1).trim());return l.filter(e=>t(getComputedStyle(e,p).getPropertyValue(k)))};
const STEP={'css-selector':(l,a)=>{if(!l)return[...document.querySelectorAll(a)];const c=a.trimStart()[0];if('+~'.includes(c)){const s=a.trimStart().slice(1).trim();return l.flatMap(e=>{const o=[];for(let x=e.nextElementSibling;x;x=x.nextElementSibling){if(x.matches(s))o.push(x);if(c==='+')break}return o})}if(/^\s|^>/.test(a))return l.flatMap(e=>[...e.querySelectorAll(':scope '+a)]);return l.filter(e=>e.matches(a))},
'has-text':(l,a)=>{const t=like(a);return l.filter(e=>t(e.textContent))},'min-text-length':(l,a)=>l.filter(e=>e.textContent.length>=+a),
'matches-attr':(l,a)=>{const m=/^("[^"]*"|'[^']*'|[^=]+)(?:=(.*))?$/s.exec(a);if(!m)return[];const k=like(bare(m[1])),x=bare(m[1])[0]==='/',v=m[2]===undefined?()=>true:like(bare(m[2]));return l.filter(e=>[...e.attributes].some(q=>(x?k(q.name):q.name===bare(m[1]))&&v(q.value)))},
'matches-css':(l,a)=>{const m=/^(before|after)\s*,\s*(.*)$/s.exec(a);return m?css(l,m[2],'::'+m[1]):css(l,a)},'matches-css-before':(l,a)=>css(l,a,'::before'),'matches-css-after':(l,a)=>css(l,a,'::after'),
'matches-path':(l,a)=>like(a)(location.pathname+location.search)?l||[document.documentElement]:[],
upward:(l,a)=>l.map(e=>{if(/^\d+$/.test(a)){for(let i=+a;e&&i>0;i--)e=e.parentElement;return e}return e.parentElement&&e.parentElement.closest(a)}).filter(Boolean),
xpath:(l,a)=>(l||[document]).flatMap(e=>{const r=document.evaluate(a,e,null,7,null),o=[];for(let i=0;i<r.snapshotLength;i++)if(r.snapshotItem(i).nodeType===1)o.push(r.snapshotItem(i));return o})};
const DO={style:(e,a)=>{const s=document.createElement('i').style;s.cssText=a;for(const k of s)e.style.setProperty(k,s.getPropertyValue(k),s.getPropertyPriority(k))},remove:e=>e.remove(),'remove-attr':(e,a)=>e.removeAttribute(a),'remove-class':(e,a)=>e.classList.remove(a)};
// What a box says can change, and YouTube shows all of its short messages in the same one. Once a rule no longer means it, it is back.
// Not with a rule about how a box looks: hidden, it looks different, and it would come and go.
const off=new Map();const act=()=>{const now=new Set();for(const a of acts)try{let l=null;for(const s of a.selector){const f=STEP[s.type];if(!f)throw 0;l=f(l,s.arg??'');if(!l.length)break}for(const e of l||[])if(e!==document.documentElement&&e!==document.body||a.action?.type==='style'||a.action?.type==='remove-class'){if(!a.action){now.add(e);if(!off.has(e)&&!a.selector.some(s=>s.type.startsWith('matches-css')))off.set(e,[e.style.getPropertyValue('display'),e.style.getPropertyPriority('display')]);if(e.style.display!=='none')e.style.setProperty('display','none','important')}else DO[a.action.type]?.(e,a.action.arg)}}catch{}
for(const[e,was]of off)if(!now.has(e)){off.delete(e);if(e.style.display==='none')e.style.setProperty('display',...was)}};
// Costs a page at most a few percent: the longer it takes, the longer until the next time.
const pass=()=>{timer=0;const t=performance.now();stay();if(names[0].length||names[1].length){if(more)ask('names',[here,names]);names=[[],[]]}if(!strict)judge();if(acts.length)act();if(!wall)walled();wait=Math.min(3000,Math.max(performance.now()>8000?250:60,(performance.now()-t)*25))};
const soon=()=>{if(!timer)timer=setTimeout(pass,wait)};
const watch=()=>{on=true;new MutationObserver(l=>{if(!strict)note(l);if(more)for(const m of l){if(m.type==='attributes')see(m.target);else for(const n of m.addedNodes)if(n.nodeType===1)scan(n)}soon()}).observe(document,{childList:true,subtree:true,attributes:true,attributeFilter:['class','id','src']});if(more&&document.documentElement)scan(document.documentElement);
document.addEventListener('DOMContentLoaded',pass,{once:true});addEventListener('load',pass,{once:true});soon()};
// On Windows the answer comes as a message.
globalThis.chrome?.webview?.addEventListener('message',e=>{const a=e.data?.[%HIDE%];if(a)globalThis[%HIDE%](a)});
globalThis[%HIDE%]=a=>{if(a.site){strict=a.strict;site=a.site;more=a.more;for(const x of a.acts||[]){const s=x.selector;if(s.length===1&&s[0].type==='css-selector'&&x.action?.type==='style'){try{test.querySelector(s[0].arg);extra+=s[0].arg+'{'+x.action.arg.replace(/[{}]/g,'')+'}\n'}catch{}}else acts.push(x)}}
for(const s of a.sure||[])try{test.querySelector(s);extra+=s+'{display:none!important}\n'}catch{}
const n=add(a.css||[]);if(!strict&&n&&document.body)judge();if(n||extra&&!sheet)paint();if(!on&&a.site&&(more||acts.length||all.size||sheet))watch()};
ask('look',here)}
