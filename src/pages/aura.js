// The light the introduction begins with, in the colors of Aphelion's own galaxy: the night around it, the blue of its arms, rose, and
// the gold in its middle. It gathers in the dark, keeps changing its shape, opens until it fills the window, and at the end
// all of it falls into one point, from which the galaxy goes on.
//   const A=aura(canvas)   gives nothing back when it can't be drawn
//   A.to({open,x,y,show},seconds,then)   open: 0 is a small light, 1 fills everything. x and y: where its middle is, in points. show: how clear
//   A.at   where it is now. A.stop()   for good
const aura=c=>{const g=c.getContext('webgl',{alpha:true,premultipliedAlpha:true,antialias:false,powerPreference:'low-power'});if(!g)return null;
const make=(k,t)=>{const s=g.createShader(k);g.shaderSource(s,t);g.compileShader(s);return s},p=g.createProgram();
// A context that is lost gives no shaders, and no program either.
if(g.isContextLost()||!p)return null;
g.attachShader(p,make(g.VERTEX_SHADER,'attribute vec2 a;void main(){gl_Position=vec4(a,0,1);}'));
g.attachShader(p,make(g.FRAGMENT_SHADER,`precision highp float;uniform vec2 size,mid;uniform float t,open,show,unit;
// One soft cloud of color.
float cloud(vec2 q,vec2 at,float k){vec2 d=q-at;return exp(-dot(d,d)*k);}
void main(){
  vec2 p=(gl_FragCoord.xy-mid)/unit;float a=atan(p.y,p.x);
  // Its edge is never round and never the same twice.
  float edge=1.+.13*sin(a*2.+t*1.15)+.09*sin(a*3.-t*1.6+1.)+.05*sin(a*5.+t*2.1+2.);
  float r=mix(.17,3.4,open)*edge,d=length(p)/r,body=smoothstep(mix(1.28,1.5,open),mix(.38,.9,open),d);
  // Small, all of its colors lie close together. Large, they drift apart.
  vec2 q=p/mix(.17,.86,smoothstep(0.,.45,open));float s=t*.32;
  vec3 c=vec3(.055,.085,.30);
  c=mix(c,vec3(.13,.27,.80),cloud(q,vec2(.55*sin(s*1.1),.42*cos(s*.9)),1.3));
  c=mix(c,vec3(.36,.60,1.),.92*cloud(q,vec2(-.72+.3*sin(s*1.3+1.),-.42+.34*cos(s*1.05)),1.7));
  c=mix(c,vec3(.03,.045,.17),.85*cloud(q,vec2(.8*cos(s*.8+2.),.55*sin(s*1.2)),2.2));
  c=mix(c,vec3(.24,.44,.98),.8*cloud(q,vec2(.74+.2*cos(s),-.6+.25*sin(s*1.4+2.)),2.4));
  // The gold of the middle is always in it, and around it the blue turns to rose. Side by side the two would make gray.
  vec2 sun=vec2(-.34+.42*sin(s*1.6+4.),.60+.20*cos(s*1.25+1.));
  c=mix(c,vec3(.80,.27,.56),.78*cloud(q,sun,mix(2.4,2.0,open)));
  c=mix(c,vec3(1.,.45,.42),.62*cloud(q,sun,mix(5.,4.2,open)));
  c=mix(c,vec3(.97,.74,.44),.86*cloud(q,sun,mix(10.,8.5,open)));
  c+=.10*(1.-open)*smoothstep(.9,.1,d);
  // Too few shades for such a soft change would show as rings.
  float n=fract(sin(dot(gl_FragCoord.xy,vec2(12.9898,78.233)))*43758.5453)-.5;
  float o=body*show;gl_FragColor=vec4((c+n*.008)*o,o);
}`));g.linkProgram(p);if(!g.getProgramParameter(p,g.LINK_STATUS))return null;g.useProgram(p);
g.bindBuffer(g.ARRAY_BUFFER,g.createBuffer());g.bufferData(g.ARRAY_BUFFER,new Float32Array([-1,-1,3,-1,-1,3]),g.STATIC_DRAW);g.enableVertexAttribArray(0);g.bindAttribLocation(p,0,'a');g.vertexAttribPointer(g.getAttribLocation(p,'a'),2,g.FLOAT,false,0,0);
const U=n=>g.getUniformLocation(p,n),u={size:U('size'),mid:U('mid'),t:U('t'),open:U('open'),show:U('show'),unit:U('unit')};
// It is soft all over, so far fewer points than the screen has are enough.
let k=.5,way=null,stop=false,from=performance.now(),last=0;const A={at:{open:0,x:innerWidth/2,y:innerHeight/2,show:0},to(to,secs,then){const was={...A.at};if(way)way.then=null;way={was,to:{...A.at,...to},from:performance.now(),secs:Math.max(.001,secs)*1000,then};if(SERENE)way.secs=1;return A},stop(){stop=true;g.getExtension('WEBGL_lose_context')?.loseContext()}};
const size=()=>{c.width=Math.max(2,Math.round(innerWidth*k));c.height=Math.max(2,Math.round(innerHeight*k));g.viewport(0,0,c.width,c.height)};size();addEventListener('resize',()=>{if(!stop)size()});
const ease=x=>x<.5?4*x*x*x:1-Math.pow(-2*x+2,3)/2;
(function draw(now){if(stop)return;if(way){const x=Math.min(1,(now-way.from)/way.secs),e=ease(Math.max(0,x));for(const n in way.to)A.at[n]=way.was[n]+(way.to[n]-way.was[n])*e;if(x>=1){const f=way.then;way=null;f?.()}}
// A slow computer gets a coarser one. You can't tell.
if(last&&now-last>40&&k>.2){k*=.8;size()}last=now;
if(!stop){g.uniform2f(u.size,c.width,c.height);g.uniform2f(u.mid,A.at.x*k,c.height-A.at.y*k);g.uniform1f(u.unit,Math.min(c.width,c.height*1.5)*.62);g.uniform1f(u.t,SERENE?2:(now-from)/1000);g.uniform1f(u.open,A.at.open);g.uniform1f(u.show,A.at.show);g.drawArrays(g.TRIANGLES,0,3);if(!SERENE||way)requestAnimationFrame(draw);else setTimeout(()=>requestAnimationFrame(draw),200)}})(performance.now());return A};
