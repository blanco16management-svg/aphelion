(()=>{%ARTICLE%
if(globalThis.__aphelionread)return true;
const from=pick();if(!from)return false;
const D=document,post=v=>(%POST%)('aphelionwatch','reader',v),look=Object.assign({size:19,serif:true,theme:'night'},%LOOK%),make=(t,c,x)=>{const e=D.createElement(t);if(c)e.className=c;if(x!=null)e.textContent=x;return e};
const meta=(...n)=>{for(const k of n){const m=D.querySelector(`meta[property="${k}"],meta[name="${k}"]`)?.content?.trim();if(m)return m}return''};
// ── what to show ──
// Everything is built again from a short list of plain elements. Nothing of the page's own code or style comes along.
const KEEP=new Set('P H1 H2 H3 H4 H5 H6 UL OL LI BLOCKQUOTE PRE CODE EM I STRONG B A BR HR FIGURE FIGCAPTION TABLE THEAD TBODY TFOOT TR TH TD CAPTION SUB SUP SMALL MARK S DEL INS KBD Q CITE ABBR DL DT DD'.split(' ')),INLINE=new Set('CODE EM I STRONG B A BR SUB SUP SMALL MARK S DEL INS KBD Q CITE ABBR'.split(' '));
const web=u=>{try{u=new URL(u,location.href);return/^https?:$/.test(u.protocol)?u.href:''}catch{return''}};
const big=s=>{let best='',w=0;for(const c of(s||'').split(/,\s+/)){const[u,d]=c.trim().split(/\s+/),n=parseFloat(d)||1;if(u&&n>w&&n<=2000){w=n;best=u}}return best};
const picture=i=>{const box=i.getBoundingClientRect(),w=Math.max(i.naturalWidth,box.width),h=Math.max(i.naturalHeight,box.height),lazy=i.dataset.src||i.dataset.original||big(i.dataset.srcset);if(!lazy&&w&&(w<120||h<70))return null;
const u=web(lazy||i.currentSrc||i.src||big(i.srcset));if(!u)return null;const m=make('img');m.alt=i.alt||'';m.loading='lazy';m.decoding='async';m.src=u;m.onerror=()=>(m.closest('figure')?.querySelector('figcaption')?m:m.closest('figure')||m).remove();return m};
const title=(()=>{const h=[...D.querySelectorAll('h1')].filter(e=>seen(e)&&words(e).length>3),t=meta('og:title','twitter:title')||D.title,near=h.find(e=>t.includes(words(e))||words(e).includes(t));return near?words(near):t.split(/\s[|–—·]\s|\s-\s(?=[^-]*$)/)[0].trim()||t})();
const total=words(from).length,used=new Set();let images=0;
const walk=(n,to,box)=>{for(const c of n.childNodes){
if(c.nodeType===3){const t=c.data;if(!t.trim()&&!to.lastChild)continue;if(box&&t.trim()&&!INLINE.has(to.tagName)){if(!box.p){box.p=make('p');to.append(box.p)}box.p.append(t)}else(box?.p||to).append(t);continue}
if(c.nodeType!==1)continue;const T=c.tagName.toUpperCase();
if(T==='IMG'){const m=picture(c);if(m&&!used.has(m.src)&&images<200){used.add(m.src);images++;if(box)box.p=null;const f=to.closest?.('figure,p,li,td');if(f)to.append(m);else{const g=make('figure');g.append(m);to.append(g)}}continue}
if(c.matches(SKIP)||!seen(c)&&T!=='BR'||OFF.test(name(c))&&words(c).length<total*.4&&!c.matches('h1,h2,h3,pre,code,a'))continue;
if(/^H[1-6]$/.test(T)&&words(c)===title)continue;
if(/^(UL|OL|DIV|SECTION)$/.test(T)&&c.querySelectorAll('a').length>2&&links(c)>.75)continue;
if(!KEEP.has(T)){const block=!/^(inline|contents)/.test(getComputedStyle(c).display);if(block&&box)box.p=null;walk(c,to,box);if(block&&box)box.p=null;continue}
const inline=INLINE.has(T);let e=make(T.toLowerCase()==='h1'?'h2':T.toLowerCase());
if(T==='A'){const u=web(c.href);if(u&&u.split('#')[0]!==location.href.split('#')[0]){e.href=u;e.rel='noopener'}else e=make('span')}
if(T==='TD'||T==='TH'){if(c.colSpan>1)e.colSpan=Math.min(c.colSpan,50);if(c.rowSpan>1)e.rowSpan=Math.min(c.rowSpan,200)}
if(T==='PRE'){e.textContent=c.innerText}else walk(c,e,/^(BLOCKQUOTE|DD|FIGURE)$/.test(T)?{p:null}:null);
if(!/^(BR|HR|TD|TH)$/.test(T)&&!e.textContent.trim()&&!e.querySelector?.('img'))continue;
if(T==='TABLE'){const w=make('div','wide');w.append(e);e=w}
if(inline&&box){if(!box.p){box.p=make('p');to.append(box.p)}box.p.append(e)}else{if(box)box.p=null;to.append(e)}}};
const text=make('div','text');walk(from,text,{p:null});
if(words(text).length<500)return false;
const by=(()=>{let a=meta('author','article:author','parsely-author');if(/^https?:/.test(a))a='';a=a||words(D.querySelector('[rel=author],[itemprop=author],.byline,.author')||make('i'));a=a.replace(/^by\s+/i,'');return a.length<80?a:''})();
for(const p of[...text.children].slice(0,4))if(by&&p.tagName==='P'&&words(p).replace(/^by\s+/i,'')===by)p.remove();
const when=(()=>{const t=meta('article:published_time','date','parsely-pub-date')||D.querySelector('time[datetime]')?.getAttribute('datetime')||'',d=new Date(t);return t&&!isNaN(d)?d.toLocaleDateString([],{day:'numeric',month:'long',year:'numeric'}):''})();
const mins=Math.max(1,Math.round(words(text).split(' ').length/230));
// ── the page ──
const host=make('div'),root=host.attachShadow({mode:'closed'}),css=new CSSStyleSheet();
for(const[k,v]of Object.entries({all:'initial',position:'fixed',inset:'0',width:'100vw',height:'100vh','max-width':'none','max-height':'none',margin:'0',padding:'0',border:'0',display:'block','z-index':'2147483647',background:'none',overflow:'hidden'}))host.style.setProperty(k,v,'important');
css.replaceSync(`*{box-sizing:border-box}
.night{--bg:#0f1011;--ink:#d0d6e0;--head:#f7f8f8;--dim:#8a8f98;--line:#ffffff12;--soft:#ffffff0d;--bar:#1e1f22}.all{--ac:%ACCENT%}
.page{position:absolute;inset:0;overflow-y:auto;overscroll-behavior:contain;background:var(--bg);color:var(--ink);font:400 var(--size)/1.68 var(--face);-webkit-font-smoothing:antialiased;outline:0;animation:in .22s ease-out;scrollbar-color:#8888 transparent}
.paper{--bg:#fbfaf8;--ink:#2a2c31;--head:#101114;--dim:#70747d;--line:#00000017;--soft:#00000009;--bar:#fff}
.sepia{--bg:#f3e9d6;--ink:#43372a;--head:#2b2117;--dim:#857661;--line:#5a43241f;--soft:#5a432412;--bar:#fbf3e3}
@keyframes in{from{opacity:0;transform:translateY(10px)}}@media(prefers-reduced-motion:reduce){.page{animation:none}}
article{max-width:36em;margin:0 auto;padding:92px 28px 140px;overflow-wrap:break-word}
.site{font:400 13px/1.4 system-ui;color:var(--dim);margin:0 0 14px}
h1{font:600 2.05em/1.16 var(--face);letter-spacing:-.018em;color:var(--head);margin:0 0 16px;text-wrap:balance}
.by{font:400 14px/1.5 system-ui;color:var(--dim);margin:0;padding:0 0 10px;display:flex;flex-wrap:wrap;gap:0 16px}
.text{margin-top:30px}.text>:first-child{margin-top:0}
p,ul,ol,blockquote,pre,figure,dl,.wide{margin:0 0 1.15em}
h2,h3,h4,h5,h6{font-family:var(--face);color:var(--head);line-height:1.28;letter-spacing:-.01em;margin:1.9em 0 .6em;text-wrap:balance}h2{font-size:1.42em}h3{font-size:1.2em}h4,h5,h6{font-size:1.02em}
a{color:inherit;text-decoration:underline;text-decoration-color:color-mix(in srgb,var(--ac) 75%,transparent);text-decoration-thickness:1.5px;text-underline-offset:.18em}a:hover{color:var(--ac)}
ul,ol{padding-left:1.35em}li{margin:.35em 0}li::marker{color:var(--dim)}
blockquote{margin-left:0;padding:0 0 0 1.6em;color:var(--dim)}blockquote>:last-child{margin-bottom:0}
img{display:block;max-width:100%;height:auto;margin:0 auto;border-radius:4px}/* Drawings with a clear background are nearly always black on nothing. */.night img{background:#e5e5e6}figure{margin:1.8em 0}figcaption{font:400 13.5px/1.5 system-ui;color:var(--dim);margin-top:10px;text-align:center}
code,kbd,pre{font-family:ui-monospace,"SF Mono",Consolas,monospace;font-size:.84em}code,kbd{background:var(--soft);padding:.12em .35em;border-radius:4px}pre{background:var(--soft);padding:16px 18px;border-radius:6px;overflow-x:auto;line-height:1.55;white-space:pre}pre code{background:none;padding:0;font-size:1em}
.wide{overflow-x:auto}table{border-collapse:collapse;font:400 .82em/1.5 system-ui;min-width:60%}th,td{text-align:left;padding:8px 12px;border-bottom:1px solid var(--line);vertical-align:top}th{color:var(--head)}hr{border:0;border-top:1px solid var(--line);margin:2.4em 0}sub,sup{line-height:0;font-size:.72em}
.end{font:400 13px/1.5 system-ui;color:var(--dim);margin-top:56px}
.bar{position:fixed;top:16px;left:50%;transform:translateX(-50%);display:flex;align-items:center;gap:2px;padding:3px;border-radius:17px;background:var(--bar);box-shadow:0 6px 24px #0005;font:510 13px/1 system-ui;transition:opacity .25s}.quiet .bar:not(:hover,:focus-within){opacity:0}
.bar button{all:unset;box-sizing:border-box;height:28px;min-width:30px;padding:0 10px;border-radius:14px;display:grid;place-items:center;color:var(--dim);cursor:default}.bar button:hover{color:var(--head)}.bar button:focus-visible{box-shadow:0 0 0 2px var(--ac)}
.bar i{width:10px}.bar .dot{padding:0;min-width:30px}.bar .dot::before{content:'';width:16px;height:16px;border-radius:50%;background:var(--c);box-shadow:0 0 0 1px #8887}.bar .dot[aria-pressed=true]::before{box-shadow:0 0 0 2px var(--bar),0 0 0 3.500px var(--dim)}
.small{font-size:12px!important}.large{font-size:17px!important}
.far{position:fixed;left:0;top:0;height:2px;width:100%;background:var(--dim);transform-origin:0 0;transform:scaleX(0)}
@media print{.bar,.far{display:none}}`);
root.adoptedStyleSheets=[css];
const wrap=make('div'),page=make('div','page'),bar=make('div','bar'),far=make('div','far'),art=make('article');page.tabIndex=0;
const site=meta('og:site_name')||location.hostname.replace(/^www\./,'');
art.append(make('p','site',site),make('h1','',title),(()=>{const p=make('p','by');for(const x of[by,when,mins+' min read'])if(x)p.append(make('span','',x));return p})(),text,make('p','end','From '+location.hostname.replace(/^www\./,'')));art.lang=D.documentElement.lang||'';art.dir=getComputedStyle(from).direction;
const save=()=>post(JSON.stringify({size:look.size,serif:look.serif,theme:look.theme})),
wear=()=>{wrap.className='all '+look.theme;wrap.style.setProperty('--size',look.size+'px');wrap.style.setProperty('--face',look.serif?'ui-serif,"New York",Charter,Georgia,serif':'system-ui,"Segoe UI",sans-serif');font.textContent=look.serif?'Serif':'Sans';for(const d of dots)d.setAttribute('aria-pressed',d.dataset.t===look.theme)};
const btn=(x,label,f,c)=>{const b=make('button',c||'',x);b.type='button';b.title=label;b.setAttribute('aria-label',label);b.onclick=()=>{f(b);wear();save()};bar.append(b);return b},gap=()=>bar.append(make('i'));
const size=n=>look.size=Math.min(30,Math.max(14,look.size+n));
btn('A','Smaller text',()=>size(-1),'small');btn('A','Larger text',()=>size(1),'large');const font=btn('Serif','Change the typeface',()=>look.serif=!look.serif);gap();
const dots=[['night','Dark','#0f1011'],['paper','Light','#fbfaf8'],['sepia','Warm','#f3e9d6']].map(([t,n,c])=>{const b=btn('',n,()=>look.theme=t,'dot');b.dataset.t=t;b.style.setProperty('--c',c);return b});gap();
const x=make('button','','Done');x.type='button';x.title='Back to the page';bar.append(x);
page.append(art);wrap.append(page,far,bar);root.append(wrap);if(!['night','paper','sepia'].includes(look.theme))look.theme='night';look.size=Math.min(30,Math.max(14,+look.size||19));wear();
const E=D.documentElement,was=E.style.overflow;let last=0;
page.onscroll=()=>{const y=page.scrollTop,m=page.scrollHeight-page.clientHeight;far.style.transform=`scaleX(${m>0?y/m:0})`;if(Math.abs(y-last)>6){bar.style.opacity=y>last&&y>120?'0':'';last=y}};
bar.onpointerenter=bar.onfocus=()=>bar.style.opacity='';root.addEventListener('pointermove',e=>{if(e.clientY<90)bar.style.opacity=''});
const close=()=>{delete globalThis.__aphelionread;E.style.overflow=was;removeEventListener('keydown',key,true);host.remove();post('closed')};
const key=e=>{if(e.key==='Escape'){e.preventDefault();e.stopImmediatePropagation();close()}else if(!e.metaKey&&!e.ctrlKey)e.stopImmediatePropagation()};
x.onclick=close;addEventListener('keydown',key,true);
E.style.overflow='hidden';E.append(host);try{host.popover='manual';host.showPopover()}catch{}page.focus({preventScroll:true});
globalThis.__aphelionread={close};return true})()
