// What is printed on the card and the pack of Aphelion Wrapped. Every number on it was counted on this computer, and nothing is made up.
// How rare it is comes from your own goals (cards.js), never from what others have, because nobody knows that.
//   SIGNS[type]   the drawing of a type, as lines between stars on a grid of 100
//   const I=printer({year,me,face,show,mark})   I.card(), I.pack(), I.back()   canvases: ink is what you see, mask is what shines (red: metal, green: the drawing, blue: darker behind words)
//   I.flat(canvas,art)   the card without a graphics chip
const SIGNS=(()=>{const ring=(x,y,r,n,a=0)=>Array.from({length:n+1},(_,i)=>[x+r*Math.cos(a+i/n*6.283185),y+r*Math.sin(a+i/n*6.283185)]),two=l=>l.concat(l.map(p=>p.map(([x,y])=>[100-x,y]))),box=(x,y,w,h)=>[[x,y],[x+w,y],[x+w,y+h],[x,y+h],[x,y]];return{
'Night owl':[...two([[[50,24],[40,20],[27,7],[23,30],[19,52],[26,76],[41,89],[50,93]],ring(37,35,10.5,8,.39),[[20,50],[35,58],[38,74],[41,89]]]),[[46,46],[54,46],[50,54],[46,46]],[[50,24],[50,33]]],
'Early bird':[[[96,37],[84,29],[72,33],[60,40],[44,14],[22,4],[34,28],[42,46],[26,60],[6,68],[24,71],[14,84],[36,74],[52,68],[70,58],[82,42],[96,37]],[[60,40],[70,58]],[[52,68],[60,90],[70,58]]],
'Music lover':[[[36,76],[36,22],[86,12],[86,66]],[[36,36],[86,26]],ring(25,78,11.5,8),ring(75,68,11.5,8)],
Explorer:[ring(50,50,43,16),[[68,24],[58,58],[32,76],[42,42],[68,24]],[[42,42],[58,58]],[[50,7],[50,14]],[[93,50],[86,50]],[[50,93],[50,86]],[[7,50],[14,50]]],
Regular:[[[50,90],[26,68],[10,47],[9,28],[21,14],[37,14],[50,29],[63,14],[79,14],[91,28],[90,47],[74,68],[50,90]],[[50,29],[50,50],[36,58]],[[50,50],[64,58]]],
Searcher:[ring(42,40,30,14),[[63.5,61.5],[74,72],[92,90]],[[24,40],[29,28],[41,22]]],
'Tab collector':[box(8,38,58,50),[[20,38],[20,26],[78,26],[78,74],[66,74]],[[32,26],[32,14],[92,14],[92,62],[78,62]],[[8,50],[66,50]]],
Weekender:[ring(50,46,19,12),...Array.from({length:12},(_,i)=>{const a=i/12*6.283185+.26;return[[50+27*Math.cos(a),46+27*Math.sin(a)],[50+(i%2?35:42)*Math.cos(a),46+(i%2?35:42)*Math.sin(a)]]})],
'All-rounder':[ring(50,50,22,14),(()=>{const l=[];for(let i=0;i<=18;i++){const a=2.9+i/18*4.55,x=44*Math.cos(a),y=11*Math.sin(a),c=Math.cos(-.42),s=Math.sin(-.42);l.push([50+x*c-y*s,50+x*s+y*c])}return l})()]}})();
function printer({year:Y,me,face=()=>null,show,mark}){const el=(w,h)=>{const c=document.createElement('canvas');c.width=w;c.height=h;return c},num=n=>Number(n).toLocaleString('en'),sign=SIGNS[Y.type?.[0]]||SIGNS['All-rounder'];
const pen=(c,scale=1)=>{const x=c.getContext('2d');x.textBaseline='alphabetic';return{x,text(t,X,y,z,o={}){const w=o.weight||590;x.textAlign=o.align||'left';const set=()=>{x.font=`${w} ${z}px Aphelion,-apple-system,"Segoe UI",sans-serif`;x.letterSpacing=(-z*(z>60?.042:z>40?.026:.012)).toFixed(2)+'px'};set();while(o.most&&x.measureText(t).width>o.most&&z>18){z-=2;set()}x.fillStyle=o.color||'#f7f8f8';x.fillText(t,X,y);const wide=x.measureText(t).width;x.textAlign='left';return wide},
lines(t,X,y,z,most,high,o={}){x.font=`${o.weight||400} ${z}px Aphelion,-apple-system,"Segoe UI",sans-serif`;x.letterSpacing=(-z*.012).toFixed(2)+'px';const l=[''];for(const w of t.split(' ')){const n=l.at(-1)?l.at(-1)+' '+w:w;if(x.measureText(n).width>most&&l.at(-1))l.push(w);else l[l.length-1]=n}x.fillStyle=o.color||'#8a8f98';l.forEach((t,i)=>x.fillText(t,X,y+i*high));return l.length},
mark(X,y,z){x.save();x.translate(X-z/2,y-z/2);x.scale(z/1024,z/1024);x.fill(new Path2D(mark),'evenodd');x.restore()},
/// Stars, and thin lines between them that stop just before they get there.
sign(l,X,y,z,color,part=1,soft=false){x.save();x.translate(X-z/2,y-z/2);x.scale(z/100,z/100);x.strokeStyle=x.fillStyle=color;x.lineWidth=.46*part;x.lineCap='round';const seen=new Set;for(const p of l){for(let i=0;i+1<p.length;i++){const[a,b]=[p[i],p[i+1]],d=Math.hypot(b[0]-a[0],b[1]-a[1]),k=Math.min(.3,1.9/d);x.globalAlpha=soft?.15:.80;x.beginPath();x.moveTo(a[0]+(b[0]-a[0])*k,a[1]+(b[1]-a[1])*k);x.lineTo(b[0]-(b[0]-a[0])*k,b[1]-(b[1]-a[1])*k);x.stroke()}
if(!soft)for(const[u,v]of p){const id=u.toFixed(0)+','+v.toFixed(0);if(seen.has(id))continue;seen.add(id);const big=(u*37+v*61)%7<2?1.25:.74;x.globalAlpha=.20;x.beginPath();x.arc(u,v,big*2.3,0,7);x.fill();x.globalAlpha=1;x.beginPath();x.arc(u,v,big*.8,0,7);x.fill()}}x.restore()}}};
const when=Y.kind==='year'?String(Y.year):Y.kind==='first'?'First weeks':'Wrapped',name=()=>Y.type?.[0]||(Y.kind==='year'?'My '+Y.year:Y.kind==='first'?'My first weeks':'My Wrapped');
/// The rarer, the wider its frame. The last two have a fine line inside it as well.
const T=Y.tier||0,[TIER,TINT]=TIERS[T],E=[20,26,32,38,44][T],frame=()=>{const p=new Path2D,r=66;p.rect(0,0,CW,CH);p.roundRect(E,E,CW-2*E,CH-2*E,r-E);if(T>2)for(const e of[E+11,E+15])p.roundRect(e,e,CW-2*e,CH-2*e,Math.max(8,r-e));return p};
/// How rare it is: a star for each tier, and its name. `P` is what you see and `M` what shines.
const rank=(P,M)=>{let X=L;for(let i=0;i<=T;i++){for(const[p,c]of[[P,TINT],[M,'#ff0000']]){if(!p)continue;const x=p.x,r=19;x.fillStyle=c;x.beginPath();for(let k=0;k<8;k++){const a=k*Math.PI/4,d=k%2?r*.34:r;x.lineTo(X+r+d*Math.sin(a),132-d*Math.cos(a))}x.closePath();x.fill()}X+=43}X+=8;const w=P.text(TIER,X,146,40,{color:TINT});M?.text(TIER,X,146,40,{color:'#ff0000'});P.text(when,X+w+22,146,40,{weight:450,color:'#aab0bb'})};
/// The most telling numbers, three at most.
const CW=1260,CH=1764,L=94,facts=()=>[[Y.blocked,'Ads and trackers stopped'],[Y.music>=7200?Math.round(Y.music/3600):0,'Hours of music'],[Y.sites,'Different sites'],[Y.row[0]>4?Y.row[0]:0,'Days in a row']].filter(f=>f[0]>0).slice(0,3);
let rear=null;
function card(){const ink=el(CW,CH),mask=el(CW,CH),P=pen(ink),M=pen(mask),m=M.x;m.fillStyle='#000';m.fillRect(0,0,CW,CH);
let g=m.createLinearGradient(0,CH*.52,0,CH*.645);g.addColorStop(0,'#000000');g.addColorStop(1,'#0000ff');m.fillStyle=g;m.fillRect(0,CH*.52,CW,CH*.48);g=m.createLinearGradient(0,CH*.165,0,CH*.27);g.addColorStop(0,'#0000f0');g.addColorStop(1,'#000000');m.fillStyle=g;m.fillRect(0,0,CW,CH*.27);
m.globalCompositeOperation='lighter';const edge=frame();m.fillStyle='#ff0000';m.fill(edge,'evenodd');for(const w of[9,16,26])M.sign(sign,CW/2,CH*.408,620,'#0000ff',w,true);M.sign(sign,CW/2,CH*.408,620,'#00ff00');
rank(P,M);P.text('Pages',CW-L,146,40,{weight:510,color:'#d0d6e0',align:'right'});const wide=P.text(num(Y.pages),CW-L,268,104,{align:'right'});P.text(name(),L-6,268,122,{most:CW-2*L-wide-44});M.text(name(),L-6,268,122,{most:CW-2*L-wide-44,color:'#ff0000'});
let y=1166;for(const[n,t]of facts()){P.text(t,L,y,48,{weight:450,color:'#d0d6e0'});P.text(num(n),CW-L,y+5,76,{align:'right'});y+=100}
y=1476;if(Y.type)y+=P.lines(Y.type[1],L,y,38,CW-2*L,50,{color:'#aab0bb'})*48;const rows=show.sites?Y.top.slice(0,3).map(t=>t.name):show.artists?Y.artists.slice(0,3).map(a=>a[0]):[];
if(rows.length)P.text(rows.join(', '),L,Math.min(1596,y+22),40,{weight:510,most:CW-2*L,color:'#f7f8f8'});
const foot=CH-86;let X=L;if(show.me&&me){const f=face();if(f){P.x.drawImage(f,X,foot-49,68,68);X+=86}X+=P.text('@'+me.name,X,foot,44,{color:me.rare?'#f6d084':'#f7f8f8',most:480})+20;if(me.no)P.text('No. '+num(me.no),X,foot,36,{weight:400,color:'#a4aab5',most:250})}else P.text('Aphelion',X,foot,44);P.text('aphelionbrowser.com',CW-L,foot,36,{weight:400,color:'#a4aab5',align:'right',most:430});
return{ink,mask,rear:rear??=behind(),mid:[.5,.592]}}
/// The back: the logo, and thin orbits around it that only show in the light.
function behind(){const c=el(900,1260),M=pen(c),x=M.x;x.fillStyle='#000';x.fillRect(0,0,900,1260);x.globalCompositeOperation='lighter';x.save();x.beginPath();x.roundRect(22,22,856,1216,34);x.clip();x.translate(450,630);x.rotate(-Math.PI/4);for(let i=0;i<34;i++){const r=196+i*i*.62+i*9;x.strokeStyle=`rgb(0,${Math.round(235-i*4.6)},0)`;x.lineWidth=i%5?1.5:3.4;x.beginPath();x.ellipse(0,0,r*1.18,r*.80,0,0,7);x.stroke()}x.restore();
const edge=new Path2D;edge.rect(0,0,900,1260);edge.roundRect(22,22,856,1216,30);x.fillStyle='#ff0000';x.fill(edge,'evenodd');x.fillStyle='#000';x.globalCompositeOperation='source-over';x.beginPath();x.arc(450,630,176,0,7);x.fill();x.globalCompositeOperation='lighter';x.fillStyle='#ff0000';M.mark(450,630,300);return c}
/// The wrapper. Green is how rough it is and blue how much of it is bare metal.
function pack(art){const W=1024,H=1702,ink=el(W,H),mask=el(W,H),P=pen(ink),M=pen(mask),x=P.x,m=M.x,seal=119;x.fillStyle='#07080a';x.fillRect(0,0,W,H);const z=1.36,w=W*z,h=w*art.height/art.width;x.drawImage(art,(W-w)/2,H*.455-h*.408,w,h);
const dark=(a,b,o)=>{const g=x.createLinearGradient(0,a,0,b);g.addColorStop(0,'rgba(7,8,10,0)');g.addColorStop(1,`rgba(7,8,10,${o})`);x.fillStyle=g;x.fillRect(0,Math.min(a,b),W,Math.abs(b-a))};dark(H*.60,H,.94);dark(H*.30,0,.90);
m.fillStyle='rgb(0,92,120)';m.fillRect(0,0,W,H);for(const y of[0,H-seal]){x.fillStyle='#878b95';x.fillRect(0,y,W,seal);m.fillStyle='rgb(0,78,255)';m.fillRect(0,y,W,seal)}
const both=(t,y,z,o={})=>{P.text(t,W/2,y,z,{align:'center',...o});if(o.metal)M.text(t,W/2,y,z,{align:'center',weight:o.weight,most:o.most,color:'rgb(255,70,190)'})};x.fillStyle='#ffffff';P.mark(W/2,372,150);m.fillStyle='rgb(255,70,190)';M.mark(W/2,372,150);
both('Aphelion',1262,92,{color:'#ffffff',metal:true});both('Wrapped',1434,214,{color:'#ffffff',metal:true,most:W-130});both(Y.kind==='year'?String(Y.year):Y.kind==='first'?'Your first weeks':'Only yours',1520,52,{weight:450,color:'#d0d6e0'});return{ink,mask}}
function flat(c,art){const p=card();c.width=CW;c.height=CH;const x=c.getContext('2d');x.save();x.beginPath();x.roundRect(0,0,CW,CH,66);x.clip();x.fillStyle='#08090a';x.fillRect(0,0,CW,CH);if(art)x.drawImage(art,0,0,CW,CH);for(const[a,b,o]of[[CH*.52,CH*.70,.72],[CH*.24,CH*.08,.5]]){const g=x.createLinearGradient(0,a,0,b);g.addColorStop(0,'rgba(8,9,10,0)');g.addColorStop(1,`rgba(8,9,10,${o})`);x.fillStyle=g;x.fillRect(0,a<b?a:0,CW,a<b?CH-a:a)}
pen(c).sign(sign,CW/2,CH*.408,600,'#eef2ff');x.drawImage(p.ink,0,0);const g=x.createLinearGradient(0,0,CW,CH);for(const[k,v]of[[0,'#f4f5f8'],[.3,'#8b909c'],[.5,'#eef0f5'],[.72,'#7f8591'],[1,'#e6e9ef']])g.addColorStop(k,v);const edge=frame();x.fillStyle=g;x.fill(edge,'evenodd');x.globalCompositeOperation='multiply';x.fillStyle=TINT;x.fill(edge,'evenodd');x.restore();return c}
/// The drawings of all the types, for the sky before the pack.
const all=()=>Object.values(SIGNS).map(l=>{const c=el(512,512);pen(c).sign(l,256,256,440,'#eef2ff',1.25);return c});
return{card,pack,flat,sign,facts,all,back:()=>rear??=behind()}}
