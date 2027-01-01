// Aphelion's own extensions, the part that is in every page: Dark, Calm YouTube, Video speed and Louder.
// It does nothing until one of them is on. Read aloud and Write like a human come only when you ask for them.
;(()=>{if(!/^https?:$/.test(location.protocol))return;
const K=name(),S=%KIT%;if(under(%LIGHT%))S.dark=false;const tellall=o=>down('k',o);
// Styles the page's own rules can't forbid. An empty one is taken away again.
const sheets={},wear=(n,css)=>{let s=sheets[n];const on=[...D.adoptedStyleSheets],has=s&&on.includes(s);if(!css){if(has)D.adoptedStyleSheets=on.filter(x=>x!==s);return}
if(!s)s=sheets[n]=new CSSStyleSheet();if(s.said!==css){s.replaceSync(css);s.said=css}if(!has)D.adoptedStyleSheets=[...on,s]},worn=n=>!!sheets[n]&&[...D.adoptedStyleSheets].includes(sheets[n]);

// ── Dark ──
// The whole page is turned around, and pictures are turned back. A page that is dark already stays as it is.
// What an extension lays over the page keeps its own colors: from here it looks empty, because what is in it is closed to everyone else.
// Proton Pass takes a filter there for a trick of the page, and then fills in nothing.
const TURN='invert(1) hue-rotate(180deg)',PICS=`img,video,embed,object,svg image,[style*="url("],[${K}]{filter:${TURN}!important}:is([style*="url("],[${K}]) :is(img,video,svg image,[style*="url("],[${K}]),:fullscreen,:fullscreen *{filter:none!important}`,
PAGE='@media screen{html{filter:invert(.93) hue-rotate(180deg)!important}dialog:modal,:popover-open:not(:empty){filter:invert(.93) hue-rotate(180deg)!important}'+PICS+'}';
const number=c=>{if(!c||c==='transparent')return null;const kind=c.slice(0,c.indexOf('(')),n=(c.slice(kind.length+1).replace(/^\s*(srgb-linear|srgb|display-p3|a98-rgb|prophoto-rgb|rec2020|xyz\S*)/,'').match(/-?[\d.]+(e-?\d+)?/g)||[]).map(Number),a=kind==='rgba'||c.includes('/')?n[n.length-1]:1;
if(n.length<3||a<.6)return null;if(/^ok/.test(kind))return n[0]>1?n[0]/100:n[0];if(/^l/.test(kind))return n[0]/100;const k=kind==='color'?1:255;return(n[0]*.3+n[1]*.59+n[2]*.11)/k};
const bare=()=>{const s=getComputedStyle(D.documentElement).colorScheme;return/dark/.test(s)&&(!/light/.test(s)||matchMedia('(prefers-color-scheme: dark)').matches)?0:1};
// How light the page is at one point. Pictures say nothing about that.
const at=(x,y)=>{for(const e of D.elementsFromPoint(x,y)){if(e===D.documentElement&&worn('bare'))break;if(/^(img|video|canvas|iframe|embed|object)$/i.test(e.tagName))return null;const s=getComputedStyle(e),n=number(s.backgroundColor);if(s.backgroundImage.includes('url('))return null;if(n!=null)return n}
// Where nothing else is, the color of the body goes on.
const b=getComputedStyle(D.body);if(b.backgroundImage.includes('url('))return null;return number(b.backgroundColor)??bare()};
// A page that says it is dark, and only dark, is taken at its word.
const says=()=>{const s=getComputedStyle(D.documentElement).colorScheme;return/dark|light/.test(s)?s:D.querySelector('meta[name="color-scheme" i]')?.content||''},sworn=()=>{const s=says();return/dark/.test(s)&&!/light/.test(s)};
// What is behind everything. While the page is turned, the white below it can be Aphelion's own.
const ground=()=>{const b=getComputedStyle(D.body),h=getComputedStyle(D.documentElement);return/url\(/.test(b.backgroundImage+h.backgroundImage)?null:number(b.backgroundColor)??(worn('bare')?null:number(h.backgroundColor))};
const light=()=>{if(!D.body)return null;if(sworn())return false;let yes=0,all=0;for(const x of[.03,.5,.97])for(const y of[.1,.5,.9]){const v=at(innerWidth*x,innerHeight*y);if(v!=null){all++;if(v>.5)yes++}}
// Pictures everywhere and only a button or two that count: a dark page with one white button is still dark, also while you scroll.
if(all<4){const g=ground();if(g!=null)return g>.5}
if(all)return yes/all>.5;const t=number(getComputedStyle(D.body).color);return t==null||t<.5};
let owns,turned=null,outer=false,began=0,raf=0,until=0,tick=0,looked=0;
const dim=()=>TOP&&S.dark;
const paint=on=>{// In a frame the page around it is turned already, so a dark frame is turned back.
if(TOP){wear('dark',on?PAGE:'');wear('bare',on&&(worn('bare')||number(getComputedStyle(D.documentElement).backgroundColor)==null)&&(!D.body||number(getComputedStyle(D.body).backgroundColor)==null)?'html{background-color:#fff!important}':'')}
else wear('dark',on==null?'':on?`@media screen{${PICS}}`:`@media screen{html{filter:${TURN}!important}}`);
if(TOP&&dim()&&owns!==!on){owns=!on;post('kit',on?'turned':'already')}if(on!==turned){turned=on;tellall({dark:TOP?!!on:on===true})}};
const judge=()=>{if(TOP?!dim():!outer)return paint(TOP?false:null);const l=light();paint(l==null?TOP||null:l)};
// Pictures that come from a style sheet have no mark of their own, so the big ones get one.
const pictures=()=>{looked=performance.now();if(turned!==true||!D.body)return;let n=0;for(const e of D.body.querySelectorAll('div,a,span,section,header,figure,li,i,button')){if(++n>4000)break;if(e.hasAttribute(K)||!getComputedStyle(e).backgroundImage.includes('url('))continue;const b=e.getBoundingClientRect();if(b.width>=60&&b.height>=60&&!e.matches('body>:only-child'))e.setAttribute(K,'')}};
const loop=()=>{raf=0;const t=performance.now();if(t-began<1200||t-tick>180){tick=t;judge()}if(t<until)raf=requestAnimationFrame(loop);else pictures()};
const soon=(ms=2500)=>{const t=performance.now();if(t>until)began=t;until=Math.max(until,t+ms);if(!raf)raf=requestAnimationFrame(loop)};
let watching=false;const watch=()=>{if(watching)return;watching=true;
const o=new MutationObserver(()=>soon(500)),eyes=()=>{for(const e of[D.documentElement,D.body])if(e)o.observe(e,{attributes:true,attributeFilter:['class','style','data-theme','data-color-mode','data-color-scheme','data-bs-theme','theme','dark']})};eyes();
D.addEventListener('DOMContentLoaded',()=>{eyes();soon()});addEventListener('load',()=>soon());addEventListener('pageshow',()=>soon(400));D.addEventListener('visibilitychange',()=>{if(!D.hidden)soon(300)});
setInterval(()=>{if(!D.hidden&&(TOP?dim():outer)){judge();if(performance.now()-looked>4000)pictures()}},1500)};
const dark=()=>{if(TOP?dim():outer){watch();judge();soon()}else if(turned!==null)paint(TOP?false:null)};

// ── Calm YouTube ──
const CALM={shorts:'ytd-reel-shelf-renderer,ytd-rich-shelf-renderer[is-shorts],ytd-rich-section-renderer:has([is-shorts]),grid-shelf-view-model:has(a[href^="/shorts"]),ytd-guide-entry-renderer:has(a[title="Shorts"],a[href^="/shorts"]),ytd-mini-guide-entry-renderer:has(a[title="Shorts"],a[href^="/shorts"]),ytd-video-renderer:has(a[href^="/shorts"]),ytd-rich-item-renderer:has(a[href^="/shorts"]),yt-tab-shape[tab-title="Shorts"],ytm-reel-shelf-renderer,ytm-shorts-lockup-view-model,ytm-pivot-bar-item-renderer:has(.pivot-shorts)',
next:'ytd-browse[page-subtype="home"] ytd-rich-grid-renderer,#related,ytd-watch-next-secondary-results-renderer,ytd-watch-flexy #secondary:not(:has(ytd-live-chat-frame:not([hidden]),ytd-playlist-panel-renderer:not([hidden]),ytd-engagement-panel-section-list-renderer[visibility$="EXPANDED"])),.ytp-endscreen-content,.ytp-modern-videowall-still,.ytp-modern-videowall,.ytp-ce-element,.ytp-fullscreen-grid,.ytp-pause-overlay,ytm-item-section-renderer[section-identifier="related-items"]',
talk:'ytd-comments,#comments,ytd-comments-entry-point-header-renderer,ytm-comments-entry-point-header-renderer,ytm-comment-section-renderer'};
// What is left when the suggestions are gone: a start page that says why it is empty, and a video in the middle instead of beside a hole.
const ROOM=`ytd-browse[page-subtype="home"]::before{content:"Suggestions are hidden. Search for what you want to watch.";display:block;width:100%;box-sizing:border-box;padding:32vh 24px 0;text-align:center;font:400 16px/1.5 Roboto,Arial,sans-serif;color:var(--yt-spec-text-secondary,#8a8f98)}
ytd-watch-flexy:not([theater]):not([fullscreen]) #columns{justify-content:center}`,TUBE=/(^|\.)youtube(-nocookie)?\.com$/.test(location.hostname);
const calm=()=>{if(!TUBE)return;const on=S.calm.length>0;wear('calm',on?S.calm.map(k=>CALM[k]+'{display:none!important}').join('')+(S.calm.includes('next')?ROOM:''):'');
// The player measures its place only when the window changes.
if(on!==calm.on){if(calm.on!==undefined||on)setTimeout(()=>dispatchEvent(new Event('resize')),60);calm.on=on}
// A Short opens as an ordinary video.
const s=S.calm.includes('shorts')&&TOP&&/^\/shorts\/([\w-]{11})/.exec(location.pathname);if(s)location.replace('/watch?v='+s[1])};
// The site builds itself anew as you go, and may take the styles along.
if(TUBE){for(const e of['yt-navigate-finish','DOMContentLoaded'])D.addEventListener(e,()=>calm());setInterval(()=>{if(S.calm.length&&!D.hidden)calm()},1500)}

// ── Video speed and Louder ──
const all=()=>[...D.querySelectorAll('video,audio')];let changed=false;
const pace=m=>{if(m.playbackRate!==S.speed)try{m.playbackRate=S.speed}catch{}};
const speed=()=>{if(S.speed===1&&!changed)return;changed=S.speed!==1;all().forEach(pace)};
// Sound from another site can't be made louder: the engine would hand over silence instead. Apple's does so for everything streamed.
const APPLE=!/Chrome\//.test(navigator.userAgent);
const foreign=m=>{const u=m.currentSrc;if(APPLE&&(/^blob:/.test(u)||/\.m3u8?([?#&]|$)/i.test(u)))return true;if(m.srcObject||m.crossOrigin!=null)return false;if(!u||/^(blob|data):/.test(u))return false;try{return new URL(u).origin!==location.origin}catch{return true}};
const amps=new WeakMap();let ac,busy=false;
const loud=async()=>{if(busy||S.loud===100&&!ac)return;busy=true;let ok=0,no=0;try{for(const m of all()){if(!m.currentSrc&&!m.srcObject)continue;let g=amps.get(m);
if(!g){if(S.loud===100)continue;if(foreign(m)){no++;continue}ac??=new AudioContext();
// While it is still asleep it would swallow the sound.
if(ac.state!=='running'){await Promise.race([ac.resume().catch(()=>{}),new Promise(r=>setTimeout(r,700))]);if(ac.state!=='running'){no++;continue}}
try{const s=ac.createMediaElementSource(m),l=ac.createDynamicsCompressor();g=ac.createGain();l.threshold.value=-3;l.knee.value=0;l.ratio.value=20;l.attack.value=.002;l.release.value=.1;s.connect(g);g.connect(l);l.connect(ac.destination);amps.set(m,g)}catch{no++;continue}}
g.gain.setTargetAtTime(S.loud/100,ac.currentTime,.03);ok++}}finally{busy=false}if(no&&!ok&&S.loud!==100)post('kit','loud')};
for(const e of['ratechange','loadedmetadata','playing'])D.addEventListener(e,x=>{const m=x.target;if(!(m instanceof HTMLMediaElement))return;if(S.speed!==1)pace(m);if(e==='playing'&&S.loud!==100)loud()},true);

// ── what is on ──
// A key changed the speed: says so on the page for a moment.
let bubble,fades;const say=t=>{if(!bubble){bubble=D.createElement('div');const r=bubble.attachShadow({mode:'closed'}),c=new CSSStyleSheet(),b=D.createElement('b');for(const[k,v]of Object.entries({all:'initial',position:'fixed',left:'50%',top:'12%',transform:'translateX(-50%)','z-index':'2147483647','pointer-events':'none'}))bubble.style.setProperty(k,v,'important');c.replaceSync('b{display:block;padding:8px 16px;border-radius:18px;background:#17181ae6;color:#f7f8f8;font:590 15px/20px Inter,-apple-system,"Segoe UI",system-ui,sans-serif}');r.adoptedStyleSheets=[c];r.append(b);bubble.text=b}
bubble.text.textContent=t;(D.fullscreenElement&&!/^(VIDEO|IFRAME)$/.test(D.fullscreenElement.tagName)?D.fullscreenElement:D.documentElement).append(bubble);clearTimeout(fades);fades=setTimeout(()=>bubble.remove(),900)};
const take=o=>{if('say'in o){say(o.say);delete o.say}if(!TOP&&'dark'in o){outer=o.dark;delete o.dark}Object.assign(S,o);if(TOP||outer||turned!==null)dark();calm();speed();loud()};
// Only the tab itself hears from Aphelion. It tells the frames in it, also the ones that come later.
frame={state:()=>({dark:turned===true,speed:S.speed,loud:S.loud}),take:o=>{if(!o||typeof o!=='object')return;const{dark:d,...rest}=o;take({...o});if(Object.keys(rest).length)tellall(rest)}};
globalThis.__aphelionkit=o=>{take(o);const{speed,loud,calm}=o,b={};if(speed!=null)b.speed=speed;if(loud!=null)b.loud=loud;if(calm)b.calm=calm;if(Object.keys(b).length)tellall(b)};
if(TOP)take({});else calm();
})()
