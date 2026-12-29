// Where you were on a page, for when its tab sleeps and loads it again. The engine only remembers how far the page was scrolled, and gives up
// when it isn't long enough yet: many sites put their text in later. A part that scrolls by itself, and a video you stopped, it forgets.
const inner=y=>{for(let e=document.elementFromPoint(innerWidth/2,innerHeight/2);e&&e!==document.body&&e!==document.documentElement;e=e.parentElement||e.getRootNode().host)if(e.scrollHeight>e.clientHeight+40&&/auto|scroll|overlay/.test(getComputedStyle(e).overflowY)&&(y===undefined?e.scrollTop>0:e.scrollHeight-e.clientHeight>=y-2))return e};
const films=()=>[...document.querySelectorAll('video,audio')].filter(m=>m.duration>8&&m.duration<1e6&&!m.loop),size=m=>{const b=m.getBoundingClientRect();return b.width*b.height};
// What the site keeps only as long as this tab is open: some keep you signed in with that. Nothing when there is none, false when it is too much to carry.
const store=()=>{let n=0;const l=[];try{for(let i=0;i<sessionStorage.length;i++){const k=sessionStorage.key(i),v=sessionStorage.getItem(k);n+=k.length+v.length;l.push([k,v])}}catch{return null}return n>3e6?false:l.length?[location.origin,l]:null};
globalThis.__place=()=>{const s=store();if(s===false)return false;const m=films().filter(m=>m.currentTime>2&&!m.ended).sort((a,b)=>size(b)-size(a))[0];return{s,y:Math.round(scrollY),i:Math.round(inner()?.scrollTop||0),t:m?m.currentTime:0,d:m?m.duration:0}};
// Until it holds, or you do something yourself: then you decide.
globalThis.__back=p=>{let yours=false,since=0,tries=0,found=0,seeks=0,film=!p.t,done=!p.i;const began=Date.now(),mine=e=>{if(e.isTrusted)yours=true},ON=['wheel','keydown','pointerdown','touchstart'];for(const e of ON)addEventListener(e,mine,{capture:true,passive:true});
const step=()=>{const late=Date.now()-began;if(document.readyState==='complete')since||=Date.now();
if(!yours){if(p.y>4&&scrollY<5&&tries<4&&document.documentElement.scrollHeight-innerHeight>=p.y-2){tries++;scrollTo({top:p.y,behavior:'instant'})}
if(!done){const e=inner(p.i);if(e){done=true;if(e.scrollTop<5)e.scrollTop=p.i}}
// It was stopped, so a page that starts it by itself is stopped as well. A moment later it can only be you: the player and the keys for music don't reach the page. Another one, an advertisement before it, isn't touched.
const m=p.t?films().find(m=>Math.abs(m.duration-p.d)<1.5):null;if(m){if(!film){film=true;found=Date.now()}
// Players set the beginning themselves while they get ready, some of them more than once.
if(m.currentTime<p.t-1&&seeks<12&&Date.now()-found<10000){seeks++;m.currentTime=p.t}if(!m.paused&&Date.now()-found<3000)m.pause()}}
if(yours||late>25000||since&&Date.now()-since>4000&&film&&(!p.t||Date.now()-found>10000)&&done&&(scrollY>4||p.y<5)){for(const e of ON)removeEventListener(e,mine,true);return}setTimeout(step,150)};step()};
