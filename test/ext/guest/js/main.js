// The website's own side. Nothing of ours belongs there.
document.documentElement.dataset.main = typeof globalThis.chrome?.runtime?.id + ' ' + typeof globalThis.__aphelionfit;
