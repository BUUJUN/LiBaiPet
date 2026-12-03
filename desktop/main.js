const { app, BrowserWindow, ipcMain, screen, Tray, Menu, nativeImage, globalShortcut } = require('electron');
const path = require('path');
const fs = require('fs');

/* 透明窗口若出现黑底/闪烁，取消下一行注释（用软件渲染兜底） */
// app.disableHardwareAcceleration();

const ROOT = fs.existsSync(path.join(__dirname, 'index.html'))
  ? __dirname
  : path.join(__dirname, '..');
const ASSETS = path.join(__dirname, 'assets');

let win = null;
let tray = null;
let ignoring = true;
let chaseOn = false;
let onTop = true;
let mimicOn = true;
let petScale = 1;
let petSkin = 'lihua';
let inputHook = null;
let lastInputSent = 0;

/* 只允许开一只 */
const gotLock = app.requestSingleInstanceLock();
if (!gotLock) {
  app.quit();
} else {
  app.on('second-instance', () => {
    if (win) { win.show(); win.setAlwaysOnTop(onTop, 'floating'); }
  });
}

function createWindow() {
  const area = screen.getPrimaryDisplay().workArea;

  win = new BrowserWindow({
    x: area.x,
    y: area.y,
    width: area.width,
    height: area.height,
    transparent: true,
    frame: false,
    hasShadow: false,
    resizable: false,
    movable: false,
    minimizable: false,
    maximizable: false,
    fullscreenable: false,
    skipTaskbar: true,
    alwaysOnTop: true,
    focusable: false,
    backgroundColor: '#00000000',
    webPreferences: {
      preload: path.join(__dirname, 'preload.js'),
      contextIsolation: true,
      nodeIntegration: false,
      backgroundThrottling: false
    }
  });

  win.setAlwaysOnTop(true, 'floating');
  win.setIgnoreMouseEvents(true, { forward: true });
  win.loadFile(path.join(ROOT, 'index.html'), { query: { desktop: '1' } });

  win.webContents.on('did-finish-load', () => {
    win.webContents.send('pet:chase-changed', chaseOn);
    win.webContents.send('pet:mimic-changed', mimicOn);
  });

  win.on('closed', () => { win = null; });

  /* 分辨率 / 任务栏变化时贴合工作区 */
  screen.on('display-metrics-changed', () => {
    if (!win) return;
    const a = screen.getPrimaryDisplay().workArea;
    win.setBounds({ x: a.x, y: a.y, width: a.width, height: a.height });
  });
}

/* ---------------- 键码 -> 字符（只用于画面上蹦字，不写日志、不落盘） ---------------- */
const KEYMAP = {
  30:'a',48:'b',46:'c',32:'d',18:'e',33:'f',34:'g',35:'h',23:'i',36:'j',37:'k',38:'l',50:'m',
  49:'n',24:'o',25:'p',16:'q',19:'r',31:'s',20:'t',22:'u',47:'v',17:'w',45:'x',21:'y',44:'z',
  2:'1',3:'2',4:'3',5:'4',6:'5',7:'6',8:'7',9:'8',10:'9',11:'0',
  12:'-',13:'=',26:'[',27:']',43:'\\',39:';',40:"'",51:',',52:'.',53:'/',41:'`'
};
const SHIFTED = {
  '1':'!','2':'@','3':'#','4':'$','5':'%','6':'^','7':'&','8':'*','9':'(','0':')',
  '-':'_','=':'+','[':'{',']':'}','\\':'|',';':':',"'":'"',',':'<','.':'>','/':'?','`':'~'
};

function keyToChar(code, shift) {
  if (code === 14) return '\u232B';   // 退格
  if (code === 28) return '';         // 回车不显示
  const base = KEYMAP[code];
  if (!base) return '';
  if (shift) return SHIFTED[base] || base.toUpperCase();
  return base;
}

/* ---------------- 全局输入监听 ---------------- */
function startInputHook() {
  try {
    const { uIOhook } = require('uiohook-napi');

    const send = (kind, data) => {
      if (!mimicOn) return;
      const now = Date.now();
      if (now - lastInputSent < 16) return;
      lastInputSent = now;
      if (win && !win.isDestroyed()) win.webContents.send('pet:input', kind, data || '');
    };

    uIOhook.on('keydown', e => {
      if (!mimicOn) return;
      send('k', keyToChar(e.keycode, e.shiftKey));
    });
    uIOhook.on('mousedown', e => send('m', String(e.button || 1)));

    uIOhook.start();
    inputHook = uIOhook;
    console.log('[pet] input hook ready');
  } catch (err) {
    console.error('[pet] input hook unavailable:', err && err.message);
  }
}

function setMimic(v) {
  mimicOn = !!v;
  if (win && !win.isDestroyed()) win.webContents.send('pet:mimic-changed', mimicOn);
}

/* ---------------- 鼠标穿透 ---------------- */
ipcMain.on('pet:over', (_e, over) => {
  if (!win) return;
  const want = !over;
  if (want === ignoring) return;
  ignoring = want;
  win.setIgnoreMouseEvents(want, { forward: true });
});

ipcMain.on('pet:quit', () => app.quit());

/* 渲染层改完尺寸/形象后回传，保证菜单里的单选状态是准的 */
ipcMain.on('pet:scale-sync', (_e, v) => {
  const n = Number(v);
  if (isFinite(n) && n > 0) petScale = n;
});

ipcMain.on('pet:skin-sync', (_e, v) => {
  if (v === 'lihua' || v === 'capoo') petSkin = v;
});

