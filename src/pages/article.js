// Finds the part of a page that is worth reading. The button and the reader both ask here, so they always agree.
const OFF=/(^|[\s_-])(share|sharing|social|related|recommend\w*|promo\w*|newsletter|signup|subscribe|advert\w*|ads?|comments?|disqus|sidebar|toc|cookie\w*|consent|breadcrumbs?|infobox|navbox|metadata|editsection|noprint|catlinks|reflist|outbrain|taboola|pagination|skip-link|visually-hidden|sr-only|hatnote|shortdescription|ambox)($|[\s_-])/i,
SKIP='nav,aside,footer,form,dialog,button,input,select,textarea,script,style,noscript,template,iframe,object,embed,svg,canvas,audio,video,[role=navigation],[role=complementary],[role=dialog],[role=search],[role=button],[aria-hidden=true],[hidden]';
const name=e=>(typeof e.className==='string'?e.className:'')+' '+(e.id||''),words=e=>(e.textContent||'').replace(/\s+/g,' ').trim(),
links=e=>{const n=words(e).length;return n?[...e.querySelectorAll('a')].reduce((s,a)=>s+words(a).length,0)/n:0},
seen=e=>e.checkVisibility?e.checkVisibility():e.getClientRects().length>0,
off=e=>{for(let x=e;x&&x!==document.body;x=x.parentElement)if(x.matches(SKIP)||OFF.test(name(x))&&!x.matches('article,main,h1'))return true;return false};
const pick=()=>{if(!document.body||location.protocol.slice(0,4)!=='http')return null;
const meta=document.querySelector('meta[property="og:type"]')?.content||'';if(location.pathname==='/'&&!/article/.test(meta))return null;
const sum=new Map(),list=[];let all=0;
for(const p of document.querySelectorAll('p,pre,blockquote>div,div>br')){const e=p.tagName==='BR'?p.parentElement:p;if(list.includes(e))continue;const n=words(e).length;if(n<60||links(e)>.5||!seen(e)||off(e)||e.tagName==='DIV'&&e.querySelector('p,div'))continue;list.push(e);all+=n;for(let x=e;x&&x!==document.documentElement;x=x.parentElement)sum.set(x,(sum.get(x)||0)+n);if(list.length>900)break}
if(all<900||list.length<3)return null;
// Down to the smallest box that still holds nearly all of the text.
let at=document.body;for(;;){const kids=[...at.children].filter(c=>sum.get(c)),n=kids.find(c=>sum.get(c)>sum.get(at)*.75);
// Text right in this box, or an article cut into sections: this is the whole of it.
if(!n||list.includes(n)||kids.some(c=>list.includes(c))||n.tagName==='SECTION'&&kids.some(c=>c!==n&&c.tagName==='SECTION'))break;at=n}
return sum.get(at)<900?null:at}
