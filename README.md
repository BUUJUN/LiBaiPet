# 李白 · 桌面灰狸花猫

> 当前版本：**v2.0.0**

一只住在 Windows 桌面上的灰狸花猫：透明悬浮、鼠标穿透、会追你的光标，**你打字它会低头敲爪子并飘出字母，你点鼠标它会抖对应那侧的耳朵**。

![预览](preview.png)

- 造型：**简州猫（狸花白）变体**，灰底 + 黑虎斑 + 白围脖白手套，纯手写 SVG，无图片素材
- 技术栈：Electron 45 + 原生 HTML/CSS/JS，零构建工具、零打包器
- 形象：内置两套皮肤，右键菜单 / 托盘 →「形象」随时切换
  - **灰狸花**：灰底黑虎斑 + 白围脖白手套（默认）
  - **Capoo**：蓝色猫虫，坐在桌前；打字时双爪落在键盘上交替敲击并张嘴，用鼠标时爪子搭在鼠标上跟着移动、点击时按下，睡觉时整只趴在键盘上
  - Capoo 形象参照台湾插画家亚拉的《猫猫虫咖波》（Bugcat Capoo）绘制，**仅供个人自用**，请勿再分发
- 尺寸：右键菜单「尺寸」选 小 / 中 / 大，或按住 **Ctrl + 滚轮** 连续微调（默认 172px，随窗口宽度自适应）
- 闲置表演：发呆时会玩毛线球、打哈欠、舔毛、东张西望、伸懒腰，各自带表情和小动作
- 睡眠：睡下后不睁眼、不敲键盘；打字只会在头顶冒「梦话字母」，点击只抖耳朵，点它或拖它才叫得醒
- 忽略按键：右键菜单 →「忽略按键」勾选不追踪的键（默认回车 / 退格），设置存于 `%APPDATA%\libai-desktop-pet\config.json`

---

## 一、目录结构

```
cat-pet\
├─ README.md                本文件：构建 / 安装 / 二次开发
├─ index.html               ★ 猫本体：SVG 造型 + 全部 CSS 动画 + 交互逻辑（单文件）
├─ preview.png              预览图
│
├─ desktop\                 Electron 外壳（源码 + 构建依赖）
│  ├─ main.js               主进程：透明置顶窗、鼠标穿透、托盘、右键菜单、
│  │                        全局键鼠监听、键码→字符映射
│  ├─ preload.js            主进程 ↔ 渲染层 的 IPC 桥（contextBridge）
│  ├─ package.json          依赖声明
│  ├─ package-lock.json
│  ├─ assets\               图标（app.ico / app.png / tray.png）
│  └─ node_modules\         构建依赖（electron 约 358 MB + uiohook-napi 1.3 MB）
│
└─ dist\                    构建产物（可直接分发，免安装）
   └─ LiBaiPet\
      ├─ 启动李白.cmd        双击启动
      ├─ 使用说明.txt        面向使用者的说明
      ├─ electron.exe        运行时本体
      ├─ *.dll / *.pak / locales\ / resources\
      └─ app\                ← 应用代码（上面几个源文件的副本）
         ├─ index.html
         ├─ main.js
         ├─ preload.js
         ├─ package.json
         ├─ assets\
         └─ node_modules\uiohook-napi\
```

