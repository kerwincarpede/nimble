use std::collections::HashMap;

use zbus::{Connection, zvariant::Value};

fn menu_entries(app_name: &str, appimage: bool) -> [String; 2] {
    let from_the_package = app_name.to_owned();
    let from_the_install_script = app_name.to_lowercase();
    if appimage {
        [from_the_install_script, from_the_package]
    } else {
        [from_the_package, from_the_install_script]
    }
}

pub(super) async fn register(connection: &Connection, app_name: &str, appimage: bool) {
    for entry in menu_entries(app_name, appimage) {
        let options = HashMap::<&str, Value>::new();
        let registered = connection
            .call_method(
                Some("org.freedesktop.portal.Desktop"),
                "/org/freedesktop/portal/desktop",
                Some("org.freedesktop.host.portal.Registry"),
                "Register",
                &(entry, options),
            )
            .await;
        if registered.is_ok() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_portal_hears_the_menu_entry_of_this_kind_of_install_first() {
        assert_eq!(menu_entries("Nimble", false), ["Nimble", "nimble"]);
        assert_eq!(menu_entries("Nimble", true), ["nimble", "Nimble"]);
    }
}
