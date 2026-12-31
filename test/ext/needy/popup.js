// Always in the same order, and what differs from one computer to the next comes last.
const last = k => /^(heard|idle)$/.test(k) ? '~' + k : k;
const wasm = () => { try { new WebAssembly.Instance(new WebAssembly.Module(Uint8Array.of(0, 97, 115, 109, 1, 0, 0, 0))); return 'yes' } catch (e) { return String(e) } };
chrome.runtime.sendMessage('all').then(r => ({...r, page: wasm()})).then(r => document.body.append('Needy says ' + JSON.stringify(Object.fromEntries(Object.entries(r).sort((a, b) => last(a[0]) < last(b[0]) ? -1 : 1)))), e => document.body.append('Needy failed ' + e));
