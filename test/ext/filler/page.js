// A pretend password manager, with the one thing the real ones are strict about: its list lies in a popover with a closed shadow root, and it
// fills in nothing when something of the page has touched that. Proton Pass asks the same questions.
const say=(k,v)=>document.documentElement.dataset[k]=JSON.stringify(v);let host;
const wrong=()=>{const s=getComputedStyle(host),open=[...document.querySelectorAll(':popover-open,:modal')];
return[!host.matches(':popover-open')&&'closed',open.at(-1)!==host&&'covered',s.filter!=='none'&&'filter '+s.filter,s.opacity<.9&&'opacity '+s.opacity,s.mixBlendMode!=='normal'&&'blend '+s.mixBlendMode].filter(Boolean)};
const set=(q,v)=>{const e=document.querySelector(q);e.focus();Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(e,v);e.dispatchEvent(new InputEvent('input',{bubbles:true}));e.dispatchEvent(new Event('change',{bubbles:true}))};
chrome.runtime.onMessage.addListener((m,from,answer)=>{if(m.size)say('inside',m.size);if(m.fill){const w=wrong();say('trust',w.length?w:'yes');if(!w.length){set('input[name=user]',m.fill[0]);set('input[name=password]',m.fill[1])}}answer(1)});
addEventListener('message',e=>{if(!/^filler/.test(e.data))return;host?.remove();for(const k of['inside','trust','focus'])delete document.documentElement.dataset[k];
host=document.createElement('filler-root');host.popover='manual';host.style.cssText='position:fixed;inset:auto;left:40px;top:160px;width:250px;height:92px;margin:0;padding:0;border:0;background:none';
const f=document.createElement('iframe');f.src=chrome.runtime.getURL('drop.html')+(e.data==='filler auto'?'#auto':'');f.style.cssText='width:250px;height:92px;border:0;display:block';host.attachShadow({mode:'closed'}).append(f);document.body.append(host);host.showPopover()});
// Whether the page still counts as the one you are in when the frame is clicked. Proton Pass closes its list when it doesn't.
addEventListener('focusout',()=>setTimeout(()=>say('focus',[document.hasFocus(),document.activeElement?.localName]),0),true);
