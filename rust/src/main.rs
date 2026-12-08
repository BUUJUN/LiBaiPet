#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use muda::{CheckMenuItem, ContextMenu, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tao::dpi::{PhysicalPosition, PhysicalSize};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Window, WindowBuilder};
use tray_icon::{TrayIcon, TrayIconBuilder, TrayIconEvent};
use wry::{WebView, WebViewBuilder};

use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, SystemParametersInfoW, SM_CXSCREEN, SM_CYSCREEN,
    SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

const HTML: &str = include_str!("../../index.html");
const SHIM: &str = include_str!("shim.js");
const ICON_PNG: &[u8] = include_bytes!("../../desktop/assets/app.png");

static CTRL_DOWN: AtomicBool = AtomicBool::new(false);
static ALT_DOWN: AtomicBool = AtomicBool::new(false);

#[derive(Debug)]
enum UserEvent {
    Ipc(String),
    Input(String, String),
    Menu(String),
    Tray,
    Hit,
    Quit,
}

/* ---------------- 系统信息 ---------------- */

fn work_area() -> (i32, i32, i32, i32) {
    let mut r = RECT::default();
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut r as *mut _ as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
    };
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if ok && w > 100 && h > 100 {
        return (r.left, r.top, w, h);
    }
    let (sw, sh) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    (0, 0, sw.max(800), sh.max(600))
}

fn cursor_pos() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe { let _ = GetCursorPos(&mut p); }
    (p.x, p.y)
}

fn hwnd_of(window: &Window) -> isize {
    match window.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(w)) => w.hwnd.get() as isize,
        _ => 0,
    }
}

/* ---------------- 图标 / 菜单 ---------------- */

fn load_icon() -> Option<tray_icon::Icon> {
    let dec = png::Decoder::new(std::io::Cursor::new(ICON_PNG));
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width, info.height);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    match info.color_type {
        png::ColorType::Rgba => rgba.extend_from_slice(&buf[..(w * h * 4) as usize]),
        png::ColorType::Rgb => {
            for px in buf[..(w * h * 3) as usize].chunks(3) {
                rgba.extend_from_slice(px);
                rgba.push(255);
            }
        }
        _ => return None,
    }
    tray_icon::Icon::from_rgba(rgba, w, h).ok()
}

fn build_context_menu() -> Menu {
    let menu = Menu::new();
    let _ = menu.append(&MenuItem::with_id("feed", "喂小鱼干", true, None));
    let _ = menu.append(&MenuItem::with_id("pet", "摸摸头", true, None));
    let _ = menu.append(&MenuItem::with_id("sleep", "睡觉 / 起床", true, None));

    let skin = Submenu::with_id("skin_sub", "形象", true);
    let _ = skin.append(&MenuItem::with_id("skin_lihua", "灰狸花（李白）", true, None));
    let _ = skin.append(&MenuItem::with_id("skin_capoo", "Capoo（猫猫虫）", true, None));
    let _ = menu.append(&skin);

    let scale = Submenu::with_id("scale_sub", "尺寸", true);
    let _ = scale.append(&MenuItem::with_id("scale_s", "小", true, None));
    let _ = scale.append(&MenuItem::with_id("scale_m", "中（默认）", true, None));
    let _ = scale.append(&MenuItem::with_id("scale_l", "大", true, None));
    let _ = menu.append(&scale);

    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&CheckMenuItem::with_id("top", "总在最前", true, true, None));
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&MenuItem::with_id("quit", "退出", true, None));
    menu
}

fn build_tray_menu() -> Menu {
    let menu = Menu::new();
    let _ = menu.append(&MenuItem::with_id("t_show", "显示 / 隐藏", true, None));
    let _ = menu.append(&MenuItem::with_id("t_come", "叫它过来", true, None));
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&CheckMenuItem::with_id("t_auto", "开机自动启动", true, is_autostart(), None));
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&MenuItem::with_id("t_quit", "退出", true, None));
    menu
}

/* ---------------- 开机自启 ---------------- */

