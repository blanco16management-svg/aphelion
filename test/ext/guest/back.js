// The other end of what page.js asks.
chrome.runtime.onMessage.addListener((m, from, say) => {
  if (m === 'hi') { say('hello'); return }
  if (m === 'late') { chrome.scripting.executeScript({target: {tabId: from.tab.id, frameIds: [from.frameId]}, files: ['js/late.js']}).then(r => say(r[0].result), e => say(String(e))); return true }
});
// Chrome never sends it here when it comes from the extension itself.
chrome.runtime.onMessageExternal.addListener((m, from, say) => say('outside'));
chrome.runtime.onConnect.addListener(p => p.onMessage.addListener(m => p.postMessage(p.name + ' ' + m)));
chrome.runtime.onConnectExternal.addListener(p => p.postMessage('outside'));
// What happened when, for whoever has to find out why something didn't.
const notes = [], note = x => { notes.push(Math.round(performance.now()) + ' ' + x) };
note('began');
chrome.runtime.onInstalled.addListener(async d => {
  note('installed ' + d.reason);
  try { await chrome.scripting.registerContentScripts([{id: 'later', matches: ['*://*/white*'], js: ['js/later.js'], runAt: 'document_end'}]); note('registered') } catch (e) { note('refused: ' + e.message) }
});
chrome.runtime.onMessage.addListener((m, from, say) => { if (m === 'notes') { chrome.scripting.getRegisteredContentScripts().then(l => say([...notes, 'there: ' + l.map(s => s.id + ' ' + s.js)].join('; ')), e => say(notes + ' list: ' + e.message)); return true } });
chrome.tabs.onUpdated.addListener((id, how, tab) => { if (how.status === 'complete' && tab.url?.includes('/wide')) chrome.scripting.executeScript({target: {tabId: id}, files: ['js/later.js']}) });
