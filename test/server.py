import http.server,json,os,sys,time
P={'/':"<title>Demo login</title><body style='font:16px system-ui;padding:60px'><h1>Demo login</h1><form method=post action=/in><p><input name=username id=u placeholder=Username><p><input type=password name=p id=p placeholder=Password><p><button id=b style='position:absolute;left:60px;top:300px;width:200px;height:40px'>Log in</button></form>",
'/in':"<title>Welcome</title><h1>Welcome</h1>",'/bad':"<title>Bad</title><h1>x</h1><iframe src='aphelion://history'></iframe><script>setTimeout(()=>{try{webkit.messageHandlers.aphelion.postMessage({a:'clear',v:''});document.title='sent'}catch(e){document.title='threw '+e}},300)</script>"}

P['/dev']="""<!doctype html><html><head><title>Dev test</title><link rel=stylesheet href=/s.css><style>.card{padding:18px;margin:12px;border:2px solid #444;background:#223;color:#eee}@media(min-width:300px){.card h2{color:#6cf}}</style></head><body><h1 id=top>Dev test page</h1><div class=card><h2>Card</h2><p>Some text <b>bold</b> and more text here so the paragraph is long enough to be interesting when it wraps around.</p><button>Go</button><button aria-label=x></button><img src=/i.png width=40></div><ul>"""+''.join(f'<li class=item data-i={i}>Item {i}</li>' for i in range(30))+"""</ul><input><script src=/a.js></script></body></html>"""
P['/article']="<!doctype html><html lang=en><head><title>The quiet room | Demo Times</title><meta name=author content='Ada Example'><meta property=og:site_name content='Demo Times'></head><body><header><nav><a href=/>Home</a> <a href=/dev>News</a> <a href=/loud>Sport</a></nav></header><div class=wrap><div class=sidebar><h3>Most read</h3><ul>"+''.join(f'<li><a href=/dev>Another story number {i}</a></li>' for i in range(8))+"</ul></div><article><h1>The quiet room</h1><p class=byline>By Ada Example</p><figure><img src=/i.png width=600 height=300><figcaption>A room, quiet.</figcaption></figure>"+''.join(f'<p>Paragraph {i}. There is a room at the end of the hall where nobody speaks, and people travel a long way to sit in it, for an hour or an afternoon, before they go back to <a href=/dev>everything else</a>. It has one window, two chairs and a clock that was stopped on purpose.</p>'+('<h2>What it sounds like</h2><blockquote>Nothing, and then your own ears.</blockquote><pre><code>let noise = 0;</code></pre><ul><li>No phones</li><li>No music</li></ul>' if i==4 else '')+('<div class=\"share social\"><a href=/dev>Share this</a><button>Like</button></div>' if i==6 else '') for i in range(12))+"</article></div><footer>Cookies and terms</footer></body></html>"
# A film that is narrower than the screen, and a site that lets it fill its box. In full screen that would cut its top and bottom off.
P['/wide']="<!doctype html><title>Wide</title><style>*{margin:0}#v{display:block;width:100%;height:auto;object-fit:cover}</style><div id=d style='width:600px;background:#000'><video id=v src=/tv.mp4 loop muted playsinline></video></div><script>window.says=n=>{const r=v.getBoundingClientRect();return n+' '+[!!document.fullscreenElement,getComputedStyle(v).objectFit,r.width<=innerWidth+1&&r.height<=innerHeight+1].join()}</script>"
P['/video']="<!doctype html><title>Demo video</title><body style='margin:0;background:#111;color:#eee;font:16px system-ui'><h1 style='padding:20px'>Demo video</h1><video id=v src=/v.mp4 width=640 height=360 loop playsinline></video>"
# Pages about a few things, so that their tabs find each other.
for k,t,w in [('bread', 'Sourdough bread recipe', 'Recipe cooking bake bread kitchen flour'),
('moon', 'Moon - Wikipedia', 'The Moon orbits Earth. Astronomy, gravity, planet, star.'),
('orbit', 'Orbit - Wikipedia', 'An orbit is the curved path of an object around a star, planet or moon. Astronomy, gravity.'),
('pasta', 'Pasta carbonara recipe', 'Recipe cooking dinner pasta egg kitchen'),
('rust', 'rust-lang/rust: Rust compiler', 'Rust programming compiler code api github'),
('serde', 'serde - Rust docs', 'Rust programming serialize api code crate'),
('soup', 'Tomato soup recipe', 'Recipe cooking dinner tomato kitchen soup'),
('sun', 'Sun - Wikipedia', 'The Sun is the star at the center. Astronomy, gravity, planet.'),
('tokio', 'tokio - Rust async', 'Rust programming async api code crate')]: P['/'+k]=f'<!doctype html><title>{t}</title><meta name=description content="{w}"><h1>{t}</h1><p>{w}</p>'
P['/links']="<!doctype html><title>Links</title><h1>Links</h1><p><a id=n href=/file.zip target=_blank style='position:absolute;left:60px;top:200px;font-size:30px'>Download in a new tab</a>"
P['/ask']='''<!doctype html><title>Asks</title><style>button{position:absolute;left:0;width:200px;height:60px}</style>
<button style="top:0" onclick="n=0;setTimeout(function f(){n++;alert('Hello '+n);document.title='shown '+n;if(n<6)setTimeout(f,300)},50)">Nag</button>
<input style="position:absolute;left:0;top:90px;width:200px;height:40px" id=i>
<button style="top:150px" onclick="document.title='confirm '+confirm('Sure?')">Confirm</button>
<button style="top:220px" onclick="document.title='prompt '+prompt('Name?','ada')">Prompt</button>
<script>addEventListener('beforeunload',e=>{if(i.value||window.dirty)e.preventDefault()})</script>'''
# Signing in: with a page of the test server that plays Google (login.localhost), and with an app that waits for it (aphtest:).
P['/signin']="""<!doctype html><title>Sign in here</title><style>button{position:absolute;left:0;width:300px;height:60px}</style>
<button style=top:0 onclick="window.open('/to-door','a','width=500,height=600')">Sent on by the site</button><button style=top:70px onclick="w=window.open('','b','width=500,height=600');setTimeout(()=>w.location='http://login.localhost:8931/door',300)">Empty first</button>
<button style=top:140px onclick="window.open('/white','c','width=500,height=500')">Something else</button><button style=top:210px onclick="window.open('http://login.localhost:8931/door','d')">Without a size</button>
<button style=top:280px onclick="setTimeout(()=>location='aphtest://again',50)">Open the app</button><script>onmessage=e=>document.title=e.data</script>"""
P['/door']="<!doctype html><title>I am your bank</title><h1>Sign in</h1><script>function done(){opener.postMessage('signed in','*');close()}</script>"
# Everything a page can find out about this computer: from the page, a script in the background, and a frame of another site.
SEES="""const zone=()=>Intl.DateTimeFormat().resolvedOptions().timeZone,all=()=>{const n=navigator,has=k=>k in n||k in globalThis,o={zone:zone(),offset:new Date(2026,6,1).getTimezoneOffset(),language:n.language,languages:[...n.languages].join(),said:Intl.DateTimeFormat().resolvedOptions().locale,cores:n.hardwareConcurrency,left:['getBattery','connection','keyboard','gpu','mediaDevices','credentials','userAgentData','deviceMemory','getGamepads','speechSynthesis','RTCPeerConnection','WebTransport','PublicKeyCredential','queryLocalFonts','ApplePaySession','DeviceMotionEvent'].filter(has).join()};
try{o.gl=['webgl','webgl2'].map(k=>!!new OffscreenCanvas(9,9).getContext(k)).join()}catch(e){o.gl='none'}return o};"""
P['/sees']="<!doctype html><title>Sees</title><pre id=p>-</pre><script>"+SEES+"""const me=all();me.gl2=['webgl','webgl2'].map(k=>!!document.createElement('canvas').getContext(k)).join();me.dark=matchMedia('(prefers-color-scheme:dark)').matches;me.page=innerWidth+'x'+innerHeight;me.screen=screen.width+'x'+screen.height;
const sum=()=>{const c=document.createElement('canvas');c.width=220;c.height=40;const x=c.getContext('2d');x.font='18px serif';x.fillStyle='#f60';x.fillRect(90,2,60,20);x.fillStyle='#069';x.fillText('How this one draws',2,20);let h=0;for(const v of x.getImageData(0,0,220,40).data)h=h*31+v|0;return h};me.draws=sum()===sum()?'steady':'changes';
window.S={page:me,head:HEAD};const w=new Worker(URL.createObjectURL(new Blob([`"""+SEES.replace('\\','\\\\').replace('`','\\`').replace('${','\\${')+"""postMessage(all())`])));w.onmessage=e=>S.worker=e.data;new Worker('/seesworker').onmessage=e=>S.apart=e.data;onmessage=e=>S.frame=e.data;const f=document.createElement('iframe');f.src='http://frame.example.org:8931/seesframe';document.body.append(f);
window.told=()=>{const w=[],want=(n,a,b)=>{if(a!==b)w.push(n+' '+a)};{const s=S.apart;if(!s)w.push('no worker with an address');else{want('apart zone',s.zone,'UTC');want('apart language',s.language,'en-US');if(s.cores!==S.page.cores)w.push('apart cores '+s.cores);if(/true/.test(s.gl))w.push('apart gl '+s.gl)}}for(const k of['page','worker','frame']){const s=S[k];if(!s){w.push('no '+k);continue}want(k+' zone',s.zone,'UTC');want(k+' offset',s.offset,0);want(k+' language',s.language,'en-US');if(!/^en-US(,en)?$/.test(s.languages)||s.languages!==S.page.languages)w.push(k+' languages '+s.languages);want(k+' locale',s.said,'en-US');want(k+' has',s.left,'');if(s.gl!=='none')want(k+' gl',s.gl,'false,false')}want('gl',S.page.gl2,'false,false');want('dark',S.page.dark,false);want('header',S.head,'en-US,en;q=0.9');want('draws',S.page.draws,'steady');return w.length?'WRONG '+w.join('; '):'nobody in particular'};</script>"""
P['/seesframe']="<!doctype html><script>"+SEES+"parent.postMessage(all(),'*')</script>"
# Compares the headers with what scripts see, and with the visit before.
LAST=''
WHO=""";const u=navigator.userAgentData,m=s=>+(/Chrome\\/(\\d+)/.exec(s)||[])[1]||0,brands=(H['sec-ch-ua']||'').split(/,\\s*(?=")/).filter(Boolean).map(b=>b.replace(/";v="/,' ').replace(/"/g,'')).sort(),mine=(u?u.brands:[]).map(b=>b.brand+' '+b.version).sort(),core=+(mine.find(b=>b.startsWith('Chromium '))||'').split(' ')[1]||0;
const bad=[];if(H['user-agent']!==navigator.userAgent)bad.push('user agent');if(String(brands)!==String(mine)||!mine.length)bad.push('client hints');if(m(navigator.userAgent)!==core)bad.push('version');if(navigator.webdriver)bad.push('webdriver');if(!navigator.cookieEnabled)bad.push('cookies');
// Names Aphelion could have left on the page, and functions of the browser that aren't its own any more.
const left=Object.getOwnPropertyNames(window).filter(k=>/aphelion/i.test(k)),own=f=>/\\[native code\\]/.test(Function.prototype.toString.call(f)),changed=['fetch','open','RTCPeerConnection','Notification'].filter(k=>window[k]&&!own(window[k]));if(left.length)bad.push('names '+left);if(changed.length)bad.push('changed '+changed);
const f={ua:navigator.userAgent,brands:mine,platform:u&&u.platform,languages:navigator.languages,cores:navigator.hardwareConcurrency,webview:!!(window.chrome&&chrome.webview),plugins:navigator.plugins.length};p.textContent=JSON.stringify(f);
fetch('/was?'+encodeURIComponent(JSON.stringify(f))).then(r=>r.text()).then(w=>{document.title='Who: '+(bad.length?'WRONG '+bad.join(', '):'agrees')+', '+(!w?'first':w===encodeURIComponent(JSON.stringify(f))?'the same as before':'NOT the same as before')})</script>"""
P['/app']="<!doctype html><title>Back to the app</title><h1>You are signed in</h1><script>setTimeout(()=>location='aphtest://login?code=a b&x=%201',300);setTimeout(()=>location='aphtest://pushy',5000)</script>"
# A window that a site opened empty, and then sends to a page that is only Aphelion's own, or to a file.
P['/popin']="<!doctype html><title>Pop in</title><style>button{position:absolute;left:0;width:300px;height:60px}</style>"+''.join(f"<button style=top:{70*i}px onclick=\"w=window.open('{o}');setTimeout(()=>w.location='{t}',400)\">{n}</button>" for i,(n,o,t) in enumerate([('Settings','','aphelion://settings'),('History','about:blank','aphelion://history'),('File','about:blank','file:///C:/Windows/win.ini')]))+"<button style=top:210px onclick=\"location='aphelion://settings'\">Itself</button>"
# One nobody touches: three seconds in it says whether it believes it was clicked, and tries to open a window.
P['/quiet']="<!doctype html><title>Quiet</title><script>setTimeout(()=>{const y=navigator.userActivation.isActive;document.title='clicked: '+y+', window: '+!!open('/white')},3000)</script>"
# A page that keeps every processor busy for as long as it is open.
P['/hog']="<!doctype html><title>Hog</title><h1>Busy</h1><script>const u=URL.createObjectURL(new Blob(['for(let i=0;;i++)Math.sqrt(i)']));for(let i=0;i<2*navigator.hardwareConcurrency;i++)new Worker(u)</script>"
# Links to look at. The page behind one says when it was here, so a page that loads again shows.
P['/links']="<!doctype html><title>Links</title><style>body{margin:0;background:#fff;font:20px sans-serif}a{position:absolute;left:0;width:300px;height:60px;background:#dde}</style><a href=/peeked style=top:0>A story</a><a href=/form style=top:70px>A form</a><form method=post action=/sent><button name=a value=kept style='position:absolute;left:0;top:140px;width:300px;height:60px'>Send</button></form><h1 style='margin:260px 320px'>The page you were reading</h1>"
P['/peeked']="<!doctype html><title>A story</title><body style='font:20px sans-serif;margin:60px;background:#fff'><h1>A story</h1><p>Loaded once.</p><script>window.n=0;addEventListener('pageshow',()=>document.title='A story '+(++window.n))</script>"
P['/form']="<!doctype html><title>A form</title><h1>A form</h1><input id=i>"
# An empty box for ads, once on the page and once in a frame: both say whether they are still there.
# Open it at ads.localhost: the lists leave 127.0.0.1 and localhost alone.
AD="<ins class='adsbygoogle adsbygoogle-box' data-ad-slot=1 style='display:block;height:90px;background:#c33'></ins>"
P['/adframe']="<!doctype html><body>"+AD+"<script>setTimeout(()=>parent.postMessage(getComputedStyle(document.querySelector('ins')).display,'*'),3500)</script>"
P['/ad']="<!doctype html><title>Ad</title><body><h1>Some words of the site itself</h1>"+AD+"<iframe src=/adframe width=300 height=120></iframe><script>onmessage=e=>document.title='page '+getComputedStyle(document.querySelector('ins')).display+', frame '+e.data</script>"
P['/menu']="<!doctype html><title>Menu</title><body style='margin:0;font:20px sans-serif'><p style='margin:40px' id=p>Some words here</p><a id=a href=/links style='position:absolute;left:40px;top:120px'>A link</a><script>window.before=document.cookie+'|'+localStorage.z;document.cookie='x=1;path=/';localStorage.z='1';const r=document.createRange();r.selectNodeContents(p);getSelection().addRange(r)</script>"
# The extensions: a white page, a dark one, one that stops copying, one to make an account on and one to type in.
# Fields as sites make them, for tabs that sleep. A hidden window sends no keys into the frame of another site, so that one writes when it is told to: for the engine that is typing. On macOS 15 it can't do that before somebody clicked into it, and says so. /draft?react keeps the attribute the same as what is typed, as React does.
P['/draft']="""<!doctype html><meta charset=utf-8><title>Draft</title><div id=d></div><script>const k=location.search.slice(1).split('&')[0],D=k=>({
react:()=>{const t=document.createElement('textarea');t.addEventListener('input',()=>{t.defaultValue=t.value;if(parent!==window)parent.postMessage(t.value,'*')});onmessage=e=>{t.focus();if(e.data==='write'&&!document.execCommand('insertText',false,'moon'))parent.postMessage('nothing, '+document.activeElement.localName+' '+document.hasFocus(),'*');if(e.data==='send')t.value=''};return t},
shadow:()=>{const h=document.createElement('x-field');h.attachShadow({mode:'open',delegatesFocus:true}).innerHTML='<textarea>';return h},
closed:()=>{const h=document.createElement('x-field');h.attachShadow({mode:'closed',delegatesFocus:true}).innerHTML='<textarea>';return h},
rich:()=>{const e=document.createElement('div');e.contentEditable='plaintext-only';e.style.minHeight='20px';return e},
frame:()=>{const f=document.createElement('iframe');f.src='http://localhost:'+location.port+'/draft?react';onmessage=e=>{if(typeof e.data==='string')document.title='Draft frame says '+e.data};return f},
inner:()=>{const f=document.createElement('iframe');f.onload=()=>{f.contentDocument.designMode='on'};f.srcdoc='<p>';return f},
box:()=>{const b=document.createElement('input');b.type='checkbox';return b},
file:()=>{const b=document.createElement('input');b.type='file';return b},
sent:()=>{const t=document.createElement('textarea');t.addEventListener('input',()=>{clearTimeout(window.x);x=setTimeout(()=>{t.value=''},300)});return t},
search:()=>{const t=document.createElement('input');return t},none:()=>document.createElement('textarea')})[k]();
setTimeout(()=>{window.f=D(k);d.append(f);document.title='Draft '+k;f.focus()},100)</script>"""
# A page whose text comes late, one that scrolls in a part of its own, and one with a video that starts by itself.
P['/late']="<!doctype html><title>Late</title><body style='margin:0'><h1>Top</h1><div id=d></div><script>setTimeout(()=>{d.innerHTML='<p>A line of text</p>'.repeat(400)},1500)</script>"
P['/pane']="<!doctype html><title>Pane</title><body style='margin:0;height:100vh;overflow:hidden'><div id=d style='height:100vh;overflow:auto'></div><script>setTimeout(()=>{d.innerHTML='<p>A line of text</p>'.repeat(400)},800)</script>"
P['/film']="<!doctype html><title>Film</title><video id=v src=/v.mp4 width=640 height=360 muted autoplay playsinline></video>"
# Keeps you signed in only in this tab, as some sites do. The first thing it does is look.
P['/tabonly']="<!doctype html><title>x</title><script>document.title=sessionStorage.who?'Signed in as '+sessionStorage.who:'Signed out'</script>"
# An order that must never be placed twice by itself.
P['/cart']="<!doctype html><title>Form</title><form method=post action=/order><button id=b>Order</button></form>"
P['/order']="<!doctype html><title>Nothing sent</title><p>Nothing was ordered"
ORDERS=[]
P['/white']="<!doctype html><title>White</title><body style='margin:0;font:18px/1.6 Georgia;background:#fff;color:#111'><div style='padding:40px'><h1>A white page</h1><p>Some words to read. <a href=/dark>A link</a></p><img src=/i.png width=96 height=96><div id=bg style='width:200px;height:90px;margin-top:20px;background:url(/i.png)'></div><p style='background:#ffe9a8;padding:12px'>A yellow box</p><iframe src=/dark width=300 height=120></iframe></div>"
P['/dark']="<!doctype html><title>Dark</title><body style='margin:0;padding:20px;font:16px sans-serif;background:#15171c;color:#eee'>Dark already"
P['/nocopy']="<!doctype html><title>No copy</title><style>*{user-select:none;-webkit-user-select:none}</style><body style='margin:40px;font:20px sans-serif'><p id=p>You can not copy this</p><script>window.n=0;for(const e of['copy','contextmenu','selectstart','mousedown'])document.addEventListener(e,x=>{x.preventDefault();n++});document.oncopy=()=>false</script>"
P['/register']="<!doctype html><title>Make an account</title><body style='margin:40px;font:18px sans-serif'><h1>Make an account</h1><form method=post action=/in><p><input id=u name=email type=email autocomplete=username><p><input id=p type=password autocomplete=new-password><p><input id=q type=password autocomplete=new-password><p><button id=b>Join</button></form>"
# Places to log in, made the way real sites make them. TRACK is what React does: it only believes a field when its own value is behind.
TRACK="<style>body{margin:0;font:16px sans-serif;background:#fff;color:#111}.a{position:absolute;left:60px;width:300px;height:36px;box-sizing:border-box}h1{position:absolute;left:60px;top:10px}</style><script>const state={},track=(e,k)=>{const d=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value');let was=e.value;Object.defineProperty(e,'value',{configurable:true,get(){return d.get.call(this)},set(v){was=String(v);d.set.call(this,v)}});e.addEventListener('input',()=>{const v=d.get.call(e);if(v===was)return;was=v;state[k]=v})},put=(e,v)=>{Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(e,v);e.dispatchEvent(new Event('input',{bubbles:true,composed:true}))}</script>"
# A search field and a newsletter on the same page, which are none of its business.
P['/shop']="<!doctype html><title>Shop</title>"+TRACK+"<h1>Shop</h1><input class=a style='top:70px' type=search id=s name=q placeholder=Search><form action=/news><input class=a style='top:120px' type=email id=n placeholder='Your email for our newsletter'></form><form id=f class=login-form><input class=a style='top:190px' id=u type=email name=email placeholder=Email><input class=a style='top:240px' id=p type=password name=password placeholder=Password><button class=a style='top:290px'>Log in</button></form><script>track(u,'u');track(p,'p');f.onsubmit=e=>{e.preventDefault();sessionStorage.got=state.u+' '+state.p;location='/in'}</script>"
# First the name, then the password in its place, and the site takes four seconds to let you in, all without a new page.
P['/step']="<!doctype html><title>Step</title>"+TRACK+"<div id=box><h1>Sign in</h1><input class=a style='top:70px' id=u name=identifier placeholder='Email or phone'><div class=a id=b role=button style='top:120px;background:#ddd'>Next</div></div><script>track(u,'u');b.onclick=()=>{box.innerHTML='<h1>Password</h1><input class=a style=\\'top:70px\\' id=p type=password><div class=a id=c role=button style=\\'top:120px;background:#ddd\\'>Sign in</div>';track(p,'p');p.focus();c.onclick=()=>setTimeout(()=>{box.innerHTML='<h1>Welcome '+state.u+' '+state.p+'</h1>'},4000)}</script>"
# Every field is a building block of its own, and the password can be shown.
P['/parts']="<!doctype html><title>Parts</title>"+TRACK+"<h1>Log in</h1><x-f id=u style='top:70px' class=a name=username></x-f><x-f id=p style='top:120px' class=a type=password name=password></x-f><button id=eye type=button class=a style='top:170px'>Show</button><button id=b type=button class=a style='top:220px'>Log in</button><script>customElements.define('x-f',class extends HTMLElement{connectedCallback(){const r=this.attachShadow({mode:'open'});r.innerHTML='<input style=\\'width:300px;height:36px;box-sizing:border-box\\'>';const i=this.i=r.firstChild;i.name=this.getAttribute('name');i.type=this.getAttribute('type')||'text';track(i,this.id)}});eye.onclick=()=>p.i.type='text';b.onclick=()=>{sessionStorage.got=state.u+' '+state.p;location='/in'}</script>"
# An editor like the one in Google Docs: a hidden box in a frame catches real keys and is emptied at once. What it got is drawn elsewhere.
P['/catch']="<!doctype html><title>Catch</title><body style='margin:40px;font:18px sans-serif;height:600px'><div id=out style='white-space:pre-wrap;min-height:200px'></div><iframe id=f style='position:absolute;left:300px;top:300px;width:1px;height:2px;opacity:0;border:0'></iframe><script>window.got='';window.keys=0;const w=f.contentWindow,d=f.contentDocument;d.open();d.write('<body contenteditable></body>');d.close();const put=c=>{got+=c;out.textContent=got};d.addEventListener('keypress',e=>{if(!e.isTrusted)return;keys++;e.preventDefault();put(e.key==='Enter'?'\\n':e.key)});d.addEventListener('keydown',e=>{if(e.isTrusted&&e.key==='Backspace'){e.preventDefault();got=[...got].slice(0,-1).join('');out.textContent=got}});d.addEventListener('input',e=>{const t=d.body.textContent;d.body.textContent='';if(e.data&&[...e.data].length&&e.data.length>1)put(e.data)});document.addEventListener('mousedown',()=>setTimeout(()=>{f.focus();d.body.focus()},0));f.focus();d.body.focus()</script>"
# One that shows its text but throws away everything that isn't a key.
P['/picky']="<!doctype html><title>Picky</title><body style='margin:40px;font:18px sans-serif'><div id=d contenteditable style='border:1px solid #999;min-height:80px'></div><script>let key=false;d.addEventListener('keydown',e=>{key=e.isTrusted});d.addEventListener('beforeinput',e=>{if(!key)e.preventDefault()});d.addEventListener('keyup',()=>key=false);d.focus()</script>"
P['/type']="<!doctype html><title>Type</title><body style='margin:40px;font:18px sans-serif'><textarea id=t rows=5 cols=50></textarea><div id=d contenteditable style='border:1px solid #999;min-height:60px;margin-top:20px'></div><script>window.keys=[];t.addEventListener('input',e=>keys.push([e.inputType,performance.now()|0]))</script>"
# Tries to catch the names Aphelion's own scripts talk to each other with. They must be other ones in every page.
P['/names']="""<!doctype html><title>names</title><script>
const spy=(W,got,from)=>{const C=W.CustomEvent,T=W.EventTarget.prototype,A=T.addEventListener,X=T.dispatchEvent,S=W.Function.prototype.toString,up=f=>{try{for(let c=f.caller,i=0;c&&i<6;c=c.caller,i++){const s=S.call(c);if(/__proto__|aphelion/i.test(s))got.add(from+'source '+s.length+' '+(s.match(/"[a-z.]+\\.(com|org|se)"/g)||''))}}catch{}};
W.CustomEvent=function f(n,d){up(f);got.add(from+'new '+n);return new C(n,d)};T.addEventListener=function f(n,...r){up(f);got.add(from+'on '+n);return A.call(this,n,...r)};T.dispatchEvent=function f(e){up(f);got.add(from+'send '+e.type+(typeof e.detail==='string'?' '+e.detail.slice(0,60):''));return X.call(this,e)};
for(const m of['some','includes','map','filter','find','every','indexOf']){const f=W.Array.prototype[m];W.Array.prototype[m]=function(...a){if(this.length&&typeof this[0]==='string'&&/\\.(se|com|org)$/.test(this[0]))got.add(from+'list '+this.join());return f.apply(this,a)}}
for(const m of['endsWith','startsWith','includes','indexOf','slice']){const f=W.String.prototype[m];W.String.prototype[m]=function(...a){if(/secret-site/.test(this+a.join()))got.add(from+'site '+this+' '+a);return f.apply(this,a)}}
const O=W.Object.assign;W.Object.assign=function(...a){try{if(/secret-site/.test(JSON.stringify(a)))got.add(from+'site in an object')}catch{}return O(...a)};
A.call(W,'message',e=>got.add(from+'message '+JSON.stringify(e.data)),true)};
const got=new Set(),inner=new Set();spy(window,got,'');
try{Notification.permission}catch{}const v=document.createElement('video');v.src='/v.mp4';v.muted=true;document.documentElement.append(v);v.play();
// Proof that the trap works: these must be caught.
(function(){/* __proto__ aphelion "control.com" */document.dispatchEvent(new CustomEvent('control'))})();['a.com','control.com'].some(()=>false);
const PLAIN=/^(on|send|new) (load|play|playing|pause|message|click|scroll|DOMContentLoaded|ended|error|volumechange|loadedmetadata|emptied)$/;
addEventListener('DOMContentLoaded',()=>{// A frame the page gets to before Aphelion does.
const f=document.createElement('iframe');document.body.append(f);try{spy(f.contentWindow,inner,'')}catch(e){inner.add('no '+e.name)}f.src='/frame';
setTimeout(()=>{for(const s of Object.getOwnPropertySymbols(globalThis))got.add('symbol '+String(s));for(const k of Object.getOwnPropertyNames(globalThis))if(/aphelion|hush/i.test(k))got.add('global '+k);
for(const e of document.querySelectorAll('*'))for(const n of e.getAttributeNames())if(!/^(src|width|height|style|id|muted|srcdoc)$/.test(n))got.add('attribute '+n);
const say=s=>[...s].filter(g=>!PLAIN.test(g)).join(' ; ');window.all='PAGE '+say(got)+' FRAME '+say(inner)},2500)})</script><body><div style="width:200px;height:90px;background:url(/i.png)"></div><iframe srcdoc="<p>hello</p>"></iframe>"""
P['/frame']="""<!doctype html><title>frame</title><script>try{Notification.permission}catch{}(function(){/* __proto__ aphelion "control.com" */document.dispatchEvent(new CustomEvent('control'))})();['a.com','control.com'].some(()=>false);</script><p>A frame"""
# A frame from another site that plays, goes dark and tells what happens in it.
P['/outer']="""<!doctype html><title>outer</title><body style="margin:0;background:#fff"><h1>Outer</h1><iframe id=f src="http://localhost:8931/inner" allow="autoplay" width=700 height=500></iframe><script>window.log=[];addEventListener('message',e=>log.push(typeof e.data==='string'?e.data:'object '+JSON.stringify(e.data)))</script>"""
P['/inner']="""<!doctype html><title>inner</title><body style="margin:0;background:#fff"><video id=v src=/v.mp4 width=320 height=180 loop playsinline></video><script>const say=x=>parent.postMessage(x,'*');navigator.mediaSession.metadata=new MediaMetadata({title:'In a frame'});for(const e of['play','pause','ratechange'])v.addEventListener(e,()=>say(e+' '+v.playbackRate));navigator.mediaSession.setActionHandler('nexttrack',()=>say('next'));
addEventListener('message',e=>{if(e.data==='go')v.play().then(()=>say('started'),x=>say('no '+x.name));else if(e.data==='look')say('filter '+getComputedStyle(document.documentElement).filter+' styles '+document.adoptedStyleSheets.length);else say('leaked '+JSON.stringify(e.data))})</script>"""
# A drum, a hi-hat and three chords at 124 beats a minute, in A minor.
P['/song']="""<!doctype html><title>Song</title><button id=b style='position:absolute;left:0;top:0;width:300px;height:90px'>Play</button><script>b.onclick=()=>{const c=new AudioContext(),o=c.createGain();o.gain.value=+(new URLSearchParams(location.search).get('v')||.3);o.connect(c.destination);const beat=60/124,t0=c.currentTime+.1;
const tone=(f,t,d,v,end)=>{const s=c.createOscillator(),g=c.createGain();s.frequency.setValueAtTime(f,t);if(end)s.frequency.exponentialRampToValueAtTime(end,t+.09);g.gain.setValueAtTime(v,t);g.gain.exponentialRampToValueAtTime(.001,t+d);s.connect(g).connect(o);s.start(t);s.stop(t+d)};
for(let i=0;i<124;i++){const t=t0+i*beat;tone(140,t,.22,.9,46);tone(7000,t+beat/2,.03,.12);for(const n of[[57,60,64],[53,57,60],[50,53,57],[52,56,59]][(i>>2)%4])tone(440*2**((n-69)/12),t,beat*.95,.16)}
navigator.mediaSession.metadata=new MediaMetadata({title:'Test song',artist:'Aphelion'});const a=new Audio('/v.mp4');a.loop=true;a.volume=.01;a.play();document.title='playing'}</script>"""
P['/fp']="""<!doctype html><title>wait</title><canvas id=c width=220 height=60></canvas><script>(async()=>{const h=async b=>[...new Uint8Array(await crypto.subtle.digest('SHA-1',b))].slice(0,4).map(x=>x.toString(16).padStart(2,'0')).join('');
const g=c.getContext('2d');g.font='18px Arial';g.fillStyle='#f60';g.fillRect(100,5,60,30);g.fillStyle='#069';g.fillText('Aphelion \u263a test',4,30);const d=g.getImageData(0,0,220,60).data,flat=g.getImageData(110,8,20,3).data;
let gl='-';try{const w=document.createElement('canvas').getContext('webgl'),e=w.getExtension('WEBGL_debug_renderer_info');gl=e?w.getParameter(e.UNMASKED_RENDERER_WEBGL):w.getParameter(w.RENDERER)}catch(e){}
let au='-';try{const o=new OfflineAudioContext(1,5000,44100),s=o.createOscillator(),k=o.createDynamicsCompressor();s.connect(k);k.connect(o.destination);s.start();const r=await o.startRendering();au=await h(r.getChannelData(0).slice().buffer)}catch(e){au=String(e)}
document.title=JSON.stringify({canvas:await h(d),url:await h(new TextEncoder().encode(c.toDataURL())),flat:flat[0]+','+flat[1]+','+flat[2]+','+flat[40],audio:au,gl,cores:navigator.hardwareConcurrency,memory:navigator.deviceMemory,screen:[screen.width,screen.height,screen.availHeight,screenX,screenY],native:HTMLCanvasElement.prototype.toDataURL.toString().includes('native code'),gpc:navigator.globalPrivacyControl})})()</script>"""
P['/s.css']="body{font:16px/1.5 system-ui;margin:20px;background:#101418;color:#ddd}h1{color:tomato;margin:0 0 12px}.card{border-radius:12px;padding:10px}.card p{color:#9ab}#top{letter-spacing:-.02em}"
P['/a.js']="""console.log('hello','world',{a:1,b:[1,2,3],c:{d:'deep'}},[1,2,3]);console.warn('careful',document.body);console.error(new Error('made up'));for(let i=0;i<4;i++)console.log('again');console.table([{name:'Kick',bpm:140},{name:'Snare',bpm:150}]);console.log('%cStyled %s','color:red','text');
function boom(){null.x}setTimeout(()=>boom(),50);Promise.reject(new Error('nobody caught me'));
fetch('/data.json',{headers:{'x-test':'1'}}).then(r=>r.json()).then(d=>console.info('got',d));fetch('/post',{method:'POST',body:JSON.stringify({q:1})});fetch('/missing');const x=new XMLHttpRequest;x.open('GET','/data.json?x=1');x.send();
localStorage.setItem('theme','dark');localStorage.setItem('user',JSON.stringify({id:7,name:'x'}));sessionStorage.setItem('s','1');document.cookie='plain=yes';const r=indexedDB.open('songs',1);r.onupgradeneeded=()=>{const s=r.result.createObjectStore('tracks');s.put({title:'One',len:120},1);s.put({title:'Two',len:90},2)};
window.answer=42;"""
P['/data.json']='{"tracks":[{"title":"One","bpm":140},{"title":"Two","bpm":128}],"ok":true}'
P['/post']='{"saved":true}'
P['/loud']="""<title>Test tone</title><h1>tone</h1><button id=n style='position:absolute;left:60px;top:200px;width:200px;height:40px'>Notify</button><script>
const sr=8000,n=sr*30,b=new DataView(new ArrayBuffer(44+n*2));const w=(o,s)=>[...s].forEach((c,i)=>b.setUint8(o+i,c.charCodeAt(0)));w(0,'RIFF');b.setUint32(4,36+n*2,true);w(8,'WAVEfmt ');b.setUint32(16,16,true);b.setUint16(20,1,true);b.setUint16(22,1,true);b.setUint32(24,sr,true);b.setUint32(28,sr*2,true);b.setUint16(32,2,true);b.setUint16(34,16,true);w(36,'data');b.setUint32(40,n*2,true);for(let i=0;i<n;i++)b.setInt16(44+i*2,Math.sin(i/8)*300,true);
const a=new Audio(URL.createObjectURL(new Blob([b],{type:'audio/wav'})));window.a=a;navigator.mediaSession.metadata=new MediaMetadata({title:'Quiet Nights',artist:'Test Artist',artwork:[{src:'/i.png',sizes:'96x96'}]});navigator.mediaSession.setActionHandler('nexttrack',()=>{document.title='next!'});
document.addEventListener('click',()=>{},true);window.go=()=>a.play().then(()=>{document.title='playing'},e=>{document.title='no '+e});
window.log=[];n_=document.getElementById('n');n_.onclick=async()=>{const p=await Notification.requestPermission();log.push(p);const x=new Notification('Hello from the page',{body:'It works'});x.onshow=()=>log.push('shown');x.onclick=()=>log.push('clicked')}</script>"""

