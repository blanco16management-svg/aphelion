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
// Opens a tab from here, the way a welcome page comes, and says what came of it and which windows it sees.
const seen = async () => (await chrome.windows.getAll({populate: true})).map(w => `${w.id}${w.focused ? '*' : ''} ${w.type} ${w.state} [${(w.tabs ?? []).map(t => `${t.id}${t.active ? '*' : ''} ${(t.url || t.pendingUrl || '?').slice(0, 60)}`)}]`).join(' / ');
chrome.runtime.onMessage.addListener((m, from, say) => { if (m === 'open') { (async () => { let r; const was = await seen().catch(e => e.message), last = await chrome.windows.getLastFocused().then(w => w.id, e => e.message); try { const t = await Promise.race([chrome.tabs.create({url: 'http://127.0.0.1:8931/dark?opened'}), new Promise(r => setTimeout(() => r('silence'), 3000))]); r = typeof t === 'string' ? t : `tab ${t.id} in ${t.windowId}` } catch (e) { r = 'refused: ' + e.message } return `${r} | last ${last} | ${was}` })().then(say, e => say(String(e))); return true } });
