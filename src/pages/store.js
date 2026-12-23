// The Chrome Web Store only lets Chrome add its extensions. Here its grey button makes room for Aphelion's own.
if(top===window&&location.hostname==='chromewebstore.google.com'){const post=v=>(%POST%)('aphelionwatch','store',v);let have=[],busy=[],shown='',t=0;
const id=()=>location.pathname.split('/').reverse().find(p=>/^[a-p]{32}$/.test(p))||'';
const box=document.createElement('div'),root=box.attachShadow({mode:'closed'}),b=document.createElement('button'),css=document.createElement('style');box.style.cssText='flex:none;margin-left:auto';
css.textContent='button{font:500 14px/20px "Google Sans",Inter,system-ui,sans-serif;height:40px;min-width:148px;padding:0 22px;border:0;border-radius:20px;background:#111214;color:#fff;cursor:pointer;white-space:nowrap;transition:background .14s,opacity .14s}button:hover{background:#2a2c30}button:focus-visible{outline:2px solid #4c7df0;outline-offset:2px}button:disabled{background:#ececef;color:#6b6f76;cursor:default}';root.append(css,b);
b.onclick=e=>{if(e.isTrusted&&!b.disabled)post(id())};
const say=()=>{const i=id(),y=have.includes(i),w=busy.includes(i);b.textContent=y?'Added':w?'Adding…':'Add to Aphelion';b.disabled=y||w};
const seen=e=>e.getClientRects().length>0,mid=e=>{const r=e.getBoundingClientRect();return r.top+r.height/2};let own=null;
const put=()=>{t=0;const h=[...document.querySelectorAll('main h1')].find(seen),i=id();if(!i||!h)return box.remove();if(i!==shown){shown=i;post('');say()}
// The store's own button is the one beside the name. It is found by where it is, because its names change.
if(!own?.isConnected||!box.isConnected||!seen(box)){if(own)own.style.removeProperty('display');box.remove();own=null;const from=h.getBoundingClientRect();for(let e=h.parentElement;e&&e.localName!=='main'&&!own;e=e.parentElement)own=[...e.querySelectorAll('button')].find(b=>seen(b)&&Math.abs(mid(b)-mid(h))<34&&b.getBoundingClientRect().left>from.left+60&&b.offsetWidth>70);
if(own){own.after(box);own.style.setProperty('display','none','important')}else h.after(box)}
// The line above it that says to switch to Chrome.
for(let e=h;e&&e.localName!=='main';e=e.parentElement)for(let p=e.previousElementSibling;p;p=p.previousElementSibling)if(p.querySelectorAll('button').length===1&&!p.querySelector('img,h1,h2,input')&&p.innerText.length<200&&p.style.display!=='none')p.style.setProperty('display','none','important')};
globalThis.__aphelionstore=(h,w)=>{have=h;busy=w;say()};
const soon=()=>{if(!t)t=setTimeout(put,120)};const go=()=>{new MutationObserver(soon).observe(document.documentElement,{childList:true,subtree:true});soon()};document.documentElement?go():addEventListener('DOMContentLoaded',go)}
