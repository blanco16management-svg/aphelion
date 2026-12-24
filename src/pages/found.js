// What a search page found, for an AI agent: title, address and a few words of each. w: it wants to know whether a person is there.
(()=>{const D=document,t=e=>(e?.textContent||'').replace(/\s+/g,' ').trim(),r=[],host=location.hostname;
const add=(a,u,s)=>{if(a&&/^https?:/.test(u)&&!r.some(q=>q[1]===u))r.push([a,u,s])};
if(/duckduckgo/.test(host))for(const q of D.querySelectorAll('.result:not(.result--ad)')){const a=q.querySelector('a.result__a');if(!a)continue;let u=a.href;try{u=new URL(u).searchParams.get('uddg')||u}catch{}if(!/duckduckgo\.com\/y\.js/.test(u))add(t(a),u,t(q.querySelector('.result__snippet')))}
else for(const q of D.querySelectorAll('li.b_algo')){const a=q.querySelector('h2 a');if(!a)continue;let u=a.href;try{const k=new URL(u).searchParams.get('u');if(k&&k.startsWith('a1'))u=new TextDecoder().decode(Uint8Array.from(atob(k.slice(2).replace(/-/g,'+').replace(/_/g,'/')),c=>c.charCodeAt(0)))}catch{}const s=q.querySelector('.b_caption p,p')?.cloneNode(true);s?.querySelectorAll('.algoSlug_icon').forEach(e=>e.remove());add(t(a),u,t(s))}
const text=D.body?.innerText||'';
return{s:D.readyState,r,none:!!D.querySelector('.no-results,.b_no')||/no results/i.test(text.slice(0,3000)),w:!r.length&&!!D.querySelector('.anomaly-modal__modal,#challenge-form,iframe[src*="challenge"],.captcha')}})()
