// What the part inside a website needs: password managers and spelling helpers do nothing there when one of these stays silent.
globalThis.mine = 'here';
(async () => {
  const C = globalThis.chrome, out = {};
  const ask = async (k, f) => { try { out[k] = await Promise.race([f(), new Promise(r => setTimeout(() => r('no answer'), 3000))]) } catch (e) { out[k] = String(e) } };
  await ask('plain', () => C.runtime.sendMessage('hi'));
  await ask('named', () => C.runtime.sendMessage(C.runtime.id, 'hi'));
  await ask('called', () => new Promise(r => C.runtime.sendMessage(C.runtime.id, 'hi', r)));
  await ask('port', () => new Promise(r => { const p = C.runtime.connect(C.runtime.id, {name: 'port'}); p.onMessage.addListener(m => r(m)); p.onDisconnect.addListener(() => r('cut off')); p.postMessage('hi') }));
  await ask('part', async () => (await import(C.runtime.getURL('js/part.js'))).where());
  await ask('late', () => C.runtime.sendMessage('late'));
  await ask('kept', async () => { await C.storage.local.set({a: 1, b: undefined}); return (await C.storage.local.get('a')).a });
  await ask('idle', () => new Promise(r => requestIdleCallback(d => r(d.timeRemaining() > 0))));
  await ask('managed', async () => typeof await C.storage.managed.get('x'));
  await ask('shadow', async () => { const d = document.createElement('div'); d.attachShadow({mode: 'open'}); return C.dom.openOrClosedShadowRoot(d) === d.shadowRoot });
  document.documentElement.dataset.guest = JSON.stringify(out);
  document.documentElement.dataset.notes = await C.runtime.sendMessage('notes');
})();
document.addEventListener('guest-open', async () => { document.documentElement.dataset.opened = 'asked'; document.documentElement.dataset.opened = await chrome.runtime.sendMessage('open') });
