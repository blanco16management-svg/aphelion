// Always in the same order, and what differs from one computer to the next comes last.
const last = k => /^(heard|idle)$/.test(k) ? '~' + k : k;
chrome.runtime.sendMessage('all').then(r => document.body.append('Needy says ' + JSON.stringify(Object.fromEntries(Object.entries(r).sort((a, b) => last(a[0]) < last(b[0]) ? -1 : 1)))), e => document.body.append('Needy failed ' + e));
