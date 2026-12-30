// Through Tor the engine thinks it is in Greenwich, so that sites do too. Aphelion's own pages still show you your own time.
(()=>{const Z='%ZONE%',I=Intl.DateTimeFormat,P=Date.prototype,get=P.getUTCFullYear;let F;try{F=new I('en-US',{timeZone:Z,hourCycle:'h23',year:'numeric',month:'numeric',day:'numeric',hour:'numeric',minute:'numeric',second:'numeric'})}catch{return}
if(!get)return;const off=d=>{const o={};for(const p of F.formatToParts(d))o[p.type]=+p.value;return Date.UTC(o.year,o.month-1,o.day,o.hour,o.minute,o.second)-Math.floor(+d/1e3)*1e3},moved=d=>new Date(+d+off(d));
for(const k of['FullYear','Month','Date','Day','Hours','Minutes','Seconds']){const u=P['getUTC'+k];P['get'+k]=function(){return isNaN(this)?NaN:u.call(moved(this))}}
P.getTimezoneOffset=function(){return isNaN(this)?NaN:-off(this)/6e4};P.toDateString=function(){return isNaN(this)?'Invalid Date':moved(this).toUTCString().slice(0,16)};
for(const k of['toLocaleString','toLocaleDateString','toLocaleTimeString']){const f=P[k];P[k]=function(l,o){return f.call(this,l,{timeZone:Z,...o})}}
const own=a=>[a[0],{timeZone:Z,...a[1]}];Intl.DateTimeFormat=new Proxy(I,{construct:(t,a)=>new t(...own(a)),apply:(t,s,a)=>new t(...own(a))})})()
