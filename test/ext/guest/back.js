// The other end of what page.js asks.
chrome.runtime.onMessage.addListener((m, from, say) => {
  if (m === 'hi') { say('hello'); return }
  if (m === 'late') { chrome.scripting.executeScript({target: {tabId: from.tab.id, frameIds: [from.frameId]}, files: ['js/late.js']}).then(r => say(r[0].result), e => say(String(e))); return true }
});
// Chrome never sends it here when it comes from the extension itself.
chrome.runtime.onMessageExternal.addListener((m, from, say) => say('outside'));
chrome.runtime.onConnect.addListener(p => p.onMessage.addListener(m => p.postMessage(p.name + ' ' + m)));
chrome.runtime.onConnectExternal.addListener(p => p.postMessage('outside'));
chrome.runtime.onInstalled.addListener(() => chrome.scripting.registerContentScripts([{id: 'later', matches: ['*://*/white*'], js: ['js/later.js'], runAt: 'document_end'}]));
chrome.tabs.onUpdated.addListener((id, how, tab) => { if (how.status === 'complete' && tab.url?.includes('/wide')) chrome.scripting.executeScript({target: {tabId: id}, files: ['js/later.js']}) });
