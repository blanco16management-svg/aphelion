// A page as plain text for an AI agent, with its headings, lists, tables and code. Runs after article.js, which knows what is worth reading.
// LINKS: also where they go. Gives back the text, and what is known about the page.
const LINKS=%LINKS%,GONE=new Set(['SCRIPT','STYLE','NOSCRIPT','TEMPLATE','IFRAME','OBJECT','EMBED','CANVAS','AUDIO','VIDEO','INPUT','SELECT','TEXTAREA','BUTTON','DIALOG','svg','HEAD','LINK','META']),
BOX=/^(ADDRESS|ARTICLE|ASIDE|BLOCKQUOTE|DD|DETAILS|DIV|DL|DT|FIELDSET|FIGCAPTION|FIGURE|FOOTER|FORM|HEADER|HR|MAIN|NAV|OL|P|SECTION|SUMMARY|TABLE|UL|H[1-6]|LI|PRE|TR)$/,
ASK=/(^|[\s_-])(cookie\w*|consent|gdpr|onetrust\S*|newsletter|skip-link|sr-only|visually-hidden|editsection|noprint|html5-video-player)($|[\s_-])/i;
const markdown=()=>{const D=document,B=D.body;
const head=n=>D.querySelector(`meta[property="${n}"],meta[name="${n}"]`)?.content||'';
const about=()=>({t:(D.title||head('og:title')).replace(/\s+/g,' ').trim(),u:location.href,d:(/^\d{4}-\d\d-\d\d/.exec(head('article:published_time')||D.querySelector('time[datetime]')?.getAttribute('datetime')||'')||[''])[0],k:D.contentType,s:D.readyState});
if(!/html|xml/.test(D.contentType))return{...about(),a:true,x:(B?.innerText||'').slice(0,500000)};if(!B)return null;
let out=[],line='',mark='',deep=0,list=[],room=500000;
const end=(gap)=>{const t=line.replace(/[ \t\n\r ]+/g,' ').replace(/ \x01 ?/g,'\n').replace(/\x01/g,'\n').trim();line='';if(t){out.push(mark+t);room-=t.length;mark=mark&&' '.repeat(mark.length)}if(gap&&out.length&&out[out.length-1]!=='')out.push('')};
const there=e=>!e.checkVisibility||e.checkVisibility()||getComputedStyle(e).display==='contents';
const kids=e=>{if(e.tagName==='SLOT'){const l=e.assignedNodes();return l.length?l:e.childNodes}return e.shadowRoot?e.shadowRoot.childNodes:e.childNodes};
const words=e=>(e.textContent||'').replace(/\s+/g,' ').trim();
let skip=null;
const walk=e=>{if(room<0)return;if(e.nodeType===3){line+=e.nodeValue;return}if(e.nodeType!==1)return;const T=e.tagName;
if(GONE.has(T)||e.hidden||e.getAttribute('aria-hidden')==='true'||e.getAttribute('role')==='dialog'||ASK.test((typeof e.className==='string'?e.className:'')+' '+e.id)&&e!==B||skip&&skip(e)||!there(e))return;
const h=/^H([1-6])$/.exec(T);if(h){end(1);const t=words(e);if(t){out.push('#'.repeat(+h[1])+' '+t);out.push('')}return}
if(T==='BR'){line+='\x01';return}if(T==='HR'){end(1);return}
if(T==='PRE'){end(1);const t=(e.innerText||e.textContent||'').replace(/\s+$/,'');if(t){out.push('```\n'+t+'\n```');out.push('');room-=t.length}return}
if(T==='CODE'||T==='KBD'||T==='SAMP'){const t=words(e);if(t)line+='`'+t+'`';return}
if(T==='A'&&LINKS){const t=words(e),u=e.href;if(t&&t.length<200&&/^https?:/.test(u)&&!e.querySelector('h1,h2,h3,h4,p,div,li')){line+=`[${t}](${u})`;return}}
if(T==='SUP'&&/^\[?\d+\]?$/.test(words(e)))return;
if(T==='UL'||T==='OL'||T==='MENU'){end(!deep);deep++;list.push(T==='OL'?(+e.getAttribute('start')||1):0);for(const c of kids(e))walk(c);list.pop();deep--;end(!deep);return}
if(T==='LI'){end();const n=list[list.length-1],was=mark;if(n)list[list.length-1]++;mark='  '.repeat(Math.max(0,deep-1))+(n?n+'. ':'- ');for(const c of kids(e))walk(c);end();mark=was;return}
if(T==='TABLE'&&!e.querySelector('table')&&e.rows&&e.rows.length&&e.rows.length<2000){const rows=[...e.rows].map(r=>[...r.cells].map(c=>words(c).replace(/\|/g,'/'))),wide=Math.max(...rows.map(r=>r.length));
if(wide>1&&rows.every(r=>r.every(c=>c.length<400))){end(1);const c=e.caption&&words(e.caption);if(c){out.push(c);out.push('')}rows.filter(r=>r.some(Boolean)).forEach((r,i)=>{const t='| '+r.join(' | ')+' |';out.push(t);room-=t.length;if(!i)out.push('|'+' --- |'.repeat(r.length))});out.push('');return}}
if(BOX.test(T)){const quote=T==='BLOCKQUOTE',from=out.length;end(!deep);for(const c of kids(e))walk(c);end(!deep);if(quote)for(let i=from;i<out.length;i++)if(out[i]&&!out[i].startsWith('>'))out[i]='> '+out[i];return}
if(T==='TD'||T==='TH')line+=' ';
for(const c of kids(e))walk(c)};
const make=(at,s)=>{out=[];line='';mark='';deep=0;list=[];room=500000;skip=s;walk(at);end();return out.join('\n').replace(/\n{3,}/g,'\n\n').trim()};
for(const d of D.querySelectorAll('details:not([open])'))d.open=true;
// The article, when there is one. Otherwise the main part, and otherwise everything but what surrounds it.
// What belongs to it may stand right beside the text itself, like a question above its answers.
let part=pick();const whole=part&&(part.closest('article')||part.closest('main,[role=main]'));if(whole&&words(whole).length<words(part).length*1.7+1500)part=whole;let x=part?make(part,e=>e!==part&&(e.matches(SKIP.replace('form,',''))||OFF.test(name(e))&&words(e).length<1500)):'';const a=x.length>=900;
if(!a){const main=[...D.querySelectorAll('main,[role=main],article')].filter(e=>!e.parentElement?.closest('main,[role=main],article')&&there(e)).sort((a,b)=>words(b).length-words(a).length)[0];
const round=e=>e.matches('nav,footer,[role=navigation],[role=contentinfo],[role=banner],[role=search]');
if(main&&words(main).length>300)x=make(main,round);if(x.length<300){const y=make(B,round);if(y.length>x.length)x=y}if(x.length<200){const y=make(B,null);if(y.length>x.length)x=y}}
// The heading of an article often stands outside of it.
const h=[...D.querySelectorAll('main h1,[role=main] h1,article h1,h1')].find(e=>there(e)&&!e.closest('dialog,[role=dialog],[aria-modal],nav,footer')),t=h?words(h):'';if(a&&t&&!x.slice(0,400).includes(t))x='# '+t+'\n\n'+x;
const wall=x.length<2500&&(/^(just a moment|attention required|access denied|are you a robot|security check|un instant|einen moment)/i.test(D.title)||/(verify|confirm|prove|know) (that )?you['’]?(re| are) (a )?(human|real person|not a (ro)?bot)|prove your humanity|unusual traffic|checking your browser/i.test(x)||!!D.querySelector('script[src*="/cdn-cgi/challenge-platform/"][src*="orchestrate"],script[src*="challenges.cloudflare.com/turnstile"]')||!!window._cf_chl_opt||!!D.querySelector('iframe[src*="challenges.cloudflare.com"],iframe[src*="hcaptcha.com/captcha"],#challenge-form,#px-captcha'));
return{...about(),x,a,w:wall}};
