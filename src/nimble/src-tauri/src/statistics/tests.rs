use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::Receiver;

use serde_json::{Value, json};

use super::summary::tests::facts;
use super::*;

const TUESDAY: i64 = 20_809 * 86_400 + 60;
const DAY: i64 = 86_400;

#[derive(Clone, Copy)]
enum Reply {
    Status(u16),
    Redirect,
    HangUp,
    Silence,
}

struct Server {
    address: String,
    bodies: Receiver<String>,
    connections: Arc<AtomicUsize>,
}

impl Server {
    fn replying(reply: Reply) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/v1/nimble", listener.local_addr().unwrap());
        let location = address.clone();
        let (seen, bodies) = channel();
        let connections = Arc::new(AtomicUsize::new(0));
        let counted = connections.clone();
        std::thread::spawn(move || {
            let mut open = Vec::new();
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                counted.fetch_add(1, Ordering::SeqCst);
                let _ = seen.send(read_request(&mut stream));
                match reply {
                    Reply::Status(status) => {
                        let _ = write!(
                            stream,
                            "HTTP/1.1 {status} Reply\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                        );
                    }
                    Reply::Redirect => {
                        let _ = write!(
                            stream,
                            "HTTP/1.1 307 Reply\r\nlocation: {location}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                        );
                    }
                    Reply::HangUp => {}
                    Reply::Silence => open.push(stream),
                }
            }
        });
        Self {
            address,
            bodies,
            connections,
        }
    }

    fn received(&self) -> Vec<Value> {
        self.bodies
            .try_iter()
            .map(|request| {
                let (head, body) = request.split_once("\r\n\r\n").unwrap();
                let head = head.to_lowercase();
                assert!(head.starts_with("post /v1/nimble "), "{head}");
                assert!(head.contains("content-type: application/json"), "{head}");
                serde_json::from_str(body).unwrap()
            })
            .collect()
    }

    fn connections(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }
}

fn read_request(stream: &mut TcpStream) -> String {
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut request = Vec::new();
    let mut part = [0; 4096];
    while let Ok(read) = stream.read(&mut part) {
        request.extend_from_slice(&part[..read]);
        let text = String::from_utf8_lossy(&request);
        let whole = text.split_once("\r\n\r\n").is_some_and(|(head, body)| {
            head.to_lowercase()
                .lines()
                .find_map(|line| line.strip_prefix("content-length: ")?.parse::<usize>().ok())
                .is_some_and(|length| body.len() >= length)
        });
        if read == 0 || whole {
            break;
        }
    }
    String::from_utf8(request).unwrap()
}

fn nobody_listens() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    format!("http://{}/v1/nimble", listener.local_addr().unwrap())
}

fn open(folder: &Path, address: &str) -> Statistics {
    let mut statistics = Statistics::open(
        folder,
        Some(calendar::day(TUESDAY)),
        Some(address.into()),
        false,
    );
    statistics.timeouts = Timeouts {
        connect: Duration::from_secs(1),
        total: Duration::from_secs(2),
    };
    statistics
}

fn check(statistics: &Statistics, now: i64) {
    statistics.check(|| Share::On, Health::default(), now, facts);
}

fn confirmed(folder: &Path, address: &str) -> Statistics {
    let statistics = open(folder, address);
    statistics
        .confirm(Some(Route::Quick), || Share::On)
        .unwrap();
    statistics
}

fn saved(folder: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(folder.join(FILE)).unwrap()).unwrap()
}

#[test]
fn nothing_is_counted_or_sent_before_continue() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::replying(Reply::Status(204));
    let statistics = open(folder.path(), &server.address);
    check(&statistics, TUESDAY);
    count(Feature::Snap);
    count_layout(Mode::Zones);
    let trouble = Health {
        config_error: true,
        permission_missing: true,
    };
    statistics.check(|| Share::On, trouble, TUESDAY + DAY, facts);
    assert_eq!(server.connections(), 0);
    assert_eq!(
        saved(folder.path())["counts"],
        serde_json::to_value(counts::Counts::default()).unwrap()
    );

    statistics
        .confirm(Some(Route::Custom), || Share::On)
        .unwrap();
    check(&statistics, TUESDAY + DAY);
    let sent = server.received();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["setup"]["route"], "custom");
    assert_eq!(sent[0]["used"]["snap"], "none");
    assert_eq!(sent[0]["health"]["config_error"], false);
}