fn is_autostart() -> bool {
    std::process::Command::new("reg")
        .args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "LiBaiPet"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn set_autostart(on: bool) {
    let Ok(p) = std::env::current_exe() else { return };
    if on {
        let _ = std::process::Command::new("reg")
            .args([
                "add", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v", "LiBaiPet", "/t", "REG_SZ",
                "/d", &format!("\"{}\"", p.display()), "/f",
            ])
            .output();
    } else {
        let _ = std::process::Command::new("reg")
            .args([
                "delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v", "LiBaiPet", "/f",
            ])
            .output();
    }
}

/* ---------------- 输入钩子线程 ---------------- */

fn spawn_input_hook(proxy: EventLoopProxy<UserEvent>) {
    std::thread::spawn(move || {
        let _ = rdev::listen(move |ev| {
            use rdev::{EventType, Key};
            match ev.event_type {
                EventType::KeyPress(Key::ControlLeft) | EventType::KeyPress(Key::ControlRight) => {
                    CTRL_DOWN.store(true, Ordering::Relaxed)
                }
                EventType::KeyRelease(Key::ControlLeft) | EventType::KeyRelease(Key::ControlRight) => {
                    CTRL_DOWN.store(false, Ordering::Relaxed)
                }
                EventType::KeyPress(Key::Alt) | EventType::KeyPress(Key::AltGr) => {
                    ALT_DOWN.store(true, Ordering::Relaxed)
                }
                EventType::KeyRelease(Key::Alt) | EventType::KeyRelease(Key::AltGr) => {
                    ALT_DOWN.store(false, Ordering::Relaxed)
                }
                EventType::KeyPress(Key::KeyQ)
                    if CTRL_DOWN.load(Ordering::Relaxed) && ALT_DOWN.load(Ordering::Relaxed) =>
                {
                    let _ = proxy.send_event(UserEvent::Quit);
                }
                EventType::KeyPress(k) => {
                    if let Some(ch) = key_to_char(k) {
                        let _ = proxy.send_event(UserEvent::Input("k".into(), ch));
                    }
                }
                EventType::ButtonPress(b) => {
                    let id = match b {
                        rdev::Button::Left => "1",
                        rdev::Button::Right => "2",
                        _ => "3",
                    };
                    let _ = proxy.send_event(UserEvent::Input("m".into(), id.into()));
                }
                _ => {}
            }
        });
    });
}

fn key_to_char(k: rdev::Key) -> Option<String> {
    use rdev::Key::*;
    let s = match k {
        KeyA => "a", KeyB => "b", KeyC => "c", KeyD => "d", KeyE => "e",
        KeyF => "f", KeyG => "g", KeyH => "h", KeyI => "i", KeyJ => "j",
        KeyK => "k", KeyL => "l", KeyM => "m", KeyN => "n", KeyO => "o",
        KeyP => "p", KeyQ => "q", KeyR => "r", KeyS => "s", KeyT => "t",
        KeyU => "u", KeyV => "v", KeyW => "w", KeyX => "x", KeyY => "y", KeyZ => "z",
        Num0 => "0", Num1 => "1", Num2 => "2", Num3 => "3", Num4 => "4",
        Num5 => "5", Num6 => "6", Num7 => "7", Num8 => "8", Num9 => "9",
        Space => " ",
        _ => return None,
    };
    Some(s.to_string())
}

fn cmd_js(name: &str, payload: &str) -> String {
    format!(
        "window.__petEmit('command', {})",
        serde_json::json!({ "name": name, "payload": payload })
    )
}

/* ---------------- 主流程 ---------------- */

fn main() -> wry::Result<()> {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let (l, t, w, h) = work_area();

    let window = WindowBuilder::new()
        .with_title("李白桌面猫")
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top(true)
        .with_resizable(false)
        .with_position(PhysicalPosition::new(l, t))
        .with_inner_size(PhysicalSize::new(w, h))
        .build(&event_loop)
        .expect("window");

    let _ = window.set_ignore_cursor_events(true);

    let mut booted = false;
    let mut webview: Option<WebView> = None;
    let mut menu_opt: Option<Menu> = None;
    let mut tray_opt: Option<TrayIcon> = None;

    let mut cat_rect = (0i32, 0i32, 0i32, 0i32);
    let mut dragging = false;
    let mut ignoring = true;
    let mut last_top = Instant::now();

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        /* WebView2 必须在事件循环启动之后创建 */
        if matches!(event, Event::NewEvents(StartCause::Init)) && !booted {
            booted = true;

            let dir = std::env::var("LOCALAPPDATA")
                .map(|p| std::path::PathBuf::from(p).join("LiBaiPet").join("EBWebView"))
                .unwrap_or_else(|_| std::path::PathBuf::from("EBWebView"));
            let _ = std::fs::create_dir_all(&dir);
            let ctx: &'static mut wry::WebContext =
                Box::leak(Box::new(wry::WebContext::new(Some(dir))));

            unsafe {
                use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            }
            #[cfg(debug_assertions)]
            eprintln!("DBG before webview build");
            let ipc = proxy.clone();
            webview = WebViewBuilder::with_web_context(ctx)
                .with_transparent(true)
                .with_html(HTML)
                .with_initialization_script(SHIM)
                .with_ipc_handler(move |req| {
                    let _ = ipc.send_event(UserEvent::Ipc(req.body().to_string()));
                })
                .build(&window)
                .ok();
            #[cfg(debug_assertions)]
            eprintln!("DBG after webview build: {}", webview.is_some());

            let m = build_context_menu();
            let mp = proxy.clone();
            MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
                let _ = mp.send_event(UserEvent::Menu(e.id().0.clone()));
            }));
            menu_opt = Some(m);

            let tm = build_tray_menu();
            let tp = proxy.clone();
            TrayIconEvent::set_event_handler(Some(move |_| {
                let _ = tp.send_event(UserEvent::Tray);
            }));
            tray_opt = load_icon().and_then(|icon| {
                TrayIconBuilder::new()
                    .with_menu(Box::new(tm))
                    .with_tooltip("李白 · 桌面猫")
                    .with_icon(icon)
                    .build()
                    .ok()
            });

            spawn_input_hook(proxy.clone());

            let hp = proxy.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_millis(200));
                if hp.send_event(UserEvent::Hit).is_err() {
                    break;
                }
            });
        }

        match event {
            Event::UserEvent(UserEvent::Ipc(msg)) => {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&msg) {
                    match v.get("cmd").and_then(|c| c.as_str()).unwrap_or("") {
                        "over" => {
                            let over = v.get("v").and_then(|x| x.as_bool()).unwrap_or(false);
                            ignoring = !over;
                            let _ = window.set_ignore_cursor_events(ignoring);
                        }
                        "rect" => {
                            if let Some(r) = v.get("v") {
                                let g = |k: &str| r.get(k).and_then(|x| x.as_i64()).unwrap_or(0) as i32;
                                cat_rect = (g("l"), g("t"), g("w"), g("h"));
                            }
                        }
                        "drag" => dragging = v.get("v").and_then(|x| x.as_bool()).unwrap_or(false),
                        "menu" => {
                            let (cx, cy) = cursor_pos();
                            let hwnd = hwnd_of(&window);
                            if hwnd != 0 {
                                if let Some(m) = menu_opt.as_ref() {
                                    unsafe {
                                        m.show_context_menu_for_hwnd(
                                            hwnd,
                                            Some(muda::dpi::Position::Physical(
                                                muda::dpi::PhysicalPosition::new(cx, cy),
                                            )),
                                        );
                                    }
                                }
                            }
                        }
                        "quit" => *control_flow = ControlFlow::Exit,
                        _ => {}
                    }
                }
            }

            Event::UserEvent(UserEvent::Menu(id)) => {
                let run_js = |js: String| {
                    if let Some(wv) = webview.as_ref() {
                        let _ = wv.evaluate_script(&js);
                    }
                };
                match id.as_str() {
                    "feed" => run_js(cmd_js("feed", "")),
                    "pet" => run_js(cmd_js("pet", "")),
                    "sleep" => run_js(cmd_js("sleep", "")),
                    "skin_lihua" => run_js(cmd_js("skin", "lihua")),
                    "skin_capoo" => run_js(cmd_js("skin", "capoo")),
                    "scale_s" => run_js(cmd_js("scale", "0.8")),
                    "scale_m" => run_js(cmd_js("scale", "1")),
                    "scale_l" => run_js(cmd_js("scale", "1.3")),
                    "top" => window.set_always_on_top(!window.is_always_on_top()),
                    "quit" | "t_quit" => *control_flow = ControlFlow::Exit,
                    "t_show" => window.set_visible(!window.is_visible()),
                    "t_come" => {
                        let (cx, _) = cursor_pos();
                        let (wl, _, _, _) = work_area();
                        run_js(cmd_js("come", &(cx - wl).to_string()));
                    }
                    "t_auto" => set_autostart(!is_autostart()),
                    _ => {}
                }
            }

            Event::UserEvent(UserEvent::Tray) => {
                if !window.is_visible() {
                    window.set_visible(true);
                }
            }

            Event::UserEvent(UserEvent::Hit) => {
                #[cfg(debug_assertions)]
                {
                    use std::sync::atomic::AtomicU32;
                    static N: AtomicU32 = AtomicU32::new(0);
                    let n = N.fetch_add(1, Ordering::Relaxed);
                    if n % 5 == 0 {
                        eprintln!("T{} visible={} pos={:?} rect={:?}", n, window.is_visible(), window.outer_position(), cat_rect);
                    }
                }
                if !dragging && cat_rect.2 > 0 {
                    let (cx, cy) = cursor_pos();
                    let (wl, wt, _, _) = work_area();
                    let pad = 10;
                    let lx = wl + cat_rect.0 - pad;
                    let ty = wt + cat_rect.1 - pad;
                    let over = cx >= lx
                        && cx <= lx + cat_rect.2 + pad * 2
                        && cy >= ty
                        && cy <= ty + cat_rect.3 + pad * 2;
                    if over && ignoring {
                        ignoring = false;
                        let _ = window.set_ignore_cursor_events(false);
                    } else if !over && !ignoring {
                        ignoring = true;
                        let _ = window.set_ignore_cursor_events(true);
                    }
                }
                if last_top.elapsed() > Duration::from_secs(5) {
                    last_top = Instant::now();
                    if window.is_always_on_top() {
                        window.set_always_on_top(false);
                        window.set_always_on_top(true);
                    }
                }
            }

            Event::UserEvent(UserEvent::Quit) => *control_flow = ControlFlow::Exit,

            Event::UserEvent(UserEvent::Input(kind, data)) => {
                if let Some(wv) = webview.as_ref() {
                    let payload = serde_json::json!({ "kind": kind, "data": data });
                    let _ = wv.evaluate_script(&format!("window.__petEmit('input', {})", payload));
                }
            }

            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                *control_flow = ControlFlow::Exit
            }
            _ => {}
        }

        let _ = (&tray_opt, &menu_opt);
    });
}
