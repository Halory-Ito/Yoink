#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{sync::Arc, sync::mpsc, thread, time::Duration};
use tauri::{
    Manager, WebviewUrl, WebviewWindowBuilder,
    menu::MenuBuilder,
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use yoink_server::{UiPreferences, WindowCommand, WindowState};

fn parse_cli_port<I, S>(args: I) -> Result<Option<u16>, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut iter = args.into_iter().skip(1);
    while let Some(arg) = iter.next() {
        let s = arg.as_ref();
        if s == "--port" || s == "-p" {
            let val = iter
                .next()
                .ok_or_else(|| format!("{s} requires a port number (0-65535)"))?;
            let port = val
                .as_ref()
                .trim()
                .parse::<u16>()
                .map_err(|_| format!("invalid port: {}", val.as_ref()))?;
            return Ok(Some(port));
        }
        if let Some(val) = s.strip_prefix("--port=") {
            let port = val
                .trim()
                .parse::<u16>()
                .map_err(|_| format!("invalid port: {val}"))?;
            return Ok(Some(port));
        }
    }
    Ok(None)
}

fn resolve_desktop_port(
    cli_port: Option<u16>,
    env_port: Option<u16>,
    config_port: Option<u16>,
    has_shared_token: bool,
    smoke: bool,
) -> u16 {
    if smoke {
        return 0;
    }
    cli_port
        .or(env_port)
        .or(config_port)
        .unwrap_or(if has_shared_token { 7890 } else { 0 })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let smoke = args.iter().any(|a| a == "--smoke-test");
    let cli_port = parse_cli_port(&args).map_err(std::io::Error::other)?;
    let (stop, shutdown) = tokio::sync::oneshot::channel::<()>();
    let (done, wait) = mpsc::channel();
    let app = tauri::Builder::default()
        .setup(move |app| setup(app, smoke, cli_port, shutdown, done))
        .build(tauri::generate_context!())?;
    let mut stop = Some(stop);
    app.run(move |_, event| {
        if let tauri::RunEvent::Exit = event
            && let Some(stop) = stop.take()
        {
            let _ = stop.send(());
            let _ = wait.recv_timeout(Duration::from_secs(3));
        }
    });
    Ok(())
}

