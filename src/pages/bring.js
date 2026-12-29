// Passwords from another browser: how it saves them to a file, and what became of them here. For the introduction and for Settings.
// What to do first, an address to open there if it has one, and what to do then.
const wayOut=(key,name)=>{const at={chrome:'chrome://password-manager/settings',brave:'brave://password-manager/settings',vivaldi:'vivaldi://password-manager/settings'}[key];
if(at)return['Open this address in '+name+':',at,'Choose Download file, next to Export passwords.'];
return{firefox:['Open this address in Firefox:','about:logins','Choose Export Passwords in the menu with the three dots.'],
edge:['Search for passwords in Edge’s settings, and open your saved passwords.','','Choose Export passwords in the menu with the three dots.'],
safari:['Open the Passwords app on your Mac.','','In its File menu, choose Export All Passwords to File.']}[key]||['Look for your passwords in the settings of '+(name||'the browser or the password app')+'.','','Export them there as a CSV file.']};
const copier=t=>{const b=document.createElement('button');b.type='button';b.textContent='Copy';b.onclick=()=>navigator.clipboard.writeText(t).then(()=>{b.textContent='Copied';setTimeout(()=>b.textContent='Copy',1600)});return b};
// What it says when it is done. The file can be read by anybody, and only you know whether you still need it.
const broughtWords=(r,vault)=>{const n=x=>x.toLocaleString('en').replace(/,/g,' '),s=(x,one,more)=>n(x)+' '+(x===1?one:more),out=[];
if(r.added)out.push('Saved in '+vault+'.');if(r.had)out.push(r.added?s(r.had,'more was','more were')+' here already.':'Aphelion keeps the ones it has.');
if(r.left)out.push(s(r.left,'couldn’t be used, because it has','couldn’t be used, because they have')+' no password or no secure website. '+(r.left===1?'It is':'They are')+' still in the other browser.');if(r.wrong&&!r.added)out.push(r.wrong);
return{title:r.added?s(r.added,'password is here','passwords are here'):r.had?(r.had===1?'That password was here already':'They were here already'):'No password came along',text:out.join(' '),file:'“'+r.file+'” isn’t encrypted: anybody who opens it can read your passwords.'}};