#[test]
fn one_summary_goes_each_utc_day_and_counts_start_again() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::replying(Reply::Status(204));
    let statistics = confirmed(folder.path(), &server.address);
    count(Feature::Snap);
    count(Feature::Cli);
    count(Feature::Cli);
    count_panel("ai");
    check(&statistics, TUESDAY);
    let first = server.received();
    assert_eq!(first[0]["used"]["snap"], "1");
    assert_eq!(first[0]["used"]["cli"], "2-9");
    assert_eq!(first[0]["used"]["panels_opened"], json!(["ai"]));
    assert_eq!(first[0]["install"]["first_this_week"], true);

    count(Feature::BenchOpen);
    check(&statistics, TUESDAY + DAY - 120);
    drop(statistics);
    let reopened = open(folder.path(), &server.address);
    check(&reopened, TUESDAY + DAY - 90);
    assert_eq!(server.received(), Vec::<Value>::new());

    check(&reopened, TUESDAY + DAY);
    let second = server.received();
    assert_eq!(second.len(), 1);
    assert_eq!(second[0]["used"]["snap"], "none");
    assert_eq!(second[0]["used"]["bench_open"], "1");
    assert_eq!(second[0]["used"]["panels_opened"], json!([]));
    assert_eq!(second[0]["install"]["first_this_week"], false);
    assert_eq!(second[0]["install"]["first_this_month"], false);
}

#[test]
fn unsent_counts_survive_a_restart() {
    let folder = tempfile::tempdir().unwrap();
    let address = nobody_listens();
    let statistics = confirmed(folder.path(), &address);
    count(Feature::LeaderCut);
    statistics.close(TUESDAY);
    drop(statistics);

    let server = Server::replying(Reply::Status(204));
    let reopened = open(folder.path(), &server.address);
    check(&reopened, TUESDAY + 5);
    let sent = server.received();
    assert_eq!(sent[0]["used"]["leader_cut"], "1");
    assert_eq!(sent[0]["health"]["unclean_exit"], false);
}

#[test]
fn a_run_that_never_quit_is_reported_once() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::replying(Reply::Status(204));
    drop(confirmed(folder.path(), &server.address));
    let reopened = open(folder.path(), &server.address);
    check(&reopened, TUESDAY);
    check(&reopened, TUESDAY + DAY);
    let sent = server.received();
    assert_eq!(sent[0]["health"]["unclean_exit"], true);
    assert_eq!(sent[1]["health"]["unclean_exit"], false);
}

#[test]
fn a_failed_restart_resumes_counting_after_a_minute() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::replying(Reply::Status(204));
    let statistics = confirmed(folder.path(), &server.address);
    statistics.close(TUESDAY);
    check(&statistics, TUESDAY + 30);
    assert_eq!(server.connections(), 0);
    assert_eq!(saved(folder.path())["running"], false);
    count(Feature::Snap);
    check(&statistics, TUESDAY + 61);
    assert_eq!(server.received()[0]["used"]["snap"], "1");
    assert_eq!(saved(folder.path())["running"], true);
}

#[test]
fn a_refused_connection_is_tried_once_more_and_keeps_its_counts() {
    let folder = tempfile::tempdir().unwrap();
    let mut statistics = confirmed(folder.path(), &nobody_listens());
    count(Feature::Snap);
    check(&statistics, TUESDAY);
    let server = Server::replying(Reply::Status(204));
    statistics.address = Some(server.address.clone());
    check(&statistics, TUESDAY + 60);
    assert_eq!(server.connections(), 0);
    count(Feature::Snap);
    check(&statistics, TUESDAY + 300);
    let sent = server.received();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["used"]["snap"], "2-9");
    assert_eq!(sent[0]["install"]["first_this_week"], true);
}

#[test]
fn a_second_refused_connection_waits_for_the_next_day() {
    let folder = tempfile::tempdir().unwrap();
    let mut statistics = confirmed(folder.path(), &nobody_listens());
    count(Feature::Snap);
    check(&statistics, TUESDAY);
    check(&statistics, TUESDAY + 300);
    let server = Server::replying(Reply::Status(204));
    statistics.address = Some(server.address.clone());
    check(&statistics, TUESDAY + 3_600);
    assert_eq!(server.connections(), 0);
    check(&statistics, TUESDAY + DAY);
    assert_eq!(server.received()[0]["used"]["snap"], "1");
}

#[test]
fn a_summary_that_may_have_arrived_is_never_sent_again() {
    for reply in [
        Reply::Status(500),
        Reply::Status(429),
        Reply::Status(200),
        Reply::Redirect,
        Reply::HangUp,
        Reply::Silence,
    ] {
        let folder = tempfile::tempdir().unwrap();
        let server = Server::replying(reply);
        let statistics = confirmed(folder.path(), &server.address);
        count(Feature::Snap);
        check(&statistics, TUESDAY);
        check(&statistics, TUESDAY + 600);
        assert_eq!(server.connections(), 1);
        check(&statistics, TUESDAY + DAY);
        let sent = server.received();
        assert_eq!(sent.len(), 2);
        assert_eq!(sent[0]["used"]["snap"], "1");
        assert_eq!(sent[1]["used"]["snap"], "none");
    }
}

