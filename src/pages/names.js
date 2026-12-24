// Choosing a username: what you can type, whether it is free, and why not.
const NEED={2:5,3:1},nameOk=n=>/^[a-z0-9][a-z0-9_]{0,18}[a-z0-9]$/.test(n)&&!/__/.test(n),tidyName=t=>t.trim().replace(/^@/,'').toLowerCase();
const why=(e,name,by)=>({name:'Use 2 to 20 letters, digits and _.',taken:name+' is taken.',by:'Nobody is called '+by+'.',code:'That code isn’t right.',slow:'That was too many tries. Wait a minute.',vault:'Aphelion couldn’t save the key to your username on this computer.',key:'This computer no longer has your username.',
short:name.length===2?'Names with 2 characters are for those who invited 5 friends.':'Names with 3 characters are for those who invited a friend.'})[e]||'Aphelion’s server doesn’t answer. Try again in a while.';
// Asks the server while you type, but not for every letter. `then` hears whether you can have it.
function nameBox(i,say,had,then){let t=0,ok=false;const is=(y,s)=>{ok=y;say.textContent=s;then(y)};i.maxLength=21;i.autocomplete='off';i.autocapitalize='off';i.spellcheck=false;
i.oninput=()=>{clearTimeout(t);const n=tidyName(i.value);if(!n)return is(false,'');if(!nameOk(n))return is(false,n.length<2?'':why('name'));if((NEED[n.length]||0)>had)return is(false,why('short',n));is(false,'aphelionbrowser.com/'+n);t=setTimeout(()=>send('me',JSON.stringify(['check',n])),280)};
window.named=(n,r)=>{if(n!==tidyName(i.value))return;if(r.error)return is(false,why(r.error,n));is(r.free,r.free?n+' is free.':why('taken',n))};return{get ok(){return ok},name:()=>tidyName(i.value),is}}
// Copies, and says so on the button itself.
const copyTo=(b,t)=>{const was=b.textContent;navigator.clipboard.writeText(t()).then(()=>{b.style.minWidth=b.offsetWidth+'px';b.textContent='Copied';setTimeout(()=>{b.textContent=was;b.style.minWidth=''},1600)})};
