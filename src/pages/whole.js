// A film that fills the screen is shown whole. Many sites crop or stretch theirs to fit a box on the page, and keep doing that in
// full screen: nobody sees it at 16:9, but on a wide screen the top and bottom are cut off. What someone chose on purpose, with an
// extension or a player of the site, says so more loudly than this does and stays.
{const mine=new Map();
const back=()=>{for(const[v,was]of mine)for(const[k,x]of Object.entries(was))v.style[k]===WHOLE[k]&&(v.style[k]=x);mine.clear()},WHOLE={objectFit:'contain',width:'100%',height:'100%',maxWidth:'none',maxHeight:'none'};
const look=()=>{const e=document.fullscreenElement;if(!e)return back();
const all=e.tagName==='VIDEO'?[e]:[...e.querySelectorAll('video')].filter(v=>{const r=v.getBoundingClientRect();return r.width*r.height>innerWidth*innerHeight*.6});
// Two of them are one film and its blurred self behind it.
if(all.length!==1)return;const v=all[0],r=v.getBoundingClientRect(),film=v.videoWidth/v.videoHeight,own=v===e;
if(mine.has(v)||!film||v.style.getPropertyPriority('object-fit'))return;const c=getComputedStyle(v),odd=Math.abs(film/(r.width/r.height)-1)>.02,off=!own&&(r.height>innerHeight*1.02||r.width>innerWidth*1.02);
if(c.transform!=='none'||!(odd&&/^(cover|fill|none)$/.test(c.objectFit))&&!off)return;
const set=own?{objectFit:WHOLE.objectFit}:WHOLE,was={};for(const k in set){was[k]=v.style[k];v.style[k]=set[k]}mine.set(v,was)};
document.addEventListener('fullscreenchange',()=>{look();setTimeout(look,250);setTimeout(look,1200)});
document.addEventListener('loadedmetadata',e=>{if(document.fullscreenElement&&e.target.tagName==='VIDEO')look()},true)}
