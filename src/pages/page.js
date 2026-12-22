(()=>{const K='%KEY%',MP=HTMLMediaElement.prototype,seen=[],acts={};let cur=null,timer=0,was=null;
const D=document,emit=(n,d)=>D.dispatchEvent(new CustomEvent(K+n,{detail:d})),meta=()=>navigator.mediaSession?.metadata;
// What is playing, for the tab's speaker, the player and the home screen.
const real=m=>!m.muted&&m.volume>0&&(m.duration>12||m.duration===Infinity||!!meta());
const look=()=>{clearTimeout(timer);timer=setTimeout(()=>{const all=seen.map(r=>r.deref()).filter(Boolean),on=all.filter(m=>!m.paused&&!m.ended&&real(m));if(on.length)cur=on[on.length-1];else if(cur&&(cur.ended&&!meta()||!cur.src&&!cur.srcObject&&!cur.currentSrc))cur=null;
const d=meta(),art=d?.artwork?.length?[...d.artwork].sort((a,b)=>Math.abs((parseInt(a.sizes)||96)-200)-Math.abs((parseInt(b.sizes)||96)-200))[0].src:cur?.poster||'';
const s=cur?JSON.stringify({playing:on.length>0,title:d?.title||D.title,artist:d?.artist||'',art,next:!!acts.nexttrack,prev:!!acts.previoustrack}):'';if(s!==was&&(s||was)){was=s;emit('m',s)}},150)};
const watch=m=>{if(seen.some(r=>r.deref()===m))return;seen.push(new WeakRef(m));if(seen.length>40)seen.splice(0,seen.length-40);for(const t of['play','playing','pause','ended','volumechange','loadedmetadata','emptied'])m.addEventListener(t,look)};
const play=MP.play;MP.play=new Proxy(play,{apply(t,m,a){watch(m);return Reflect.apply(t,m,a)}});
D.addEventListener('play',e=>{if(e.target instanceof HTMLMediaElement){watch(e.target);look()}},true);
const MS=globalThis.MediaSession?.prototype;if(MS){const set=MS.setActionHandler;MS.setActionHandler=new Proxy(set,{apply(t,s,a){if(typeof a[1]==='function')acts[a[0]]=a[1];else delete acts[a[0]];look();return Reflect.apply(t,s,a)}});
const p=Object.getOwnPropertyDescriptor(MS,'metadata');if(p?.set)Object.defineProperty(MS,'metadata',{...p,set(v){p.set.call(this,v);look()}})}
const act=c=>{if(c==='toggle'){if(cur){cur.paused?play.call(cur).catch(()=>{}):cur.pause();return true}}else{const f=acts[c==='next'?'nexttrack':'previoustrack'];if(f){f({action:c==='next'?'nexttrack':'previoustrack'});return true}}return false};
const pass=c=>{for(let i=0;i<frames.length;i++)frames[i].postMessage({[K]:c},'*')};
D.addEventListener(K+'c',e=>{if(!act(e.detail))pass(e.detail)});addEventListener('message',e=>{const c=e.data&&e.data[K];if(c){e.stopImmediatePropagation();if(!act(c))pass(c)}},true);
// Notifications. The engine has none of its own here, so Aphelion carries them to the system.
if(%NOTIFY%&&isSecureContext&&top===window){const live=new Map(),ids=new WeakMap();let n=0;
const ask=(k,d)=>{let r;const f=e=>{r=e.detail};D.addEventListener(K+'r',f);emit('n',JSON.stringify([k,d]));D.removeEventListener(K+'r',f);return r},perm=()=>ask('perm')||'default';
const fire=(o,t)=>{const e=new Event(t,{cancelable:true});o.dispatchEvent(e);if(typeof o['on'+t]==='function')o['on'+t](e)};
class Notification extends EventTarget{constructor(title,o={}){super();Object.assign(this,{title:String(title),body:String(o.body??''),tag:String(o.tag??''),icon:String(o.icon??''),data:o.data??null,lang:'',dir:'auto',silent:!!o.silent,requireInteraction:false,onclick:null,onshow:null,onclose:null,onerror:null});
if(perm()!=='granted'){setTimeout(()=>fire(this,'error'));return}const id=String(++n);ids.set(this,id);live.set(id,this);if(live.size>60)live.delete(live.keys().next().value);ask('show',{id,title:this.title,body:this.body});setTimeout(()=>fire(this,'show'))}
close(){const i=ids.get(this);if(live.delete(i))setTimeout(()=>fire(this,'close'))}
static get permission(){return perm()}static get maxActions(){return 0}
static requestPermission(cb){return new Promise(done=>{const end=p=>{if(typeof cb==='function')cb(p);done(p)},p=perm();if(p!=='default')return end(p);D.addEventListener(K+'p',e=>end(e.detail),{once:true});ask('ask')})}}
Object.defineProperty(globalThis,'Notification',{value:Notification,writable:true,configurable:true});
D.addEventListener(K+'k',e=>{const o=live.get(String(e.detail));if(o)fire(o,'click')});
if(globalThis.ServiceWorkerRegistration){ServiceWorkerRegistration.prototype.showNotification=function(t,o){new Notification(t,o);return Promise.resolve()};ServiceWorkerRegistration.prototype.getNotifications??=()=>Promise.resolve([])}
const Q=globalThis.Permissions?.prototype;if(Q){const query=Q.query;Q.query=new Proxy(query,{apply(t,s,a){if(a[0]?.name==='notifications'){const p=perm();return Promise.resolve({state:p==='default'?'prompt':p,name:'notifications',onchange:null,addEventListener(){},removeEventListener(){}})}return Reflect.apply(t,s,a)}})}}
})()
