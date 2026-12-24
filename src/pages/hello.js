// No website can tell that this is Aphelion, except its own: there Aphelion says hello, so the site knows it has nothing to offer you.
// One word on the page, and nothing about you. Never in a private window or through Tor: then this isn't here at all.
if(top===window&&location.origin==='%HOME%'){const hi=()=>{document.documentElement.dataset.aphelion='hello'};document.documentElement?hi():addEventListener('DOMContentLoaded',hi,{once:true})}
