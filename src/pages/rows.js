// What Settings and the profile are built from: a group with a name, and rows with something to click at the end.
const $=i=>document.getElementById(i),el=(t,c,x)=>{const e=document.createElement(t);if(c)e.className=c;if(x!=null)e.textContent=x;return e};
const row=(t,s,c)=>{const r=el('div','set'),d=el('div');d.append(el('b','',t));if(s)d.append(el('span','',s));r.append(d);if(c)r.append(c);r.find=(t+' '+(s||'')).toLowerCase();return r};
const btn=(t,f,c)=>{const b=el('button',c,t);b.onclick=()=>f(b);return b};
const link=(t,u)=>{const a=el('a','btn',t);a.href=u;return a};
// Asks a second time before anything that can't be undone.
const sure=(t,q,f,done)=>btn(t,b=>{if(!b.dataset.y){b.dataset.y=1;b.textContent=q;b.classList.add('sure');b.onblur=()=>{if(b.disabled)return;delete b.dataset.y;b.textContent=t;b.classList.remove('sure')};return}b.disabled=true;b.classList.remove('sure');b.textContent=done;f(b)},'danger');
const part=(t,say,...r)=>{const p=el('div','part'),d=el('div'),c=el('div');d.append(el('h3','',t));if(say)d.append(el('p','',say));c.append(...r);p.append(d,c);return p};
