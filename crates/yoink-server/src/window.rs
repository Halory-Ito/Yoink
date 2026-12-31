use crate::{Api, Shared, error};
use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub enum WindowCommand {
    Status,
    Minimize,
    ToggleMaximize,
    Close,
    StartDragging,
    SetDecorations(bool),
    PickDirectory(Option<String>),
    PickFile {
        initial: Option<String>,
        extensions: Vec<String>,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct WindowState {
    pub supported: bool,
    pub maximized: bool,
    pub decorations: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

pub type WindowHandler = Arc<dyn Fn(WindowCommand) -> Result<WindowState, String> + Send + Sync>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WindowInput {
    action: String,
    value: Option<bool>,
    path: Option<String>,
    extensions: Option<Vec<String>>,
}

pub(crate) async fn get_window(State(app): State<Shared>) -> Api {
    let Some(handler) = &app.window else {
        return Ok(Json(json!(WindowState {
            supported: false,
            maximized: false,
            decorations: true,
            path: None,
        })));
    };
    let state = handler(WindowCommand::Status)
        .map_err(|msg| error(StatusCode::INTERNAL_SERVER_ERROR, &msg))?;
    Ok(Json(json!(state)))
}

pub(crate) async fn control_window(
    State(app): State<Shared>,
    Json(input): Json<WindowInput>,
) -> Api {
    let Some(handler) = app.window.clone() else {
        return Err(error(StatusCode::NOT_FOUND, "desktop window unavailable"));
    };
    let cmd = match input.action.as_str() {
        "minimize" => WindowCommand::Minimize,
        "toggle_maximize" => WindowCommand::ToggleMaximize,
        "close" => WindowCommand::Close,
        "drag" => WindowCommand::StartDragging,
        "decorations" => WindowCommand::SetDecorations(
            input
                .value
                .ok_or_else(|| error(StatusCode::BAD_REQUEST, "missing boolean value"))?,
        ),
        "pick_directory" => WindowCommand::PickDirectory(input.path),
        "pick_file" => WindowCommand::PickFile {
            initial: input.path,
            extensions: input.extensions.unwrap_or_default(),
        },
        _ => return Err(error(StatusCode::BAD_REQUEST, "unknown window action")),
    };
    let state = tokio::task::spawn_blocking(move || handler(cmd))
        .await
        .map_err(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "window action failed"))?
        .map_err(|msg| error(StatusCode::INTERNAL_SERVER_ERROR, &msg))?;
    Ok(Json(json!(state)))
}