#[test]
fn turning_sharing_off_deletes_the_counts_and_stops_sending() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::replying(Reply::Status(204));
    let statistics = confirmed(folder.path(), &nobody_listens());
    count(Feature::Snap);
    count_layout(Mode::Tiles);
    check(&statistics, TUESDAY);
    assert_eq!(saved(folder.path())["counts"]["snap"], 1);

    statistics.apply(|| Share::Off).unwrap();
    assert_eq!(
        saved(folder.path())["counts"],
        serde_json::to_value(counts::Counts::default()).unwrap()
    );
    count(Feature::Snap);
    let off = Statistics {
        address: Some(server.address.clone()),
        ..statistics
    };
    off.check(|| Share::Off, Health::default(), TUESDAY + DAY, facts);
    assert_eq!(server.connections(), 0);

    off.apply(|| Share::On).unwrap();
    check(&off, TUESDAY + DAY);
    assert_eq!(server.received()[0]["used"]["snap"], "none");
    off.apply(|| Share::Off).unwrap();
    off.apply(|| Share::On).unwrap();
    check(&off, TUESDAY + DAY + 60);
    assert_eq!(server.connections(), 1);
}

#[test]
fn do_not_track_stops_counting_deletes_counts_and_shows_sharing_off() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::replying(Reply::Status(204));
    let statistics = confirmed(folder.path(), &nobody_listens());
    count(Feature::Snap);
    check(&statistics, TUESDAY);
    drop(statistics);

    let blocked = Statistics::open(folder.path(), None, Some(server.address.clone()), true);
    count(Feature::Snap);
    check(&blocked, TUESDAY + DAY);
    assert_eq!(server.connections(), 0);
    assert_eq!(saved(folder.path())["counts"]["snap"], 0);
    let status = blocked.status(Share::On);
    assert!(status.confirmed && status.do_not_track && !status.share);
}

#[test]
fn do_not_track_is_read_as_a_switch() {
    for asked in ["1", "true", "yes", " 1 "] {
        assert!(asks_not_to_track(Some(asked)), "{asked:?}");
    }
    for not_asked in [None, Some(""), Some("0"), Some("false"), Some("FALSE")] {
        assert!(!asks_not_to_track(not_asked), "{not_asked:?}");
    }
}

#[test]
fn unreadable_settings_send_nothing_and_keep_the_counts() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::replying(Reply::Status(204));
    let statistics = confirmed(folder.path(), &server.address);
    count(Feature::Snap);
    let refused = Health {
        config_error: true,
        permission_missing: false,
    };
    statistics.check(|| Share::Unreadable, refused, TUESDAY, facts);
    count(Feature::Snap);
    assert_eq!(server.connections(), 0);
    check(&statistics, TUESDAY + 60);
    let sent = server.received();
    assert_eq!(sent[0]["used"]["snap"], "1");
    assert_eq!(sent[0]["health"]["config_error"], true);
}

#[test]
fn the_preview_is_the_summary_that_is_sent() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::replying(Reply::Status(204));
    let statistics = confirmed(folder.path(), &server.address);
    count(Feature::WindowFocusMove);
    count_layout(Mode::Scrolling);
    let shown = statistics.preview(&facts(), None, TUESDAY);
    check(&statistics, TUESDAY);
    assert_eq!(
        server.received(),
        [serde_json::from_str::<Value>(&shown).unwrap()]
    );
}

#[test]
fn a_build_without_an_address_sends_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let statistics = Statistics::open(folder.path(), None, None, false);
    statistics.confirm(None, || Share::On).unwrap();
    statistics.check(
        || Share::On,
        Health::default(),
        TUESDAY,
        || panic!("nothing is gathered to send"),
    );
    assert!(!statistics.status(Share::On).sends);
}

#[test]
fn a_summary_that_cannot_be_marked_as_sent_stays_here() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::replying(Reply::Status(204));
    let statistics = confirmed(folder.path(), &server.address);
    std::fs::remove_file(folder.path().join(FILE)).unwrap();
    std::fs::create_dir(folder.path().join(FILE)).unwrap();
    check(&statistics, TUESDAY);
    assert_eq!(server.connections(), 0);
}

#[test]
fn a_clock_set_forward_does_not_stop_later_summaries() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::replying(Reply::Status(204));
    let statistics = confirmed(folder.path(), &server.address);
    check(&statistics, TUESDAY + 400 * DAY);
    check(&statistics, TUESDAY);
    check(&statistics, TUESDAY + 60);
    assert_eq!(server.connections(), 2);
}

