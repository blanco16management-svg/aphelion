const WATCH=%WATCH%,PERMS=%PERMS%,post=(a,v)=>(%POST%)('aphelionwatch',a,String(v));
// The half beside the page's own code picks a name for the two to talk under, a new one in every page, so no site can know you by it.
// They meet once, before the page's own code begins. p: page.js, y: copy.js.
const names={},tell=(k,n,d)=>!!names[k]&&!send(names[k]+n,d);let frame=null;
const met=e=>{const d=e.detail,k=typeof d==='string'?d[0]:'';if(k!=='p'&&k!=='y'||names[k])return;names[k]=d.slice(1);e.preventDefault();e.stopImmediatePropagation();if(k==='p')heard();if(names.p)off('aphelion',met)};
// Frames: each tells the page around it which name it answers to. What comes from anyone else is left alone.
const TOP=top===window,mine=name(),kids=new WeakMap(),kid=(w,k,o)=>{const n=kids.get(w);if(n)w.postMessage({[n]:[k,o]},'*')},down=(k,o)=>{for(let i=0;i<frames.length;i++)kid(frames[i],k,o)};
const media=c=>{if(!tell('p','c',c))down('c',c)},copy=y=>{down('y',y);if(names.y){tell('y','',y);return true}if(y)on('aphelion',met);return false};
addEventListener('message',e=>{const d=e.data,w=e.source;if(!d||typeof d!=='object'||!w)return;if(!TOP&&w===parent&&Array.isArray(d[mine])){e.stopImmediatePropagation();const[k,o]=d[mine];if(k==='c')media(o);else if(k==='y')copy(o===true);else if(k==='k')frame?.take(o);return}
if(typeof d.aphelion==='string'&&w!==window&&w!==parent){for(let i=0;i<frames.length;i++)if(frames[i]===w){e.stopImmediatePropagation();kids.set(w,d.aphelion.slice(0,40));if(frame)kid(w,'k',frame.state());return}}},true);
if(!TOP)parent.postMessage({aphelion:mine},'*');
// Failed loads, so blocked trackers can be counted.
if(WATCH){let q=[],t;addEventListener('error',e=>{const u=e.target&&(e.target.src||e.target.href);if(typeof u!=='string'||!u.startsWith('http'))return;try{q.push(new URL(u).hostname)}catch{}clearTimeout(t);t=setTimeout(()=>post('failed',q.splice(0).slice(0,200).join(' ')),400)},true)}
// Whose servers the page talks to, for the site report: every address once, a few times a second at most.
{const had=new Set();let q=[],t=0;const note=l=>{for(const e of l.getEntries()){let o;try{o=new URL(e.name).origin}catch{continue}if(o.startsWith('http')&&!had.has(o)&&had.size<400){had.add(o);q.push(o)}}if(q.length&&!t)t=setTimeout(()=>{t=0;post('seen',q.splice(0).join(' '))},300)};try{new PerformanceObserver(note).observe({type:'resource',buffered:true})}catch{}}
let perm=PERMS[location.hostname.replace(/^www\./,'')];
const heard=()=>{on(names.p+'m',e=>{if(typeof e.detail==='string'&&e.detail.length<4000)post('media',e.detail||'null')});
on(names.p+'n',e=>{let m;try{m=JSON.parse(e.detail)}catch{return}
if(m[0]==='perm')tell('p','r',perm===true?'granted':perm===false?'denied':'default');else if(m[0]==='ask'){if(top===window)post('askperm','')}else if(m[0]==='show'&&perm===true)post('notify',JSON.stringify(m[1]))})};
on('aphelion',met);send('aphelion?');
// A video big enough to watch can pop out into its own small window.
if(top===window){let had=false,t=0;const see=()=>{clearTimeout(t);const has=[...document.querySelectorAll('video')].some(v=>{const b=v.getBoundingClientRect();return v.readyState>0&&b.width>=240&&b.height>=130&&(v.duration>8||v.duration===Infinity)&&!(v.muted&&v.loop)||v.webkitPresentationMode==='picture-in-picture'||document.pictureInPictureElement===v});if(has!==had){had=has;post('video',has?1:0)}if(has)t=setTimeout(see,2500)};
for(const e of['loadedmetadata','playing','emptied','volumechange'])document.addEventListener(e,()=>{clearTimeout(t);t=setTimeout(see,200)},true)}
globalThis.__aphelion={media,copy,perm:y=>{perm=y;tell('p','p',y?'granted':'denied')},click:i=>tell('p','k',i)};
