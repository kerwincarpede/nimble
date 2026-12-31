pub const IDENTIFIER: &str = "com.kerwincarpede.nimble.test";
pub const NAME: &str = "Nimble Test";

pub fn separate<R: tauri::Runtime>(context: &mut tauri::Context<R>) {
    context.config_mut().identifier = IDENTIFIER.into();
    context.package_info_mut().name = NAME.into();
}

fn bar_table(document: &mut toml_edit::DocumentMut) -> Result<&mut toml_edit::Table, String> {
    use toml_edit::{Item, Table};

    let root = if document.contains_key("settings") {
        document["settings"]
            .as_table_mut()
            .ok_or("settings is not a table.")?
    } else {
        document.as_table_mut()
    };
    root.entry("bar")
        .or_insert_with(|| Item::Table(Table::new()))
        .as_table_mut()
        .ok_or_else(|| "bar is not a table.".into())
}

pub fn bar_without_percentages(current: &str) -> Result<String, String> {
    let mut document: toml_edit::DocumentMut =
        current.parse().map_err(|error| format!("{error}"))?;
    bar_table(&mut document)?.insert("showPercentages", toml_edit::value(false));
    Ok(document.to_string())
}

pub fn bar_layout_settings(current: &str, display: &str, layout: &str) -> Result<String, String> {
    use toml_edit::{Array, DocumentMut, InlineTable, Item, Table, value};

    let mut document: DocumentMut = current.parse().map_err(|error| format!("{error}"))?;
    let bar = bar_table(&mut document)?;
    let displays = bar
        .entry("displays")
        .or_insert_with(|| {
            let mut table = Table::new();
            table.set_implicit(true);
            Item::Table(table)
        })
        .as_table_mut()
        .ok_or("bar.displays is not a table.")?;
    let (theme, position) = match layout {
        "capsules" => ("monolith", "top"),
        "full" => ("ember", "top"),
        "bottom" => ("monolith", "bottom"),
        "rail-left" => ("monolith", "left"),
        "rail-right" => ("monolith", "right"),
        _ => return Err(format!("No theme draws the {layout} layout.")),
    };
    let mut ai = InlineTable::new();
    ai.insert("id", "ai".into());
    ai.insert("enabled", true.into());
    let mut widgets = Array::new();
    widgets.push(ai);
    let mut shows = InlineTable::new();
    shows.insert(theme, widgets.into());
    let mut choice = Table::new();
    choice.insert("preset", value(theme));
    choice.insert("position", value(position));
    choice.insert("shows", value(shows));
    displays.insert(display, Item::Table(choice));
    bar.entry("theme")
        .or_insert_with(|| Item::Table(Table::new()))
        .as_table_like_mut()
        .ok_or("bar.theme is not a table.")?
        .insert("id", value(theme));
    Ok(document.to_string())
}

#[cfg(feature = "desktop-tests")]
pub use probe::{PROBE_PREFIX, PROBE_VAR, start_probe};

#[cfg(feature = "desktop-tests")]
mod probe {
    use std::io::{BufRead, Write};
    use std::sync::atomic::{AtomicBool, Ordering};

    use serde_json::{Value, json};
    use tauri::{AppHandle, Manager};

    use crate::workspace::{WorkspaceRequest, workspace_request};

    pub const PROBE_VAR: &str = "NIMBLE_DESKTOP_PROBE";
    pub const PROBE_PREFIX: &str = "probe ";
    const HOST_WAIT: std::time::Duration = std::time::Duration::from_secs(30);
    static OPENED: AtomicBool = AtomicBool::new(false);

