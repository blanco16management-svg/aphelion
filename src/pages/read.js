// Read aloud: what you marked, or the article on the page, with a voice this computer already has. A second time stops it.
(()=>{%ARTICLE%
if(globalThis.__aphelionsay){__aphelionsay();return'off'}
const V=globalThis.speechSynthesis,post=v=>(%POST%)('aphelionwatch','kit',v);if(!V)return'novoice';
const mark=String(getSelection()||'').trim(),lines=[];
if(mark.length>1)lines.push(...mark.split(/\n+/));else{const box=pick()||document.querySelector('article,main,[role=main]')||document.body;if(!box)return'nothing';
const h=[...document.querySelectorAll('h1')].find(e=>seen(e)&&words(e));if(h&&!box.contains(h))lines.push(words(h));
for(const e of box.querySelectorAll('h1,h2,h3,h4,p,li,blockquote,dd,dt,figcaption')){if(e.querySelector('p,li,blockquote')||!seen(e)||off(e)||links(e)>.75)continue;const t=words(e);if(t)lines.push(/[.!?:;…]$/.test(t)?t:t+'.')}
if(!lines.length)lines.push(...(box.innerText||'').split(/\n+/))}
// Short pieces, because the engine gives up on long ones.
const parts=[];for(const l of lines){let now='';for(const s of l.replace(/\[\d+\]/g,'').replace(/\s+/g,' ').trim().match(/[^.!?…]+[.!?…]*["”’)]*\s*|[.!?…]+/g)||[]){if(now&&now.length+s.length>220){parts.push(now);now=''}now+=s;while(now.length>300){const i=now.lastIndexOf(' ',260);parts.push(now.slice(0,i>80?i:260));now=now.slice(i>80?i:260)}}if(now.trim())parts.push(now)}
if(!parts.some(p=>/[\p{L}\p{N}]/u.test(p)))return'nothing';
let i=0,over=false,u;const lang=(document.documentElement.lang||navigator.language||'en').replace('_','-');
const end=why=>{if(over)return;over=true;delete globalThis.__aphelionsay;V.cancel();removeEventListener('pagehide',end);post(why==='bad'?'noread':'quiet')};
globalThis.__aphelionsay=()=>end();addEventListener('pagehide',end);
const go=v=>{if(over)return;if(i>=parts.length)return end();u=new SpeechSynthesisUtterance(parts[i++]);u.voice=v;u.lang=v.lang;u.volume=%VOLUME%;u.onend=()=>go(v);u.onerror=e=>{if(!/interrupted|canceled/.test(e.error))end('bad')};V.speak(u)};
// Only voices that live on this computer. The others would send the text away.
const voice=()=>{const all=V.getVoices().filter(v=>v.localService!==false),two=lang.slice(0,2).toLowerCase(),same=all.filter(v=>v.lang.toLowerCase().startsWith(two)),exact=same.filter(v=>v.lang.replace('_','-').toLowerCase()===lang.toLowerCase()),l=exact.length?exact:same.length?same:all;
return l.find(v=>/premium|enhanced/i.test(v.name+v.voiceURI))||l.find(v=>v.default)||l[0]};
const first=n=>{if(over)return;const v=voice();if(v)return go(v);if(n<12)return setTimeout(()=>first(n+1),120);over=true;delete globalThis.__aphelionsay;post('novoice')};
V.cancel();first(0);return'on'})()
