const { app, BrowserWindow, ipcMain, screen, Tray, Menu, nativeImage, globalShortcut, powerMonitor } = require('electron');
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

  /* 渲染进程崩溃 / 卡死时自动恢复（睡眠唤醒后偶发） */
  win.webContents.on('render-process-gone', (_e, details) => {
    console.error('[pet] renderer gone:', details && details.reason);
    if (!win || win.isDestroyed()) return;
    setTimeout(() => { if (win && !win.isDestroyed()) win.reload(); }, 400);
  });
  win.webContents.on('unresponsive', () => {
    console.error('[pet] renderer unresponsive');
    if (!win || win.isDestroyed()) return;
    setTimeout(() => { if (win && !win.isDestroyed()) win.reload(); }, 400);
  });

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
  if (code === 28) return '\u21B5';   // 回车
  const base = KEYMAP[code];
  if (!base) return '';
  if (shift) return SHIFTED[base] || base.toUpperCase();
  return base;
}

/* ---------------- 忽略按键（可在菜单里勾选） ---------------- */
const IGNORE_GROUPS = [
  { id: 'enter',     label: '回车 Enter',          codes: [28] },
  { id: 'backspace', label: '退格 Backspace',      codes: [14] },
  { id: 'tab',       label: 'Tab',                 codes: [15] },
  { id: 'esc',       label: 'Esc',                 codes: [1] },
  { id: 'space',     label: '空格',                codes: [57] },
  { id: 'arrows',    label: '方向键 ↑↓←→',         codes: [57419, 57416, 57421, 57424] },
  { id: 'modifiers', label: 'Shift / Ctrl / Alt',  codes: [42, 54, 29, 3613, 56, 3640] },
  { id: 'capslock',  label: 'CapsLock',            codes: [58] }
];
const DEFAULT_IGNORE = ['enter', 'backspace'];

let ignoreIds = DEFAULT_IGNORE.slice();
let ignoreCodes = new Set();

function configPath() {
  return path.join(app.getPath('userData'), 'config.json');
}

function rebuildIgnoreCodes() {
  ignoreCodes = new Set();
  IGNORE_GROUPS.forEach(g => {
    if (ignoreIds.indexOf(g.id) >= 0) g.codes.forEach(c => ignoreCodes.add(c));
  });
}

function loadConfig() {
  try {
    const j = JSON.parse(fs.readFileSync(configPath(), 'utf8'));
    if (Array.isArray(j.ignoreKeys)) {
      ignoreIds = j.ignoreKeys.filter(id => IGNORE_GROUPS.some(g => g.id === id));
    }
  } catch (_) {}
  rebuildIgnoreCodes();
}

function saveConfig() {
  try {
    fs.mkdirSync(path.dirname(configPath()), { recursive: true });
    fs.writeFileSync(configPath(), JSON.stringify({ ignoreKeys: ignoreIds }, null, 2));
  } catch (err) {
    console.error('[pet] 保存设置失败:', err && err.message);
  }
}

function setIgnore(id, on) {
  const i = ignoreIds.indexOf(id);
  if (on && i < 0) ignoreIds.push(id);
  if (!on && i >= 0) ignoreIds.splice(i, 1);
  rebuildIgnoreCodes();
  saveConfig();
}

function ignoreMenuItems() {
  const items = IGNORE_GROUPS.map(g => ({
    label: g.label,
    type: 'checkbox',
    checked: ignoreIds.indexOf(g.id) >= 0,
    click: item => setIgnore(g.id, item.checked)
  }));
  items.push({ type: 'separator' });
  items.push({
    label: '恢复默认（回车 / 退格）',
    click: () => {
      ignoreIds = DEFAULT_IGNORE.slice();
      rebuildIgnoreCodes();
      saveConfig();
    }
  });
  return items;
}

/* ---------------- 全局输入监听 ---------------- */
let moveHooked = false;
let lastMx = null, lastMy = null, lastMoveAt = 0;

function onGlobalMouseMove(e) {
  if (!mimicOn || petSkin !== 'capoo') return;
  if (!win || win.isDestroyed()) return;
  if (lastMx === null) { lastMx = e.x; lastMy = e.y; return; }
  const now = Date.now();
  if (now - lastMoveAt < 70) return;
  lastMoveAt = now;
  const dx = e.x - lastMx, dy = e.y - lastMy;
  lastMx = e.x; lastMy = e.y;
  if (Math.abs(dx) + Math.abs(dy) < 2) return;
  win.webContents.send('pet:input', 'mm', dx + ',' + dy);
}

/* 切到非 Capoo 皮肤时摘掉监听，切回来再挂上 */
function syncMouseTracking() {
  if (!inputHook) return;
  const want = petSkin === 'capoo';
  if (want === moveHooked) return;
  moveHooked = want;
  if (want) inputHook.on('mousemove', onGlobalMouseMove);
  else inputHook.off('mousemove', onGlobalMouseMove);
}