fn setup(
    app: &mut tauri::App,
    smoke: bool,
    cli_port: Option<u16>,
    shutdown: tokio::sync::oneshot::Receiver<()>,
    done: mpsc::Sender<()>,
) -> Result<(), Box<dyn std::error::Error>> {
    let native_titlebar = UiPreferences::load()
        .map(|p| p.native_titlebar)
        .unwrap_or(false);
    let shared = std::env::var("YOINK_TOKEN").ok();
    let env_port = yoink_server::env_port().map_err(|e| std::io::Error::other(e.to_string()))?;
    let config_port = yoink_server::configured_port().ok().flatten();
    let port = resolve_desktop_port(cli_port, env_port, config_port, shared.is_some(), smoke);
    let token = match shared {
        Some(t) => t,
        None => {
            let mut bytes = [0u8; 32];
            getrandom::fill(&mut bytes).map_err(|e| std::io::Error::other(e.to_string()))?;
            bytes.iter().map(|b| format!("{b:02x}")).collect()
        }
    };
    let secret = token.clone();
    let (send, receive) = mpsc::channel();
    let dir = app.path().download_dir()?.join("Yoink");
    let handle = app.handle().clone();
    let win_handle = app.handle().clone();
    let window_handler = Arc::new(move |cmd: WindowCommand| -> Result<WindowState, String> {
        let win = win_handle
            .get_webview_window("main")
            .ok_or_else(|| "main window not ready".to_owned())?;
        let mut picked_path = None;
        match cmd {
            WindowCommand::Status => {}
            WindowCommand::Minimize => win.minimize().map_err(|e| e.to_string())?,
            WindowCommand::ToggleMaximize => {
                if win.is_maximized().unwrap_or(false) {
                    win.unmaximize().map_err(|e| e.to_string())?;
                } else {
                    win.maximize().map_err(|e| e.to_string())?;
                }
            }
            WindowCommand::Close => win.hide().map_err(|e| e.to_string())?,
            WindowCommand::StartDragging => win.start_dragging().map_err(|e| e.to_string())?,
            WindowCommand::SetDecorations(enabled) => {
                win.set_decorations(enabled).map_err(|e| e.to_string())?;
            }
            WindowCommand::PickDirectory(initial) => {
                let mut dialog = rfd::FileDialog::new();
                if let Some(dir) = initial
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(std::path::Path::new)
                    .filter(|p| p.is_dir())
                {
                    dialog = dialog.set_directory(dir);
                }
                picked_path = dialog.pick_folder().map(|p| p.display().to_string());
            }
            WindowCommand::PickFile {
                initial,
                extensions,
            } => {
                let mut dialog = rfd::FileDialog::new();
                if let Some(dir) = initial
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(std::path::Path::new)
                    .and_then(|p| if p.is_dir() { Some(p) } else { p.parent() })
                    .filter(|p| p.is_dir())
                {
                    dialog = dialog.set_directory(dir);
                }
                if !extensions.is_empty() {
                    let ext_refs: Vec<&str> = extensions.iter().map(String::as_str).collect();
                    dialog = dialog.add_filter("Config", &ext_refs);
                }
                picked_path = dialog.pick_file().map(|p| p.display().to_string());
            }
        }
        Ok(WindowState {
            supported: true,
            maximized: win.is_maximized().unwrap_or(false),
            decorations: win.is_decorated().unwrap_or(native_titlebar),
            path: picked_path,
        })
    });
    thread::spawn(move || {
        let runtime = tokio::runtime::Runtime::new().expect("Tokio runtime");
        runtime.block_on(async move {
            tokio::select! {
                result = yoink_server::serve_with_window(port, secret, Some(dir), Some(window_handler), |p| { let _ = send.send(Ok(p)); }) => {
                    if let Err(e) = result && send.send(Err(e.to_string())).is_err() {
                        handle.exit(1);
                    }
                }
                _ = shutdown => {}
            }
        });
        let _ = done.send(());
    });
    let port = receive
        .recv_timeout(Duration::from_secs(20))?
        .map_err(std::io::Error::other)?;
    let origin = format!("http://127.0.0.1:{port}");
    let url: tauri::Url = origin.parse()?;
    let init = format!(
        "if(location.origin==={}){{sessionStorage.setItem('yoink',{});window.__YOINK_DESKTOP__=true;}}",
        serde_json::to_string(&origin)?,
        serde_json::to_string(&token)?
    );
    let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
        .title("Yoink!")
        .inner_size(1100., 760.)
        .min_inner_size(400., 520.)
        .decorations(native_titlebar)
        .visible(!smoke)
        .disable_drag_drop_handler()
        .on_navigation(move |u| u.origin().ascii_serialization() == origin)
        .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
        .initialization_script(init);
    if smoke {
        builder = builder
            .initialization_script("setInterval(()=>{if(document.querySelector('[data-yoink-ready=\"true\"]'))document.title='yoink-ready'},200)")
            .on_document_title_changed(|window, title| {
                if title == "yoink-ready" {
                    println!("yoink-ready");
                    window.app_handle().exit(0);
                }
            });
        let timeout = app.handle().clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_secs(20));
            timeout.exit(2);
        });
    }
    let window = builder.build()?;
    let menu = MenuBuilder::new(app)
        .text("open", "显示 Yoink")
        .text("quit", "退出")
        .build()?;
    let tray = TrayIconBuilder::new()
        .tooltip(format!("Yoink! (127.0.0.1:{port})"))
        .menu(&menu)
        .icon(
            app.default_window_icon()
                .ok_or("missing tray icon")?
                .clone(),
        )
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
                && let Some(w) = tray.app_handle().get_webview_window("main")
            {
                let _ = w.show();
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.unminimize();
                    let _ = w.set_focus();
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    if smoke {
        tray.set_visible(false)?;
    }
    let close = window.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::CloseRequested { api, .. } = event
            && close.hide().is_ok()
        {
            api.prevent_close();
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_desktop_port_flags_and_precedence() {
        assert_eq!(
            parse_cli_port(["yoink", "--port", "9001"]).unwrap(),
            Some(9001)
        );
        assert_eq!(parse_cli_port(["yoink", "-p", "8080"]).unwrap(), Some(8080));
        assert_eq!(
            parse_cli_port(["yoink", "--port=7891"]).unwrap(),
            Some(7891)
        );
        assert!(parse_cli_port(["yoink", "--port", "abc"]).is_err());

        assert_eq!(
            resolve_desktop_port(Some(9001), Some(8000), Some(7000), true, false),
            9001
        );
        assert_eq!(
            resolve_desktop_port(None, Some(8000), Some(7000), true, false),
            8000
        );
        assert_eq!(
            resolve_desktop_port(None, None, Some(7000), false, false),
            7000
        );
        assert_eq!(resolve_desktop_port(None, None, None, true, false), 7890);
        assert_eq!(resolve_desktop_port(None, None, None, false, false), 0);
        assert_eq!(
            resolve_desktop_port(Some(9001), Some(8000), Some(7000), true, true),
            0
        );
    }
}
