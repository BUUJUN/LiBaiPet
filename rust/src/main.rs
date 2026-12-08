#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::atomic::{AtomicBool, Ordering};
use tao::dpi::{PhysicalPosition, PhysicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::{WebView, WebViewBuilder};

use windows::Win32::Foundation::RECT;
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

const HTML: &str = include_str!("../../index.html");
const SHIM: &str = include_str!("shim.js");

static CTRL_DOWN: AtomicBool = AtomicBool::new(false);
static ALT_DOWN: AtomicBool = AtomicBool::new(false);

#[derive(Debug)]
enum UserEvent {
    Ipc(String),
    Input(String, String),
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

    // 先全穿透，等页面报告鼠标悬停在猫身上再关掉
    let _ = window.set_ignore_cursor_events(true);

    let ipc_proxy = proxy.clone();
    let webview: WebView = WebViewBuilder::new()
        .with_html(HTML)
        .with_initialization_script(SHIM)
        .with_ipc_handler(move |req| {
            let _ = ipc_proxy.send_event(UserEvent::Ipc(req.body().to_string()));
        })
        .build(&window)?;

    // 全局键鼠钩子（低层 WH_KEYBOARD_LL / WH_MOUSE_LL）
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

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Ipc(msg)) => {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&msg) {
                    match v.get("cmd").and_then(|c| c.as_str()).unwrap_or("") {
                        "over" => {
                            let over = v.get("v").and_then(|x| x.as_bool()).unwrap_or(false);
                            let _ = window.set_ignore_cursor_events(!over);
                        }
                        "quit" => *control_flow = ControlFlow::Exit,
                        "menu" => {
                            // TODO: 原生右键菜单
                        }
                        _ => {}
                    }
                }
            }
            Event::UserEvent(UserEvent::Quit) => *control_flow = ControlFlow::Exit,
            Event::UserEvent(UserEvent::Input(kind, data)) => {
                let payload = serde_json::json!({ "kind": kind, "data": data });
                let js = format!("window.__petEmit('input', {})", payload);
                let _ = webview.evaluate_script(&js);
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control_flow = ControlFlow::Exit,
            _ => {}
        }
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
