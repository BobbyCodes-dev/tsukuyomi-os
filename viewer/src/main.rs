//! tsukuyomi-view — minimal native webview window host for Tsukuyomi OS.
//!
//! Uses wry (Tauri's webview engine) + tao to open a frameless native window
//! around a web module (e.g. the OSINT dashboard served on localhost).
//!
//! Usage:
//!   tsukuyomi-view --url http://127.0.0.1:3178 [--title "…"]
//!                  [--width 1440] [--height 900] [--bordered] [--maximized]
//!
//! While the window is focused: ESC or Ctrl+Q closes it. On KDE/GNOME you can
//! still move a frameless window with Alt+drag / Meta+drag.

use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

#[derive(Debug, Clone, Copy)]
enum UserEvent {
    Close,
}

struct Args {
    url: String,
    title: String,
    width: f64,
    height: f64,
    decorated: bool,
    maximized: bool,
}

fn parse_args() -> Args {
    let mut args = Args {
        url: "http://127.0.0.1:3178".to_string(),
        title: "Tsukuyomi OS".to_string(),
        width: 1440.0,
        height: 900.0,
        decorated: false,
        maximized: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        match flag.as_str() {
            "--url" => {
                if let Some(v) = it.next() {
                    args.url = v;
                }
            }
            "--title" => {
                if let Some(v) = it.next() {
                    args.title = v;
                }
            }
            "--width" => {
                if let Some(v) = it.next().and_then(|v| v.parse().ok()) {
                    args.width = v;
                }
            }
            "--height" => {
                if let Some(v) = it.next().and_then(|v| v.parse().ok()) {
                    args.height = v;
                }
            }
            "--bordered" => args.decorated = true,
            "--maximized" => args.maximized = true,
            "--help" | "-h" => {
                println!(
                    "tsukuyomi-view — native webview window for Tsukuyomi OS modules\n\n\
                     OPTIONS:\n  \
                     --url <url>       URL to load (default: http://127.0.0.1:3178)\n  \
                     --title <text>    window title (default: Tsukuyomi OS)\n  \
                     --width <px>      initial width (default: 1440)\n  \
                     --height <px>     initial height (default: 900)\n  \
                     --bordered        draw window decorations (default: frameless)\n  \
                     --maximized       open maximized\n\n\
                     KEYS: ESC or Ctrl+Q closes the window."
                );
                std::process::exit(0);
            }
            other => {
                eprintln!("unknown flag: {other} (try --help)");
                std::process::exit(2);
            }
        }
    }
    args
}

// Injected at document start: ESC / Ctrl+Q asks the host window to close.
// Captured in the capture phase so page handlers can't swallow it.
const CLOSE_KEYS_JS: &str = r#"
window.addEventListener('keydown', (e) => {
  const close = e.key === 'Escape' || ((e.ctrlKey || e.metaKey) && (e.key === 'q' || e.key === 'Q'));
  if (close) {
    e.preventDefault();
    e.stopPropagation();
    window.ipc.postMessage('tsukuyomi:close');
  }
}, true);
"#;

fn main() {
    let args = parse_args();

    // WebKit's DMABUF renderer renders blank/black on some X11/VM/GPU setups.
    // The software path is slower but always correct, so prefer it unless the
    // user explicitly opted into hardware rendering.
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none()
        && std::env::var_os("WEBKIT_FORCE_DMABUF_RENDERER").is_none()
    {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }

    let mut loop_builder = EventLoopBuilder::<UserEvent>::with_user_event();
    let event_loop = loop_builder.build();
    let proxy = event_loop.create_proxy();

    let mut builder = WindowBuilder::new()
        .with_title(&args.title)
        .with_inner_size(LogicalSize::new(args.width, args.height))
        .with_decorations(args.decorated);
    if args.maximized {
        builder = builder.with_maximized(true);
    }
    let window = match builder.build(&event_loop) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("tsukuyomi-view: failed to create window: {e}");
            std::process::exit(1);
        }
    };
    window.set_min_inner_size(Some(LogicalSize::new(960.0, 600.0)));

    let webview = {
        let builder = WebViewBuilder::new()
            .with_url(&args.url)
            .with_initialization_script(CLOSE_KEYS_JS)
            .with_ipc_handler(move |request: wry::http::Request<String>| {
                if std::env::var_os("TSUKUYOMI_VIEW_DEBUG").is_some() {
                    eprintln!("[tsukuyomi-view] ipc: {:?}", request.body());
                }
                if request.body().trim() == "tsukuyomi:close" {
                    let _ = proxy.send_event(UserEvent::Close);
                }
            });
        // On Linux, embed into the tao window's GTK vbox (the supported path —
        // matches wry's own examples). `build(&window)` takes an X11-reparent
        // path that renders blank on some desktops. Other platforms use the
        // direct builder.
        #[cfg(target_os = "linux")]
        {
            use tao::platform::unix::WindowExtUnix;
            use wry::WebViewBuilderExtUnix;
            let vbox = window
                .default_vbox()
                .expect("tao window has a default vbox on Linux");
            builder.build_gtk(vbox)
        }
        #[cfg(not(target_os = "linux"))]
        {
            builder.build(&window)
        }
    };
    let webview = match webview {
        Ok(wv) => wv,
        Err(e) => {
            eprintln!("tsukuyomi-view: failed to create webview: {e}");
            std::process::exit(1);
        }
    };

    // Keep the webview alive for the lifetime of the event loop.
    let _keepalive = webview;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Close) => *control_flow = ControlFlow::Exit,
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control_flow = ControlFlow::Exit,
            _ => {}
        }
    });
}
