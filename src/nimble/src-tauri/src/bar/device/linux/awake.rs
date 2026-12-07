use gio::{BusType, DBusCallFlags, DBusConnection, glib::Variant, prelude::*};

use super::{
    super::awake::{Assertion, AwakeError},
    dbus::{self, NO_CANCEL, Target},
};

const APP: &str = "Nimble";
const REASON: &str = "Keep the display awake";
const GNOME_INHIBIT_IDLE: u32 = 8;

struct Service {
    target: Target<'static>,
    release: &'static str,
    request: fn() -> Variant,
}

static SERVICES: [Service; 3] = [
    Service {
        target: Target {
            name: "org.freedesktop.ScreenSaver",
            path: "/org/freedesktop/ScreenSaver",
            interface: "org.freedesktop.ScreenSaver",
        },
        release: "UnInhibit",
        request: || (APP, REASON).to_variant(),
    },
    Service {
        target: Target {
            name: "org.gnome.SessionManager",
            path: "/org/gnome/SessionManager",
            interface: "org.gnome.SessionManager",
        },
        release: "Uninhibit",
        request: || (APP, 0_u32, REASON, GNOME_INHIBIT_IDLE).to_variant(),
    },
    Service {
        target: Target {
            name: "org.freedesktop.PowerManagement",
            path: "/org/freedesktop/PowerManagement/Inhibit",
            interface: "org.freedesktop.PowerManagement.Inhibit",
        },
        release: "UnInhibit",
        request: || (APP, REASON).to_variant(),
    },
];

pub(in crate::bar::device) struct DisplayAssertion(Option<Held>);

struct Held {
    connection: DBusConnection,
    service: &'static Service,
    cookie: u32,
}

impl DisplayAssertion {
    pub(in crate::bar::device) fn acquire() -> Result<Self, AwakeError> {
        Self::acquire_on(dbus::connect(BusType::Session).map_err(|_| AwakeError::NoService)?)
    }

    fn acquire_on(connection: DBusConnection) -> Result<Self, AwakeError> {
        for service in &SERVICES {
            let reply = dbus::call(
                &connection,
                &service.target,
                "Inhibit",
                Some(&(service.request)()),
                DBusCallFlags::NO_AUTO_START,
            );
            if let Some((cookie,)) = reply.ok().and_then(|reply| reply.get::<(u32,)>()) {
                return Ok(Self(Some(Held {
                    connection,
                    service,
                    cookie,
                })));
            }
        }
        let _ = connection.close_sync(NO_CANCEL);
        Err(AwakeError::NoService)
    }
}

impl Assertion for DisplayAssertion {
    fn release(&mut self) -> Result<(), AwakeError> {
        if let Some(held) = self.0.take() {
            let _ = dbus::call(
                &held.connection,
                &held.service.target,
                held.service.release,
                Some(&(held.cookie,).to_variant()),
                DBusCallFlags::NO_AUTO_START,
            );
            let _ = held.connection.close_sync(NO_CANCEL);
        }
        Ok(())
    }
}

