use super::{plug_and_play_name, real_display_name};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct MonitorName {
    pub(super) source: String,
    pub(super) path: String,
    pub(super) model: String,
    /// Whether the connection is the computer's own panel, from the
    /// connector Windows reports rather than the name.
    pub(super) built_in: bool,
}

fn matching<'a>(
    names: &'a [MonitorName],
    source: &str,
    device_id: &str,
) -> Option<&'a MonitorName> {
    let mut same_source = names
        .iter()
        .filter(|entry| entry.source.eq_ignore_ascii_case(source));
    let first = same_source.next()?;
    let chosen = if !device_id.is_empty() && first.path.eq_ignore_ascii_case(device_id) {
        first
    } else if device_id.is_empty() {
        if same_source.next().is_some() {
            return None;
        }
        first
    } else {
        same_source.find(|entry| entry.path.eq_ignore_ascii_case(device_id))?
    };
    Some(chosen)
}

pub(super) fn model_for<'a>(
    names: &'a [MonitorName],
    source: &str,
    device_id: &str,
) -> Option<&'a str> {
    real_display_name(&matching(names, source, device_id)?.model)
}

/// Whether the display on `source` is the computer's own panel. An unknown
/// or ambiguous display counts as external.
pub(super) fn is_built_in(names: &[MonitorName], source: &str, device_id: &str) -> bool {
    matching(names, source, device_id).is_some_and(|entry| entry.built_in)
}

pub(super) fn display_name(
    names: &[MonitorName],
    source: &str,
    device_id: &str,
) -> (String, Option<String>) {
    match model_for(names, source, device_id) {
        Some(model) => (model.to_owned(), None),
        None => match plug_and_play_name(device_id) {
            Some(name) => (name, Some(source.to_owned())),
            None => (source.to_owned(), None),
        },
    }
}

#[derive(Debug, Default)]
pub(super) struct NameCache {
    connected: Vec<(String, String)>,
    names: Vec<MonitorName>,
}

impl NameCache {
    pub(super) const fn new() -> Self {
        Self {
            connected: Vec::new(),
            names: Vec::new(),
        }
    }

    #[cfg(test)]
    pub(super) fn names(
        &mut self,
        connected: &[(String, String)],
        read: impl FnOnce() -> Vec<MonitorName>,
    ) -> Vec<String> {
        self.details(connected, read)
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    }

