// As in Proton Pass: the list in the frame tells this part what was picked, and this tells the tab it came from to fill it in.
chrome.runtime.onMessage.addListener((m,from,answer)=>{chrome.tabs.sendMessage(from.tab.id,m,{frameId:0}).then(answer,e=>answer(String(e)));return true});
