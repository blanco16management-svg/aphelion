chrome.runtime.onMessage.addListener((m, from, say) => { if (m.parse) say(new DOMParser().parseFromString(m.parse, 'text/html').querySelector('p').textContent) });
