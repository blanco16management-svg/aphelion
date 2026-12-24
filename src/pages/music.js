// Moves with the music. Aphelion listens to its own pages, works out what they sound like, and tells it here thirty times a
// second: beat([level, six bars from low to high, hits, how hard, beats a minute, seconds to the next beat, how sure, key, minor,
// how clear, louder or softer than the rest of the song, the melody, how clear it is, parts of the song, how the last one began, notes,
// and the last eight notes with how strong each was]). In between, this keeps time by itself. music.note and music.turn are told of every
// note and every new part as it begins.
const music=(()=>{let at=0,hits=-1,phase=0,period=.5,sure=0,aim=[0,0,0,0,0,0],loud=0,key=0,minor=0,clear=0,part=0,last=0,hue=null,struck=0,parts=0;
const m={on:false,level:0,bars:[0,0,0,0,0,0],low:0,mid:0,high:0,pulse:0,lift:0,bpm:0,count:0,waves:[],voice:60,sings:0,note:null,turn:null,radius:new Float32Array(4),force:new Float32Array(4),tint:[1,1,1],color:null,
beat(p){const now=performance.now(),first=now-at>600;at=now;loud=p[0];aim=p.slice(1,7);m.bpm=p[9];sure=p[11];key=p[12];minor=p[13];clear=p[14];part=p[15];
if(p[9]>0){period=60/p[9];let off=1-p[10]/period-phase;off-=Math.round(off);phase+=first||Math.abs(off)>.25?off:off*.16}
if(hits>=0&&p[7]!==hits&&!first){m.pulse=Math.max(m.pulse,p[8]*.8);if(!steady())send_(p[8])}hits=p[7];
m.voice=p[16];m.sings=p[17];if(!first){for(let i=Math.min(8,p[20]-struck)-1;i>=0;i--)m.note?.(p[21+i*2],p[22+i*2]);if(p[18]!==parts)m.turn?.(p[19])}struck=p[20];parts=p[18]},
// One picture further. Everything that jumps in the music arrives quickly here and leaves slowly.
step(t){const dt=Math.min(.1,(t-last)/1000||.016);last=t;const live=performance.now()-at<450;if(!live){loud=0;aim=[0,0,0,0,0,0];part=0;clear=0;m.sings=0}
const ease=(a,b,up,down)=>a+(b-a)*(1-Math.exp(-dt*(b>a?up:down)));m.level=ease(m.level,loud,14,3);for(let i=0;i<6;i++)m.bars[i]=ease(m.bars[i],aim[i],34,11);
const b=m.bars;m.low=ease(m.low,b[0]*.65+b[1]*.35,26,7);m.mid=ease(m.mid,(b[2]+b[3])/2,16,5);m.high=ease(m.high,b[4]*.4+b[5]*.6,30,8);m.lift=ease(m.lift,part,.8,.8);m.pulse*=Math.exp(-dt*5.5);
if(live&&steady()){phase+=dt/period;if(phase>=1){phase-=Math.floor(phase);m.count++;const s=(.42+.58*m.low)*Math.min(1,.4+sure)*Math.min(1,m.level*1.6)*(m.count%4?.86:1.15);m.pulse=Math.max(m.pulse,s);send_(s)}}
// A wave needs three beats from the middle to the edge, so a faster song has faster waves, always equally far apart.
for(const w of m.waves)w.r+=dt*128/(Math.min(.9,Math.max(.33,period))*3);m.waves=m.waves.filter(w=>w.r<128);m.radius.fill(-99);m.force.fill(0);m.waves.forEach((w,i)=>{const k=w.r/128;m.radius[i]=w.r;m.force[i]=w.f*Math.min(1,w.r/7)*(1-k)**.55});
const to=live?color():[1,1,1],q=1-Math.exp(-dt*1.1);m.tint=m.tint.map((v,i)=>v+(to[i]-v)*q);m.on=live||m.level>.01||m.pulse>.01||m.waves.length>0||m.tint.some(v=>Math.abs(v-1)>.004);return m},
// The strongest color of the cover, for the wave and a trace of it in everything else.
cover(url,then){hue=null;m.color=null;if(!url)return then?.();const i=new Image();i.onload=()=>{const c=document.createElement('canvas'),n=16;c.width=c.height=n;const x=c.getContext('2d',{willReadFrequently:true});let d;try{x.drawImage(i,0,0,n,n);d=x.getImageData(0,0,n,n).data}catch{return then?.()}
const bins=new Float32Array(24),sum=Array.from(bins,()=>[0,0,0]);for(let j=0;j<d.length;j+=4){const[r,g,b]=[d[j],d[j+1],d[j+2]],hi=Math.max(r,g,b),lo=Math.min(r,g,b),s=hi?(hi-lo)/hi:0,w=s*s*hi/255;if(hi<40||s<.18)continue;const k=Math.floor(angle(r,g,b)*24)%24;bins[k]+=w;sum[k][0]+=r*w;sum[k][1]+=g*w;sum[k][2]+=b*w}
let best=-1,most=.8;bins.forEach((v,k)=>{const near=v+.6*(bins[(k+1)%24]+bins[(k+23)%24]);if(near>most&&v>0){most=near;best=k}});if(best>=0){const c=sum[best].map(v=>v/bins[best]);hue=angle(...c);m.color=`hsl(${Math.round(hue*360)} 78% 72%)`}then?.()};i.onerror=()=>then?.();i.src=url}};
const steady=()=>m.bpm>0&&sure>.22,send_=f=>{if(f<.08)return;m.waves.unshift({r:0,f:Math.min(1.2,f)});m.waves.length=Math.min(4,m.waves.length)};
const angle=(r,g,b)=>{const h=Math.max(r,g,b),l=Math.min(r,g,b),d=h-l;if(!d)return 0;return((h===r?(g-b)/d:h===g?2+(b-r)/d:4+(r-g)/d)/6+1)%1};
// Keys that sound close lie next to each other on the circle of fifths, and so do their colors. Minor is cooler and deeper.
function color(){const k=(key*7%12)/12,n=clear>0;let h=hue??(n?.58+k:.6),s=hue==null?.30*Math.min(1,clear*1.4):.46;if(n&&hue!=null)h+=(k-.5)*.14*clear;if(n&&minor){s*=1.12;const d=.62-h-Math.round(.62-h);h+=d*.16}
const c=[0,1/3,2/3].map(o=>{const a=Math.abs(((h-o)%1+1.5)%1-.5)*6;return 1-s+s*Math.min(1,Math.max(0,2-a))}),g=.3*c[0]+.55*c[1]+.15*c[2];return c.map(v=>v/g)}
return m})();
window.beat=p=>music.beat(p);
// The six bars beside the song. Low sounds in the middle. Without anything to go by they only breathe.
function wave(c,m,t,playing){const k=Math.min(3,devicePixelRatio||1),W=30,H=26;if(c.width!==W*k){c.width=W*k;c.height=H*k}const x=c.getContext('2d');x.setTransform(k,0,0,k,0,0);x.clearRect(0,0,W,H);x.fillStyle=m.color||'#f7f8f8';
[4,2,0,1,3,5].forEach((n,i)=>{const v=m.on?m.bars[n]:playing?.2+.1*Math.sin(t/520+i*1.1):0,h=Math.max(3,v*H);x.beginPath();x.roundRect(i*5.4,(H-h)/2,3,h,1.5);x.fill()})}
