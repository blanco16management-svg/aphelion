(()=>{const K='%KEY%',WATCH=%WATCH%,PERMS=%PERMS%,post=(a,v)=>(%POST%)('aphelionwatch',a,String(v));
// Failed loads, so blocked trackers can be counted.
if(WATCH){let q=[],t;addEventListener('error',e=>{const u=e.target&&(e.target.src||e.target.href);if(typeof u!=='string'||!u.startsWith('http'))return;try{q.push(new URL(u).hostname)}catch{}clearTimeout(t);t=setTimeout(()=>post('failed',q.splice(0).slice(0,200).join(' ')),400)},true)}
// Whose servers the page talks to, for the site report: every address once, a few times a second at most.
{const had=new Set();let q=[],t=0;const note=l=>{for(const e of l.getEntries()){let o;try{o=new URL(e.name).origin}catch{continue}if(o.startsWith('http')&&!had.has(o)&&had.size<400){had.add(o);q.push(o)}}if(q.length&&!t)t=setTimeout(()=>{t=0;post('seen',q.splice(0).join(' '))},300)};try{new PerformanceObserver(note).observe({type:'resource',buffered:true})}catch{}}
const tell=(n,d)=>document.dispatchEvent(new CustomEvent(K+n,{detail:d}));
document.addEventListener(K+'m',e=>{if(typeof e.detail==='string'&&e.detail.length<4000)post('media',e.detail||'null')});
let perm=PERMS[location.hostname.replace(/^www\./,'')];
document.addEventListener(K+'n',e=>{let m;try{m=JSON.parse(e.detail)}catch{return}
if(m[0]==='perm')tell('r',perm===true?'granted':perm===false?'denied':'default');else if(m[0]==='ask'){if(top===window)post('askperm','')}else if(m[0]==='show'&&perm===true)post('notify',JSON.stringify(m[1]))});
// A video big enough to watch can pop out into its own small window.
if(top===window){let had=false,t=0;const see=()=>{clearTimeout(t);const has=[...document.querySelectorAll('video')].some(v=>{const b=v.getBoundingClientRect();return v.readyState>0&&b.width>=240&&b.height>=130&&(v.duration>8||v.duration===Infinity)&&!(v.muted&&v.loop)||v.webkitPresentationMode==='picture-in-picture'||document.pictureInPictureElement===v});if(has!==had){had=has;post('video',has?1:0)}if(has)t=setTimeout(see,2500)};
for(const e of['loadedmetadata','playing','emptied','volumechange'])document.addEventListener(e,()=>{clearTimeout(t);t=setTimeout(see,200)},true)}
globalThis.__aphelion={media:c=>tell('c',c),perm:y=>{perm=y;tell('p',y?'granted':'denied')},click:i=>tell('k',i)}})()