> **要点**：`dist\LiBaiPet\app\` 里放的是**副本**，改源码不会自动生效，必须重新执行一次「构建」（见第三节）。

---

## 二、环境要求

| 项目 | 版本 / 说明 |
|---|---|
| 操作系统 | Windows 10 / 11 x64（本项目只在 Windows 上验证过） |
| Node.js | ≥ 18（开发时用的 v22.22.2） |
| npm | ≥ 9（开发时用的 10.9.7） |
| Shell | 命令以 **Git Bash** 为准；用 PowerShell / CMD 时注意路径写法 |
| 磁盘 | 源码 + 依赖约 733 MB，成品 359 MB |

不需要 Visual Studio、Python、.NET SDK —— `uiohook-napi` 有预编译二进制，`electron` 直接下压缩包。

---

## 三、从源码运行（开发调试）

### 3.1 安装依赖

```bash
cd cat-pet/desktop
npm install
```

会装两个包：

- `electron` —— 运行时（约 358 MB）
- `uiohook-napi` —— 全局键盘/鼠标监听（N-API 预编译，无需编译）

### 3.2 如果 Electron 二进制没下下来（常见坑）

`npm install` 成功 ≠ 能跑。网络不畅时 `postinstall` 会静默失败，表现为
`node_modules/electron/dist` **目录不存在**，启动时报 `Cannot find module`。

手动补一次：

```bash
cd cat-pet/desktop
VER=$(node -p "require('./node_modules/electron/package.json').version")

# 国内建议走镜像；下不动就换官方 GitHub Releases
curl -L --retry 3 -o /tmp/electron.zip \
  "https://registry.npmmirror.com/-/binary/electron/${VER}/electron-v${VER}-win32-x64.zip"

mkdir -p node_modules/electron/dist
unzip -q -o /tmp/electron.zip -d node_modules/electron/dist
printf 'electron.exe' > node_modules/electron/path.txt
```

验证：`ls node_modules/electron/dist/electron.exe` 能列出文件即可。

### 3.3 启动

```bash
cd cat-pet/desktop
npx electron .
```

> **注意**：如果你的终端里有 `ELECTRON_RUN_AS_NODE=1` 这个环境变量（VS Code、部分
> IDE 的集成终端会设置），`electron.exe` 会退化成纯 Node 运行，报
> **`Cannot read properties of undefined (reading 'requestSingleInstanceLock')`**。
>
> 解决：先清掉再启动
> ```bash
> export -n ELECTRON_RUN_AS_NODE   # 或 unset ELECTRON_RUN_AS_NODE
> npx electron .
> ```

只想看网页版（没有桌面悬浮和全局打字监听）：

```
直接双击 index.html
```

---

## 四、构建可分发版本（免安装绿色包）

「构建」在本项目里就是**拼接一个自包含目录**：Electron 运行时 + 应用代码 + 原生依赖。

### 4.1 一条命令

```bash
cd cat-pet
./build.sh
```

默认输出到 **`<build.sh 所在目录>/dist/LiBaiPet`**，和你在哪个目录执行无关。

### 4.2 指定输出目录

```bash
./build.sh ~/Desktop/LiBaiPet          # 相对路径：按「当前工作目录」解析
./build.sh "D:/portable/LiBaiPet"      # 盘符写法
./build.sh /d/portable/LiBaiPet        # Git Bash 写法
./build.sh -h                          # 帮助
```

| 传入参数 | 实际输出目录 |
|---|---|
| 不传 | `<脚本所在目录>/dist/LiBaiPet` |
| 相对路径 `out/pet` | `<当前工作目录>/out/pet` |
| `D:/x/pet`、`/d/x/pet` | 原样 |

**安全约束**：若目标目录已存在、但不像构建产物（既没有 `electron.exe`，也没有 `app/index.html`），
脚本会拒绝删除并报错退出，避免 `rm -rf` 误伤。

### 4.3 脚本做了什么

1. 校验 `desktop/node_modules/electron/dist` 是否存在（缺了提示去看 3.2）
2. 清理上一次的产物（带上面的安全判断）
3. 拷 Electron 运行时 → 输出目录
4. 拷 `index.html`、`main.js`、`preload.js`、`package.json`、`assets/`
5. 拷原生依赖 `uiohook-napi` + `node-gyp-build`
6. 拷 `使用说明.txt` 与 `launcher/启动李白.cmd`

产物约 359 MB：

```
LiBaiPet/
├─ 启动李白.cmd       ← 双击这个
├─ 使用说明.txt
├─ electron.exe + dll / pak / locales / resources
└─ app/
   ├─ index.html · main.js · preload.js · package.json
   ├─ assets/
   └─ node_modules/uiohook-napi/
