use gio::{
    BusType, Cancellable, DBusCallFlags, DBusConnection, DBusConnectionFlags,
    glib::{Error, Variant},
};

const TIMEOUT_MS: i32 = 3_000;

pub(in crate::bar) const NO_CANCEL: Option<&Cancellable> = None;

pub(in crate::bar) struct Target<'a> {
    pub name: &'a str,
    pub path: &'a str,
    pub interface: &'a str,
}

pub(in crate::bar) fn connect(bus: BusType) -> Result<DBusConnection, Error> {
    connect_to(&gio::dbus_address_get_for_bus_sync(bus, NO_CANCEL)?)
}

pub(in crate::bar) fn connect_to(address: &str) -> Result<DBusConnection, Error> {
    DBusConnection::for_address_sync(
        address,
        DBusConnectionFlags::AUTHENTICATION_CLIENT | DBusConnectionFlags::MESSAGE_BUS_CONNECTION,
        None,
        NO_CANCEL,
    )
}

pub(in crate::bar) fn call(
    connection: &DBusConnection,
    target: &Target,
    method: &str,
    parameters: Option<&Variant>,
    flags: DBusCallFlags,
) -> Result<Variant, Error> {
    connection.call_sync(
        Some(target.name),
        target.path,
        target.interface,
        method,
        parameters,
        None,
        flags,
        TIMEOUT_MS,
        NO_CANCEL,
    )
}
