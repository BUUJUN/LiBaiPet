const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('petAPI', {
  desktop: true,
  setOver: v => ipcRenderer.send('pet:over', !!v),
  rect: r => ipcRenderer.send('pet:rect', r),
  drag: v => ipcRenderer.send('pet:drag', !!v),
  menu: () => ipcRenderer.send('pet:menu'),
  quit: () => ipcRenderer.send('pet:quit'),
  onChase: cb => ipcRenderer.on('pet:chase-changed', (_e, v) => cb(!!v)),
  onMimic: cb => ipcRenderer.on('pet:mimic-changed', (_e, v) => cb(!!v)),
  onInput: cb => ipcRenderer.on('pet:input', (_e, kind, data) => cb(kind, data)),
  syncScale: v => ipcRenderer.send('pet:scale-sync', v),
  syncSkin: v => ipcRenderer.send('pet:skin-sync', v),
  onCommand: cb => ipcRenderer.on('pet:command', (_e, name, payload) => cb(name, payload))
});
