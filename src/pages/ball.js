// The ball of dots. ball(canvas, {size, dots, f}) starts one and gives back:
//   .to(f)    how far the dots have gathered, 0 (apart) to 1 (a whole ball); it gets there smoothly
//   .gather(f) brings them together one after another, over about 3 seconds. Without f they wait nearly whole until .to(1)
//   .stop()   ends it
// It stands still when the system asks for less movement, and costs nothing while it can't be seen.
function ball(canvas,{size=360,dots=0,f=0}={}){const x=canvas.getContext('2d'),R=size*104/360,k=Math.min(devicePixelRatio||1,2),calm=matchMedia('(prefers-reduced-motion:reduce)').matches,N=dots||Math.round(Math.min(460,Math.max(60,460*(R/104)**1.4))),smooth=v=>v*v*(3-2*v);
canvas.width=canvas.height=Math.round(size*k);canvas.style.width=canvas.style.height=size+'px';
// Evenly spread by the golden angle. The random part is the same every time, so a ball never changes shape.
let seed=7;const rnd=()=>(seed=seed*16807%2147483647)/2147483647,P=Array.from({length:N},(_,i)=>{const y=1-2*(i+.5)/N,r=Math.sqrt(1-y*y),a=i*2.399963;return{x:r*Math.cos(a),y,z:r*Math.sin(a),late:rnd(),own:rnd()*6.283,f}});
let goal=f,since=0,hold=1,turn=0,t=0,last=0,raf=0,dead=false,seen=true;
const aim=p=>since?hold*Math.min(1,Math.max(0,((performance.now()-since)/2900-p.late*.45)/.55)):goal;
function draw(){x.setTransform(k,0,0,k,0,0);x.clearRect(0,0,size,size);x.fillStyle='#fff';const c=Math.cos(turn),s=Math.sin(turn),dot=Math.max(.45,Math.sqrt(R/104));
for(const p of P){const e=smooth(p.f),m=1+(1-e)*(.12+p.late*.62)+(1-e)*.05*Math.sin(t+p.own),a=.2+e*.62,X=p.x*c+p.z*s,Z=p.z*c-p.x*s,Y=p.y*.94-Z*.34,z=p.y*.34+Z*.94,d=(z+1.7)/2.7;x.globalAlpha=Math.min(1,a*(.18+d*d*1.05));x.beginPath();x.arc(size/2+X*m*R,size/2+Y*m*R,(1+d*1.5)*dot,0,6.2832);x.fill()}}
function step(now){raf=0;if(dead||document.hidden||!seen)return;const dt=Math.min(.1,(now-last)/1000);last=now;t+=dt;turn+=dt*(.12+(since?.5:0));const near=1-.92**(dt*60);for(const p of P)p.f+=(aim(p)-p.f)*near;draw();raf=requestAnimationFrame(step)}
function go(){if(dead)return;if(calm){for(const p of P)p.f=since?hold:goal;return draw()}if(!raf){last=performance.now();raf=requestAnimationFrame(step)}}
const eye=new IntersectionObserver(l=>{seen=l[l.length-1].isIntersecting;if(seen)go()});eye.observe(canvas);document.addEventListener('visibilitychange',go);draw();go();
return{to(v){since=0;goal=Math.min(1,Math.max(0,v));go()},gather(v=.74){hold=v;if(!since)since=performance.now();go()},stop(){dead=true;cancelAnimationFrame(raf);eye.disconnect();document.removeEventListener('visibilitychange',go)}}}
