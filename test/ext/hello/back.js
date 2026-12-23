chrome.runtime.onInstalled.addListener(() => chrome.storage.local.set({installed: Date.now()}));
chrome.commands.onCommand.addListener(c => chrome.storage.local.set({command: c}));
const log = [], note = x => { log.push(x); if (log.length > 60) log.shift() };
chrome.tabs.onCreated.addListener(t => note('created'));
chrome.tabs.onRemoved.addListener(t => note('removed'));
chrome.tabs.onActivated.addListener(t => note('activated'));
chrome.runtime.onMessage.addListener((m, from, say) => {
  if (m === 'count') { chrome.action.setBadgeText({text: '7', tabId: from.tab.id}); chrome.storage.local.get('n').then(({n = 0}) => chrome.storage.local.set({n: n + 1}).then(() => say({n: n + 1, url: from.tab.url}))); return true }
  if (m === 'tabs') { chrome.tabs.query({}).then(t => chrome.windows.getAll().then(w => say({tabs: t.map(t => [t.url, t.active, t.title, t.incognito]), windows: w.length, log}))); return true }
  if (m && m.open) { chrome.tabs.create({url: m.open}).then(t => say({id: t.id})); return true }
});
