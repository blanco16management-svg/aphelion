// Small fixes for sites that stop working, or keep opening ads, when their ads are gone. The lists say which site needs which.
// Written for Aphelion; the names and what each one does follow uBlock Origin's lists.
// In the page itself, before its own code. SITES: one line per site, "\nsite.com 3 8 21\n". RULES: the calls, one per line.
(()=>{'use strict';
const host=location.hostname.toLowerCase();if(!host)return;
const SITES=%SITES%;
{const n=host.split('.'),keys=[];for(let i=0;i<n.length;i++){keys.push(n.slice(i).join('.'));if(i<n.length-1)keys.push(n.slice(i,-1).join('.')+'.*');if(i<n.length-2&&n[n.length-2].length<4)keys.push(n.slice(i,-2).join('.')+'.*')}
const look=(t,k)=>{const i=t.indexOf('\n'+k+' ');return i<0?'':t.slice(i+k.length+2,t.indexOf('\n',i+1))};
const mine=new Set(),not=new Set();for(const k of keys)for(const x of look(SITES,k).split(' '))if(x)(x[0]==='-'?not:mine).add(x.replace('-',''));
if(!mine.size||not.has('*'))return;const off=%NOT%;for(const k of keys)if(off[k.replace(/^www\./,'')])return;
var calls=[...mine].filter(x=>!not.has(x)).map(Number).sort((a,b)=>a-b)}
const RULES=%RULES%.split('\n');
const W=window,D=document,none=()=>{},str=Function.prototype.toString,own=Object.getOwnPropertyDescriptor,def=Object.defineProperty,apply=Reflect.apply;
const mark='a'+Math.random().toString(36).slice(2),stop=()=>{throw new ReferenceError(mark)};
W.addEventListener('error',e=>{if(e.message&&String(e.message).includes(mark)){e.preventDefault();e.stopImmediatePropagation()}},true);
const like=p=>{if(!p)return()=>true;const m=/^\/(.+)\/([gimsu]*)$/.exec(p);if(m)try{const r=new RegExp(m[1],m[2].replace('g',''));return s=>r.test(s)}catch{return()=>false}return s=>String(s).includes(p)};
const maybe=p=>{p=p||'';const no=p[0]==='!',t=like(no?p.slice(1):p);return s=>t(s)!==no};
const find=(o,k)=>{for(let x=o;x;x=Object.getPrototypeOf(x)){const d=own(x,k);if(d)return d}};
const thing=v=>v!==null&&(typeof v==='object'||typeof v==='function');
// Also one that was made in a frame: those are of another kind than the page's own.
const isRequest=r=>thing(r)&&Object.prototype.toString.call(r)==='[object Request]';
// Goes along "a.b.c" and hands over the last step. What isn't there yet is waited for.
const waits=new WeakMap(),reach=(o,path,f)=>{const i=path.indexOf('.');if(i<0)return f(o,path);const k=path.slice(0,i),rest=path.slice(i+1);let v;try{v=o[k]}catch{return}
if(thing(v))return reach(v,rest,f);let m=waits.get(o);if(!m)waits.set(o,m=new Map());if(m.has(k))return m.get(k).push([rest,f]);
const d=own(o,k);if(d&&!d.configurable)return;const l=[[rest,f]];m.set(k,l);def(o,k,{get:()=>v,set(n){v=n;if(thing(n))for(const[r,g]of l)try{reach(n,r,g)}catch{}},configurable:true,enumerable:true})};
// What is wrapped here still says what it said before when a page asks for its text. Sites look for that to find a blocker.
const from=new WeakMap();let masked=false;const mask=(p,g)=>{from.set(p,g);if(masked)return;masked=true;const F=Function.prototype,q=new Proxy(str,{apply(t,me,a){while(from.has(me))me=from.get(me);return apply(t,me,a)}});from.set(q,str);try{def(F,'toString',{value:q,configurable:true,enumerable:false,writable:true})}catch{}};
const wrap=(o,k,f)=>{const g=o&&o[k];if(typeof g!=='function')return;const d=own(o,k)||{configurable:true,enumerable:true,writable:true};const p=new Proxy(g,{apply:(t,me,a)=>f(t,me,a)});mask(p,g);try{if(d.configurable!==false)def(o,k,{value:p,configurable:true,enumerable:d.enumerable,writable:true});else o[k]=p}catch{}};
const at=(path,f)=>{const n=path.split('.'),k=n.pop();let o=W;for(const p of n){o=o&&o[p];if(!o)return}wrap(o,k,f)};
const VALUES={undefined:undefined,false:false,true:true,null:null,"''":'','':'',yes:'yes',no:'no',noopFunc:none,trueFunc:()=>true,falseFunc:()=>false,throwFunc:()=>{throw''},noopCallbackFunc:()=>none,noopPromiseResolve:()=>Promise.resolve(new Response()),noopPromiseReject:()=>Promise.reject()};
const value=t=>t==='[]'||t==='emptyArr'?[]:t==='{}'||t==='emptyObj'?{}:Object.hasOwn(VALUES,t)?VALUES[t]:/^-?\d+(\.\d+)?$/.test(t)&&Math.abs(+t)<=0x7fff?+t:null;
const known=t=>['[]','{}','emptyArr','emptyObj'].includes(t)||Object.hasOwn(VALUES,t)||/^-?\d+(\.\d+)?$/.test(t)&&Math.abs(+t)<=0x7fff;
const now=(f,when)=>{if(when==='complete'?D.readyState==='complete':D.readyState!=='loading')f();else W.addEventListener(when==='complete'?'load':'DOMContentLoaded',f,{once:true,capture:true})};
// Runs again when something is added, but not more often than the page can take.
const again=(f,o)=>{let t=0;const run=()=>{t=0;f()};f();new MutationObserver(()=>{if(!t)t=setTimeout(run,40)}).observe(D,o||{childList:true,subtree:true})};
const nodes=(name,f)=>{const t=maybe(name.toLowerCase()==='#text'?'#text':name),see=n=>{if(t(n.nodeName.toLowerCase())||name.startsWith('/')&&t(n.nodeName))f(n);for(let c=n.firstChild;c;c=c.nextSibling)see(c)};
new MutationObserver(l=>{for(const m of l)for(const n of m.addedNodes)see(n)}).observe(D,{childList:true,subtree:true});if(D.documentElement)see(D.documentElement)};
// Some sites only take code that was signed for. Without this the change is refused there.
let signer;const code=s=>{const T=W.trustedTypes;if(!T||!T.createPolicy)return s;if(signer===undefined)try{signer=T.createPolicy(mark,{createScript:x=>x})}catch{signer=null}return signer?signer.createScript(s):s};
const timer=(name,needle,delay)=>{const t=maybe(needle),no=(delay||'')[0]==='!',d=parseInt(no?delay.slice(1):delay);if(!needle&&isNaN(d))return;
wrap(W,name,(f,me,a)=>{const s=typeof a[0]==='function'?apply(str,a[0],[]):String(a[0]);if(t(s)&&(isNaN(d)||(Number(a[1]||0)===d)!==no))a[0]=none;return apply(f,me,a)})};
const faster=(name,needle,delay,boost)=>{const t=maybe(needle),d=delay==='*'?NaN:parseInt(delay)||1000,b=Math.min(50,Math.max(.001,parseFloat(boost)||.05));
wrap(W,name,(f,me,a)=>{const s=typeof a[0]==='function'?apply(str,a[0],[]):String(a[0]);if(t(s)&&(isNaN(d)||Number(a[1])===d))a[1]=Number(a[1])*b;return apply(f,me,a)})};
const asks=p=>{const l=(p||'').split(/\s+/).filter(Boolean).map(x=>{const m=/^(url|method|mode|credentials|cache|body|referrer|headers):(.*)$/.exec(x);return m?[m[1],maybe(m[2])]:['url',maybe(x)]});return o=>l.length>0&&l.every(([k,t])=>t(o[k]===undefined?'':String(o[k])))};
// "matches, /x/, propsToMatch, y": what comes after the fixed parts, by name.
const named=m=>{const o={};for(let i=0;i<m.length;i+=2)if(m[i])o[m[i]]=m[i+1]??'';return o};
const every=p=>p?asks(p):()=>true,plain=s=>s.replace(/[.*+?^${}()|[\]\\]/g,'\\$&');
const pattern=(p,flags)=>{if(p==='*')p='.*';const m=/^\/(.+)\/([gimsuy]*)$/s.exec(p);try{return m?new RegExp(m[1],m[2]||flags):new RegExp(p==='.*'?p:plain(p),flags)}catch{return null}};
// "/this/that/g"
const swap=t=>{const l=[];let s='';for(let i=1;i<t.length;i++){if(t[i]==='\\'&&i+1<t.length){s+=t[i+1]==='/'?'/':t[i]+t[i+1];i++}else if(t[i]==='/'&&l.length<2){l.push(s);s=''}else s+=t[i]}if(l.length<2)return null;try{const r=new RegExp(l[0],s);return v=>String(v).replace(r,l[1])}catch{return null}};
// What a page asked for with fetch.
const asked=a=>{const o={},r=a[0],i=a[1];if(isRequest(r))for(const k of['url','method','mode','credentials','cache','referrer'])o[k]=r[k];else o.url=String(r);if(thing(i))for(const k in i)if(typeof i[k]==='string')o[k]=i[k];return o};
// The answer, changed before the page sees it. `f` gets the text and gives back another one, or the same.
const onFetch=(t,f)=>wrap(W,'fetch',(g,me,a)=>{let yes=false;try{yes=t(asked(a))}catch{}const p=apply(g,me,a);return yes?p.then(r=>r.clone().text().then(s=>{const v=f(s);if(v===s)return r;const n=new Response(v,{status:r.status,statusText:r.statusText,headers:r.headers});for(const k of['url','type','ok','redirected'])try{def(n,k,{value:r[k]})}catch{}return n}).catch(()=>r)):p});
// The same for XMLHttpRequest: one door for all rules, and every answer is worked on only once.
let doors=null;const onXhr=(t,f)=>{if(doors)return doors.push([t,f]);doors=[[t,f]];const X=XMLHttpRequest.prototype,on=new WeakMap();
wrap(X,'open',(g,me,a)=>{const o={method:String(a[0]),url:String(a[1])},l=doors.filter(r=>r[0](o));if(l.length)on.set(me,{l});else on.delete(me);return apply(g,me,a)});
for(const k of['response','responseText']){const d=own(X,k);if(!d||!d.get)continue;const get=function(){const v=apply(d.get,this,[]),c=on.get(this);if(!c||this.readyState<3||!v||typeof v!=='string'&&this.responseType!=='json')return v;if(c.was===v)return c.now;let n=v;for(const[,g]of c.l)try{n=g(n)}catch{}c.was=v;c.now=n;return n};mask(get,d.get);def(X,k,{...d,get})}};
// Rules that go along a path through what was read, in uBlock's own way of writing them.
let Path=null;const path=q=>{if(!Path)Path=(()=>{%JSONPATH%
return JSONPath})();const p=Path.create(q||'');return p.valid?p:null};
const read=JSON.parse,write=JSON.stringify;
const inJson=p=>v=>{if(typeof v!=='string')return p.apply(v)||v;let o;try{o=read(v)}catch{return v}if(!thing(o))return v;const n=p.apply(o);return n===undefined?v:write(n)};
const inLines=(p,part)=>{const x=part?new RegExp(part):/^(.*)$/;return v=>typeof v!=='string'?v:v.split('\n').map(l=>{const m=x.exec(l);if(!m)return l;let o;try{o=read(m[1])}catch{return l}if(!thing(o))return l;const n=p.apply(o);return n===undefined?l:l.slice(0,m.index)+write(n)+l.slice(m.index+m[1].length)}).join('\n')};
const filler=t=>{if(t==='emptyObj')return'{}';if(t==='emptyArr')return'[]';if(t==='emptyStr'||!t)return'';const m=/^length:(\d+)/.exec(t),n=t==='true'?10:m?Math.min(500000,+m[1]):0;let s='';while(s.length<n)s+=Math.random().toString(36).slice(2);return s.slice(0,n)};
// "a.*.b", "[].x": takes these out of what the page has read.
const prune=(o,path)=>{const go=(x,p)=>{if(!thing(x))return;const k=p[0];if(k==='[]'||k==='*'||k==='[-]'||k==='{-}'){for(const i of Object.keys(x))if(p.length===1){if(k!=='[]')delete x[i]}else if(k==='[-]'||k==='{-}'){if(has(x[i],p.slice(1)))Array.isArray(x)?x.splice(+i,1):delete x[i]}else go(x[i],p.slice(1));return}if(p.length===1){if(Object.hasOwn(x,k))delete x[k]}else go(x[k],p.slice(1))};go(o,path.split('.'))};
const has=(o,p)=>{let x=[o];for(const k of p){x=x.flatMap(y=>!thing(y)?[]:k==='[]'||k==='*'?Object.values(y):Object.hasOwn(y,k)?[y[k]]:[]);if(!x.length)return false}return true};
const pruner=(paths,need)=>{const l=(paths||'').split(/\s+/).filter(Boolean),n=(need||'').split(/\s+/).filter(Boolean);return o=>{if(l.length&&thing(o)&&n.every(p=>has(o,p.split('.'))))for(const p of l)try{prune(o,p)}catch{}return o}};
const safe=v=>/^(\d{1,5}|true|false|yes|no|y|n|t|f|ok|on|off|ac{0,2}ept(ed)?|reject(ed)?|den(y|ied)|allow(ed)?|disallow(ed)?|enabled?|disabled?|close[dr]?|hide|hidden|dismiss(ed)?|necessary|required|essential|nonessential|checked|unchecked|done|seen|shown|granted|undefined|null|none|\$now\$|\$currentDate\$)?$/i.test(v)||v==='{}'||v==='[]'||v==='""';
const day=v=>v==='$now$'?String(Date.now()):v==='$currentDate$'?Date():v==='emptyArr'?'[]':v==='emptyObj'?'{}':v;
const F={
// Stops the piece of code that reads or writes this.
aopr:p=>reach(W,p,(o,k)=>{const d=own(o,k);if(d&&(!d.configurable||d.get===stop))return;def(o,k,{get:stop,set:none,configurable:true})}),
aopw:p=>reach(W,p,(o,k)=>{const d=own(o,k);if(d&&!d.configurable)return;let v;try{v=o[k]}catch{}def(o,k,{get:()=>v,set:stop,configurable:true})}),
acs:(p,needle,from)=>{const t=like(needle),c=like(from),me=D.currentScript,check=()=>{const e=D.currentScript;if(!(e instanceof HTMLScriptElement)||e===me||from&&!c(e.src))return;let s=e.textContent;if(!s&&/^data:/.test(e.src))try{const[h,b]=e.src.split(/,(.*)/s);s=/base64/.test(h)?atob(b):decodeURIComponent(b)}catch{}if(!needle||t(s))stop()};
reach(W,p,(o,k)=>{const d=find(o,k),mine=own(o,k);if(mine&&!mine.configurable)return;let v=d&&!d.get?d.value:undefined;def(o,k,{get(){check();return d&&d.get?d.get.call(this):v},set(n){check();if(d&&d.set)d.set.call(this,n);else v=n},configurable:true,enumerable:d?!!d.enumerable:true})})},
aost:(p,needle)=>{const t=like(needle),check=()=>{const here=location.href.split('#')[0],s=String(new Error().stack).split('\n').slice(2).map(l=>l.replace(here,'inlineScript').replace(/^.*(user-script|<anonymous>|injected).*$/,'injectedScript')).join('\n');if(needle&&t(s))stop()};
reach(W,p,(o,k)=>{const d=find(o,k),mine=own(o,k);if(mine&&!mine.configurable)return;let v=d&&!d.get?d.value:undefined;def(o,k,{get(){check();return d&&d.get?d.get.call(this):v},set(n){check();if(d&&d.set)d.set.call(this,n);else v=n},configurable:true})})},
set:(p,t)=>{if(!known(t))return;const v=value(t),other=n=>n!==undefined&&n!==null&&v!==undefined&&v!==null&&typeof n!==typeof v;
reach(W,p,(o,k)=>{const d=own(o,k);let was;try{was=o[k]}catch{}if(other(was))return;if(d&&!d.configurable){if(d.writable)try{o[k]=v}catch{}return}let real=v;def(o,k,{get:()=>real,set(n){if(other(n))real=n},configurable:true,enumerable:!/^Object\.prototype\./.test(p)})})},
nostif:(n,d)=>timer('setTimeout',n,d),nosiif:(n,d)=>timer('setInterval',n,d),
'nano-stb':(n,d,b)=>faster('setTimeout',n,d,b),'nano-sib':(n,d,b)=>faster('setInterval',n,d,b),
aeld:(type,needle,...more)=>{if(!type&&!needle)return;const t=like(type),h=like(needle),i=more.indexOf('elements'),sel=i<0?'':more[i+1];
wrap(EventTarget.prototype,'addEventListener',(f,me,a)=>{let s='';try{s=typeof a[1]==='function'?apply(str,a[1],[]):a[1]&&typeof a[1].handleEvent==='function'?apply(str,a[1].handleEvent,[]):String(a[1])}catch{}
if(t(String(a[0]))&&h(s)&&(!sel||sel==='window'&&me===W||sel==='document'&&me===D||me instanceof Element&&me.matches(sel)))return;return apply(f,me,a)})},
nowoif:(p,delay,how)=>{let q=p||'';if(q==='1'||q==='0'){q=q==='0'?'!'+(delay||''):delay||'';if(q==='!')return;delay=''}const t=maybe(q);
wrap(W,'open',(f,me,a)=>{if(!t(a.join(' ')))return apply(f,me,a);if(!delay&&!how)return null;const w=new Proxy(none,{get:(o,k)=>k==='closed'?false:k==='location'?{href:''}:k==='document'?D.implementation.createHTMLDocument(''):typeof k==='symbol'?undefined:none,set:()=>true});return w})},
'no-xhr-if':(p,how)=>{const t=asks(p),hit=new WeakMap(),X=XMLHttpRequest.prototype;if(!p)return;
wrap(X,'open',(f,me,a)=>{hit.delete(me);let u=String(a[1]);try{u=new URL(u,location.href).href}catch{}if(t({method:a[0],url:u}))hit.set(me,u);return apply(f,me,a)});
wrap(X,'send',(f,me,a)=>{if(!hit.has(me))return apply(f,me,a);const u=hit.get(me),s=filler(how);let r=s;if(me.responseType==='json')try{r=JSON.parse(s||'{}')}catch{r={}}else if(me.responseType==='arraybuffer')r=new ArrayBuffer(0);else if(me.responseType==='blob')r=new Blob([]);else if(me.responseType==='document')r=D.implementation.createHTMLDocument('');
const say=(n,o)=>{for(const k in o)def(me,k,{value:o[k],configurable:true})};setTimeout(()=>{say(0,{readyState:4,status:200,statusText:'OK',responseURL:u,response:r});if(!me.responseType||me.responseType==='text')say(0,{responseText:s});for(const e of['readystatechange','load','loadend'])me.dispatchEvent(new(e==='readystatechange'?Event:ProgressEvent)(e))},1)})},
'no-fetch-if':(p,how,kind)=>{if(!p)return;const t=asks(p);
wrap(W,'fetch',(f,me,a)=>{let o={};try{const r=a[0],i=a[1]||{};o=isRequest(r)?{url:r.url,method:r.method,mode:r.mode,credentials:r.credentials}:{url:new URL(String(r),location.href).href,method:'GET'};for(const k in i)if(typeof i[k]==='string')o[k]=i[k]}catch{return apply(f,me,a)}
if(!t(o))return apply(f,me,a);const r=new Response(filler(how),{status:200,statusText:'OK'});try{def(r,'url',{value:o.url});if(['basic','cors','opaque'].includes(kind))def(r,'type',{value:kind})}catch{}return Promise.resolve(r)})},
'json-prune':(p,need)=>{const f=pruner(p,need);wrap(JSON,'parse',(g,me,a)=>f(apply(g,me,a)));wrap(Response.prototype,'json',(g,me,a)=>apply(g,me,a).then(f))},
'json-prune-fetch-response':(p,need,...m)=>{const f=pruner(p,need),i=m.indexOf('propsToMatch'),t=i<0?()=>true:asks(m[i+1]);wrap(W,'fetch',(g,me,a)=>apply(g,me,a).then(r=>{if(!t({url:r.url}))return r;const c=r.clone();return c.json().then(o=>{const n=new Response(JSON.stringify(f(o)),{status:r.status,statusText:r.statusText,headers:r.headers});try{def(n,'url',{value:r.url});def(n,'type',{value:r.type})}catch{}return n}).catch(()=>r)}))},
'json-prune-xhr-response':(p,need,...m)=>{const g=pruner(p,need);onXhr(every(named(m).propsToMatch),v=>{if(typeof v!=='string')return g(v);let o;try{o=read(v)}catch{return v}return write(g(o))})},
'json-edit':(q,...m)=>{const p=path(q),t=named(m).matches;if(!p)return;const is=t?like(t):null;wrap(JSON,'parse',(g,me,a)=>{const o=apply(g,me,a);if(!thing(o)||is&&typeof a[0]==='string'&&!is(a[0]))return o;return p.apply(o)??o})},
// Only what a rule is about is copied: this runs for everything a page writes.
'edit-in':(what,n,q)=>{const p=path(q),i=parseInt(n);if(p&&!isNaN(i))at(what,(f,me,a)=>{const k=i<0?a.length+i:i;if(thing(a[k])&&typeof a[k]!=='function')try{if(p.evaluate(a[k]).length){const c=p.apply(structuredClone(a[k]));if(c!==undefined){a=[...a];a[k]=c}}}catch{}return apply(f,me,a)})},
'edit-out':(what,q)=>{const p=path(q);if(p)at(what,(f,me,a)=>{const o=apply(f,me,a);return thing(o)?p.apply(o)??o:o})},
'json-edit-fetch-response':(q,...m)=>{const p=path(q);if(p)onFetch(every(named(m).propsToMatch),inJson(p))},
'json-edit-xhr-response':(q,...m)=>{const p=path(q);if(p)onXhr(every(named(m).propsToMatch),inJson(p))},
'jsonl-edit-fetch-response':(q,...m)=>{const p=path(q),o=named(m);if(p)onFetch(every(o.propsToMatch),inLines(p,o.jsonExtract))},
'jsonl-edit-xhr-response':(q,...m)=>{const p=path(q),o=named(m);if(p)onXhr(every(o.propsToMatch),inLines(p,o.jsonExtract))},
'text-fetch':(p,to,ask,...m)=>{const r=p&&pattern(p),t=named(m).includes,is=t?like(t):()=>true;if(r)onFetch(every(ask),s=>is(s)?s.replace(r,to||''):s)},
'text-xhr':(p,to,ask,...m)=>{const r=p&&pattern(p),t=named(m).includes,is=t?like(t):()=>true;if(r)onXhr(every(ask),s=>typeof s==='string'&&is(s)?s.replace(r,to||''):s)},
'text-out':(what,p,to,...m)=>{const r=p&&pattern(p),t=named(m).condition,is=t?like(t):()=>true;if(r)at(what,(f,me,a)=>{const s=apply(f,me,a);return typeof s==='string'&&is(s)?s.replace(r,to||''):s})},
'argument':(what,n,to,...m)=>{const t=named(m).condition,is=t===undefined?()=>true:like(t);let f=null;to=to||'';if(to.startsWith('repl:/'))f=swap(to.slice(5));else if(to.startsWith('add:'))f=v=>Number(v)+parseFloat(to.slice(4));else{let v;try{v=to.startsWith('json:')?read(to.slice(5)):to[0]==='{'?read(to).value:known(to)?value(to):to}catch{return}f=()=>v}
if(f)at(what,(g,me,a)=>{if(n==='this')return apply(g,is(String(me))?f(me):me,a);const i=parseInt(n),k=i<0?a.length+i:i;if(!(k>=0&&k<a.length)||!is(String(a[k])))return apply(g,me,a);a=[...a];a[k]=f(a[k]);return apply(g,me,a)})},
noeval:()=>{W.eval=new Proxy(W.eval,{apply:none})},
'noeval-if':n=>{const t=like(n);wrap(W,'eval',(f,me,a)=>t(String(a[0]))?undefined:apply(f,me,a))},
nowebrtc:()=>{for(const k of['RTCPeerConnection','webkitRTCPeerConnection'])if(W[k]){const P=function(){};P.prototype={close:none,createDataChannel:none,createOffer:()=>Promise.reject(),setLocalDescription:none,setRemoteDescription:none,addEventListener:none,removeEventListener:none,toString:()=>'[object RTCPeerConnection]'};def(W,k,{value:P,configurable:true,writable:true})}},
ra:(names,sel,when)=>{const n=(names||'').split(/\s*\|\s*/).filter(Boolean);if(!n.length)return;const s=sel||n.map(x=>`[${CSS.escape(x)}]`).join(','),f=()=>{try{for(const e of D.querySelectorAll(s))for(const x of n)e.removeAttribute(x)}catch{}};now(()=>/\bcomplete\b/.test(when||'')&&!/\bstay\b/.test(when)?f():again(f,{childList:true,subtree:true,attributes:true,attributeFilter:n}),/\bcomplete\b/.test(when||'')?'complete':'')},
rc:(names,sel,when)=>{const n=(names||'').split(/\s*\|\s*/).filter(Boolean);if(!n.length)return;const s=sel||n.map(x=>'.'+CSS.escape(x)).join(','),f=()=>{try{for(const e of D.querySelectorAll(s))e.classList.remove(...n)}catch{}};now(()=>/\bcomplete\b/.test(when||'')&&!/\bstay\b/.test(when)?f():again(f,{childList:true,subtree:true,attributes:true,attributeFilter:['class']}),/\bcomplete\b/.test(when||'')?'complete':'')},
rmnt:(name,needle)=>{const t=like(needle);nodes(name,n=>{if(n!==D.currentScript&&t(n.textContent))n.textContent=n.nodeName==='SCRIPT'?code(''):''})},
rpnt:(name,needle,to,...m)=>{const r=needle?pattern(needle,'gms'):/^[^]*$/,o=named(m),t=o.condition||o.includes?like(o.condition||o.includes):()=>true,no=o.excludes?like(o.excludes):()=>false;let left=parseInt(o.sedCount)||Infinity;if(!r)return;
nodes(name,n=>{if(left<1||n===D.currentScript)return;const s=n.textContent;if(!t(s)||no(s))return;const v=s.replace(r,to||'');if(v===s)return;left--;n.textContent=n.nodeName==='SCRIPT'?code(v):v})},
'set-cookie':(n,v,path)=>{if(!n||!safe(v))return;try{D.cookie=`${encodeURIComponent(n)}=${day(v)}; max-age=31536000${path==='none'?'':'; path=/'}${location.protocol==='https:'?'; secure':''}`}catch{}},
'set-local-storage-item':(k,v)=>{try{if(v==='$remove$')localStorage.removeItem(k);else if(safe(v)||v==='emptyArr'||v==='emptyObj')localStorage.setItem(k,day(v).replace(/^""$/,''))}catch{}},
'set-any-local':(k,v)=>{try{localStorage.setItem(k,day(v??''))}catch{}},
'set-session-storage-item':(k,v)=>{try{if(v==='$remove$')sessionStorage.removeItem(k);else if(safe(v))sessionStorage.setItem(k,day(v).replace(/^""$/,''))}catch{}},
'set-cookie-reload':(n,v,path)=>{if(D.cookie.split(';').some(c=>c.trim()===`${encodeURIComponent(n)}=${v}`))return;F['set-cookie'](n,v,path);if(D.cookie.split(';').some(c=>c.trim()===`${encodeURIComponent(n)}=${v}`))location.reload()},
'set-attr':(sel,k,v)=>{if(!sel||!k||/^on/i.test(k))return;const m=/^\[(.+)\]$/.exec(v||'');now(()=>again(()=>{try{for(const e of D.querySelectorAll(sel)){const x=m?e.getAttribute(m[1]):v||'';if(x!==null&&e.getAttribute(k)!==x&&!/^\s*javascript:/i.test(x))e.setAttribute(k,x)}}catch{}}))},
'href-sanitizer':(sel,from)=>{const get=e=>{let u=from==='text'?e.textContent.trim():from?.[0]==='['?e.getAttribute(from.slice(1,-1)):from?.[0]==='?'?new URL(e.href,location.href).searchParams.get(from.slice(1)):'';try{u=new URL(u);return/^https?:$/.test(u.protocol)?u.href:''}catch{return''}};now(()=>again(()=>{try{for(const e of D.querySelectorAll(sel)){const u=get(e);if(u&&u!==e.href)e.setAttribute('href',u)}}catch{}}))},
'disable-newtab-links':()=>D.addEventListener('click',e=>{const l=e.target instanceof Element&&e.target.closest('a[target="_blank"]');if(l)e.preventDefault()},true),
norafif:n=>{const t=maybe(n);wrap(W,'requestAnimationFrame',(f,me,a)=>{if(t(typeof a[0]==='function'?apply(str,a[0],[]):String(a[0])))a=[none];return apply(f,me,a)})},
'not-on':(what,sel)=>at(what,(f,me,a)=>{try{if(me instanceof Element&&(!sel||me.matches(sel)))return}catch{}return apply(f,me,a)}),
'remove-cookie':n=>{const t=like(n),f=()=>{try{for(const c of D.cookie.split(';')){const k=c.split('=')[0].trim();if(!k||!t(k))continue;const p=host.split('.');for(const d of['',...p.map((_,i)=>'; domain=.'+p.slice(i).join('.'))])for(const w of['','; path=/'])D.cookie=`${k}=; expires=Thu, 01 Jan 1970 00:00:00 GMT${d}${w}`}}catch{}};f();W.addEventListener('beforeunload',f)},
'refresh-defuser':()=>now(()=>{if(D.querySelector('meta[http-equiv="refresh" i]'))W.stop()}),
'suppress-native':(p,args,how,stack)=>{const l=(args||'').split(/\s*\|\s*/).map(x=>x===''?null:/^(["']).*\1$/s.test(x)?(q=>v=>v===q)(x.slice(1,-1)):x==='true'||x==='false'||x==='null'||/^-?\d+$/.test(x)?v=>String(v)===x:like(x)),t=stack?like(stack):null;at(p,(f,me,a)=>{if(a.length<l.length||l.some((m,i)=>m&&!m(typeof a[i]==='string'||typeof a[i]==='number'||typeof a[i]==='boolean'||a[i]===null?a[i]:thing(a[i])&&a[i].outerHTML||String(a[i])))||t&&!t(String(new Error().stack)))return apply(f,me,a);if(how==='abort')stop()})},
// A frame has a clean one of everything. It can also come inside something else, and what was added may be empty afterwards, so it is looked at before.
'same-window':(p,k)=>at(p,(f,me,a)=>{const l=[];for(const e of a)try{if(e instanceof HTMLIFrameElement)l.push(e);else if(e.firstElementChild)l.push(...e.querySelectorAll('iframe'))}catch{}const r=apply(f,me,a);const x=(k||'').split('.')[0];for(const e of l)try{const w=e.contentWindow;if(w)w[x]=W[x]}catch{}return r}),
nofab:()=>{%NOFAB%},popads:()=>{%POPADS%}};
for(const i of calls)try{const[n,...a]=JSON.parse(RULES[i]);F[n]?.(...a)}catch{}
})();