```

### 4.4 启动器行为

`启动李白.cmd` 每次运行会做三件事：

1. 清掉 `ELECTRON_RUN_AS_NODE`（继承到该变量时 electron.exe 会退化成 Node）
2. **在自身所在目录生成 `桌宠李白.lnk`**
   - 目标写成**绝对路径**：先创建在 `%TEMP%` 再移动过去，否则 Windows 会优化成
     `.\electron.exe` 这种相对目标，把 lnk 拖到桌面就失效了
   - **已存在且指向正确时跳过**，不反复生成、不覆盖用户改过的图标
   - 整个文件夹搬走后再次运行会**自动修复**指向
3. 启动 `electron.exe app`

所以绿色包的使用者不需要手动建快捷方式：双击 `启动李白.cmd` 一次，同目录就有
`桌宠李白.lnk`，拖到桌面/开始菜单即可。

### 4.5 手工等价步骤

不想用脚本时，4.3 的每一步都可以手动执行，本质就是 `cp`：

```bash
cp -a desktop/node_modules/electron/dist/. dist/LiBaiPet/
cp index.html dist/LiBaiPet/app/
cp desktop/main.js desktop/preload.js desktop/package.json dist/LiBaiPet/app/
cp -r desktop/assets dist/LiBaiPet/app/
mkdir -p dist/LiBaiPet/app/node_modules
cp -r desktop/node_modules/uiohook-napi desktop/node_modules/node-gyp-build dist/LiBaiPet/app/node_modules/
cp 使用说明.txt launcher/启动李白.cmd dist/LiBaiPet/
```

**日常小改动**（只改了猫的造型/动画）同步到已有产物：

```bash
cp index.html dist/LiBaiPet/app/
```

---

### 4.6 精简包体积（可选）

```bash
./build.sh --slim
```

| 处理 | 省下 |
|---|---|
| `locales/` 只留 `zh-CN.pak` / `en-US.pak`（原本 55 个语言包） | ≈ 48 MB |
| 删除 `dxcompiler.dll`（D3D12 着色器编译） | 24.6 MB |
| 删除 `vk_swiftshader.dll` / `vulkan-1.dll`（Vulkan 软渲染） | 6.1 MB |

解压后 **359 MB → 约 280 MB**，zip 约 153 MB → 115 MB 左右。

代价：失去 D3D12 / Vulkan 相关的图形通道，**用不到 WebGL 的场景完全无感**（本项目是纯 DOM + SVG）。
如果以后要加滤镜、canvas 特效，建议用完整包。

---

## 五、安装到本机

绿色包本身不需要安装。想要「桌面图标 + 开机自启 + 托盘常驻」，再做三步：

### 5.1 放到固定位置

建议放在当前用户目录，避免权限问题：

```bash
# Git Bash 用 /c/... 写法；$USER 就是你的 Windows 用户名
DEST="/c/Users/$USER/AppData/Local/LiBaiPet"
rm -rf "$DEST"
mkdir -p "$DEST"
cp -a dist/LiBaiPet/. "$DEST/"
```

### 5.2 建快捷方式

> 用绿色包的话**不需要这一步**：双击一次 `启动李白.cmd`，同目录会自动生成 `桌宠李白.lnk`（见 4.4）。
> 下面适用于把程序装到 `%LOCALAPPDATA%` 的场景。

**手动方式（最简单）**

1. 右键 `C:\Users\<用户名>\AppData\Local\LiBaiPet\electron.exe` → 发送到 → 桌面快捷方式
2. 右键该快捷方式 → 属性
   - **目标**：`"...\LiBaiPet\electron.exe" "...\LiBaiPet\app"`（在原有路径后**追加** app 目录，含引号）
   - **起始位置**：`C:\Users\<用户名>\AppData\Local\LiBaiPet`
   - **更改图标**：选 `...\LiBaiPet\app\assets\app.ico`
   - 名称改成「桌宠李白」

**脚本方式**

把下面内容存为 `make-shortcut.ps1`（**必须存成 UTF-8 with BOM**，否则 PowerShell 5.1 会把中文读成乱码），
然后右键「使用 PowerShell 运行」：

```powershell
$exe = "$env:LOCALAPPDATA\LiBaiPet\electron.exe"
$app = "$env:LOCALAPPDATA\LiBaiPet\app"
$ico = "$env:LOCALAPPDATA\LiBaiPet\app\assets\app.ico"

