use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Kind {
    Audio,
    Keyboard,
    Mouse,
    Gamepad,
    Phone,
    Computer,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Device {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub connected: bool,
    pub battery: Option<u8>,
    pub switchable: bool,
}

impl Kind {
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub fn of_class(major: u32, minor: u32) -> Self {
        const COMPUTER: u32 = 1;
        const PHONE: u32 = 2;
        const AUDIO: u32 = 4;
        const PERIPHERAL: u32 = 5;
        const KEYBOARD: u32 = 0x10;
        const POINTER: u32 = 0x20;
        match major {
            COMPUTER => Self::Computer,
            PHONE => Self::Phone,
            AUDIO => Self::Audio,
            PERIPHERAL if minor & KEYBOARD != 0 => Self::Keyboard,
            PERIPHERAL if minor & POINTER != 0 => Self::Mouse,
            PERIPHERAL if matches!(minor & 0xf, 1 | 2) => Self::Gamepad,
            _ => Self::Other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_device_class_gives_its_kind() {
        let kinds = [(4, 1), (5, 0x10), (5, 0x30), (5, 0x20), (5, 2), (2, 3)]
            .map(|(major, minor)| Kind::of_class(major, minor));
        assert_eq!(
            kinds,
            [
                Kind::Audio,
                Kind::Keyboard,
                Kind::Keyboard,
                Kind::Mouse,
                Kind::Gamepad,
                Kind::Phone
            ]
        );
        assert_eq!(Kind::of_class(1, 3), Kind::Computer);
        assert_eq!(Kind::of_class(31, 0), Kind::Other);
    }
}
