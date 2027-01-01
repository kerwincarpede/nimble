const GTK: [&str; 2] = ["/libgtk-3.so", "/libgtk-4.so"];
const PASTES_THE_SELECTION: [&str; 6] = [
    "/libvte-",
    "/ghostty",
    "/gvim",
    "/vim.gtk",
    "v8_context_snapshot",
    "snapshot_blob.bin",
];

pub(super) fn loses_its_selection(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/maps")).is_ok_and(|maps| gtk_text(&maps))
}

fn gtk_text(maps: &str) -> bool {
    let loaded = |names: &[&str]| names.iter().any(|name| maps.contains(name));
    loaded(&GTK) && !loaded(&PASTES_THE_SELECTION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_gtk_apps_that_paste_the_clipboard_keep_their_selection() {
        let maps = |files: &[&str]| -> String {
            files
                .iter()
                .map(|file| format!("7f00-7f10 r-xp 00000000 08:01 42   {file}\n"))
                .collect()
        };
        let gtk = "/usr/lib/x86_64-linux-gnu/libgtk-3.so.0.2411.32";
        assert!(gtk_text(&maps(&["/usr/bin/gedit", gtk])));
        assert!(gtk_text(&maps(&[
            "/usr/bin/gnome-text-editor",
            "/usr/lib/libgtk-4.so.1"
        ])));
        for other in [
            "/usr/lib/x86_64-linux-gnu/libvte-2.91.so.0",
            "/usr/bin/ghostty",
            "/usr/bin/vim.gtk3",
            "/usr/share/code/v8_context_snapshot.bin",
        ] {
            assert!(!gtk_text(&maps(&[gtk, other])), "{other}");
        }
        assert!(!gtk_text(&maps(&["/usr/bin/xterm"])));
        assert!(!gtk_text(""));
    }
}