    /// Each connected display's name and whether it is the built-in panel.
    pub(super) fn details(
        &mut self,
        connected: &[(String, String)],
        read: impl FnOnce() -> Vec<MonitorName>,
    ) -> Vec<(String, bool)> {
        if !connected.is_empty() && (self.names.is_empty() || self.connected != connected) {
            self.names = read();
            self.connected = connected.to_vec();
        }
        connected
            .iter()
            .map(|(source, device_id)| {
                (
                    display_name(&self.names, source, device_id).0,
                    is_built_in(&self.names, source, device_id),
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    fn monitor(source: &str, path: &str, model: &str) -> MonitorName {
        MonitorName {
            source: source.into(),
            path: path.into(),
            model: model.into(),
            built_in: false,
        }
    }

    fn device(hardware: &str) -> String {
        format!(r"\\?\DISPLAY#{hardware}#5&2a1b3c4d&0&UID4352#{{e6f07b5f-ee97-4a90-b076}}")
    }

    #[test]
    fn identifies_the_model_by_monitor_path_and_avoids_an_ambiguous_clone_source() {
        let names = [
            monitor("Display1", "Device A", "HISENSE"),
            monitor("Display1", "Device B", "Dell U2723QE"),
            monitor("Display2", "Device C", "Generic PnP Monitor"),
        ];
        assert_eq!(
            model_for(&names, "display1", "device b"),
            Some("Dell U2723QE")
        );
        assert_eq!(model_for(&names, "Display1", ""), None);
        assert_eq!(model_for(&names, "Display2", "Device C"), None);
        assert_eq!(model_for(&names, "Display1", "Unknown"), None);
    }

    #[test]
    fn a_display_is_named_by_model_then_plug_and_play_id_then_gdi_device() {
        let dell = device("DEL40F1");
        let hkm = device("HKM2700");
        let names = [
            monitor(r"\\.\DISPLAY1", &dell, "DELL U2723QE"),
            monitor(r"\\.\DISPLAY2", &hkm, ""),
        ];
        assert_eq!(
            display_name(&names, r"\\.\DISPLAY1", &dell),
            ("DELL U2723QE".into(), None)
        );
        assert_eq!(
            display_name(&names, r"\\.\DISPLAY2", &hkm),
            ("HKM 2700".into(), Some(r"\\.\DISPLAY2".into()))
        );
        assert_eq!(
            display_name(&names, r"\\.\DISPLAY3", ""),
            (r"\\.\DISPLAY3".into(), None)
        );
    }

    #[test]
    fn two_generic_monitors_get_the_names_tiling_gives_them() {
        let left = device("HKM2700");
        let right = device("DEL40F1");
        let names = vec![
            monitor(r"\\.\DISPLAY1", &left, ""),
            monitor(r"\\.\DISPLAY2", &right, "DELL U2723QE"),
        ];
        let connected = vec![
            (r"\\.\DISPLAY1".to_owned(), left.clone()),
            (r"\\.\DISPLAY2".to_owned(), right.clone()),
        ];
        let tiling: Vec<String> = connected
            .iter()
            .map(|(source, device_id)| display_name(&names, source, device_id).0)
            .collect();
        let mut cache = NameCache::new();
        let bar = cache.names(&connected, || names.clone());
        assert_eq!(bar, tiling);
        assert_eq!(bar, ["HKM 2700", "DELL U2723QE"]);
    }

    #[test]
    fn display_names_are_read_again_only_when_the_connected_displays_change() {
        let first = device("HKM2700");
        let second = device("DEL40F1");
        let reads = Cell::new(0);
        let read = |names: Vec<MonitorName>| {
            reads.set(reads.get() + 1);
            names
        };
        let one = vec![(r"\\.\DISPLAY1".to_owned(), first.clone())];
        let two = vec![
            (r"\\.\DISPLAY1".to_owned(), first.clone()),
            (r"\\.\DISPLAY2".to_owned(), second.clone()),
        ];
        let both = vec![
            monitor(r"\\.\DISPLAY1", &first, ""),
            monitor(r"\\.\DISPLAY2", &second, "DELL U2723QE"),
        ];
        let mut cache = NameCache::new();
        assert_eq!(cache.names(&one, || read(both.clone())), ["HKM 2700"]);
        assert_eq!(cache.names(&one, || read(Vec::new())), ["HKM 2700"]);
        assert_eq!(reads.get(), 1);
        assert_eq!(
            cache.names(&two, || read(both.clone())),
            ["HKM 2700", "DELL U2723QE"]
        );
        assert_eq!(reads.get(), 2);
        assert!(cache.names(&[], || read(Vec::new())).is_empty());
        assert_eq!(reads.get(), 2);
    }

    #[test]
    fn display_names_are_read_again_after_a_failed_read() {
        let path = device("DEL40F1");
        let connected = vec![(r"\\.\DISPLAY1".to_owned(), path.clone())];
        let mut cache = NameCache::new();
        assert_eq!(cache.names(&connected, Vec::new), ["Dell 40F1"]);
        let read = vec![monitor(r"\\.\DISPLAY1", &path, "DELL U2723QE")];
        assert_eq!(cache.names(&connected, || read), ["DELL U2723QE"]);
    }

    #[test]
    fn a_laptop_panel_is_built_in_from_its_connector_not_its_name() {
        let panel = device("BOE0A8D");
        let dell = device("DEL40F1");
        let names = vec![
            MonitorName {
                built_in: true,
                ..monitor(r"\\.\DISPLAY1", &panel, "")
            },
            monitor(r"\\.\DISPLAY2", &dell, "DELL U2723QE"),
        ];
        let connected = vec![
            (r"\\.\DISPLAY1".to_owned(), panel),
            (r"\\.\DISPLAY2".to_owned(), dell),
            (r"\\.\DISPLAY3".to_owned(), String::new()),
        ];
        let mut cache = NameCache::new();
        let details = cache.details(&connected, || names);
        let built_in: Vec<bool> = details.iter().map(|(_, built_in)| *built_in).collect();
        assert_eq!(built_in, [true, false, false]);
    }
}