/* ---------------- 右键菜单 ---------------- */
ipcMain.on('pet:menu', () => {
  if (!win) return;
  const send = (name, payload) => win && win.webContents.send('pet:command', name, payload);

  const menu = Menu.buildFromTemplate([
    { label: '喂小鱼干', click: () => send('feed') },
    { label: '摸摸头', click: () => send('pet') },
    { label: '睡觉 / 起床', click: () => send('sleep') },
    {
      label: '形象',
      submenu: [
        { label: '灰狸花（李白）', type: 'radio', checked: petSkin === 'lihua', click: () => send('skin', 'lihua') },
        { label: '蓝猫（扁平贴纸风）', type: 'radio', checked: petSkin === 'capoo', click: () => send('skin', 'capoo') }
      ]
    },
    {
      label: '尺寸',
      submenu: [
        { label: '小', type: 'radio', checked: Math.abs(petScale - 0.8) < 0.06, click: () => send('scale', '0.8') },
        { label: '中（默认）', type: 'radio', checked: Math.abs(petScale - 1) < 0.06, click: () => send('scale', '1') },
        { label: '大', type: 'radio', checked: Math.abs(petScale - 1.3) < 0.06, click: () => send('scale', '1.3') }
      ]
    },
    { type: 'separator' },
    {
      label: '模仿打字 / 点击', type: 'checkbox', checked: mimicOn,
      click: item => setMimic(item.checked)
    },
    { type: 'separator' },
    {
      label: '跟着鼠标跑', type: 'checkbox', checked: chaseOn,
      click: item => { chaseOn = item.checked; win.webContents.send('pet:chase-changed', chaseOn); }
    },
    {
      label: '始终置顶', type: 'checkbox', checked: onTop,
      click: item => {
        onTop = item.checked;
        win.setAlwaysOnTop(onTop, 'floating');
        if (!onTop) win.setIgnoreMouseEvents(ignoring, { forward: true });
      }
    },
    { type: 'separator' },
    { label: '退出李白', click: () => app.quit() }
  ]);

  win.setFocusable(true);
  menu.popup({ window: win, callback: () => win && win.setFocusable(false) });
});

/* ---------------- 托盘 ---------------- */
function buildTrayMenu() {
  const login = app.getLoginItemSettings({
    path: process.execPath,
    args: [__dirname]
  }).openAtLogin;

  const cmd = (name, payload) => win && win.webContents.send('pet:command', name, payload);

  return Menu.buildFromTemplate([
    { label: '李白 · 桌面猫', enabled: false },
    { type: 'separator' },
    { label: '显示 / 隐藏', click: toggleVisible },
    {
      label: '叫它过来',
      click: () => {
        if (!win) return;
        win.show();
        const p = screen.getCursorScreenPoint();
        const b = win.getBounds();
        win.webContents.send('pet:command', 'come', { x: p.x - b.x, y: p.y - b.y });
      }
    },
    {
      label: '形象',
      submenu: [
        { label: '灰狸花（李白）', type: 'radio', checked: petSkin === 'lihua', click: () => cmd('skin', 'lihua') },
        { label: '蓝猫（扁平贴纸风）', type: 'radio', checked: petSkin === 'capoo', click: () => cmd('skin', 'capoo') }
      ]
    },
    {
      label: '尺寸',
      submenu: [
        { label: '小', type: 'radio', checked: Math.abs(petScale - 0.8) < 0.06, click: () => cmd('scale', '0.8') },
        { label: '中（默认）', type: 'radio', checked: Math.abs(petScale - 1) < 0.06, click: () => cmd('scale', '1') },
        { label: '大', type: 'radio', checked: Math.abs(petScale - 1.3) < 0.06, click: () => cmd('scale', '1.3') }
      ]
    },
    { type: 'separator' },
    {
      label: '跟着鼠标跑', type: 'checkbox', checked: chaseOn,
      click: item => { chaseOn = item.checked; win && win.webContents.send('pet:chase-changed', chaseOn); }
    },
    {
      label: '模仿打字 / 点击', type: 'checkbox', checked: mimicOn,
      click: item => setMimic(item.checked)
    },
    {
      label: '开机自动启动', type: 'checkbox', checked: login,
      click: item => {
        app.setLoginItemSettings({
          openAtLogin: item.checked,
          path: process.execPath,
          args: [__dirname]
        });
      }
    },
    { type: 'separator' },
    { label: '退出', click: () => app.quit() }
  ]);
}

function buildTray() {
  let img = nativeImage.createFromPath(path.join(ASSETS, 'tray.png'));
  if (img.isEmpty()) {
    img = nativeImage.createFromPath(path.join(ASSETS, 'app.png'));
  }
  tray = new Tray(img);

  tray.setToolTip('李白 · 桌面猫');
  tray.on('click', toggleVisible);
  tray.on('right-click', () => {
    if (tray && !tray.isDestroyed()) tray.popUpContextMenu(buildTrayMenu());
  });
}

function toggleVisible() {
  if (!win) return;
  if (win.isVisible()) win.hide();
  else win.show();
}

/* ---------------- 生命周期 ---------------- */
app.whenReady().then(() => {
  Menu.setApplicationMenu(null);
  createWindow();
  buildTray();
  startInputHook();

  /* 兜底：Ctrl+Alt+Q 退出，Ctrl+Alt+H 显示/隐藏 */
  globalShortcut.register('CommandOrControl+Alt+Q', () => app.quit());
  globalShortcut.register('CommandOrControl+Alt+H', toggleVisible);

  app.on('activate', () => {
    if (BrowserWindow.getAllWindows().length === 0) createWindow();
  });
});

app.on('will-quit', () => {
  globalShortcut.unregisterAll();
  if (inputHook) { try { inputHook.stop(); } catch (e) {} }
});
app.on('window-all-closed', () => app.quit());
