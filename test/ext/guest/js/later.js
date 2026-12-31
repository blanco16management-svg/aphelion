// Not named in the manifest: put into the page by back.js, once by itself and once as a script it registered. Says whether it finds what Chrome has.
document.documentElement.dataset.later = [typeof requestIdleCallback, typeof chrome.storage.managed?.get, typeof chrome.dom?.openOrClosedShadowRoot].join();
