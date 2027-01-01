// What the big ones do the moment they start. One name that is missing stops everything after it.
importScripts('more.js');
chrome.runtime.onUpdateAvailable.addListener(() => {});
chrome.runtime.onInstalled.addListener(d => d.reason === chrome.runtime.OnInstalledReason.INSTALL);
chrome.idle.setDetectionInterval(60);
// Password managers and wallets do their arithmetic in this. Bitwarden gives up without it.
const wasm = () => { try { new WebAssembly.Instance(new WebAssembly.Module(Uint8Array.of(0, 97, 115, 109, 1, 0, 0, 0))); return 'yes' } catch (e) { return String(e) } };
const heard = [];
chrome.idle.onStateChanged.addListener(s => { heard.push(s); chrome.storage.local.set({heard}) });
chrome.notifications.onClicked.addListener(() => {});
chrome.identity.getRedirectURL('done');
chrome.sidePanel.setPanelBehavior({openPanelOnActionClick: false}).catch(() => {});
chrome.storage.managed.get().catch(() => {});
// Two that listen: the first one has nothing to say, and the second takes its time.
chrome.runtime.onMessage.addListener(() => {});
chrome.runtime.onMessage.addListener((m, from, say) => {
  if (m !== 'all') return;
  (async () => {
    const out = {more: self.more, wasm: wasm(), idle: await chrome.idle.queryState(60), back: chrome.identity.getRedirectURL('done').endsWith('.chromiumapp.org/done')};
    await chrome.offscreen.createDocument({url: 'off.html', reasons: ['DOM_PARSER'], justification: 'test'}).catch(e => out.wrong = String(e));
    out.off = (await chrome.runtime.getContexts({contextTypes: ['OFFSCREEN_DOCUMENT']})).length;
    out.parsed = await chrome.runtime.sendMessage({parse: '<p>it works</p>'});
    await chrome.offscreen.closeDocument(); out.gone = (await chrome.runtime.getContexts({contextTypes: ['OFFSCREEN_DOCUMENT']})).length;
    out.heard = (await chrome.storage.local.get('heard')).heard?.join() ?? 'nothing';
    say(out);
  })().catch(e => say({wrong: String(e)}));
  return true;
});