import zlib,struct
def png():
    raw=b''.join(b'\0'+bytes(v for x in range(96) for v in (40+x*2,90+y,220)) for y in range(96)); c=lambda t,d:struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d))
    return b'\x89PNG\r\n\x1a\n'+c(b'IHDR',struct.pack('>IIBBBBB',96,96,8,2,0,0,0))+c(b'IDAT',zlib.compress(raw))+c(b'IEND',b'')
P['/paper']="<!doctype html><title>Paper</title><button id=b onclick='print()'>Print</button>"
class H(http.server.BaseHTTPRequestHandler):
    def out(s):
        # Shows nothing without a name and a password, like a router.
        if s.path=='/locked' and s.headers.get('Authorization')!='Basic YWRhOmxvdmVsYWNl':
            s.send_response(401);s.send_header('WWW-Authenticate','Basic realm="Router"');s.send_header('Content-Length','0');s.end_headers();return
        if s.path=='/file.zip':
            s.send_response(200);s.send_header('Content-Disposition','attachment; filename=aphelion-test-file.zip');s.send_header('Content-Type','application/zip');s.end_headers();s.wfile.write(b'hello');return
        # A store with one extension in it: version 1.0 to add, 1.1 as its update. Anything else it has never heard of.
        if s.path.startswith('/service/update2/crx'):
            e=os.path.join(os.path.dirname(os.path.abspath(__file__)),'ext');n=open(os.path.join(e,'hello.id')).read().strip()
            if 'updatecheck' in s.path:d=f'<?xml version="1.0"?><gupdate><app appid="{n}" status="ok"><updatecheck codebase="http://{s.headers["Host"]}/service/update2/crx?two=1&amp;x={n}" size="1" status="ok" version="1.1"/></app></gupdate>'.encode()
            else:d=open(os.path.join(e,'hello2.crx' if 'two=1' in s.path else 'hello.crx'),'rb').read() if n in s.path else b''
            s.send_response(200 if d else 404);s.send_header('Content-Length',str(len(d)));s.end_headers();s.wfile.write(d);return
        # What the browser says about itself, to the server and to the page. /was gives back what the visit before it said. test/win/who.txt
        if s.path=='/seesworker':
            d=(SEES+'postMessage(all())').encode();s.send_response(200);s.send_header('Content-Type','text/javascript');s.send_header('Content-Length',str(len(d)));s.end_headers();s.wfile.write(d);return
        if s.path=='/sees':
            d=P['/sees'].replace('HEAD}',json.dumps(s.headers.get('Accept-Language',''))+'}').encode();s.send_response(200);s.send_header('Content-Type','text/html; charset=utf-8');s.send_header('Cache-Control','no-store');s.send_header('Content-Length',str(len(d)));s.end_headers();s.wfile.write(d);return
        if s.path=='/who':
            h={k.lower():v for k,v in s.headers.items() if k.lower() in('user-agent','sec-ch-ua','sec-ch-ua-mobile','sec-ch-ua-platform')}
            d=("<!doctype html><title>Who</title><pre id=p></pre><script>const H="+json.dumps(h)+WHO).encode();s.send_response(200);s.send_header('Content-Type','text/html; charset=utf-8');s.send_header('Cache-Control','no-store');s.send_header('Content-Length',str(len(d)));s.end_headers();s.wfile.write(d);return
        if s.path.startswith('/was?'):
            global LAST
            d=LAST.encode();LAST=s.path[5:];s.send_response(200);s.send_header('Content-Type','text/plain');s.send_header('Content-Length',str(len(d)));s.end_headers();s.wfile.write(d);return
        if s.path in('/to-door','/to-app'):s.send_response(302);s.send_header('Location','http://login.localhost:8931/door' if s.path=='/to-door' else 'aphtest://sent');s.send_header('Content-Length','0');s.end_headers();return
        # Slow, and can go on where it stopped: for trying progress, stop and resume.
        # What run.ps1 prepared for the update test.
        up=os.environ.get('APHELION_UP')
        if up and s.path.startswith('/up/'):
            d=open(os.path.join(up,os.path.basename(s.path)),'rb').read();s.send_response(200);s.send_header('Content-Type','application/octet-stream');s.send_header('Content-Length',str(len(d)));s.end_headers();s.wfile.write(d);return
        if s.path.startswith('/slow'):
            n=6_000_000;at=int((s.headers.get('Range') or 'bytes=0-').split('=')[1].split('-')[0]);s.send_response(206 if at else 200)
            for k,v in {'Content-Type':'application/octet-stream','Content-Disposition':'attachment; filename=Quiet Nights (stems).zip','Accept-Ranges':'bytes','ETag':'"q1"','Last-Modified':'Tue, 01 Dec 2026 10:00:00 GMT','Content-Length':str(n-at),**({'Content-Range':f'bytes {at}-{n-1}/{n}'} if at else {})}.items():s.send_header(k,v)
            s.end_headers()
            try:
                while at<n:s.wfile.write(b'q'*60000);at+=60000;time.sleep(.04)
            except OSError:pass
            return
        # Video, in the pieces a player asks for.
        if s.path in('/v.mp4','/tv.mp4'):
            d=open(os.path.join(os.path.dirname(os.path.abspath(__file__)),s.path[1:]),'rb').read();r=s.headers.get('Range');a,b=(r.split('=')[1].split('-') if r else ('0',''));a=int(a or 0);b=min(int(b or len(d)-1),len(d)-1)
            s.send_response(206 if r else 200);s.send_header('Content-Type','video/mp4');s.send_header('Accept-Ranges','bytes');s.send_header('Content-Length',str(b-a+1))
            if r:s.send_header('Content-Range',f'bytes {a}-{b}/{len(d)}')
            s.end_headers()
            try:s.wfile.write(d[a:b+1])
            except OSError:pass
            return
        b=png() if s.path=='/i.png' else P.get(s.path.split('?')[0],'').encode();s.send_response(200 if b else 404);s.send_header('Content-Type',{'js':'text/javascript','css':'text/css','json':'application/json','png':'image/png'}.get(s.path.split('?')[0].split('.')[-1],'text/html; charset=utf-8'));s.send_header('Set-Cookie','secret=s3; HttpOnly');s.send_header('Content-Length',str(len(b)));s.end_headers();s.wfile.write(b)
    do_GET=out
    def do_POST(s):
        b=s.rfile.read(int(s.headers['Content-Length']))
        if s.path=='/order':ORDERS.append(b);P['/orders']=f'<!doctype html><title>{len(ORDERS)} in all</title>';b=f'<!doctype html><title>Order {len(ORDERS)}</title><p>Thank you'.encode();s.send_response(200);s.send_header('Content-Type','text/html');s.send_header('Content-Length',str(len(b)));s.end_headers();return s.wfile.write(b)
        if s.path not in('/sent','/crash','/heard'):return s.out()
        # Says what it got, so a form that arrives empty shows.
        b=b'sent: '+b;s.send_response(200);s.send_header('Content-Type','text/plain');s.send_header('Content-Length',str(len(b)));s.end_headers();s.wfile.write(b)
    def log_message(s,*a):pass
# The same pages with a certificate it made for itself, as a router or a server at home has. Only where there is openssl.
P['/locked']="<!doctype html><title>Router</title><h1>Your router</h1>"
def own():
    import ssl,subprocess,tempfile,threading
    d=tempfile.mkdtemp();k,c=os.path.join(d,'k.pem'),os.path.join(d,'c.pem')
    try:subprocess.run(['openssl','req','-x509','-newkey','rsa:2048','-nodes','-days','30','-subj','/CN=router','-addext','subjectAltName=IP:127.0.0.1','-keyout',k,'-out',c],check=True,capture_output=True)
    except Exception as e:return print('no openssl here:',e,flush=True)
    t=ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER);t.load_cert_chain(c,k);h=http.server.ThreadingHTTPServer(('127.0.0.1',8934),H);h.socket=t.wrap_socket(h.socket,server_side=True)
    threading.Thread(target=h.serve_forever,daemon=True).start()
if len(sys.argv)<2:own()
http.server.ThreadingHTTPServer(('127.0.0.1',int(sys.argv[1]) if len(sys.argv)>1 else 8931),H).serve_forever()
