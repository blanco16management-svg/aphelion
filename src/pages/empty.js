(tell=>{try{let D;try{D=globalThis.chrome?.dom}catch{}const THING='input,button,select,textarea,iframe,a[href],[role=button],[onclick]',words=[];let thing=false,picture=false;
const look=r=>{for(const e of r.querySelectorAll('*')){if(/^(script|style|link|template|noscript|title|meta)$/i.test(e.tagName))continue;const b=e.getBoundingClientRect();
if(b.width>7&&b.height>7){if(e.matches(THING))thing=true;if(e.matches('canvas,video,img'))picture=true;for(const n of e.childNodes)if(n.nodeType===3&&n.data.trim())words.push(n.data.trim())}
let s=e.shadowRoot;try{s??=D?.openOrClosedShadowRoot?.(e)}catch{}if(s)look(s)}};
const b=document.body;if(b){look(document);if(!words.length&&b.innerText?.trim())words.push(b.innerText.trim())}
return tell?innerWidth+'x'+innerHeight+' '+words.join(' ').replace(/\s+/g,' ').slice(0,220):thing||words.length?2:picture?1:0}catch(e){return tell?'can’t look: '+e:null}})()
