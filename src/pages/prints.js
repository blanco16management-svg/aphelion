// Private windows on Windows: drawings, sound and the look of this computer come out a little different for every site and every
// window, so they can't be used to recognize you. The Mac's engine does this itself. Flat colors stay exact, and the same
// drawing gives the same answer twice, so pages don't notice.
(()=>{'use strict';if(%NOT%[location.hostname.replace(/^www\./,'')])return;
// `text` is this same function as text, for the scripts a page runs in the background.
const all=(host,text)=>{
/*CLOAK*/
let seed=2166136261;for(const c of '%SEED%'+host.split('.').slice(-2).join('.'))seed=Math.imul(seed^c.charCodeAt(0),16777619)>>>0;
const mix=n=>{n=Math.imul(n^n>>>16^seed,0x45d9f3b);n=Math.imul(n^n>>>15,0x2c1b3c6d);return(n^n>>>14)>>>0},own=Reflect.apply,was=new WeakMap(),as=(f,h)=>{const p=new Proxy(f,h);was.set(p,f);return p},wrap=(o,k,f)=>{const d=o&&Object.getOwnPropertyDescriptor(o,k);if(d&&typeof d.value==='function')Object.defineProperty(o,k,{...d,value:as(d.value,{apply:f})})},
give=(o,k,v)=>{const d=o&&Object.getOwnPropertyDescriptor(o,k);if(d?.get)Object.defineProperty(o,k,{...d,get:as(d.get,{apply(t,s,a){const n=own(t,s,a);return typeof v==='function'?v(n,s):v}})})};
// Printed, they look like the ones that were there.
wrap(Function.prototype,'toString',(t,s,a)=>own(t,was.get(s)||s,a));
// One step lighter or darker, only where a color changes from one point to the next.
const blur=(d,w)=>{const row=w*4;for(let i=4;i<d.length;i+=4){if(i%row===0||d[i+3]!==255||d[i]===d[i-4]&&d[i+1]===d[i-3]&&d[i+2]===d[i-2])continue;const r=mix(i*31+d[i]*7+d[i+1]*13+d[i+2]);if(r&3)continue;const c=i+(r>>>4)%3;d[c]+=d[c]>127?-1:1}return d};
const C2=globalThis.CanvasRenderingContext2D?.prototype,O2=globalThis.OffscreenCanvasRenderingContext2D?.prototype,read=C2?.getImageData,read2=O2?.getImageData,small=c=>c.width*c.height>0&&c.width*c.height<=2e6;
for(const p of[C2,O2])wrap(p,'getImageData',(t,s,a)=>{const i=own(t,s,a);if(i.data instanceof Uint8ClampedArray&&i.width*i.height<=2e6)blur(i.data,i.width);return i});
const copy=c=>{if(!small(c))return c;try{const front=C2&&c instanceof HTMLCanvasElement,n=front?document.createElement('canvas'):new OffscreenCanvas(c.width,c.height);if(front){n.width=c.width;n.height=c.height}const x=n.getContext('2d');x.drawImage(c,0,0);const i=own(front?read:read2,x,[0,0,n.width,n.height]);blur(i.data,i.width);x.putImageData(i,0,0);return n}catch{return c}};
const H=globalThis.HTMLCanvasElement?.prototype;for(const k of['toDataURL','toBlob'])wrap(H,k,(t,s,a)=>own(t,copy(s),a));
wrap(globalThis.OffscreenCanvas?.prototype,'convertToBlob',(t,s,a)=>own(t,copy(s),a));
for(const G of['WebGLRenderingContext','WebGL2RenderingContext']){const p=globalThis[G]?.prototype;
wrap(p,'readPixels',(t,s,a)=>{own(t,s,a);const d=a[6];if(d instanceof Uint8Array&&a[2]*a[3]<=2e6)blur(d,a[2])});
wrap(p,'getParameter',(t,s,a)=>{const v=own(t,s,a);return a[0]===37445&&v?'Google Inc. (Intel)':a[0]===37446&&v?'ANGLE (Intel, Intel(R) UHD Graphics Direct3D11 vs_5_0 ps_5_0, D3D11)':v})}
// Far too little to hear.
const heard=new WeakSet(),hum=d=>{if(!heard.has(d)){heard.add(d);for(let i=0;i<d.length;i+=7)if(d[i])d[i]*=1+((mix(i)&1023)-511)*4e-9*32}return d};
wrap(globalThis.AudioBuffer?.prototype,'getChannelData',(t,s,a)=>hum(own(t,s,a)));
wrap(globalThis.AudioBuffer?.prototype,'copyFromChannel',(t,s,a)=>{own(AudioBuffer.prototype.getChannelData,s,[a[1]]);return own(t,s,a)});
for(const k of['getFloatFrequencyData','getFloatTimeDomainData'])wrap(globalThis.AnalyserNode?.prototype,k,(t,s,a)=>{own(t,s,a);const d=a[0];for(let i=0;i<d.length;i+=7)d[i]*=1+((mix(i)&1023)-511)*1e-7});
// What most computers have, and the window in place of the screen.
const N=(globalThis.Navigator||globalThis.WorkerNavigator)?.prototype,S=globalThis.Screen?.prototype;give(N,'hardwareConcurrency',8);give(N,'deviceMemory',8);
for(const[k,v]of[['width','innerWidth'],['height','innerHeight'],['availWidth','innerWidth'],['availHeight','innerHeight']])give(S,k,was=>top===window?globalThis[v]||was:was);
for(const k of['availLeft','availTop'])give(S,k,0);for(const k of['screenX','screenY','screenLeft','screenTop'])give(globalThis,k,0);
// A script a page wrote itself and runs in the background gets all this first. One with an address of its own stays as it is:
// changing that would break sites.
const W=globalThis.Worker,parts=new Map(),make=globalThis.URL?.createObjectURL,drop=globalThis.URL?.revokeObjectURL;if(!W||!make)return;
wrap(URL,'createObjectURL',(t,s,a)=>{const u=own(t,s,a);if(a[0]instanceof Blob&&a[0].size<4e6){parts.set(u,a[0]);if(parts.size>200)parts.delete(parts.keys().next().value)}return u});
wrap(URL,'revokeObjectURL',(t,s,a)=>{parts.delete(String(a[0]));return own(t,s,a)});
const P=as(W,{construct(t,a,n){const b=a.length&&parts.get(String(a[0]));if(!b)return Reflect.construct(t,a,n);
const u=own(make,URL,[new Blob(['(()=>{try{const f=',text,';f(',JSON.stringify(host),',String(f))}catch{}})();\n',b],{type:b.type||'text/javascript'})]);setTimeout(()=>own(drop,URL,[u]),2e4);return Reflect.construct(t,[u,...[...a].slice(1)],n)}});
Object.defineProperty(globalThis,'Worker',{...Object.getOwnPropertyDescriptor(globalThis,'Worker'),value:P});Object.defineProperty(W.prototype,'constructor',{...Object.getOwnPropertyDescriptor(W.prototype,'constructor'),value:P});
};all(location.hostname,String(all))
})()
