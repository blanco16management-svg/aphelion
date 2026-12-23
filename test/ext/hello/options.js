Promise.all([chrome.storage.local.get(), chrome.storage.local.get(null), chrome.storage.local.get('n')]).then(s => { document.getElementById('n').textContent = JSON.stringify(s) });
