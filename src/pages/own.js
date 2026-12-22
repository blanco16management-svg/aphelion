(()=>{const K='%KEY%',WATCH=%WATCH%,PERMS=%PERMS%,post=(a,v)=>(%POST%)('hushwatch',a,String(v));
// Failed loads, so blocked trackers can be counted.
if(WATCH){let q=[],t;addEventListener('error',e=>{const u=e.target&&(e.target.src||e.target.href);if(typeof u!=='string'||!u.startsWith('http'))return;try{q.push(new URL(u).hostname)}catch{}clearTimeout(t);t=setTimeout(()=>post('failed',q.splice(0).slice(0,200).join(' ')),400)},true)}
const tell=(n,d)=>document.dispatchEvent(new CustomEvent(K+n,{detail:d}));
document.addEventListener(K+'m',e=>{if(typeof e.detail==='string'&&e.detail.length<4000)post('media',e.detail||'null')});
let perm=PERMS[location.hostname.replace(/^www\./,'')];
document.addEventListener(K+'n',e=>{let m;try{m=JSON.parse(e.detail)}catch{return}
if(m[0]==='perm')tell('r',perm===true?'granted':perm===false?'denied':'default');else if(m[0]==='ask'){if(top===window)post('askperm','')}else if(m[0]==='show'&&perm===true)post('notify',JSON.stringify(m[1]))});
globalThis.__hush={media:c=>tell('c',c),perm:y=>{perm=y;tell('p',y?'granted':'denied')},click:i=>tell('k',i)}})()
