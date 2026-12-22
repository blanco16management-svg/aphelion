(()=>{const P=globalThis.RTCPeerConnection;if(!P)return;
// With encrypted lookups: calls keep working, but only with helpers given as a number. The engine would ask the network for the others.
const number=h=>/^(\[[\da-f:.]+\]|[\da-f]*:[\da-f:.]+|\d+(\.\d+){3})$/i.test(h),ok=u=>{const m=/^(?:stun|turn)s?:(\[[^\]]*\]|[^:?]*)/i.exec(u);return!!m&&number(m[1])};
const fit=c=>c&&c.iceServers?{...c,iceServers:[...c.iceServers].map(s=>({...s,url:undefined,urls:[].concat(s.urls??s.url??[]).map(String).filter(ok)})).filter(s=>s.urls.length)}:c;
const far=l=>{const a=/candidate:\S+ \d+ \S+ \d+ (\S+) /.exec(l)?.[1];return!!a&&!number(a)&&!a.endsWith('.local')};
const wrap=(n,f)=>{const t=P.prototype[n];if(t)P.prototype[n]=new Proxy(t,{apply:(t,o,a)=>f(t,o,a)})};
wrap('setConfiguration',(t,o,a)=>Reflect.apply(t,o,[fit(a[0])]));
wrap('addIceCandidate',(t,o,a)=>far(String(a[0]?.candidate??''))?Promise.resolve():Reflect.apply(t,o,a));
wrap('setRemoteDescription',(t,o,a)=>{const d=a[0],sdp=d?.sdp;return Reflect.apply(t,o,typeof sdp==='string'?[{type:d.type,sdp:sdp.split('\r\n').filter(l=>!l.startsWith('a=candidate:')||!far(l)).join('\r\n')},...a.slice(1)]:a)});
const W=new Proxy(P,{construct:(t,a,n)=>Reflect.construct(t,[fit(a[0]),...a.slice(1)],n)});P.prototype.constructor=W;
for(const k of['RTCPeerConnection','webkitRTCPeerConnection'])if(k in globalThis)Object.defineProperty(globalThis,k,{value:W,writable:true,configurable:true})})()
