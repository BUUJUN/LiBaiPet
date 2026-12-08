#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use muda::{CheckMenuItem, ContextMenu, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tao::dpi::{PhysicalPosition, PhysicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{Window, WindowBuilder};
use tray_icon::{TrayIcon, TrayIconBuilder, TrayIconEvent};
use wry::{WebView, WebViewBuilder};

use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, SystemParametersInfoW, SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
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
    HitCheck,
    Quit,
}

fn work_area() -> (i32, i32, i32, i32) {
    let mut r = RECT::default();
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut r as *mut _ as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    (r.left, r.top, r.right - r.left, r.bottom - r.top)
}

fn hwnd_of(window: &Window) -> isize {
    match window.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(w)) => w.hwnd.get() as isize,
        _ => 0,
    }
}

fn cursor_pos() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe { let _ = GetCursorPos(&mut p); }
    (p.x, p.y)
}

fn load_icon() -> Option<tray_icon::Icon> {
    let dec = png::Decoder::new(std::io::Cursor::new(ICON_PNG));
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let w = info.width;
    let h = info.height;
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

fn autostart_path() -> Option<std::path::PathBuf> {
    std::env::current_exe().ok()
}

fn is_autostart() -> bool {
    std::process::Command::new("reg")
        .args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "LiBaiPet"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn set_autostart(on: bool) {
    if let Some(p) = autostart_path() {
        if on {
            let _ = std::process::Command::new("reg")
                .args([
                    "add",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v", "LiBaiPet", "/t", "REG_SZ",
                    "/d", &format!("\"{}\"", p.display()),
                    "/f",
                ])
                .output();
        } else {
            let _ = std::process::Command::new("reg")
                .args([
                    "delete",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v", "LiBaiPet", "/f",
                ])
                .output();
        }
    }
}

fn cmd_js(name: &str, payload: &str) -> String {
    format!(
        "window.__petEmit('command', {})",
        serde_json::json!({ "name": name, "payload": payload })
    )
}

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

    /* WebView2 的缓存放到 LOCALAPPDATA，避免污染安装目录、也避免 Program Files 无写权限 */
    let data_dir = std::env::var("LOCALAPPDATA")
        .map(|p| std::path::PathBuf::from(p).join("LiBaiPet").join("EBWebView"))
        .unwrap_or_else(|_| std::path::PathBuf::from("EBWebView"));
    let _ = std::fs::create_dir_all(&data_dir);

    /* WebContext 需要活到 webview 结束，用 Box::leak 拿一个 'static 引用 */
    let web_context: &'static mut wry::WebContext =
        Box::leak(Box::new(wry::WebContext::new(Some(data_dir))));

    let ipc_proxy = proxy.clone();
    let webview: WebView = WebViewBuilder::with_web_context(web_context)
        .with_html(HTML)
        .with_initialization_script(SHIM)
        .with_ipc_handler(move |req| {
            let _ = ipc_proxy.send_event(UserEvent::Ipc(req.body().to_string()));
        })
        .build(&window)?;

    /* ---------- 右键菜单 ---------- */
    let menu = build_context_menu();
    let menu_proxy = proxy.clone();
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
        let _ = menu_proxy.send_event(UserEvent::Menu(e.id().0.clone()));
    }));

    /* ---------- 托盘 ---------- */
    let tray_menu = build_tray_menu();
    let tray_proxy = proxy.clone();
    TrayIconEvent::set_event_handler(Some(move |_e| {
        let _ = tray_proxy.send_event(UserEvent::Tray);
    }));
    let tray: Option<TrayIcon> = load_icon().and_then(|icon| {
        TrayIconBuilder::new()
            .with_menu(Box::new(tray_menu))
            .with_tooltip("李白 · 桌面猫")
            .with_icon(icon)
            .build()
            .ok()
    });

    /* ---------- 全局键鼠钩子 ---------- */
    let hook_proxy = proxy.clone();
    std::thread::spawn(move || {
        let _ = rdev::listen(move |ev| {
            use rdev::{EventType, Key};
            match ev.event_type {
                EventType::KeyPress(Key::ControlLeft) | EventType::KeyPress(Key::ControlRight) => {
                    CTRL_DOWN.store(true, Ordering::Relaxed);
                }
                EventType::KeyRelease(Key::ControlLeft) | EventType::KeyRelease(Key::ControlRight) => {
                    CTRL_DOWN.store(false, Ordering::Relaxed);
                }
                EventType::KeyPress(Key::Alt) | EventType::KeyPress(Key::AltGr) => {
                    ALT_DOWN.store(true, Ordering::Relaxed);
                }
                EventType::KeyRelease(Key::Alt) | EventType::KeyRelease(Key::AltGr) => {
                    ALT_DOWN.store(false, Ordering::Relaxed);
                }
                EventType::KeyPress(Key::KeyQ)
                    if CTRL_DOWN.load(Ordering::Relaxed) && ALT_DOWN.load(Ordering::Relaxed) =>
                {
                    let _ = hook_proxy.send_event(UserEvent::Quit);
                }
                EventType::KeyPress(k) => {
                    if let Some(ch) = key_to_char(k) {
                        let _ = hook_proxy.send_event(UserEvent::Input("k".into(), ch));
                    }
                }
                EventType::ButtonPress(b) => {
                    let id = match b {
                        rdev::Button::Left => "1",
                        rdev::Button::Right => "2",
                        _ => "3",
                    };
                    let _ = hook_proxy.send_event(UserEvent::Input("m".into(), id.into()));
                }
                _ => {}
            }
        });
    });

    /* ---------- 命中看门狗：不依赖页面事件 ---------- */
    let hit_proxy = proxy.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(200));
        if hit_proxy.send_event(UserEvent::HitCheck).is_err() {
            break;
        }
    });

    // 猫在窗口内的矩形（页面上报）
    let mut cat_rect = (0i32, 0i32, 0i32, 0i32);
    let mut dragging = false;
    let mut ignoring = true;
    let mut last_topmost = Instant::now();

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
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
                                unsafe {
                                    menu.show_context_menu_for_hwnd(
                                        hwnd,
                                        Some(muda::dpi::Position::Physical(
                                            muda::dpi::PhysicalPosition::new(cx, cy),
                                        )),
                                    );
                                }
                            }
                        }
                        "quit" => *control_flow = ControlFlow::Exit,
                        _ => {}
                    }
                }
            }
            Event::UserEvent(UserEvent::Menu(id)) => match id.as_str() {
                "feed" => { let _ = webview.evaluate_script(&cmd_js("feed", "")); }
                "pet" => { let _ = webview.evaluate_script(&cmd_js("pet", "")); }
                "sleep" => { let _ = webview.evaluate_script(&cmd_js("sleep", "")); }
                "skin_lihua" => { let _ = webview.evaluate_script(&cmd_js("skin", "lihua")); }
                "skin_capoo" => { let _ = webview.evaluate_script(&cmd_js("skin", "capoo")); }
                "scale_s" => { let _ = webview.evaluate_script(&cmd_js("scale", "0.8")); }
                "scale_m" => { let _ = webview.evaluate_script(&cmd_js("scale", "1")); }
                "scale_l" => { let _ = webview.evaluate_script(&cmd_js("scale", "1.3")); }
                "top" => {
                    let on = window.is_always_on_top();
                    window.set_always_on_top(!on);
                }
                "quit" | "t_quit" => *control_flow = ControlFlow::Exit,
                "t_show" => {
                    window.set_visible(!window.is_visible());
                }
                "t_come" => {
                    let (cx, _) = cursor_pos();
                    let (wl, _, _, _) = work_area();
                    let _ = webview.evaluate_script(&cmd_js("come", &(cx - wl).to_string()));
                }
                "t_auto" => set_autostart(!is_autostart()),
                _ => {}
            },
            Event::UserEvent(UserEvent::Tray) => {
                if !window.is_visible() {
                    window.set_visible(true);
                }
            }
            Event::UserEvent(UserEvent::HitCheck) => {
                /* 每 200ms 用真实光标位置纠正穿透状态，锁屏/唤醒后能自愈 */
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
                /* 每 5 秒重新声明一次置顶，防止唤醒后被系统降级 */
                if last_topmost.elapsed() > Duration::from_secs(5) {
                    last_topmost = Instant::now();
                    if window.is_always_on_top() {
                        window.set_always_on_top(false);
                        window.set_always_on_top(true);
                    }
                }
            }
            Event::UserEvent(UserEvent::Quit) => *control_flow = ControlFlow::Exit,
            Event::UserEvent(UserEvent::Input(kind, data)) => {
                let payload = serde_json::json!({ "kind": kind, "data": data });
                let _ = webview.evaluate_script(&format!("window.__petEmit('input', {})", payload));
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                *control_flow = ControlFlow::Exit
            }
            _ => {}
        }

        // 保持 tray 存活
        let _ = &tray;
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
