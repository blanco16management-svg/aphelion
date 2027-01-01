// The part of an extension that runs inside websites is made for Chrome, too, and WebKit lacks a few things there. Proton Pass left
// its icons out of the fields and LanguageTool marked nothing, because one word was missing. This runs before it, in the same place
// apart from the website, which sees none of it. The background part and the extension's own pages have `chrome.js`.
(()=>{
const C=globalThis.chrome??globalThis.browser;
if(!C?.runtime?.id||globalThis.__aphelionguest)return;
Object.defineProperty(globalThis,'__aphelionguest',{value:1});
const quiet=f=>{try{return f()}catch{}},fill=(o,all)=>{if(o)for(const k in all)if(quiet(()=>o[k])===undefined)quiet(()=>Object.defineProperty(o,k,{value:all[k],configurable:true,enumerable:true,writable:true}))};
fill(globalThis,{requestIdleCallback:f=>setTimeout(()=>{const t=performance.now();f({didTimeout:false,timeRemaining:()=>Math.max(0,50-performance.now()+t)})},1),cancelIdleCallback:n=>clearTimeout(n)});
const says=v=>(...a)=>{const f=a.at(-1);if(typeof f==='function'){setTimeout(()=>f(v()),0);return}return Promise.resolve(v())},none=()=>({addListener(){},removeListener(){},hasListener:()=>false});
fill(C.storage,{managed:{get:says(()=>({})),getBytesInUse:says(()=>0),getKeys:says(()=>[]),onChanged:none()}});
// What WebKit itself knows about it is taken now: Dashlane makes the element ask this function, and the two of them asked each other forever.
const root=quiet(()=>Object.getOwnPropertyDescriptor(Element.prototype,'openOrClosedShadowRoot')?.get);
fill(C,{dom:{}});fill(C.dom,{openOrClosedShadowRoot:e=>quiet(()=>root?.call(e))??quiet(()=>e.shadowRoot)??null});
// An older WebKit stops at "\-" inside [ ] in a pattern that is written the newest way (v), and NordPass stopped with it. There it is read again
// with the same sign by its number. Where even that isn't understood, it is read the way before (u).
if(quiet(()=>RegExp('a','v'))&&!quiet(()=>RegExp('[\\w\\-\\/]','v'))){const sign=['\\x2d','\\u002d','\\u{2d}'].find(s=>quiet(()=>RegExp('[\\w'+s+'\\/]','v').test('-'))),other=([p,f])=>{p=String(p?.source??p);return sign?[p.replace(/\\([^])/g,(m,c)=>c==='-'?sign:m),f]:[p,f.replace('v','u')]};
const again=(a,f)=>{try{return f(a)}catch(e){if(!String(a[1]).includes('v'))throw e;return f(other(a))}};globalThis.RegExp=new Proxy(RegExp,{apply:(t,me,a)=>again(a,a=>Reflect.apply(t,me,a)),construct:(t,a,n)=>again(a,a=>Reflect.construct(t,a,n===undefined?t:n))})}
/// WebKit makes these anew when nobody holds them, without what was put in them.
Object.defineProperty(globalThis,'__aphelionheld',{value:[C,C.storage,C.dom,C.runtime]});
})();