    pub fn start_probe(app: &AppHandle) {
        if std::env::var_os(PROBE_VAR).is_none() {
            return;
        }
        if let Some(main) = app.get_webview_window("main") {
            let opened = main.is_visible().unwrap_or(false);
            #[cfg(target_os = "linux")]
            let opened = opened || crate::main_window::was_opened();
            OPENED.store(opened, Ordering::Relaxed);
            let _ = main.hide();
        }
        let app = app.clone();
        std::thread::spawn(move || {
            // The suite runs CLI commands as soon as it reads this, so say
            // ready only once the CLI host accepts connections.
            match crate::manager::wait_until_listening(HOST_WAIT) {
                Ok(()) => say(&json!({ "ok": "ready" })),
                Err(error) => say(&json!({ "error": error })),
            }
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                say(&match answer(&app, &line) {
                    Ok(value) => json!({ "ok": value }),
                    Err(error) => json!({ "error": error }),
                });
            }
            app.exit(0);
        });
    }

    fn answer(app: &AppHandle, line: &str) -> Result<Value, String> {
        let value: Value = serde_json::from_str(line).map_err(|error| error.to_string())?;
        if let Some(kind) = value.get("probe").and_then(Value::as_str) {
            return answer_probe(app, kind, &value);
        }
        let request: WorkspaceRequest =
            serde_json::from_value(value).map_err(|error| error.to_string())?;
        tauri::async_runtime::block_on(workspace_request(app.clone(), request))
    }

    fn answer_probe(app: &AppHandle, kind: &str, value: &Value) -> Result<Value, String> {
        match kind {
            "systemReading" => serde_json::to_value(crate::bar::system::probe_reading(app))
                .map_err(|error| error.to_string()),
            "deviceReading" => serde_json::to_value(crate::bar::device::probe_reading(app))
                .map_err(|error| error.to_string()),
            "dropzoneState" => serde_json::to_value(crate::dropzone::current_states())
                .map_err(|error| error.to_string()),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            "leaderMenuView" => leader_menu_view(app),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            "mainPage" => main_page(app),
            #[cfg(target_os = "linux")]
            "keyLayout" => tauri::async_runtime::block_on(crate::runtime::runtime_request(
                app.clone(),
                crate::runtime::RuntimeRequest::KeyLayout,
            )),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            "leaderCapture" => Ok(crate::leader::capture_state(app)),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            "leaderReady" => Ok(crate::leader::ready(app).into()),
            #[cfg(target_os = "windows")]
            "leaderSessionLock" | "leaderSessionUnlock" => {
                crate::leader::simulate_session_change(app, kind == "leaderSessionLock")?;
                Ok(Value::Null)
            }
            #[cfg(target_os = "windows")]
            "leaderCaptureUnavailable" => {
                crate::leader::simulate_capture_unavailable(app);
                Ok(Value::Null)
            }
            "leaderRequest" => {
                let request: crate::leader::LeaderRequest =
                    serde_json::from_value(value.get("request").cloned().unwrap_or(Value::Null))
                        .map_err(|error| error.to_string())?;
                tauri::async_runtime::block_on(crate::leader::leader_request(app.clone(), request))
            }
            #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
            "barState" => Ok(crate::bar::probe_state(app)),
            #[cfg(target_os = "windows")]
            "barSettingsStatus" => Ok(crate::bar::probe_settings_status(app)),
            #[cfg(target_os = "windows")]
            "barClockPoint" => {
                let label =
                    crate::bar::probe_primary_label(app).ok_or("No Workspace bar is open.")?;
                bar_point(app, &label, ".bar-device-clock")
            }
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            "barPoint" => {
                let text = |key: &str| {
                    value
                        .get(key)
                        .and_then(Value::as_str)
                        .ok_or_else(|| format!("Missing {key}."))
                };
                bar_point(app, text("label")?, text("selector")?)
            }
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            "barNotice" => {
                let label = value
                    .get("label")
                    .and_then(Value::as_str)
                    .ok_or("Missing label.")?;
                bar_notice(app, label)
            }
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            "barLabel" => {
                let text = |key: &str| {
                    value
                        .get(key)
                        .and_then(Value::as_str)
                        .ok_or_else(|| format!("Missing {key}."))
                };
                bar_label(app, text("label")?, text("selector")?)
            }
            #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
            "barOpenPanel" => {
                let panel: crate::bar::panels::PanelId =
                    serde_json::from_value(value.get("panel").cloned().unwrap_or(Value::Null))
                        .map_err(|error| error.to_string())?;
                crate::bar::probe_open_panel(app, panel)?;
                Ok(json!(true))
            }
            #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
            "barClosePanel" => {
                crate::bar::probe_close_panel(app)?;
                Ok(json!(true))
            }
            #[cfg(target_os = "macos")]
            "barSetLayout" => {
                let workspace = value
                    .get("workspace")
                    .and_then(Value::as_str)
                    .ok_or("Missing workspace name.")?;
                let layout: Option<crate::tiling::tree::Mode> = match value.get("layout") {
                    Some(Value::Null) | None => None,
                    Some(raw) => {
                        Some(serde_json::from_value(raw.clone()).map_err(|e| e.to_string())?)
                    }
                };
                crate::manager::set_bar_workspace_layout(workspace, layout)?;
                Ok(json!(true))
            }
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            "mainWindowOpened" => Ok(json!(OPENED.load(Ordering::Relaxed))),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            "mainWindowShown" => app
                .get_webview_window("main")
                .ok_or("No main window.")?
                .is_visible()
                .map(|shown| json!(shown))
                .map_err(|error| error.to_string()),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            "prepareRestart" => {
                tauri::async_runtime::block_on(crate::manager::prepare_for_restart());
                Ok(json!(true))
            }
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            "dataFolder" => Ok(json!(
                app.state::<crate::runtime::RuntimeState>().data_folder()
            )),
            #[cfg(target_os = "windows")]
            "trayRegistered" => Ok(json!(crate::background::probe_registered(app))),
            #[cfg(target_os = "windows")]
            "loseTrayIcon" => Ok(json!(crate::background::probe_lose(app))),
            #[cfg(target_os = "windows")]
            "mainWindow" => {
                let shown = value
                    .get("shown")
                    .and_then(Value::as_bool)
                    .ok_or("Missing shown.")?;
                let main = app.get_webview_window("main").ok_or("No main window.")?;
                let result = if shown { main.show() } else { main.hide() };
                result.map_err(|error| error.to_string())?;
                Ok(json!(true))
            }
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            "barExpand" => {
                let expanded = value
                    .get("expanded")
                    .and_then(Value::as_bool)
                    .ok_or("Missing expanded.")?;
                crate::bar::probe_expand(app, expanded)?;
                Ok(json!(true))
            }
            #[cfg(target_os = "linux")]
            "clickAway" => {
                let (reply, received) = std::sync::mpsc::channel();
                app.run_on_main_thread(move || {
                    let _ = reply.send(crate::layer_shell::click_away_keys());
                })
                .map_err(|error| error.to_string())?;
                let keys = received
                    .recv_timeout(std::time::Duration::from_secs(5))
                    .map_err(|error| error.to_string())?;
                Ok(json!(keys))
            }
            #[cfg(target_os = "linux")]
            "zoneEditor" => {
                use crate::tiling::zone_overlay::{zone_overlay_cancel, zone_overlay_open};
                let main = app.get_webview_window("main").ok_or("No main window.")?;
                tauri::async_runtime::block_on(async {
                    match value.get("input").cloned() {
                        Some(input) => {
                            let input =
                                serde_json::from_value(input).map_err(|error| error.to_string())?;
                            zone_overlay_open(main, input, tauri::ipc::Channel::new(|_| Ok(())))
                                .await
                        }
                        None => zone_overlay_cancel(main).await,
                    }
                })?;
                Ok(json!(true))
            }
            #[cfg(target_os = "linux")]
            "barSupport" => serde_json::to_value(crate::bar::window::report())
                .map_err(|error| error.to_string()),
            #[cfg(target_os = "linux")]
            "highlightSupport" => {
                crate::highlight::highlight_request(crate::highlight::HighlightRequest::Support)
            }
            "highlightFrame" => {
                let number = |key: &str| value.get(key).and_then(Value::as_f64).unwrap_or(0.0);
                crate::highlight::report_frame(
                    app,
                    Some(crate::highlight::Focused {
                        rect: crate::highlight::Rect {
                            x: number("x"),
                            y: number("y"),
                            width: number("width"),
                            height: number("height"),
                        },
                        app: "Fixed frame".into(),
                        title: "Fixed frame".into(),
                        window: 1,
                        ..crate::highlight::Focused::default()
                    }),
                );
                Ok(json!(true))
            }
            _ => Err(format!("Unknown desktop probe request: {kind}.")),
        }
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn read_page(app: &AppHandle, window: &str, script: &str) -> Result<Value, String> {
        let window = app
            .get_webview_window(window)
            .ok_or_else(|| format!("No {window} window."))?;
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        window
            .eval_with_callback(script, move |result| {
                let _ = send.try_send(result);
            })
            .map_err(|error| error.to_string())?;
        let result = receive
            .recv_timeout(std::time::Duration::from_secs(1))
            .map_err(|error| error.to_string())?;
        serde_json::from_str(&result).map_err(|error| error.to_string())
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn leader_menu_view(app: &AppHandle) -> Result<Value, String> {
        read_page(
            app,
            crate::leader::OVERLAY,
            r#"(() => ({
                label: document.querySelector('[role="dialog"]')?.getAttribute("aria-label"),
                status: document.querySelector('[role="status"]')?.textContent,
                size: [innerWidth, innerHeight],
                scale: devicePixelRatio,
                moving: document.getAnimations().some(animation =>
                    animation.playState === "running" &&
                    Number.isFinite(animation.effect?.getComputedTiming().endTime)),
                path: [...document.querySelectorAll(".ov-crumbs b")].map(name => name.textContent),
                list: document.querySelector('[role="listbox"]')?.getAttribute("aria-label"),
                filter: document.querySelector('[role="combobox"]')?.value,
                choices: [...document.querySelectorAll('[role="option"]')].map(choice => choice.getAttribute("aria-label")),
                chosen: document.querySelector('[role="option"][aria-selected="true"]')?.getAttribute("aria-label"),
                buttons: [...document.querySelectorAll('[role="dialog"] button')].map(button => {
                    const rect = button.getBoundingClientRect();
                    return {
                        label: button.getAttribute("aria-label") ?? button.querySelector("span")?.textContent,
                        x: (rect.left + rect.width / 2) / innerWidth,
                        y: (rect.top + rect.height / 2) / innerHeight,
                    };
                }),
            }))()"#,
        )
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn main_page(app: &AppHandle) -> Result<Value, String> {
        read_page(
            app,
            crate::background::MAIN,
            r#"(() => ({
                heading: document.querySelector("h1")?.textContent,
                name: [...document.querySelectorAll("label")].find(label => label.textContent === "Name")?.control?.value,
            }))()"#,
        )
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn bar_notice(app: &AppHandle, label: &str) -> Result<Value, String> {
        let bar = app
            .get_webview_window(label)
            .ok_or("No Workspace bar window.")?;
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        bar.eval_with_callback(
            r#"(() => {
                const card = document.querySelector(".bar-notice[data-open]");
                if (!card) return null;
                const skin = card.querySelector(".bar-notice-skin");
                const place = part => {
                    const { left, top, right, bottom } = part.getBoundingClientRect();
                    return [left, top, right, bottom].map(side => Math.round(side * devicePixelRatio));
                };
                const pen = document.createElement("canvas").getContext("2d");
                pen.fillStyle = getComputedStyle(skin).backgroundColor;
                pen.fillRect(0, 0, 1, 1);
                const moving = card.getAnimations({ subtree: true }).some(animation => animation.playState === "running");
                return {
                    says: card.getAttribute("aria-label"),
                    moving,
                    colour: [...pen.getImageData(0, 0, 1, 1).data],
                    card: place(skin),
                    word: place(card.querySelector(".bar-notice-label")),
                };
            })()"#,
            move |result| {
                let _ = send.try_send(result);
            },
        )
        .map_err(|error| error.to_string())?;
        let result = receive
            .recv_timeout(std::time::Duration::from_secs(1))
            .map_err(|error| error.to_string())?;
        serde_json::from_str(&result).map_err(|error| error.to_string())
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn bar_label(app: &AppHandle, label: &str, selector: &str) -> Result<Value, String> {
        let bar = app
            .get_webview_window(label)
            .ok_or("No Workspace bar window.")?;
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        bar.eval_with_callback(
            format!(
                "document.querySelector({})?.getAttribute('aria-label') ?? null",
                json!(selector)
            ),
            move |result| {
                let _ = send.try_send(result);
            },
        )
        .map_err(|error| error.to_string())?;
        let result = receive
            .recv_timeout(std::time::Duration::from_secs(1))
            .map_err(|error| error.to_string())?;
        serde_json::from_str(&result).map_err(|error| error.to_string())
    }

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    fn bar_point(app: &AppHandle, label: &str, selector: &str) -> Result<Value, String> {
        let bar = app
            .get_webview_window(label)
            .ok_or("No Workspace bar window.")?;
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        bar.eval_with_callback(
            format!(
                r#"(() => {{
                window.nimbleTestPresses ??= (() => {{
                    const seen = [];
                    for (const kind of ["pointerdown", "pointerup", "click"]) {{
                        addEventListener(kind, event => {{
                            seen.push([kind, Math.round(event.clientX), Math.round(event.clientY), event.target?.getAttribute?.("aria-label") ?? event.target?.className ?? ""]);
                            seen.splice(0, seen.length - 6);
                        }}, true);
                    }}
                    return seen;
                }})();
                const part = document.querySelector({});
                if (!part) return null;
                const rect = part.getBoundingClientRect();
                const x = rect.left + rect.width / 2;
                const y = rect.top + rect.height / 2;
                if (!part.contains(document.elementFromPoint(x, y))) return null;
                const moving = document.getAnimations().some(animation =>
                    animation.playState === "running" &&
                    Number.isFinite(animation.effect?.getComputedTiming().endTime));
                const page = [innerWidth, innerHeight].map(size => Math.round(size * devicePixelRatio));
                const failure = document.querySelector(".bar-error")?.title ?? null;
                return {{ x: x / innerWidth, y: y / innerHeight, page, moving, hovered: part.matches(":hover"), presses: window.nimbleTestPresses, failure }};
            }})()"#,
                json!(selector)
            ),
            move |result| {
                let _ = send.try_send(result);
            },
        )
        .map_err(|error| error.to_string())?;
        let result = receive
            .recv_timeout(std::time::Duration::from_secs(1))
            .map_err(|error| error.to_string())?;
        serde_json::from_str(&result).map_err(|error| error.to_string())
    }

    fn say(reply: &Value) {
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{PROBE_PREFIX}{reply}");
        let _ = out.flush();
    }
}