function startInputHook() {
  try {
    const { uIOhook } = require('uiohook-napi');

    const send = (kind, data) => {
      if (!mimicOn) return;
      const now = Date.now();
      if (now - lastInputSent < 16) return;
      lastInputSent = now;
      safeSend('pet:input', kind, data || '');
    };

    uIOhook.on('keydown', e => {
      if (!mimicOn) return;
      if (ignoreCodes.has(e.keycode)) return;   // 忽略的键完全跳过
      send('k', keyToChar(e.keycode, e.shiftKey));
    });
    uIOhook.on('mousedown', e => send('m', String(e.button || 1)));

    /* 鼠标移动：只有 Capoo 皮肤需要，按需挂载，减少低层钩子的回调压力 */
    uIOhook.on('mousemove', onGlobalMouseMove);
    moveHooked = true;
    syncMouseTracking();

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

/* 渲染层上报猫的实际矩形（窗口内坐标），主进程据此自己判命中 */
let catRect = { l: 0, t: 0, w: 0, h: 0 };
let dragging = false;

ipcMain.on('pet:rect', (_e, r) => {
  if (r && r.w > 0 && r.h > 0) catRect = r;
});

ipcMain.on('pet:drag', (_e, v) => { dragging = !!v; });

/* 命中看门狗：不依赖页面事件。
   锁屏/唤醒后页面可能收不到 pointermove，穿透状态就会卡死在这里自愈。 */
function startHitWatchdog() {
  setInterval(() => {
    if (!win || win.isDestroyed() || dragging) return;
    if (!catRect.w) return;
    const b = win.getBounds();
    const p = screen.getCursorScreenPoint();
    const pad = 10;
    const over =
      p.x >= b.x + catRect.l - pad && p.x <= b.x + catRect.l + catRect.w + pad &&
      p.y >= b.y + catRect.t - pad && p.y <= b.y + catRect.t + catRect.h + pad;
    if (over && ignoring) {
      ignoring = false;
      win.setIgnoreMouseEvents(false);
    } else if (!over && !ignoring) {
      ignoring = true;
      win.setIgnoreMouseEvents(true, { forward: true });
    }
  }, 180);
}

ipcMain.on('pet:quit', () => app.quit());

/* 渲染层改完尺寸/形象后回传，保证菜单里的单选状态是准的 */
ipcMain.on('pet:scale-sync', (_e, v) => {
  const n = Number(v);
  if (isFinite(n) && n > 0) petScale = n;
});

ipcMain.on('pet:skin-sync', (_e, v) => {
  if (v === 'lihua' || v === 'capoo') {
    petSkin = v;
    syncMouseTracking();
  }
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
        { label: 'Capoo（猫猫虫）', type: 'radio', checked: petSkin === 'capoo', click: () => send('skin', 'capoo') }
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
    { label: '忽略按键', submenu: ignoreMenuItems() },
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
        { label: 'Capoo（猫猫虫）', type: 'radio', checked: petSkin === 'capoo', click: () => cmd('skin', 'capoo') }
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
    { label: '忽略按键', submenu: ignoreMenuItems() },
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
/* 锁屏 / 待机恢复：重新置顶、强制回到穿透态，并让渲染层重置状态 */
function safeSend(channel, ...args) {
  if (!win || win.isDestroyed()) return;
  const wc = win.webContents;
  if (!wc || wc.isDestroyed()) return;
  try { wc.send(channel, ...args); } catch (_) {}
}

function resyncWindow() {
  if (!win || win.isDestroyed()) return;
  try {
    if (onTop) win.setAlwaysOnTop(true, 'floating');
  } catch (_) {}

  /* 隐藏再显示一次：强制 Windows 重新注册分层窗口与命中测试，
     这是锁屏后透明穿透窗口失灵最有效的一招 */
  try {
    ignoring = true;
    win.setIgnoreMouseEvents(true, { forward: true });
    win.hide();
    setTimeout(() => {
      if (!win || win.isDestroyed()) return;
      win.showInactive();
      win.setIgnoreMouseEvents(true, { forward: true });
    }, 80);
  } catch (_) {}

  safeSend('pet:command', 'resync');
}

app.whenReady().then(() => {
  Menu.setApplicationMenu(null);
  createWindow();
  buildTray();
  loadConfig();
  startInputHook();
  startHitWatchdog();

  /* 兜底：Ctrl+Alt+Q 退出，Ctrl+Alt+H 显示/隐藏 */
  globalShortcut.register('CommandOrControl+Alt+Q', () => app.quit());
  globalShortcut.register('CommandOrControl+Alt+H', toggleVisible);

  app.on('activate', () => {
    if (BrowserWindow.getAllWindows().length === 0) createWindow();
  });

  /* 锁屏 / 睡眠唤醒后自愈 */
  powerMonitor.on('unlock-screen', resyncWindow);
  powerMonitor.on('resume', resyncWindow);
  powerMonitor.on('user-did-become-active', resyncWindow);
});

app.on('will-quit', () => {
  globalShortcut.unregisterAll();
  if (inputHook) { try { inputHook.stop(); } catch (e) {} }
});
app.on('window-all-closed', () => app.quit());
