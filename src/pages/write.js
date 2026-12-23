// Write like a human: paste a text, press Start, and it is typed into the page at the pace of a person.
(()=>{const D=document;if(globalThis.__aphelionwrite){__aphelionwrite();return true}if(!D.body)return false;
const make=(t,c,x)=>{const e=D.createElement(t);if(c)e.className=c;if(x!=null)e.textContent=x;return e};
const host=make('div'),root=host.attachShadow({mode:'%SHUT%'}),css=new CSSStyleSheet();
for(const[k,v]of Object.entries({all:'initial',position:'fixed',left:'50%',bottom:'24px',transform:'translateX(-50%)',width:'min(520px, calc(100vw - 32px))',display:'block','z-index':'2147483647','color-scheme':'dark',filter:'none'}))host.style.setProperty(k,v,'important');
css.replaceSync(`*{box-sizing:border-box;margin:0}
.box{background:#17181a;color:#f7f8f8;border-radius:14px;padding:16px;font:13px/1.5 Inter,-apple-system,"Segoe UI",system-ui,sans-serif;letter-spacing:-.006em;box-shadow:0 18px 50px #0009;-webkit-font-smoothing:antialiased;animation:in .18s cubic-bezier(.2,.7,.2,1)}@keyframes in{from{opacity:0;transform:translateY(8px)}}
.top{display:flex;align-items:center}h2{flex:1;font-size:15px;font-weight:590}
textarea{display:block;width:100%;height:116px;margin:12px 0;padding:10px 12px;border:0;border-radius:8px;background:#0f1011;color:inherit;font:inherit;resize:none;outline:none}textarea:focus{background:#0c0d0e}::placeholder{color:#7c818a}
.row{display:flex;align-items:center;gap:14px}.say{flex:1;min-width:0;color:#8a8f98}
button,select{font:inherit;font-weight:510;color:inherit;background:#1e1f22;border:0;border-radius:14px;height:28px;padding:0 13px;outline-offset:2px}button:hover{background:#2a2b2f}.go{background:#e5e5e6;color:#08090a}.go:hover{background:#fff}.x{background:none;padding:0 6px;color:#8a8f98;margin:-4px -6px 0 0}.x:hover{background:none;color:#f7f8f8}
select{appearance:none;-webkit-appearance:none;background:none;color:#d0d6e0;font-weight:400;padding:0 2px;text-align:right;text-align-last:right}label{display:flex;align-items:center;gap:7px;color:#d0d6e0}input{accent-color:%ACCENT%;margin:0}
.bar{height:2px;border-radius:1px;background:#ffffff14;margin-top:14px;overflow:hidden}.bar i{display:block;height:100%;width:0;background:%ACCENT%}@media(prefers-reduced-motion:reduce){.box{animation:none}}`);
root.adoptedStyleSheets=[css];
const box=make('div','box'),head=make('div','top'),x=make('button','x','Close'),text=make('textarea'),row=make('div','row'),say=make('div','say'),how=make('select'),slips=make('label'),tick=make('input'),go=make('button','go','Start'),bar=make('div','bar'),fill=make('i');
text.placeholder='Paste your text here';text.setAttribute('aria-label','Text to write');text.spellcheck=false;how.setAttribute('aria-label','Pace');for(const[v,n]of[['240','Slow'],['150','Normal'],['80','Fast']]){const o=make('option','',n);o.value=v;how.append(o)}how.value='150';tick.type='checkbox';tick.checked=true;slips.append(tick,'Small typos');say.setAttribute('role','status');
head.append(make('h2','','Write like a human'),x);row.append(say,slips,how,go);bar.append(fill);box.append(head,text,row,bar);root.append(box);

// Where it goes: the field you were in last. Never one for passwords.
const field=e=>{if(!e||e===host)return null;if(e.tagName==='IFRAME'){const r=e.getBoundingClientRect();return r.width>200&&r.height>60?e:null}if(e.isContentEditable)return e;if(e.tagName==='TEXTAREA')return e.disabled||e.readOnly?null:e;return e.tagName==='INPUT'&&/^(text|search|email|url|tel|)$/.test(e.type)&&!e.disabled&&!e.readOnly?e:null};
const inside=()=>{let e=D.activeElement;for(let i=0;e&&i<4;i++){if(e===host)return null;let next=e.shadowRoot?.activeElement;if(!next&&e.tagName==='IFRAME')try{next=e.contentDocument?.activeElement;if(next===e.contentDocument?.body&&!next.isContentEditable&&e.contentDocument.designMode!=='on')next=null}catch{}if(!next)break;e=next}return field(e)};
let to=inside(),letters=[],n=0,timer=0,on=false,spot=null,wrong=0,real=false;
// Some editors, like the one in Google Docs, catch every key in a hidden box and empty it at once, or sit in a frame of another site.
// Those only believe real keys, so Aphelion presses them.
const post=(a,v)=>(%POST%)('aphelionwatch',a,v),due=[],type=c=>{due.push(c==='\n'||c==='\v'?'Enter':c==='\b'?'Backspace':c);if(due.length>12)due.shift();post('type',JSON.stringify([%TOKEN%,c]))};
const frameOf=()=>to.tagName==='IFRAME'?to:to.ownerDocument!==D?to.ownerDocument.defaultView?.frameElement:null;
const trap=()=>{if(to.tagName==='IFRAME')return true;const e=frameOf()||to,r=e.getBoundingClientRect();return r.width<14||r.height<10||r.bottom<0||r.right<0||getComputedStyle(e).opacity==='0'||getComputedStyle(to).opacity==='0'};
const del=()=>{back();real?type('\b'):to.ownerDocument.execCommand('delete')};
// Whole signs, so an emoji isn't cut in half.
const cut=t=>{t=t.replace(/\r\n?/g,'\n');return globalThis.Intl?.Segmenter?[...new Intl.Segmenter().segment(t)].map(x=>x.segment):[...t]};
// Where the cursor was in a rich text field. It gets lost when the panel takes the keyboard.
const mark=()=>{if(!to?.isContentEditable||inside()!==to)return;const s=to.getRootNode().getSelection?.()||to.ownerDocument.getSelection();if(s?.rangeCount&&to.contains(s.anchorNode))spot=s.getRangeAt(0).cloneRange()};
const back=()=>{const d=to.ownerDocument;if(inside()===to)return;if(d!==D)frameOf()?.focus({preventScroll:true});to.focus({preventScroll:true});if(!to.isContentEditable)return;const s=d.getSelection();if(spot&&to.contains(spot.startContainer)){s.removeAllRanges();s.addRange(spot)}else{s.selectAllChildren(to);s.collapseToEnd()}};
mark();
const said=t=>{say.textContent=t};
const left=()=>{const m=(letters.length-n)*+how.value*1.9/60000;return m<1?'Less than a minute left':`About ${Math.round(m)} minute${Math.round(m)===1?'':'s'} left`};
const ready=()=>{if(on)return;said(!to?'Click where the text should go.':letters.length&&n<letters.length&&n?'Paused. '+left()+'.':text.value.trim()?(letters=cut(text.value),n=0,left()+'.'):'');go.textContent=n&&n<letters.length?'Go on':'Start'};
const pause=t=>{on=false;clearTimeout(timer);for(;wrong>0;wrong--)if(to?.isConnected&&inside()===to)del();ready();if(t)said(t)};
const put=c=>{const d=to.ownerDocument;back();
if(real&&(c!=='\n'||trap())){type(c);return true}
if(c==='\n'){if(to.tagName==='INPUT')c=' ';else if(to.isContentEditable){const was=to.innerHTML,did=d.execCommand('insertParagraph')||d.execCommand('insertLineBreak');
// With Shift, so a chat never sends half a text.
if(real&&was===to.innerHTML)type('\v');return did}}return d.execCommand('insertText',false,c)};
const size=()=>(to.tagName==='IFRAME'?'':to.isContentEditable?to.textContent:to.value).length,NEAR={a:'sq',b:'vn',c:'xv',d:'sf',e:'wr',f:'dg',g:'fh',h:'gj',i:'uo',j:'hk',k:'jl',l:'kö',m:'n',n:'bm',o:'ip',p:'o',r:'et',s:'ad',t:'ry',u:'yi',v:'cb',w:'qe',x:'zc',y:'tu',z:'x'};
const QUICK=/^(th|he|in|er|an|re|on|en|at|es|ed|or|ti|is|it|ar|te|de|st|nd|ng|ou|et|ha|to)$/i;let pace=1;
// People aren't even: most letters come quickly, some late, and they stop to think between sentences.
const wait=(c,was)=>{const base=+how.value,u=Math.max(1e-6,Math.random()),z=Math.sqrt(-2*Math.log(u))*Math.cos(6.2831853*Math.random());let t=base*Math.exp(z*.38-.07);if(c===was)t*=.7;if(QUICK.test(was+c))t*=.72;t*=pace;if(c===' ')t*=1.15;if(/[A-ZÅÄÖ"“(]/.test(c))t*=1.35;
if(/[,;:]/.test(was))t+=base*(1+Math.random()*2);if(/[.!?]/.test(was))t+=base*(3+Math.random()*5);if(was==='\n')t+=base*(5+Math.random()*9);if(c===' ')pace=Math.min(1.3,Math.max(.75,pace+(Math.random()-.5)*.24+(1-pace)*.15));if(c===' '&&Math.random()<.018)t+=base*(6+Math.random()*16);return t};
const again=(f,t)=>{timer=setTimeout(()=>{if(on)f()},t)};
// A slip is often noticed a letter or two late. Then all of it goes, one by one.
const slip=(c,next)=>{const w=next[Math.floor(Math.random()*next.length)],rest=[];for(let i=1;i<=2&&Math.random()<.45&&/^[a-zåäö]$/i.test(letters[n+i]||'');i++)rest.push(letters[n+i]);
const all=[c===c.toLowerCase()?w:w.toUpperCase(),...rest];let i=0;
const on1=()=>{put(all[i++]);wrong++;again(i<all.length?on1:off,i<all.length?wait(all[i],all[i-1]):+how.value*(1.6+Math.random()*2.4))},off=()=>{del();i--;wrong--;again(i?off:step,+how.value*(i?.55+Math.random()*.25:.8+Math.random()))};on1()};
const step=()=>{if(!on)return;
// Some sites build their field anew while you write. The new one is where the cursor is.
if(!to.isConnected){const f=inside();if(!f)return pause('The field is gone. Click a new one.');to=f;spot=null}
const c=letters[n],was=letters[n-1]||'',next=NEAR[c?.toLowerCase()];
if(tick.checked&&next&&/[a-zåäö]/i.test(was)&&Math.random()<.014)return slip(c,next);
const before=size(),blind=real&&trap(),took=put(c);
// The first letter shows how this field wants it. A rich text field may answer a moment later.
if(n===0&&c.trim()&&!blind)return again(()=>{if(size()>before){n=1;return again(step,wait(letters[1]||'',c))}if(!real){real=true;return step()}pause('This field doesn’t take text.')},real?400:160);
if(!took&&c.trim()&&n>=1&&size()===before)return pause('The field is full.');
n++;fill.style.width=n/letters.length*100+'%';if(n%12===0)said(left()+'.');
if(n>=letters.length){on=false;letters=[];n=0;go.textContent='Start';said('Done.');text.value='';fill.style.width='0';return}
timer=setTimeout(step,wait(letters[n],c))};
go.onclick=()=>{if(on)return pause();if(!text.value.trim()){text.focus();return said('Paste your text first.')}if(!to?.isConnected)return said('Click where the text should go.');if(!letters.length)letters=cut(text.value);on=true;if(!n)real=trap();go.textContent='Pause';said(left()+'.');back();timer=setTimeout(step,350)};
text.oninput=()=>{letters=[];n=0;fill.style.width='0';ready()};how.onchange=()=>{if(on)said(left()+'.');else ready()};
// A click or a key of your own takes over at once.
const press=e=>{if(!e.isTrusted||e.target===host)return;if(e.type==='focusin'){const f=field(e.composedPath()[0]);if(!f||f===to)return}if(on)pause();setTimeout(()=>{const f=inside();if(f&&f!==to){to=f;ready()}},0)};
const key=e=>{if(!e.isTrusted||e.target===host)return;const mine=due.indexOf(e.key);if(on&&mine>=0){due.splice(0,mine+1);return}if(on&&!/^(Shift|Control|Alt|Meta|CapsLock)$/.test(e.key)){if(e.key==='Escape'){e.preventDefault();e.stopImmediatePropagation()}pause()}};
D.addEventListener('mousedown',press,true);D.addEventListener('focusin',press,true);D.addEventListener('keydown',key,true);
D.addEventListener('selectionchange',mark);
// A click into a frame of another site is only felt as the page losing the keyboard.
const away=()=>setTimeout(()=>{const f=inside();if(f?.tagName==='IFRAME'&&f!==to){if(on)pause();to=f;ready()}},0);addEventListener('blur',away);
const shut=()=>{removeEventListener('blur',away);D.removeEventListener('selectionchange',mark);on=false;clearTimeout(timer);D.removeEventListener('mousedown',press,true);D.removeEventListener('focusin',press,true);D.removeEventListener('keydown',key,true);host.remove();delete globalThis.__aphelionwrite};
globalThis.__aphelionwrite=shut;x.onclick=shut;root.addEventListener('keydown',e=>{e.stopPropagation();if(e.key==='Escape')on?pause():shut()});for(const k of['keyup','keypress','paste','copy','cut'])root.addEventListener(k,e=>e.stopPropagation());
(D.fullscreenElement||D.body).append(host);ready();text.focus({preventScroll:true});return true})()
