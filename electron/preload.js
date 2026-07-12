const { contextBridge, ipcRenderer } = require('electron');

// contextIsolation stays on and nodeIntegration off — the renderer only ever
// talks to the real reclaim_core engine through this explicit, narrow
// surface, never via direct Node/Electron access.
contextBridge.exposeInMainWorld('reclaim', {
  platform: process.platform,
  versions: {
    node: process.versions.node,
    chrome: process.versions.chrome,
    electron: process.versions.electron,
  },

  drives: {
    list: () => ipcRenderer.invoke('drives:list'),
  },
  app: {
    defaultOutputDir: () => ipcRenderer.invoke('app:defaultOutputDir'),
  },
  dialog: {
    pickFolder: () => ipcRenderer.invoke('dialog:pickFolder'),
  },
  health: {
    check: (args) => ipcRenderer.invoke('health:check', args),
  },
  formats: {
    list: () => ipcRenderer.invoke('formats:list'),
  },
  scan: {
    start: (args) => ipcRenderer.invoke('scan:start', args),
    poll: (args) => ipcRenderer.invoke('scan:poll', args),
    cancel: (args) => ipcRenderer.invoke('scan:cancel', args),
    free: (args) => ipcRenderer.invoke('scan:free', args),
  },
  repair: {
    pickFile: () => ipcRenderer.invoke('repair:pickFile'),
    pickFiles: () => ipcRenderer.invoke('repair:pickFiles'),
    analyzeMcu: (args) => ipcRenderer.invoke('repair:analyzeMcu', args),
    repairMcu: (args) => ipcRenderer.invoke('repair:repairMcu', args),
    fix: (args) => ipcRenderer.invoke('repair:fix', args),
    validate: (args) => ipcRenderer.invoke('repair:validate', args),
    runSmart: (args) => ipcRenderer.invoke('repair:runSmart', args),
    readPreview: (args) => ipcRenderer.invoke('repair:readPreview', args),
  },
  shell: {
    openFolder: (args) => ipcRenderer.invoke('shell:openFolder', args),
  },
});
