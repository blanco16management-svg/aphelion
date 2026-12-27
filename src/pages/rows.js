// What Settings and the profile are built from: a group with a name, and rows with something to click at the end.
const $=i=>document.getElementById(i),el=(t,c,x)=>{const e=document.createElement(t);if(c)e.className=c;if(x!=null)e.textContent=x;return e};
const row=(t,s,c)=>{const r=el('div','set'),d=el('div');d.append(el('b','',t));if(s)d.append(el('span','',s));r.append(d);if(c)r.append(c);r.find=(t+' '+(s||'')).toLowerCase();return r};
const btn=(t,f,c)=>{const b=el('button',c,t);b.onclick=()=>f(b);return b};
const link=(t,u)=>{const a=el('a','btn',t);a.href=u;return a};
// Asks a second time before anything that can't be undone.
const sure=(t,q,f,done)=>btn(t,b=>{if(!b.dataset.y){b.dataset.y=1;b.textContent=q;b.classList.add('sure');b.onblur=()=>{if(b.disabled)return;delete b.dataset.y;b.textContent=t;b.classList.remove('sure')};return}b.disabled=true;b.classList.remove('sure');b.textContent=done;f(b)},'danger');
const part=(t,say,...r)=>{const p=el('div','part'),d=el('div'),c=el('div');d.append(el('h3','',t));if(say)d.append(el('p','',say));c.append(...r);p.append(d,c);return p};

// ── the list under a choice ──
// The engine would draw its own, which looks different on every computer. The select stays what it is, for the keyboard and for people who have the page read to them.
{let open=null;const css=el('style');css.textContent=`.menu{position:fixed;z-index:50;min-width:150px;max-height:min(420px,100vh - 24px);overflow:auto;padding:5px;border-radius:10px;background:var(--card);box-shadow:0 0 0 1px #ffffff12,0 18px 50px #000a;font-size:13px;transform-origin:var(--o);animation:opens .3s var(--spring)}
@keyframes opens{from{opacity:0;transform:scale(.94) translateY(var(--from))}}.menu.out{opacity:0;transition:opacity .1s;pointer-events:none}
.menu div{position:relative;display:flex;align-items:center;height:30px;padding:0 34px 0 11px;border-radius:6px;white-space:nowrap;color:var(--mid);scroll-margin:5px}.menu div.on{background:#ffffff14;color:var(--text)}.menu div[aria-selected=true]{color:var(--text)}
.menu div[aria-selected=true]:after{content:"";position:absolute;right:9px;width:16px;height:16px;background:currentColor;-webkit-mask:var(--tick) center/14px no-repeat;mask:var(--tick) center/14px no-repeat}`;document.head.append(css);
const shut=()=>{if(!open)return;const{m,s}=open;open=null;m.classList.add('out');setTimeout(()=>m.remove(),110);s.setAttribute('aria-expanded','false')};
const light=i=>{const k=[...open.m.children];i=Math.max(0,Math.min(k.length-1,i));k.forEach((d,n)=>d.classList.toggle('on',n===i));k[i]?.scrollIntoView({block:'nearest'});open.at=i};
const take=i=>{const s=open.s,o=s.options[i];shut();if(o&&s.value!==o.value){s.value=o.value;s.dispatchEvent(new Event('change',{bubbles:true}))}};
const show=s=>{shut();const m=el('div','menu'),b=s.getBoundingClientRect();m.setAttribute('role','listbox');[...s.options].forEach((o,i)=>{const d=el('div','',o.textContent);d.setAttribute('role','option');d.setAttribute('aria-selected',o.selected);d.onmousemove=()=>open?.at!==i&&light(i);d.onmouseup=()=>{if(open?.ready)take(i)};m.append(d)});
document.body.append(m);const w=m.offsetWidth,h=m.offsetHeight,x=Math.max(12,Math.min(b.right-w+8,innerWidth-w-12)),under=b.bottom+6+h<innerHeight-8||b.top<innerHeight-b.bottom,y=under?Math.min(b.bottom+6,innerHeight-h-8):Math.max(8,b.top-6-h);
m.style.cssText=`left:${x}px;top:${y}px;--o:${Math.round(b.right-x-20)}px ${under?0:'100%'};--from:${under?-6:6}px`;s.setAttribute('aria-expanded','true');open={m,s,at:-1,ready:false};light(s.selectedIndex);
// One long press picks as well: down on the choice, up on a line. A quick click only opens the list.
setTimeout(()=>{if(open?.m===m)open.ready=true},220)};
addEventListener('mousedown',e=>{const s=e.target.closest?.('select');if(open&&!open.m.contains(e.target)){const was=open.s;shut();if(s===was){e.preventDefault();return}}if(open){e.preventDefault();open.ready=true;return}if(s&&e.button===0&&!s.disabled){e.preventDefault();s.focus({focusVisible:false});show(s)}},true);
addEventListener('keydown',e=>{const s=document.activeElement;if(!open){if(s?.tagName==='SELECT'&&!e.metaKey&&!e.ctrlKey&&[' ','Enter','ArrowDown','ArrowUp'].includes(e.key)){e.preventDefault();show(s)}return}
const n=open.m.children.length,k=e.key;if(k==='Escape'||k==='Tab')shut();else if(k==='ArrowDown')light((open.at+1)%n);else if(k==='ArrowUp')light((open.at+n-1)%n);else if(k==='Home')light(0);else if(k==='End')light(n-1);else if(k==='Enter'||k===' ')take(open.at);
else if(k.length===1){const l=[...open.m.children],t=k.toLowerCase(),i=[...l.keys()].map(i=>(i+open.at+1)%n).find(i=>l[i].textContent.toLowerCase().startsWith(t));if(i!=null)light(i)}else return;if(k!=='Tab'){e.preventDefault();e.stopPropagation()}},true);
for(const w of['blur','resize'])addEventListener(w,shut);addEventListener('scroll',e=>{if(open&&e.target!==open.m)shut()},true)}
