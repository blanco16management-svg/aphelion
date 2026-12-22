(()=>{if(!/(^|\.)youtube(-nocookie)?\.com$/.test(location.hostname))return;
const KEYS=['adPlacements','adSlots','playerAds','adBreakHeartbeatParams'];
const prune=o=>{if(o&&typeof o==='object'){for(const k of KEYS)if(k in o)delete o[k];if(o.playerResponse)prune(o.playerResponse)}return o};
let first;try{Object.defineProperty(window,'ytInitialPlayerResponse',{configurable:true,get:()=>first,set:v=>{first=prune(v)}})}catch{}
const parse=JSON.parse;JSON.parse=new Proxy(parse,{apply:(t,s,a)=>prune(Reflect.apply(t,s,a))});
const json=Response.prototype.json;Response.prototype.json=new Proxy(json,{apply:(t,s,a)=>Reflect.apply(t,s,a).then(prune)});
})();
