// The numbers of the clock: each is one thick line with round ends. How wide it is and the way the line goes, in thousandths
// of the size of the clock, up from the line they stand on.
const NIB=134,NUMBERS=[
[578,'M289-668C425-668 480-545 480-363S425-59 289-59 98-182 98-363 153-668 289-668Z'],
[404,'M104-540 258-661V-66'],
[562,'M104-512C112-606 184-668 280-668 382-668 456-603 456-510 456-444 424-398 366-338L108-66H466'],
[566,'M102-560C130-628 192-668 274-668 372-668 440-610 440-526 440-440 374-384 276-384H232 276C392-384 468-320 468-224 468-126 390-59 278-59 180-59 112-104 92-182'],
[592,'M382-66V-661L90-212H506'],
[564,'M446-661H158L128-364C166-406 220-430 284-430 394-430 468-354 468-246 468-136 390-59 276-59 184-59 116-104 94-178'],
[576,'M440-578C412-636 364-668 298-668 164-668 98-552 98-346V-239M288-419C393-419 478-338 478-239S393-59 288-59 98-140 98-239 183-419 288-419Z'],
[528,'M94-661H444L204-66'],
[572,'M286-384C190-384 128-444 128-526S190-668 286-668 444-608 444-526 382-384 286-384C176-384 98-318 98-222S176-59 286-59 474-126 474-222 396-384 286-384Z'],
[576,'M136-149C164-91 212-59 278-59 412-59 478-175 478-381V-488M288-668C393-668 478-587 478-488S393-308 288-308 98-389 98-488 183-668 288-668Z']],
COLON=[262,'M131-514V-514.1M131-214V-214.1'];
// Every number is a wheel that rolls on to the next one. It has some weight: it goes a hair too far and settles.
// They go one after the other, and the dots give way a little. `still`: they are simply there. `done`: all of them stand.
function wheels(box,still,done){let all=[],shown='',raf=0,then=0;const CLOSE=14,HIGH=1160,LINE=944,
line=([w,d],y,nib)=>`<path transform="translate(${300-w/2} ${y+LINE})" stroke-width="${nib}" d="${d}"/>`,
make=(c,i)=>{const s=document.createElement('span'),n=c===':'?1:11;s.innerHTML=`<svg viewBox="0 0 600 ${n*HIGH}" style="height:${n*1.16}em" aria-hidden="true">${n>1?Array.from({length:n},(_,k)=>line(NUMBERS[k%10],k*HIGH,NIB)).join(''):line(COLON,0,160)}</svg>`;
const w={s,to:n>1?+c+10:-1,v:0,wait:i*.05,firm:.8};w.at=still()?w.to:w.to-3;s.shape=n>1?NUMBERS[+c]:COLON;s.nib=n>1?NIB:160;if(n===1)s.style.width=(COLON[0]-CLOSE)/1000+'em';box.append(s);return w},
put=w=>{const p=(w.at%10+10)%10,k=Math.floor(p),f=p-k;w.s.firstChild.style.transform=`translateY(${(-p*1.16).toFixed(4)}em)`;w.s.style.width=((NUMBERS[k][0]*(1-f)+NUMBERS[(k+1)%10][0]*f-CLOSE)/1000).toFixed(4)+'em'},
go=t=>{const dt=Math.min(.05,Math.max(.001,(t-then)/1000));then=t;let moving=false;for(const w of all)if(w.to>=0&&w.at!==w.to){moving=true;if(w.wait>0){w.wait-=dt;continue}
const k=9.5,z=w.firm,o=k*Math.sqrt(1-z*z),e=Math.exp(-z*k*dt),c=Math.cos(o*dt),s=Math.sin(o*dt),d=w.at-w.to,b=(w.v+z*k*d)/o;w.at=w.to+e*(d*c+b*s);w.v=e*((b*o-z*k*d)*c-(d*o+z*k*b)*s);
if(Math.abs(w.at-w.to)<.0015&&Math.abs(w.v)<.02){w.at=w.to;w.v=0}put(w)}raf=moving?requestAnimationFrame(go):0;if(!moving)done()};
return text=>{if(text===shown)return;const first=text.length!==shown.length;if(first){box.replaceChildren();all=[...text].map(make)}else{let n=0;for(let i=text.length-1;i>=0;i--){const w=all[i],c=text[i];if(c===shown[i])continue;const by=(+c-+shown[i]+10)%10;w.s.shape=NUMBERS[+c];w.to+=by;w.wait=.07*n++;w.firm=Math.min(.86,.62+.05*by);if(still())w.at=w.to}
if(!still())for(const w of all)if(w.to<0)w.s.firstChild.animate([{transform:'none'},{transform:'scaleY(.8)',offset:.3},{transform:'none'}],{duration:760,easing:'cubic-bezier(.3,.1,.2,1)'})}
shown=text;for(const w of all)if(w.to>=0)put(w);if(!raf){then=performance.now();raf=requestAnimationFrame(go)}}}

// The same clock made of stardust, for in front of the galaxy: with every minute the dust of the old number flows over into the new one.
// `D` comes from words.js, `mid` is the light they lie in, `burst` throws them out of it the first time.
function grains(box,D,mid,burst){let all=[],shown='',light=1;const NS='http://www.w3.org/2000/svg',
make=()=>{const s=document.createElement('span'),i=document.createElement('i'),v=document.createElementNS(NS,'svg'),p=document.createElementNS(NS,'path');s.className='num';v.setAttribute('viewBox','0 0 600 1160');v.append(p);i.append(v);s.append(i);box.append(s);return{s,i,p,c:''}},
put=(w,c)=>{const dots=c===':',[wide,d]=dots?COLON:NUMBERS[+c],nib=dots?160:NIB,far=300-wide/2;w.c=c;w.s.style.width=(wide-14)/1000+'em';w.p.setAttribute('transform',`translate(${far} 944)`);w.p.setAttribute('stroke-width',nib);w.p.setAttribute('d',d);w.i.dataset.line=[nib,far,d].join('|')};
return{say(text){if(text===shown)return;const all_=text.length!==shown.length;shown=text;if(all_){for(const w of all)D.drop(w.i);box.replaceChildren();all=[...text].map(c=>{const w=make();put(w,c);return w});for(const w of all)D.show(w.i,true,burst,mid,0,light,burst?0:innerHeight*.09);burst=null}
else[...text].forEach((c,i)=>{if(all[i].c!==c){put(all[i],c);D.turn(all[i].i)}})},
fit(){for(const w of all)D.forget(w.i);D.look()},flow(){for(const w of all)D.turn(w.i)},look(){D.look()},dim(v){light=v;for(const w of all)D.dim(w.i,v)},end(){for(const w of all)D.drop(w.i);box.replaceChildren();all=[];shown=''}}}
