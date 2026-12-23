document.documentElement.dataset.hello = chrome.runtime.id;
chrome.runtime.sendMessage('count').then(r => document.documentElement.dataset.count = JSON.stringify(r), e => document.documentElement.dataset.count = 'failed ' + e);
addEventListener('message', e => { if (e.data?.hello) chrome.runtime.sendMessage(e.data.hello).then(r => document.documentElement.dataset.answer = JSON.stringify(r)) });
