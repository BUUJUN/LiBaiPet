# 李白桌面猫 · Rust 版

> ## ⚠️ 当前状态：未跑通（2026-12-08）
>
> 窗口能创建（透明、置顶、铺满工作区），但 **WebView2 初始化会死锁**，
> 页面始终不加载，所以看不到猫。已用最小页面 `<h1>hi</h1>` 复现，排除 HTML 原因。
>
> 卡点是 `WebViewBuilder::build()` 内部调用
> `CreateCoreWebView2EnvironmentWithOptions` 后一直等待回调；
> 已尝试：事件循环外创建 / `StartCause::Init` 内创建 / 显式 `CoInitializeEx` /
> 替换 HTML —— 均无改善。
>
> 最可能的原因是 **Windows GNU 工具链 + webview2-com-sys 0.28** 的组合，
> 需要在 **MSVC 工具链**下复验（Tauri/wry 官方只支持 MSVC）。
>
> 结论：这个版本目前**不能替代 Electron 版使用**，仅作技术验证留档。

用 Rust + WebView2 重写的桌面宠物外壳，**渲染层完全复用 `../index.html`**（编译期 `include_str!` 嵌入，单文件运行时）。

## 现状

| 项目 | 状态 |
|---|---|
| 透明无边框置顶窗口（铺满工作区） | ✅ |
| 载入现有 index.html + 注入 `petAPI` 桥 | ✅ |
| 鼠标穿透（页面 hover 上报 → `set_ignore_cursor_events`） | ✅ |
| 全局键鼠钩子（rdev，低层 hook） | ✅ |
| 打字/点击 → 页面反应 | ✅ |
| Ctrl+Alt+Q 退出 | ✅ |
| 右键菜单（muda） | ✅ 喂食/摸摸/睡觉/形象/尺寸/置顶/退出 |
| 托盘图标（tray-icon） | ✅ 显示隐藏 / 叫它过来 / 开机自启 / 退出 |
| 开机自启 | ✅ 写 `HKCU\...\Run`，托盘可开关 |
| 锁屏自愈 | ✅ 200ms 命中看门狗 + 5s 重新置顶 |

体积：**1.0 MB**（exe）+ **159 KB**（WebView2Loader.dll），内存约 24 MB。
WebView2 缓存写到 `%LOCALAPPDATA%\LiBaiPet`，安装目录保持干净。
对照 Electron 版：280 MB / 368 MB。

## 构建

```bash
# 1. 需要 Rust（本机用的是 GNU 工具链，免管理员）
rustup toolchain install stable-x86_64-pc-windows-gnu

# 2. Windows GNU 目标需要 dlltool（MSYS2 binutils 里的）
#    放到 PATH 里即可，例如 <binutils>/mingw64/bin
#    https://repo.msys2.org/mingw/mingw64/mingw-w64-x86_64-binutils-*
#    同时需要它的运行时 DLL：libz-1 / libintl-8 / libiconv-2 / libzstd

# 3. 编译
cargo build --release

# 4. WebView2Loader.dll 必须和 exe 同目录
#    可从 webview2-com-sys crate 里取：
#    ~/.cargo/registry/src/*/webview2-com-sys-0.28.0/x64/WebView2Loader.dll
```

有 MSVC 生成工具时可直接用默认的 msvc 目标，不需要 dlltool。

## 结构

- `src/main.rs`：窗口、WebView、IPC、全局钩子、退出快捷键
- `src/shim.js`：注入页面的 `window.petAPI` 实现（对接 `window.ipc.postMessage`）
- `src/../index.html`：与 Electron 版共用同一份渲染层（`include_str!("../../index.html")`）
