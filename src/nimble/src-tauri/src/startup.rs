use tauri::{
    AppHandle, Manager, Runtime,
    plugin::{Builder, TauriPlugin},
};

use crate::runtime::RuntimeState;

pub fn open_runtime<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<RuntimeState> {
    let paths = app.path();
    Ok(RuntimeState::open(
        paths.app_config_dir()?,
        paths.app_data_dir()?,
        paths.app_local_data_dir()?,
    ))
}

pub fn state_before_windows<R: Runtime>(
    open: fn(&AppHandle<R>) -> tauri::Result<RuntimeState>,
) -> TauriPlugin<R> {
    Builder::new("startup-state")
        .setup(move |app, _| {
            let first_run = crate::statistics::first_run(app);
            app.manage(open(app)?);
            crate::statistics::prepare(app, &first_run);
            crate::appearance::prepare(app);
            crate::main_window::reload(app);
            crate::bar::prepare(app);
            Ok(())
        })
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::{Appearance, Theme};

    fn open_saved<R: Runtime>(_: &AppHandle<R>) -> tauri::Result<RuntimeState> {
        let home = tempfile::tempdir()?.keep();
        let config = home.join("config");
        std::fs::create_dir_all(&config)?;
        std::fs::write(
            config.join("settings.toml"),
            "version = 1\ntextScale = 120\ntheme = \"dark\"\n",
        )?;
        Ok(RuntimeState::open_in(
            home.join("app"),
            home.join("data"),
            home.join("local"),
            &config,
        ))
    }

    #[test]
    fn saved_state_is_ready_before_any_window_is_created() {
        let app = tauri::test::mock_builder()
            .plugin(state_before_windows(open_saved))
            .setup(|_| panic!("windows and setup come after the state"))
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let appearance = app.state::<Appearance>();
        assert_eq!(appearance.scale(), 120);
        assert_eq!(appearance.theme(), Theme::Dark);
        let data = app.state::<RuntimeState>().data_folder().to_path_buf();
        std::fs::remove_dir_all(data.parent().unwrap()).unwrap();
    }
}