foreach ($dir in @([Environment]::GetFolderPath("Desktop"),
                   [Environment]::GetFolderPath("Programs"))) {
  $sh = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path $dir "桌宠李白.lnk"))
  $sh.TargetPath       = $exe
  $sh.Arguments        = '"' + $app + '"'
  $sh.WorkingDirectory = "$env:LOCALAPPDATA\LiBaiPet"
  $sh.IconLocation     = "$ico,0"
  $sh.Description      = "李白 · 桌面灰狸花猫"
  $sh.Save()
}
```

### 5.3 开机自启（可选）

**推荐**：右键托盘里的猫咪图标 → 勾选「开机自动启动」。等价于在注册表
`HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 写入
`electron.exe "<app 目录>"`，不需要管理员权限。

也可以手动把 5.2 的快捷方式复制到：

```
C:\Users\<用户名>\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Startup
```

---

## 六、卸载

1. 托盘图标 → 退出（或按 `Ctrl+Alt+Q`）
2. 删除 `C:\Users\<用户名>\AppData\Local\LiBaiPet`
3. 删除桌面与开始菜单里的「桌宠李白」快捷方式
4. 若开过自启：托盘取消勾选，或删除上面对应的注册表项

没有写注册表安装信息、没有系统服务，删目录即干净卸载。

---

## 七、二次开发

### 改外观

`index.html` 顶部 `:root` 集中了配色，改这几个变量就能换毛色：

```css
:root{
  --fur:#C7C9CF;        /* 毛色底 */
  --fur-shade:#3B3D44;  /* 虎斑 / 胡须 / 指甲 */
  --cream:#FDFDFF;      /* 白围脖、白手套 */
  --pink:#F2A9B8;       /* 耳内、腮红 */
  --ink:#232329;        /* 眼睛 */
  --ground:150px;       /* 站立高度（桌面模式被 html.desktop 覆盖为 6px） */
}
```

造型本身是文件中部那段 `<svg id="catSvg" viewBox="0 4 200 196">`，坐标都在 viewBox 内，
直接用浏览器 DevTools 改 `d` 属性最直观。

### 改行为

状态机集中在 `index.html` 底部的 IIFE 里：

```
idle / chase / catch / sleep / drag / air / eat   ← S.mode
S.typing  ← 打字模仿（叠加态，不占用 mode）
```

`setMode(mode)` 统一切换 CSS class；动画都在 `<style>` 里，改 `@keyframes` 即可。

### 改输入监听

`desktop/main.js`：

- `startInputHook()` —— 启动 uiohook，节流 16 ms 后 IPC 推给渲染层
- `KEYMAP` / `SHIFTED` / `keyToChar()` —— 键码转字符（libuiohook 的 VC_ 码）
- 右键菜单与托盘菜单都在文件里，新增项照着 `Menu.buildFromTemplate` 加即可

### 调试小技巧

- 想看桌面模式的透明效果：打开 `index.html?desktop=1`
- 临时关掉穿透、方便点选元素：把 `main.js` 里 `setIgnoreMouseEvents(true, ...)` 改成 `false`

---

## 八、常见问题

