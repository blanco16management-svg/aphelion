// What the introduction and "What's new" share: words that come in one after the other, and a camera that swoops from place to place.
const SERENE=matchMedia('(prefers-reduced-motion:reduce)').matches;
/// A line, word by word.
function spell(e,text){let n=0;e.replaceChildren(...text.split(/(\s)/).filter(Boolean).map(w=>{if(w==='\n')return document.createElement('br');if(w===' ')return document.createTextNode(' ');const s=document.createElement('span');s.className='word';s.textContent=w;s.style.setProperty('--n',n++);return s}))}
/// Close past the stars on the way, and turned a little into the curve, like something that flies.
let bend=0;function swoop(G,to,back,far=.5){if(!G)return;clearTimeout(bend);if(SERENE)return G.sit(to);
// Close by, every star covers much more of the screen. A slow computer keeps its distance.
if(G.slow)return G.go(to,1.6);G.go({...to,far:to.far*far,zoom:to.zoom*1.35,roll:to.roll+(back?.24:-.24),above:Math.max(.16,to.above*.55),around:to.around+(back?.5:-.5),calm:to.calm*.6},2.5);bend=setTimeout(()=>G.go(to,1.75),430)}