impl Drop for DisplayAssertion {
    fn drop(&mut self) {
        let _ = self.release();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader},
        process::{Child, Command, Stdio},
        sync::mpsc::{self, Receiver},
        time::Duration,
    };

    use gio::{DBusMessageType, DBusSendMessageFlags};

    const HOLD_ADDRESS: &str = "NIMBLE_TEST_HOLD_AWAKE";
    const WAIT: Duration = Duration::from_secs(20);

    struct Process(Child);

    impl Drop for Process {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    fn private_bus() -> (Process, String) {
        let mut daemon = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("dbus-daemon runs the keep-awake tests");
        let mut address = String::new();
        BufReader::new(daemon.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();
        (Process(daemon), address.trim().to_owned())
    }

    #[derive(Debug, PartialEq, Eq)]
    enum Seen {
        Inhibited(String),
        Released(u32),
        Left(String),
    }

    fn mock_service(address: &str, service: &'static Service) -> (DBusConnection, Receiver<Seen>) {
        let connection = dbus::connect_to(address).unwrap();
        let (sender, seen) = mpsc::channel();
        connection.add_filter(move |connection, message, incoming| {
            let member = message.member().unwrap_or_default();
            let body = message.body();
            if incoming && message.message_type() == DBusMessageType::MethodCall {
                let reply = message.new_method_reply();
                if member == "Inhibit" {
                    assert_eq!(body, Some((service.request)()));
                    reply.set_body(&(7_u32,).to_variant());
                    let _ = sender.send(Seen::Inhibited(message.sender().unwrap().into()));
                } else if member == service.release {
                    let (cookie,) = body.unwrap().get::<(u32,)>().unwrap();
                    let _ = sender.send(Seen::Released(cookie));
                }
                let _ = connection.send_message(&reply, DBusSendMessageFlags::NONE);
                return None;
            }
            if incoming
                && member == "NameOwnerChanged"
                && let Some((name, _, owner)) =
                    body.and_then(|body| body.get::<(String, String, String)>())
                && owner.is_empty()
            {
                let _ = sender.send(Seen::Left(name));
            }
            Some(message.clone())
        });
        let bus = Target {
            name: "org.freedesktop.DBus",
            path: "/org/freedesktop/DBus",
            interface: "org.freedesktop.DBus",
        };
        for (method, parameters) in [
            (
                "AddMatch",
                ("type='signal',member='NameOwnerChanged'",).to_variant(),
            ),
            ("RequestName", (service.target.name, 0_u32).to_variant()),
        ] {
            dbus::call(
                &connection,
                &bus,
                method,
                Some(&parameters),
                DBusCallFlags::NONE,
            )
            .unwrap();
        }
        (connection, seen)
    }

    fn inhibitor(seen: &Receiver<Seen>) -> String {
        loop {
            if let Seen::Inhibited(name) = seen.recv_timeout(WAIT).unwrap() {
                return name;
            }
        }
    }

    fn wait_for(seen: &Receiver<Seen>, expected: &Seen) {
        while seen.recv_timeout(WAIT).unwrap() != *expected {}
    }

    #[test]
    fn each_desktop_service_keeps_the_display_awake_until_released() {
        for service in &SERVICES {
            let (_daemon, address) = private_bus();
            let (_mock, seen) = mock_service(&address, service);
            let mut held =
                DisplayAssertion::acquire_on(dbus::connect_to(&address).unwrap()).unwrap();
            let name = inhibitor(&seen);
            assert_eq!(held.release(), Ok(()));
            wait_for(&seen, &Seen::Released(7));
            wait_for(&seen, &Seen::Left(name));
            assert_eq!(held.release(), Ok(()));
        }
    }

    #[test]
    fn says_so_when_the_desktop_has_no_inhibit_service() {
        let (_daemon, address) = private_bus();
        let error = DisplayAssertion::acquire_on(dbus::connect_to(&address).unwrap())
            .err()
            .unwrap();
        assert_eq!(
            error.to_string(),
            "This desktop has no service for keeping the display awake."
        );
    }

    #[test]
    fn killing_the_process_ends_keep_awake() {
        let (_daemon, address) = private_bus();
        let (_mock, seen) = mock_service(&address, &SERVICES[0]);
        let mut holder = Process(
            Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "bar::device::linux::awake::tests::hold_display_awake",
                    "--ignored",
                ])
                .env(HOLD_ADDRESS, &address)
                .stdout(Stdio::null())
                .spawn()
                .unwrap(),
        );
        let name = inhibitor(&seen);
        assert!(holder.0.try_wait().unwrap().is_none());
        assert!(seen.try_recv().is_err());
        holder.0.kill().unwrap();
        wait_for(&seen, &Seen::Left(name));
    }

    #[test]
    #[ignore = "killing_the_process_ends_keep_awake starts this in a process of its own"]
    fn hold_display_awake() {
        let Ok(address) = std::env::var(HOLD_ADDRESS) else {
            return;
        };
        let _held = DisplayAssertion::acquire_on(dbus::connect_to(&address).unwrap()).unwrap();
        std::thread::sleep(Duration::from_secs(60));
    }
}