| 现象 | 原因 / 解决 |
|---|---|
| 双击 `启动李白.cmd` 没反应 | 检查是否继承了 `ELECTRON_RUN_AS_NODE`；命令行里跑一次看报错 |
| 报 `app.requestSingleInstanceLock is not a function` | 同上，electron 被当成 Node 跑了 |
| `node_modules/electron/dist` 不存在 | `postinstall` 下载失败，按 3.2 手动补二进制 |
| 桌面出现整块黑底 / 挡住一切 | 透明窗口合成异常。按 `Ctrl+Alt+Q` 退出，把 `main.js` 里 `app.disableHardwareAcceleration()` 打开后重试 |
| 打字时没反应 | ① 右键菜单「模仿打字 / 点击」是否勾选；② 部分安全软件会拦全局钩子；③ 以管理员权限运行的窗口（任务管理器等）收不到 |
| 看不到飘出的字母 | 确认版本已更新（3 秒停留），并检查是否同时开了「睡觉」状态 |
| 猫不追鼠标 | 设计如此：启动默认不跟随，右键菜单 / 托盘里的「跟着鼠标跑」可开启 |
| 锁屏 / 待机后宠物失灵 | 已修：①主进程监听 `unlock-screen`/`resume`，恢复时 hide→show 强制 Windows 重新注册穿透窗口；②**主进程自己按光标位置做命中检测（180ms 看门狗）**，不再依赖页面 pointermove，穿透状态卡死能自愈；③渲染层 `resync` 清理拖拽状态、重测尺寸、重启动画循环；④2.5s 心跳兜底 rAF 被挂起 |
| 偶尔卡死、拖不动 | 已修：`frame()` 现在容错（单帧异常不会让主循环停摆）；拖拽增加窗口级 pointerup / 失焦兜底，指针在窗口外抬起也能正常收尾；悬停判定改为纯计算，不再每次移动都强制重排 |
| 快捷方式图标是白的 | 图标缓存问题，改一下快捷方式名称或重启资源管理器 |
| 中文快捷方式名乱码 | PowerShell 脚本必须存为 UTF-8 with BOM（或用 base64 传中文） |

---

## 九、技术说明

### 窗口

`BrowserWindow` 用 `transparent: true` + `frame: false` + `alwaysOnTop` + `skipTaskbar`，
铺满主显示器**工作区**（`screen.getPrimaryDisplay().workArea`，避开任务栏）。

### 鼠标穿透

全屏透明窗口默认会挡住整个桌面，所以：

1. 启动时 `setIgnoreMouseEvents(true, { forward: true })` —— 点击全部穿透，但仍能收到 `mousemove`
2. 渲染层用 `cat.getBoundingClientRect()` 判断光标是否落在猫身上，通过 IPC 通知主进程
3. 命中时关闭穿透，猫才能被点击、拖拽；移开后恢复穿透

`forward: true` 是关键：没有它，穿透状态下连鼠标移动都收不到，猫就无法感知光标。

### 全局输入监听

`uiohook-napi`（N-API 预编译）在主进程安装 `WH_KEYBOARD_LL` / `WH_MOUSE_LL` 钩子：

```
keydown  → KEYMAP 映射成字符 → IPC('pet:input', 'k', 'a')
mousedown→ IPC('pet:input', 'm', '2')   // 1=左 2=右 3=中
```

渲染层收到后：`k` 进入打字态（低头、敲爪、蹦字母），`m` 只抖对应侧的耳朵。

### 隐私

- 字符**只用于在屏幕上绘制**，不写日志、不落盘、不发网络请求
- 关闭「模仿打字 / 点击」后，`keydown` 处理器直接 return，连键码都不解析
- 输入监听只影响当前用户会话，不注入、不修改任何输入

### 版本

| 组件 | 版本 |
|---|---|
| Electron | 45.6.0 |
| uiohook-napi | 1.5.5 |
| Node.js（构建用） | 22.22.2 |

---

## 十、许可

项目代码可自由使用、修改、分发。
Electron 及其运行时组件遵循 MIT / Chromium 相关许可，随包附带
`LICENSE`、`LICENSES.chromium.html`，分发时请一并保留。
