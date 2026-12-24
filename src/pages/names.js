// An @handle: what you can type, and why not.
const NEED={1:Infinity,2:5,3:1},nameOk=n=>/^[a-z0-9]([a-z0-9_]{0,18}[a-z0-9])?$/.test(n)&&!/__/.test(n),tidyName=t=>t.trim().replace(/^@/,'').toLowerCase();
const why=(e,name,by)=>({name:'Use up to 20 letters, digits and _.',taken:'@'+name+' is taken.',by:'Nobody is called @'+by+'.',code:'That code isn’t right.',rare:'That code isn’t right.',used:'That code has already been used.',slow:'That was too many tries. Wait a minute.',vault:'Aphelion couldn’t save the key to your @handle on this computer.',key:'This computer no longer has your @handle.',have:'You already used a rare code.',
short:name.length===1?'Names with 1 character take a rare code.':name.length===2?'Names with 2 characters are for those who invited 5 friends.':'Names with 3 characters are for those who invited a friend.'})[e]||'Aphelion’s server doesn’t answer. Try again in a while.';
// Copies, and says so on the button itself.
const copyTo=(b,t)=>{const was=b.textContent;navigator.clipboard.writeText(t()).then(()=>{b.style.minWidth=b.offsetWidth+'px';b.textContent='Copied';setTimeout(()=>{b.textContent=was;b.style.minWidth=''},1600)})};
