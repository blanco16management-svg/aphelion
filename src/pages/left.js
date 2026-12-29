// A tab that sleeps loses its page. Did you write, choose or attach something here that hasn't been sent? Then it stays awake, and in doubt too.
// What a field says at first is no help: many sites keep that the same as what you type. So it remembers which ones you touched.
const touched=new Set(),within=new Set();
// A search that the page is already about is in its address, too.
const sought=t=>{let u=location.href;try{u=decodeURIComponent(u.replace(/\+/g,' '))}catch{}return u.toLowerCase().includes(t.trim().toLowerCase())};
const kept=e=>{if(!e.isConnected)return false;const k=e.type;if(k==='checkbox'||k==='radio'||e.localName==='select')return true;if(k==='file')return e.files.length>0;
if(typeof e.value==='string')return!!e.value.trim()&&!sought(e.value);return e.shadowRoot||e.localName.includes('-')?true:!!(e.innerText||'').trim()};
// The same for everything you can see that isn't as it was at first, whoever wrote it, in here and in the frames of this site. Hidden ones are
// the site's own: the check for robots on every page of Reddit is one.
const FIELD=['hidden','checkbox','radio','submit','button','reset','image','range','color'];
const full=d=>[...d.querySelectorAll('input,textarea')].some(i=>!FIELD.includes(i.type)&&i.value!==i.defaultValue&&i.getClientRects().length>0&&kept(i))||d.designMode==='on'||[...d.querySelectorAll('[contenteditable]')].some(e=>e.isContentEditable&&e.innerText.trim())||[...d.querySelectorAll('iframe,frame')].some(f=>{try{return f.contentDocument?.body&&full(f.contentDocument)}catch{return false}});
const mineleft=()=>{for(const e of touched)if(!kept(e))touched.delete(e);return touched.size>0};
globalThis.__left=()=>mineleft()||full(document);
// Frames of other sites can't be asked, so they say it themselves, and again when it is gone.
const me=Math.random().toString(36).slice(2);let said=false,look=0;
const tell_=()=>{const on=mineleft();if(on!==said){said=on;post('left',(on?'+':'-')+me)}if(on&&!look)look=setInterval(tell_,5000);else if(!on&&look){clearInterval(look);look=0}};
for(const t of['input','change'])addEventListener(t,e=>{const f=e.composedPath()[0];if(!e.isTrusted||!(f instanceof Element))return;
// A site may click its own boxes, and for the engine that is as good as you. Not before you have done anything here.
if((f.type==='checkbox'||f.type==='radio'||f.localName==='select')&&navigator.userActivation?.hasBeenActive===false)return;touched.add(f);if(touched.size>60)mineleft();if(!TOP)tell_()},true);
