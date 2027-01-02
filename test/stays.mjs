// An extension's window on Windows stays until what it asked for is answered (STAYS_JS in src/pc/ext.rs).
import fs from 'node:fs'; import vm from 'node:vm'; import assert from 'node:assert'; import test from 'node:test'
const src=fs.readFileSync('src/pc/ext.rs','utf8'); const js=JSON.parse(src.match(/const STAYS_JS: &str = (".*");/)[1]);
const wait=ms=>new Promise(r=>setTimeout(r,ms));
const make=(answer)=>{const log=[];const w={setTimeout,Date,log};w.window=w;w.globalThis=w;w.close=()=>log.push('closed');
 w.chrome={runtime:{lastError:null,sendMessage(m,f){if(typeof f==='function')return void setTimeout(()=>{log.push('answered');f('yes')},answer);if(answer<0)throw new Error('no');return new Promise((r,x)=>setTimeout(()=>{log.push('answered');m==='bad'?x(new Error('bad')):r('yes')},answer))}},tabs:{create(){return undefined}}};vm.createContext(w);vm.runInContext(js,w);return w};
test('an extension closes its window only after its last question is answered, and a moment later',async()=>{
 // Nothing was asked for: at once.
 let w=make(200);w.close();assert.deepEqual(w.log,['closed']);
 // The page it asked for is still opening when the answer comes.
 w=make(200);w.chrome.runtime.sendMessage('a');w.close();await wait(350);assert.deepEqual(w.log,['answered']);await wait(450);assert.deepEqual(w.log,['answered','closed']);
 w=make(100);let got;w.chrome.runtime.sendMessage('a',x=>got=x);w.close();await wait(300);assert.deepEqual([w.log,got],[['answered'],'yes']);await wait(400);assert.deepEqual(w.log,['answered','closed']);
 w=make(50);w.chrome.runtime.sendMessage('a');await wait(600);w.close();assert.deepEqual(w.log,['answered','closed']);
 w=make(100);const e=w.chrome.runtime.sendMessage('bad').catch(e=>e.message);w.close();await wait(700);assert.deepEqual([w.log,await e],[['answered','closed'],'bad']);
 // No answer ever: a second and a half.
 w=make(5000);w.chrome.runtime.sendMessage('a');w.close();await wait(1400);assert.deepEqual(w.log,[]);await wait(250);assert.deepEqual(w.log,['closed']);
 w=make(-1);assert.throws(()=>w.chrome.runtime.sendMessage('a'));
});
