// What Aphelion has to know about the fields of a page to save a login and fill it in: which ones there are, also inside the page's
// own building blocks, which are for a password, and which is for the name that goes with it.
const once=new WeakSet(),pass=e=>e.type==='password'||once.has(e),text=e=>!pass(e)&&['text','email','tel'].includes(e.type),
seen=e=>e.getClientRects().length>0,writes=e=>seen(e)&&!e.disabled&&!e.readOnly,
inputs=()=>{const all=[],go=r=>{for(const e of r.querySelectorAll('*'))if(e instanceof HTMLInputElement)all.push(e);else if(e.shadowRoot)go(e.shadowRoot)};go(document);return all},
// How much a field looks like the one for your name. 4: it says so. 3: an address. 2: it is called something like it. 1: who knows. 0: something else.
mark=e=>{const a=e.autocomplete||'',n=[e.name,e.id,e.placeholder,e.getAttribute('aria-label'),e.getAttribute('data-testid')].join(' ');
if(/username/.test(a))return 4;if(/one-time|cc-|given|family|postal|address-l/.test(a)||/search|captcha|coupon|\bq\b|s[oö]k\b|[-_ ](otp|code)\b|^(otp|code)\b/i.test(n))return 0;
if(/email/.test(a)||e.type==='email')return 3;return/user|log[-_ ]?in|e-?mail|e-?post|account|konto|anv[aä]nd|identif|member|medlem|personnummer/i.test(n)?2:1},
// The name that belongs to a password: the clearest one in the same form, and of those the last one before it. Without a password only one that is clear.
whose=(all,w)=>{const at=w?all.indexOf(w):0;let l=all.filter(text);if(w?.form){const own=l.filter(e=>e.form===w.form);if(own.some(e=>mark(e)))l=own}
let best=null,most=0;for(const e of l){const m=mark(e),near=w&&all.indexOf(e)<at;if(!m||m===1&&!near||!w&&m<2)continue;const n=m*2+(near?1:0);if(n>most||n===most&&near){best=e;most=n}}return best},
// A box for a password that doesn't exist yet: the page says so, there are two to fill in the same way, or the page is one for making
// an account. A box for the password you have now never is.
fresh=e=>{const all=[...(e.form||document).querySelectorAll('input[type=password]')].filter(writes),i=all.indexOf(e),name=x=>x.name+' '+x.id+' '+x.autocomplete,now=x=>/current|old[-_ ]?pass|pass(word)?[-_ ]?old/i.test(name(x));
if(/new-password/.test(e.autocomplete))return true;if(i<0||now(e)||all.length>3)return false;if(all.length===3)return i>0;if(all.length===2)return i===1||!now(all[0]);
return/sign[-_ ]?up|regist|create[-_ ]?(an[-_ ]?)?account|new[-_ ]?account|join|skapa/i.test(location.pathname+' '+(e.form?(e.form.getAttribute('action')||'')+' '+e.form.id+' '+e.form.className:''))};
