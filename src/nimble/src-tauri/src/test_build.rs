pub const IDENTIFIER: &str = "com.kerwincarpede.nimble.test";
pub const NAME: &str = "Nimble Test";

pub fn separate<R: tauri::Runtime>(context: &mut tauri::Context<R>) {
    context.config_mut().identifier = IDENTIFIER.into();
    context.package_info_mut().name = NAME.into();
}

#[cfg(feature = "desktop-tests")]
pub use probe::{PROBE_PREFIX, PROBE_VAR, start_probe};

#[cfg(feature = "desktop-tests")]
mod probe {
    use std::io::{BufRead, Write};

    use serde_json::{Value, json};
    use tauri::{AppHandle, Manager};

    use crate::workspace::{WorkspaceRequest, workspace_request};

    pub const PROBE_VAR: &str = "NIMBLE_DESKTOP_PROBE";
    pub const PROBE_PREFIX: &str = "probe ";

    pub fn start_probe(app: &AppHandle) {
        if std::env::var_os(PROBE_VAR).is_none() {
            return;
        }
        if let Some(main) = app.get_webview_window("main") {
            let _ = main.hide();
        }
        let app = app.clone();
        std::thread::spawn(move || {
            say(&json!({ "ok": "ready" }));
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
        let request: WorkspaceRequest =
            serde_json::from_str(line).map_err(|error| error.to_string())?;
        tauri::async_runtime::block_on(workspace_request(app.clone(), request))
    }

    fn say(reply: &Value) {
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{PROBE_PREFIX}{reply}");
        let _ = out.flush();
    }
}
