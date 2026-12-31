// The two places your tabs can be, as small windows in which somebody is at work: goes from tab to tab, opens one and closes it again.
// For the introduction and Settings. Both do the same at the same time, so you see what is different.
//   looksOf(side,change,seen)   side: which one it is now. change(side): you chose one. seen(): whether anybody looks at it
function looksOf(side,change,seen){const box=document.createElement('div'),calm=matchMedia('(prefers-reduced-motion:reduce)').matches,HUES=['#5e9bff','#f2a65a','#a98bff','#4fd6a5'],all=[];box.className='looks';box.setAttribute('role','radiogroup');box.setAttribute('aria-label','Where your tabs are');
const lit=()=>{for(const b of box.children)b.setAttribute('aria-checked',(b.key==='side')===side)};
for(const[key,name,how]of[['top','At the top','above'],['side','In a sidebar','aside']]){const b=document.createElement('button'),m=document.createElement('div'),put=(c,to=m,hue)=>{const i=document.createElement('i');i.className=c;if(hue)i.style.setProperty('--c',hue);to.append(i);return i};b.type='button';b.className='look';b.setAttribute('role','radio');b.key=key;m.className='mini '+how;m.setAttribute('aria-hidden','true');
const here=put('s here'),tabs=HUES.map(c=>put('s t',m,c)),plus=put('s plus');put('bar');const leaf=put('leaf'),pages=HUES.map(c=>{const i=put('',leaf,c);for(const w of[100,82,94,58]){const u=document.createElement('u');u.style.width=w+'%';i.append(u)}return i}),hand=put('hand');hand.innerHTML='<svg viewBox="0 0 16 16"><path d="M3 1.6 13.2 8.300 8.500 9.100 6 13.400z" fill="#fff" stroke="#000" stroke-opacity=".55" stroke-width="1" stroke-linejoin="round"/></svg>';
all.push({
/// Which tabs there are, and which one is in front.
lay(order,on){tabs.forEach((t,i)=>{const n=order.indexOf(i);t.classList.toggle('gone',n<0);if(n>=0)t.style.setProperty('--n',n)});here.style.setProperty('--n',order.indexOf(on));plus.style.setProperty('--n',order.length);plus.classList.toggle('gone',order.length>3);pages.forEach((x,i)=>x.classList.toggle('on',i===on))},
/// The mouse goes to a place in the row: where in that place, from 0 to 1.
to(n,part=.5){hand.style.transform=how==='above'?`translate(${4+23.5*(n+part*.96)}%,${10.5}%)`:`translate(${3+27*part}%,${31+13.5*n+5.5}%)`},press(){hand.firstChild.classList.remove('press');void hand.offsetWidth;hand.firstChild.classList.add('press')}});
const s=document.createElement('span');s.innerHTML='{{icon:check 16}}';s.prepend(name);b.append(m,s);b.onclick=()=>{if((key==='side')!==side){side=key==='side';change(side)}lit()};box.append(b)}lit();
let order=[0,1,2],on=1,k=0;const lay=()=>{for(const m of all)m.lay(order,on)};lay();for(const m of all)m.to(1);
const go=(n,part,then)=>{for(const m of all)m.to(n,part);setTimeout(()=>{for(const m of all)m.press();then();lay()},430)},ACTS=[()=>go(3,.12,()=>{order=[0,1,2,3];on=3}),()=>go(0,.5,()=>{on=0}),()=>go(3,.86,()=>{order=[0,1,2]}),()=>go(2,.5,()=>{on=2}),()=>go(1,.5,()=>{on=1})];
if(!calm)setInterval(()=>{if(!document.hidden&&seen())ACTS[k++%ACTS.length]()},1300);return box}
