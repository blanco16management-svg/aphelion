// Always in the same order, and what differs from one computer to the next comes last.
const last = k => /^(heard|idle)$/.test(k) ? '~' + k : k;
const wasm = () => { try { new WebAssembly.Instance(new WebAssembly.Module(Uint8Array.of(0, 97, 115, 109, 1, 0, 0, 0))); return 'yes' } catch (e) { return String(e) } };
// Text must not run as code, whatever it takes to have WebAssembly.
const text = () => { const o = []; for (const f of [() => eval('1'), () => new Function('return 1')(), () => (async () => {}).constructor('return 1')]) try { f(); o.push('runs') } catch { o.push('no') } return o.join() };
chrome.runtime.sendMessage('all').then(async r => ({...r, page: wasm(), text: text(), tab: await chrome.tabs.getCurrent() ?? 'none'})).then(r => document.body.append('Needy says ' + JSON.stringify(Object.fromEntries(Object.entries(r).sort((a, b) => last(a[0]) < last(b[0]) ? -1 : 1)))), e => document.body.append('Needy failed ' + e));
