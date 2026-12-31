chrome.runtime.sendMessage('all').then(r => document.body.append('Needy says ' + JSON.stringify(r)), e => document.body.append('Needy failed ' + e));
