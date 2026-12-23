// Always allow copy: select, copy and right click also where a site tries to stop it. Runs beside the page's own code, and only while it is on.
;(()=>{'use strict';%MEET%if(!/^https?:$/.test(location.protocol)||under(%NOT%))return;
const K=name();let live=true;on(K,e=>{live=e.detail!==false;wear()});meet('y',K);
const css=new CSSStyleSheet();css.replaceSync('html,body,:not(button,input,textarea,select,option,canvas,svg,svg *,[role=button],[role=slider],[role=tab],[role=menuitem],[draggable=true],[contenteditable]){-webkit-user-select:text!important;user-select:text!important}');
const wear=()=>{const l=[...D.adoptedStyleSheets],has=l.includes(css);if(live&&!has)D.adoptedStyleSheets=[...l,css];if(!live&&has)D.adoptedStyleSheets=l.filter(s=>s!==css)};wear();D.addEventListener('DOMContentLoaded',wear);
const E=Event.prototype,stop=E.preventDefault,writes=e=>{const t=e.composedPath()[0];return!!t?.closest?.('input,textarea,[contenteditable]:not([contenteditable=false])')||!!t?.isContentEditable},handle=e=>!!e.composedPath()[0]?.closest?.('button,input,select,canvas,[role=button],[role=slider],[draggable=true]');
const chosen=()=>{const s=getSelection();return s&&!s.isCollapsed?s:null};
const html=s=>{const b=D.createElement('div');for(let i=0;i<s.rangeCount;i++)b.append(s.getRangeAt(i).cloneContents());return b.innerHTML};
// What the page may no longer stop. A page that copies something of its own still can: it writes over what is put there first.
const spare=e=>{if(!live||!e.isTrusted)return false;switch(e.type){
case'copy':{const s=chosen(),c=e.clipboardData;if(s&&c&&!writes(e)&&!c.types.length){c.setData('text/plain',String(s));c.setData('text/html',html(s))}return false}
case'cut':case'paste':return false;
case'selectstart':return!handle(e);
case'dragstart':return false;
case'keydown':return(e.metaKey||e.ctrlKey)&&!e.altKey&&/^[cC]$/.test(e.key)&&!!chosen()&&!writes(e)}return false};
// A page with a menu of its own shows it in the same moment. One that only says no shows nothing.
let seen=null;const menu=()=>{const l=seen?.takeRecords()||[];return l.some(m=>m.type==='attributes'||m.addedNodes.length)};
const held=new WeakSet();
E.preventDefault=new Proxy(stop,{apply(t,e,a){if(e instanceof Event&&live&&e.isTrusted&&e.type==='contextmenu'){held.add(e);return}if(e instanceof Event&&spare(e))return;return Reflect.apply(t,e,a)}});
addEventListener('contextmenu',e=>{if(!live)return;seen=new MutationObserver(()=>{});seen.observe(D,{subtree:true,childList:true,attributes:true,attributeFilter:['style','class','hidden','open']})},true);
addEventListener('contextmenu',e=>{if(live&&held.has(e)&&menu())Reflect.apply(stop,e,[]);seen?.disconnect();seen=null});
// Handlers written as onsomething="return false" say no without calling anything.
const KINDS=['contextmenu','copy','cut','selectstart'];
for(const k of KINDS)addEventListener(k,e=>{if(!live)return;for(const n of e.composedPath()){const f=n['on'+k];if(typeof f!=='function')continue;n['on'+k]=null;let r;try{r=f.call(n,e)}catch{}if(r===false)e.preventDefault();queueMicrotask(()=>{if(n['on'+k]===null)n['on'+k]=f})}},true)
})()
