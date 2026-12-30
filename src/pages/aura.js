// The light of the introduction, in the colors of Aphelion's own galaxy. It gathers in the dark, keeps changing its shape and opens until it
// fills the window. Then it stays with you: with every step it moves on across the sky like a sun, from a blue morning over violet to rose.
// At the end you fly through it. It opens in the middle, its edges rush past you, and a glow of it stays behind the galaxy.
//   const A=aura(canvas)   gives nothing back when it can't be drawn
//   A.to({open,x,y,show,gate,left},seconds,then)   open: 0 is a small light, 1 fills everything. x and y: where its middle is, in points. show: how clear
//   gate: how far it has opened for you, up to 1, around A.heart=[x,y]. left: how much of its glow stays
//   A.at   where it is now. A.stop()   for good
//   A.mood(name,now)   one of SKY. It is on its way at once and can change its mind at any time. now: without a way there
//   A.touch(x,y,p)   the light answers there. A.lean(x,y)   follows the mouse a little. A.pace=1   how fast it drifts
//   A.sleep(), A.wake()   nothing is drawn while nobody sees it. A.slow: this computer can't draw it as finely as others
// Each: what is around it, the light itself, its bright side, its dark side, its rim, and the three rings of the sun. Then where the sun stands,
// how far it wanders from there, and how much quieter it is behind the words.
const SKY=(()=>{// Gold only where it is bright: a dim gold is brown.
const GOLD=[[.56,.18,.80],[1,.34,.56],[1,.72,.44]],DAWN=[[.48,.16,.80],[1,.34,.66],[1,.60,.62]],DUSK=[[.78,.15,.68],[1,.32,.62],[1,.54,.66]];return{
hello:[[.020,.034,.17],[.065,.17,.76],[.25,.50,1],[.010,.017,.095],[.13,.32,.98],...GOLD,[-.40,.66],1,0],
look:[[.021,.033,.18],[.075,.17,.79],[.27,.51,1],[.011,.018,.105],[.13,.33,.98],...DAWN,[-.98,.56],.14,1],
import:[[.034,.028,.19],[.15,.15,.81],[.36,.42,1],[.017,.014,.112],[.26,.27,.98],...DAWN,[-.62,.70],.13,1],
pass:[[.047,.026,.20],[.24,.14,.80],[.47,.39,1],[.023,.013,.118],[.38,.24,.96],...DAWN,[-.22,.76],.12,1],
favorites:[[.064,.024,.20],[.38,.12,.77],[.62,.36,1],[.032,.012,.118],[.54,.21,.92],...DAWN,[.22,.76],.12,1],
phone:[[.082,.021,.185],[.54,.115,.65],[.80,.34,.89],[.042,.010,.108],[.70,.19,.78],...DUSK,[.58,.68],.12,1],
hs:[[.088,.020,.165],[.60,.105,.50],[.92,.32,.68],[.046,.010,.098],[.80,.18,.60],...DUSK,[.92,.56],.13,1.05],
gilt:[[.105,.052,.030],[.62,.35,.10],[.96,.66,.26],[.060,.030,.018],[.82,.50,.16],[.92,.50,.18],[1,.70,.28],[1,.88,.56],[.30,.66],.2,1.1],
fly:[[.060,.018,.165],[.42,.11,.72],[.84,.36,.92],[.030,.010,.095],[.62,.18,.84],...GOLD,[.05,.30],.10,0]}})();
const aura=c=>{const g=c.getContext('webgl',{alpha:true,premultipliedAlpha:true,antialias:false,powerPreference:'low-power'});if(!g)return null;
const make=(k,t)=>{const s=g.createShader(k);g.shaderSource(s,t);g.compileShader(s);return s},p=g.createProgram();
// A context that is lost gives no shaders, and no program either.
if(g.isContextLost()||!p)return null;
g.attachShader(p,make(g.VERTEX_SHADER,'attribute vec2 a;void main(){gl_Position=vec4(a,0,1);}'));
g.attachShader(p,make(g.FRAGMENT_SHADER,`precision highp float;uniform vec2 size,mid,sky,heart;uniform float t,open,show,unit,roam,deep,tall,gate,left;uniform vec3 K[8];uniform vec4 hit[3];
// One soft cloud of color.
float cloud(vec2 q,vec2 at,float k){vec2 d=q-at;return exp(-dot(d,d)*k);}
void main(){
  vec2 p=(gl_FragCoord.xy-mid)/unit;float a=atan(p.y,p.x);
  // Its edge is never round and never the same twice.
  float edge=1.+.13*sin(a*2.+t*1.15)+.09*sin(a*3.-t*1.6+1.)+.05*sin(a*5.+t*2.1+2.);
  float r=mix(.17,3.4,open)*edge,d=length(p)/r,body=smoothstep(mix(1.28,1.5,open),mix(.38,.9,open),d);
  // Small, all of its colors lie close together. Large, they drift apart.
  vec2 q=p/mix(.17,.86,smoothstep(0.,.45,open));float s=t*.32;
  // On your way through it, everything in it moves outwards.
  vec2 h=(gl_FragCoord.xy-heart)/unit;q-=h/.86*.62*gate*(2.-gate);
  vec3 c=K[0];
  c=mix(c,K[1],cloud(q,vec2(.55*sin(s*1.1),.42*cos(s*.9)),1.3));
  c=mix(c,K[2],.92*cloud(q,vec2(-.72+.3*sin(s*1.3+1.),-.42+.34*cos(s*1.05)),1.7));
  c=mix(c,K[3],.85*cloud(q,vec2(.8*cos(s*.8+2.),.55*sin(s*1.2)),2.2));
  c=mix(c,K[4],.8*cloud(q,vec2(.74+.2*cos(s),-.6+.25*sin(s*1.4+2.)),2.4));
  // The gold of the middle is always in it, and around it the blue turns to rose. Side by side the two would make gray.
  vec2 sun=sky+roam*vec2(.42*sin(s*1.6+4.),.20*cos(s*1.25+1.));
  c=mix(c,K[5],.78*cloud(q,sun,mix(2.4,2.0,open)));
  c=mix(c,K[6],.76*cloud(q,sun,mix(5.,4.2,open)));
  c=mix(c,K[7],.86*cloud(q,sun,mix(10.,8.5,open)));
  // Behind words it is evening already, so they can be read wherever the sun stands. It gets darker in its own color, never gray.
  vec2 w=q*vec2(1.12,1.75/(.4+.6*tall))-vec2(0.,.10);float quiet=min(1.,deep*(.80+.12*min(1.,(tall-1.)*3.))*exp(-pow(dot(w,w),1.25)*1.15));c=mix(c,K[0]*.80+c*.20,quiet);
  // What you touch lights up, and the light runs out from there.
  for(int i=0;i<3;i++){float o=hit[i].z,l=length(gl_FragCoord.xy-hit[i].xy)/unit;c+=hit[i].w*exp(-o*3.4)*(1.-exp(-o*16.))*exp(-pow(l/(.10+.62*(1.-exp(-o*2.6))),2.)*2.2)*(c*1.1+.045);}
  c+=.10*(1.-open)*smoothstep(.9,.1,d);
  // Darker towards the corners, so the light itself looks brighter.
  vec2 e=(gl_FragCoord.xy/size-.5)*vec2(1.18,1.06);c*=1.-.46*open*smoothstep(.10,.62,dot(e,e));
  float o=body*show,rest=1.;vec3 glow=vec3(0);
  if(gate>0.){
    // The opening: clouds at its edge, brighter where they are thin, and beams between them as long as you are fast.
    float b=atan(h.y,h.x),f=length(h*vec2(.86,1.)),wild=.15*sin(b*3.+t*.9)+.11*sin(b*5.-t*1.3+1.)+.07*sin(b*11.+t*1.7+f*5.)+.05*sin(b*19.-t*2.3-f*8.),fast=4.*gate*(1.-gate),wide=gate*gate*2.7;
    rest=smoothstep(wide-.20-.85*gate,wide+.12+.22*gate,f*(1.+wild)+.10*(1.-gate));
    float beam=pow(.5+.5*sin(b*31.+2.*sin(b*7.+t)-t*1.1),5.)*pow(.5+.5*sin(b*17.-t*.8+3.*sin(b*4.)),3.);
    c+=c*(1.3*beam*fast*smoothstep(.05,.5,f)+.85*fast*rest*(1.-rest)*4.);
  }
  if(left>0.){
    // What stays: violet all around the galaxy, rose close to it, and at the bottom the last of the evening.
    vec2 g=h+vec2(.05*sin(s*.9),.03*cos(s*.7));float low=gl_FragCoord.y/size.y;
    glow=vec3(.135,.055,.42)*.50*exp(-dot(g*vec2(.66,1.15),g*vec2(.66,1.15))*1.05)+vec3(.62,.14,.44)*.13*exp(-dot(g*vec2(.95,1.9),g*vec2(.95,1.9))*3.4)
      +vec3(.06,.11,.62)*.27*cloud(h,vec2(-.62+.06*sin(s),-.42),2.0)+vec3(.46,.07,.52)*.22*cloud(h,vec2(.66,-.50+.05*cos(s*.8)),2.1)+vec3(.16,.05,.42)*.34*exp(-low*low*7.);
    glow*=left*(1.-.62*smoothstep(.12,.62,dot(e,e)));
  }
  c=min(c,1.);
  // As much of what lies behind it gives way as it adds, so the galaxy never gets brighter than white.
  float over=max(glow.r,max(glow.g,glow.b)),in_=1.-o*rest;gl_FragColor=vec4(c*o*rest+glow*in_,o*rest+over*in_);
}`));g.linkProgram(p);if(!g.getProgramParameter(p,g.LINK_STATUS))return null;g.useProgram(p);
g.bindBuffer(g.ARRAY_BUFFER,g.createBuffer());g.bufferData(g.ARRAY_BUFFER,new Float32Array([-1,-1,3,-1,-1,3]),g.STATIC_DRAW);g.bindAttribLocation(p,0,'a');const A0=g.getAttribLocation(p,'a');g.enableVertexAttribArray(A0);g.vertexAttribPointer(A0,2,g.FLOAT,false,0,0);
const U=n=>g.getUniformLocation(p,n),u=Object.fromEntries(['size','mid','t','open','show','unit','sky','roam','deep','tall','gate','left','heart','K','hit'].map(n=>[n,U(n)]));
// Everything a mood says, as one row of numbers, each on a spring that comes to rest without swinging.
const row=m=>{const[...k]=SKY[m];return[...k.slice(0,8).flat(),...k[8],k[9],k[10]]},N=28;let goal=row('hello'),now=[...goal],vel=goal.map(()=>0);let soft=SERENE?9:5.2;
const spring=dt=>{let on=false;const e=Math.exp(-soft*dt);for(let i=0;i<N;i++){const d=now[i]-goal[i],b=vel[i]+soft*d;now[i]=goal[i]+(d+b*dt)*e;vel[i]=(vel[i]-soft*b*dt)*e;if(Math.abs(d)>.0012||Math.abs(vel[i])>.004)on=true}return on};
// It is soft all over, so far fewer points than the screen has are enough.
let k=.5,way=null,stop=false,asleep=false,raf=0,last=0,time=0,seen=performance.now(),long=0,weak=false,mx=0,my=0,lx=0,ly=0,first=true;const hits=[],still=SERENE;
const A={pace:1,at:{open:0,x:innerWidth/2,y:innerHeight/2,show:0,gate:0,left:0},heart:[innerWidth/2,innerHeight/2],
// Its bright side at the moment, for others that shine too.
get ink(){return now.slice(6,9)},get slow(){return k<.4},get weak(){return weak},
// What was still on its way somewhere else goes on to there. A slow computer would otherwise be left in the dark, halfway.
to(to,secs,then){const was={...A.at};if(way)way.then=null;way={was,to:{...A.at,...way?.to,...to},from:performance.now(),secs:Math.max(.001,secs)*1000,then};if(still)way.secs=1;A.wake();return A},
mood(m,at){goal=row(m);if(at){now=[...goal];vel=goal.map(()=>0)}A.wake()},
touch(x,y,p=1){if(still||weak)return;if(hits.length>2)hits.shift();hits.push([x,y,0,p]);A.wake()},
lean(x,y){mx=x;my=y;A.wake()},
wake(){seen=performance.now();asleep=false;if(!raf&&!stop){last=0;raf=requestAnimationFrame(draw)}},sleep(){asleep=true},
stop(){stop=true;cancelAnimationFrame(raf);g.getExtension('WEBGL_lose_context')?.loseContext()}};
const size=()=>{c.width=Math.max(2,Math.round(innerWidth*k));c.height=Math.max(2,Math.round(innerHeight*k));g.viewport(0,0,c.width,c.height)};size();addEventListener('resize',()=>{if(!stop){size();A.wake()}});
const ease=x=>x<.5?4*x*x*x:1-Math.pow(-2*x+2,3)/2;
function draw(at){raf=0;if(stop||asleep&&!way)return;const gap=last?at-last:16;
// It drifts so slowly that thirty pictures a second are enough while nothing else moves.
const calm=!way&&!hits.length&&A.pace<1.6&&!first;if(last&&calm&&moved<1&&gap<30){raf=requestAnimationFrame(draw);return}
last=at;const dt=Math.min(.05,gap/1000);if(way){const x=Math.min(1,(at-way.from)/way.secs),e=ease(Math.max(0,x));for(const n in way.to)A.at[n]=way.was[n]+(way.to[n]-way.was[n])*e;if(x>=1){const f=way.then;way=null;f?.()}}
if(stop)return;if(!still)time+=dt*A.pace;const q=1-Math.exp(-dt*3.2);lx+=(mx-lx)*q;ly+=(my-ly)*q;moved=spring(dt)||Math.abs(mx-lx)+Math.abs(my-ly)>.01?1:0;for(const h of hits)h[2]+=dt;while(hits.length&&hits[0][2]>1.7)hits.shift();
// A computer that is slow for a while gets a coarser one. You can't tell. One long pause, while something else begins, says nothing about it.
long=gap>40&&gap<400?long+1:Math.max(0,long-.34);if(long>10){long=0;if(k>.24){k*=.75;size()}else weak=true}
g.uniform2f(u.size,c.width,c.height);g.uniform2f(u.mid,A.at.x*k,c.height-A.at.y*k);g.uniform1f(u.unit,Math.min(c.width,c.height*1.5)*.62);g.uniform1f(u.t,still?2:time);g.uniform1f(u.open,A.at.open);g.uniform1f(u.show,A.at.show);g.uniform1f(u.gate,A.at.gate);g.uniform1f(u.left,A.at.left);g.uniform2f(u.heart,A.heart[0]*k,c.height-A.heart[1]*k);
g.uniform3fv(u.K,now.slice(0,24));const near=now[27];// In a window that is higher than it is wide, the sun stands higher too.
const tall=Math.max(1,c.height/Math.min(c.width,c.height*1.5)*1.5);g.uniform1f(u.tall,tall);g.uniform2f(u.sky,now[24]+lx*.055*near,now[25]*(1+(tall-1)*Math.min(1,near))+ly*.04*near);g.uniform1f(u.roam,now[26]);g.uniform1f(u.deep,near);
const H=new Float32Array(12);hits.forEach((h,i)=>H.set([h[0]*k,c.height-h[1]*k,h[2],h[3]],i*4));g.uniform4fv(u.hit,H);g.drawArrays(g.TRIANGLES,0,3);first=false;
// Nobody there, or a computer that has enough to do: it stands still until something happens.
if(document.hidden||calm&&!moved&&(still||weak||at-seen>50000))return;raf=requestAnimationFrame(draw)}
let moved=1;document.addEventListener('visibilitychange',()=>{if(!document.hidden&&!asleep)A.wake()});A.wake();return A};
