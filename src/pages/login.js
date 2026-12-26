// Runs in every page: tells Aphelion about a login that is sent, and where the field is that you click, so your saved logins can show under it.
// The logins themselves never come here before you choose one.
(()=>{if(top!==window)return;const post=(a,v)=>(%POST%)('aphelionwatch',a,v);
/*BOXES*/
const field=e=>{const t=e.composedPath()[0];return t instanceof HTMLInputElement?t:null};

// ── what you send ──
let last='',name='';
addEventListener('input',e=>{const t=field(e);if(t?.type==='password')once.add(t)},true);
const grab=form=>{const all=inputs().filter(e=>e.value);let p=all.filter(e=>pass(e)&&seen(e));
if(form&&p.some(e=>e.form===form))p=p.filter(e=>e.form===form);
// Only a name so far: many sites ask for the password on the next page.
if(!p.length){const u=whose(all,null)?.value||'';if(u&&u!==name){name=u;post('name',u)}return}
const w=p[p.length-1],u=whose(all,w)?.value||'',k=u+'\n'+w.value;if(k===last)return;last=k;post('login',JSON.stringify([u,w.value]))};
// A link that leads somewhere else, like "Forgot your password?", sends nothing.
const sends=n=>n instanceof Element&&(n.matches('button,input[type=submit],input[type=button],input[type=image],[role=button],[onclick]')||n.matches('a')&&/^(#.*|javascript:.*)?$/i.test(n.getAttribute('href')||''));
addEventListener('submit',e=>grab(e.target),true);
addEventListener('keydown',e=>{if(e.isTrusted&&e.key==='Enter')grab(field(e)?.form)},true);
addEventListener('click',e=>{if(!e.isTrusted)return;const b=e.composedPath().find(sends);if(b)grab(b.form||b.closest('form'))},true);

// ── the field you are in ──
let at=null,said='',watch=0,soon=0;
const end=()=>{if(!at)return;at=null;said='';clearInterval(watch);post('field','')};
const tell=()=>{if(!at)return;const r=at.getBoundingClientRect();
if(!at.isConnected||at.getRootNode().activeElement!==at||!seen(at)||r.bottom<4||r.right<4||r.top>innerHeight-4||r.left>innerWidth-4)return end();
const s=[r.left,r.top,r.width,r.height].map(Math.round).join(' ');if(s!==said){const first=!said;said=s;post(first?'field':'moved',s)}};
const signs=t=>{if(pass(t))return!fresh(t);if(!text(t)||!mark(t))return false;const all=inputs().filter(writes),w=all.find(e=>pass(e)&&!fresh(e));
if(w)return whose(all,w)===t;if(all.some(pass))return false;
return mark(t)===4||mark(t)>1&&/log[-_ ]?[io]n|sign[-_ ]?[io]n|auth|session|\bsso\b|account|konto|identif/i.test(location.host+location.pathname+location.hash+' '+document.title+' '+t.name+' '+t.id+' '+(t.form?(t.form.getAttribute('action')||'')+' '+t.form.id+' '+t.form.className:''))};
const open=t=>{if(!t||!writes(t))return;if(at!==t){if(!signs(t))return;end();at=t;watch=setInterval(tell,400)}said='';tell()};
// A page can put you in a field by itself. The list waits until you did something.
addEventListener('focusin',e=>{if(navigator.userActivation?.isActive)open(field(e))},true);
addEventListener('click',e=>{if(e.isTrusted)open(field(e))},true);
addEventListener('focusout',e=>{if(field(e)===at)end()},true);
// You write it yourself.
addEventListener('input',e=>{if(!e.isTrusted)return;const t=field(e);if(t&&!t.value)open(t);else end()},true);
const move=()=>{if(at&&!soon)soon=requestAnimationFrame(()=>{soon=0;tell()})};
addEventListener('scroll',move,true);addEventListener('resize',move)})()