#[test]
fn the_choice_is_read_from_settings() {
    let folder = tempfile::tempdir().unwrap();
    let store = ConfigStore::new(folder.path());
    assert_eq!(Share::read(&store), Share::On);
    for (written, read) in [
        ("version = 1\ntextScale = 110\n", Share::On),
        ("version = 1\nshareStatistics = true\n", Share::On),
        ("version = 1\nshareStatistics = false\n", Share::Off),
        ("version = 1\nshareStatistics = \n", Share::Unreadable),
    ] {
        std::fs::write(folder.path().join("settings.toml"), written).unwrap();
        assert_eq!(
            Share::read(&ConfigStore::new(folder.path())),
            read,
            "{written}"
        );
    }
}

#[test]
fn only_an_empty_computer_counts_as_a_new_install() {
    let folder = tempfile::tempdir().unwrap();
    assert!(!holds_data(folder.path()));
    assert!(!holds_data(&folder.path().join("missing")));
    std::fs::write(folder.path().join("location.json"), "{}").unwrap();
    assert!(holds_data(folder.path()));
}

#[test]
fn the_preview_before_continue_shows_the_route_that_is_sent() {
    for (route, name) in [(Route::Quick, "quick"), (Route::Custom, "custom")] {
        let folder = tempfile::tempdir().unwrap();
        let server = Server::replying(Reply::Status(204));
        let statistics = open(folder.path(), &server.address);
        let shown: Value =
            serde_json::from_str(&statistics.preview(&facts(), Some(route), TUESDAY)).unwrap();
        assert_eq!(shown["setup"]["route"], name);
        statistics.confirm(Some(route), || Share::On).unwrap();
        check(&statistics, TUESDAY);
        assert_eq!(server.received(), [shown]);
    }
}

#[test]
fn a_connection_that_stalls_before_anything_is_sent_is_tried_again() {
    let folder = tempfile::tempdir().unwrap();
    let stalled = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("https://{}/v1/nimble", stalled.local_addr().unwrap());
    let mut statistics = confirmed(folder.path(), &address);
    count(Feature::Snap);
    check(&statistics, TUESDAY);
    let server = Server::replying(Reply::Status(204));
    statistics.address = Some(server.address.clone());
    check(&statistics, TUESDAY + 300);
    assert_eq!(server.received()[0]["used"]["snap"], "1");
}

#[test]
fn a_check_never_sends_with_a_choice_read_before_sharing_was_turned_off() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::replying(Reply::Status(204));
    let statistics = confirmed(folder.path(), &server.address);
    count(Feature::Snap);
    let saved_choice = Mutex::new(Share::On);
    std::thread::scope(|scope| {
        let (asked, asks) = channel();
        let (saved, waits) = channel();
        let (statistics, saved_choice) = (&statistics, &saved_choice);
        let user = scope.spawn(move || {
            asks.recv().unwrap();
            assert!(
                statistics.inner.try_lock().is_err(),
                "the choice is read while no other change can be applied"
            );
            *saved_choice.lock().unwrap() = Share::Off;
            saved.send(()).unwrap();
            statistics.apply(|| *saved_choice.lock().unwrap()).unwrap();
        });
        statistics.check(
            || {
                asked.send(()).unwrap();
                waits.recv().unwrap();
                *saved_choice.lock().unwrap()
            },
            Health::default(),
            TUESDAY,
            facts,
        );
        user.join().unwrap();
    });
    assert_eq!(server.connections(), 0);
    assert_eq!(saved(folder.path())["counts"]["snap"], 0);
}

#[test]
fn turning_sharing_off_while_facts_are_gathered_sends_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::replying(Reply::Status(204));
    let statistics = confirmed(folder.path(), &server.address);
    statistics.check(
        || Share::On,
        Health::default(),
        TUESDAY,
        || {
            statistics.apply(|| Share::Off).unwrap();
            facts()
        },
    );
    assert_eq!(server.connections(), 0);
}

#[test]
fn turning_sharing_off_stops_a_summary_that_is_still_connecting() {
    let folder = tempfile::tempdir().unwrap();
    let stalled = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("https://{}/v1/nimble", stalled.local_addr().unwrap());
    let mut statistics = confirmed(folder.path(), &address);
    statistics.timeouts.connect = Duration::from_secs(60);
    statistics.timeouts.total = Duration::from_secs(60);
    let started = std::time::Instant::now();
    std::thread::scope(|scope| {
        scope.spawn(|| check(&statistics, TUESDAY));
        let _connection = stalled.accept().unwrap();
        statistics.apply(|| Share::Off).unwrap();
    });
    assert!(started.elapsed() < Duration::from_secs(30));
}

#[test]
fn the_summary_says_whether_the_focus_highlight_is_on() {
    let folder = tempfile::tempdir().unwrap();
    let store = ConfigStore::new(folder.path()).upgraded();
    assert!(!focus_highlight(&store));
    crate::runtime::settings::save(&store, "highlight", json!({ "enabled": true })).unwrap();
    assert!(focus_highlight(&store));
}
