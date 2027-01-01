// What the frame sees of itself, and the one login there is. "#auto" picks it without a mouse.
const size=()=>chrome.runtime.sendMessage({size:[innerWidth,innerHeight]});size();addEventListener('resize',size);
b.onclick=()=>chrome.runtime.sendMessage({fill:['anna','secret-1']});if(location.hash==='#auto')setTimeout(()=>b.click(),1200);
