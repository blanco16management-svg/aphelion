// Fills in one login. Checks the address again inside the page, in case it changed after the click.
(()=>{if(top!==window||location.origin!==%ORIGIN%)return[false,false];
/*BOXES*/
const set=(e,v)=>{const key=t=>e.dispatchEvent(new KeyboardEvent(t,{bubbles:true,composed:true}));key('keydown');Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(e,v);
e.dispatchEvent(new InputEvent('input',{bubbles:true,composed:true,inputType:'insertReplacementText',data:v}));key('keyup');e.dispatchEvent(new Event('change',{bubbles:true}))};
let a=document.activeElement;while(a?.shadowRoot?.activeElement)a=a.shadowRoot.activeElement;
const all=inputs().filter(writes);if(!all.includes(a))a=null;
// The one you are in comes first, then one in the same form.
const p=all.filter(pass),old=p.filter(e=>!fresh(e)),w=a&&pass(a)?a:a?.form&&old.find(e=>e.form===a.form)||old[0]||p[0];
const u=a&&text(a)&&mark(a)>1?a:whose(all,w);
if(u&&%USER%)set(u,%USER%);if(w)set(w,%PASS%);return[!!u,!!w]})()
