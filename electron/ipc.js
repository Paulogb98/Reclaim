const { ipcMain, dialog, shell, app } = require('electron');
const path = require('node:path');
const fs = require('node:fs/promises');
const core = require('./native/reclaimCore.js');

const PREVIEW_MIME_BY_EXT = { '.png': 'image/png', '.jpg': 'image/jpeg', '.jpeg': 'image/jpeg' };

// All handlers are thin wrappers around reclaimCore.js — the renderer never
// touches the native bridge directly (see preload.js).
function registerIpcHandlers() {
  ipcMain.handle('drives:list', () => core.listDevices());

  ipcMain.handle('app:defaultOutputDir', () => path.join(app.getPath('documents'), 'Reclaim'));
  ipcMain.handle('dialog:pickFolder', async () => {
    const result = await dialog.showOpenDialog({ properties: ['openDirectory', 'createDirectory'] });
    if (result.canceled || result.filePaths.length === 0) return { canceled: true };
    return { canceled: false, path: result.filePaths[0] };
  });

  ipcMain.handle('health:check', (_event, { drive, outputDir }) => core.healthCheck(drive, outputDir));

  ipcMain.handle('formats:list', () => core.listSupportedFormats());

  ipcMain.handle('scan:start', (_event, { drive, outputDir, format }) => {
    const handle = core.startRecovery(drive, outputDir, format);
    return { handle };
  });
  ipcMain.handle('scan:poll', (_event, { handle }) => core.pollRecovery(handle));
  ipcMain.handle('scan:cancel', (_event, { handle }) => ({ ok: core.cancelRecovery(handle) }));
  ipcMain.handle('scan:free', (_event, { handle }) => ({ ok: core.freeRecovery(handle) }));

  ipcMain.handle('repair:pickFile', async () => {
    const result = await dialog.showOpenDialog({
      properties: ['openFile'],
      filters: [{ name: 'Images', extensions: ['jpg', 'jpeg', 'png'] }],
    });
    if (result.canceled || result.filePaths.length === 0) return { canceled: true };
    return { canceled: false, path: result.filePaths[0] };
  });
  ipcMain.handle('repair:pickFiles', async () => {
    const result = await dialog.showOpenDialog({
      properties: ['openFile', 'multiSelections'],
      filters: [{ name: 'Images', extensions: ['jpg', 'jpeg', 'png'] }],
    });
    if (result.canceled || result.filePaths.length === 0) return { canceled: true };
    return { canceled: false, paths: result.filePaths };
  });
  ipcMain.handle('repair:analyzeMcu', (_event, { filePath }) => core.analyzeMcu(filePath));
  ipcMain.handle('repair:repairMcu', (_event, { filePath, outputPath, ops }) =>
    core.repairMcu(filePath, outputPath, ops),
  );
  ipcMain.handle('repair:fix', (_event, { filePath, outputPath }) => core.repairFile(filePath, outputPath));
  ipcMain.handle('repair:validate', (_event, { filePath }) => core.validateFile(filePath));
  ipcMain.handle('repair:runSmart', (_event, { filePath, outputPath }) => core.runSmartRepair(filePath, outputPath));
  // Lets the Diagnosis screen show the actual photo above the auth card, so
  // the user can judge it before authorizing repair — CSP only allows
  // 'self'/data: for img-src, so arbitrary file:// paths must come in as a
  // data URL rather than a direct <img src>.
  ipcMain.handle('repair:readPreview', async (_event, { filePath }) => {
    const mime = PREVIEW_MIME_BY_EXT[path.extname(filePath).toLowerCase()] || 'image/jpeg';
    try {
      const buf = await fs.readFile(filePath);
      return { dataUrl: `data:${mime};base64,${buf.toString('base64')}` };
    } catch {
      return { dataUrl: null };
    }
  });

  ipcMain.handle('shell:openFolder', (_event, { path: targetPath }) => shell.openPath(targetPath));
}

module.exports = { registerIpcHandlers };
