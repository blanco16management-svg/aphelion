// Loaded from inside the page, into the same place as page.js.
export const where = () => (globalThis.mine ?? 'elsewhere') + ' ' + typeof globalThis.chrome?.runtime?.sendMessage;
