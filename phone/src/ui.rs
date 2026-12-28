//! `Lemon`, what the QML side sees: the service's data and orders. Nothing
//! here waits on the window's thread: a question is answered by a signal.

use std::collections::HashSet;
use std::pin::Pin;
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use zbus::blocking::{Connection, MessageIterator, connection::Builder};

use crate::daemon::{LARGE, SMALL};
use crate::{BUS, IFACE, PATH, store};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        type Lemon = super::LemonRust;

        /// "state", "queue", "seek", "library" or "all": ask for it again
        #[qsignal]
        fn changed(self: Pin<&mut Lemon>, what: &QString);
        #[qsignal]
        fn failed(self: Pin<&mut Lemon>, text: &QString);
        /// the answer to `ask`, as JSON; {"error": TEXT} if it failed
        #[qsignal]
        fn answered(self: Pin<&mut Lemon>, id: i32, json: &QString);
        /// the picture `url` can be read now
        #[qsignal]
        fn covered(self: Pin<&mut Lemon>, url: &QString);
        /// opened a second time
        #[qsignal]
        fn knocked(self: Pin<&mut Lemon>);

        #[qinvokable]
        fn start(self: Pin<&mut Lemon>);
        #[qinvokable]
        fn ask(self: Pin<&mut Lemon>, what: &QString, arg: &QString) -> i32;
        #[qinvokable]
        fn order(self: Pin<&mut Lemon>, what: &QString, a: &QString, b: &QString);
        /// the file of a picture, "" while it is fetched (then `covered`)
        #[qinvokable]
        fn cover(self: Pin<&mut Lemon>, url: &QString, large: bool) -> QString;
    }
    impl cxx_qt::Threading for Lemon {}
}

#[derive(Default)]
pub struct LemonRust {
    last: i32,
    fetching: HashSet<(String, bool)>,
}

static BUS_CONN: OnceLock<Connection> = OnceLock::new();

fn bus() -> zbus::Result<Connection> {
    if let Some(c) = BUS_CONN.get() {
        return Ok(c.clone());
    }
    let c = Builder::session()?.method_timeout(Duration::from_secs(60)).build()?;
    Ok(BUS_CONN.get_or_init(|| c).clone())
}

pub fn order(what: &str, a: &str, b: &str) -> zbus::Result<()> {
    bus()?.call_method(Some(BUS), PATH, Some(IFACE), "Do", &(what, a, b)).map(drop)
}

fn get(what: &str, arg: &str) -> String {
    let r = bus()
        .and_then(|c| c.call_method(Some(BUS), PATH, Some(IFACE), "Get", &(what, arg)))
        .and_then(|m| m.body().deserialize::<String>());
    r.unwrap_or_else(|e| {
        log::error!("{what}: {e}");
        r#"{"error":"El servicio de música no responde"}"#.into()
    })
}

// ── one window ──
struct Door(Mutex<Sender<()>>);

#[zbus::interface(name = "org.nx769j.Lemon.Window")]
impl Door {
    fn open(&self) {
        let _ = self.0.lock().unwrap_or_else(|e| e.into_inner()).send(());
    }
}

const WINDOW: &str = "org.nx769j.Lemon.Window";
static KNOCKS: OnceLock<Mutex<Option<Receiver<()>>>> = OnceLock::new();
static DOOR: OnceLock<Connection> = OnceLock::new();

/// False if the window is already open: it gets the focus.
pub fn claim() -> bool {
    let (tx, rx) = channel();
    let made = Builder::session().and_then(|b| b.serve_at("/", Door(Mutex::new(tx)))).and_then(|b| b.build());
    let Ok(conn) = made else { return true };
    use zbus::fdo::RequestNameFlags as F;
    if conn.request_name_with_flags(WINDOW, F::DoNotQueue.into()).is_ok() {
        let _ = KNOCKS.set(Mutex::new(Some(rx)));
        let _ = DOOR.set(conn);
        return true;
    }
    let _ = conn.call_method(Some(WINDOW), "/", Some(WINDOW), "Open", &());
    let _ = Command::new("hyprctl")
        .args(["dispatch", "hl.dsp.focus({ window = \"class:lemon\" })"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    false
}

impl qobject::Lemon {
    pub fn start(self: Pin<&mut Self>) {
        let Some(rx) = KNOCKS.get().and_then(|k| k.lock().ok()?.take()) else { return };
        let qt = self.qt_thread();
        std::thread::spawn(move || {
            for () in rx {
                if qt.queue(|t| t.knocked()).is_err() {
                    return;
                }
            }
        });
        let qt = self.qt_thread();
        std::thread::spawn(move || {
            let Ok(c) = Connection::session() else { return };
            let it = MessageIterator::from(&c);
            for r in [
                format!("type='signal',interface='{IFACE}'"),
                format!("type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='{BUS}'"),
            ] {
                let _ = c.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "AddMatch", &(r,));
            }
            for m in it.flatten() {
                let h = m.header();
                let Some(member) = h.member().map(|x| x.to_string()) else { continue };
                let what = match member.as_str() {
                    "Changed" | "Failed" => m.body().deserialize::<(String,)>().map(|x| x.0).unwrap_or_default(),
                    // it left (nothing to ask) or came back
                    "NameOwnerChanged" => match m.body().deserialize::<(String, String, String)>() {
                        Ok((_, _, new)) if !new.is_empty() => "all".to_string(),
                        _ => continue,
                    },
                    _ => continue,
                };
                let r = qt.queue(move |t| {
                    let q = QString::from(&what);
                    if member == "Failed" { t.failed(&q) } else { t.changed(&q) }
                });
                if r.is_err() {
                    return;
                }
            }
        });
    }

    pub fn ask(mut self: Pin<&mut Self>, what: &QString, arg: &QString) -> i32 {
        self.as_mut().rust_mut().last += 1;
        let id = self.rust().last;
        let (qt, what, arg) = (self.qt_thread(), what.to_string(), arg.to_string());
        std::thread::spawn(move || {
            let r = get(&what, &arg);
            let _ = qt.queue(move |t| t.answered(id, &QString::from(&r)));
        });
        id
    }

    pub fn order(self: Pin<&mut Self>, what: &QString, a: &QString, b: &QString) {
        let (qt, what, a, b) = (self.qt_thread(), what.to_string(), a.to_string(), b.to_string());
        // one after another, as they were given
        static LINE: Mutex<()> = Mutex::new(());
        std::thread::spawn(move || {
            let _turn = LINE.lock();
            if let Err(e) = order(&what, &a, &b) {
                log::error!("{what}: {e}");
                let _ = qt.queue(|t| t.failed(&QString::from("El servicio de música no responde")));
            }
        });
    }

    pub fn cover(mut self: Pin<&mut Self>, url: &QString, large: bool) -> QString {
        let url = url.to_string();
        if url.is_empty() {
            return QString::default();
        }
        let edge = if large { LARGE } else { SMALL };
        let file = store::cover_file(&url, edge);
        if file.exists() {
            return QString::from(&format!("file://{}", file.display()));
        }
        // once: a picture that fails is not asked for again by this window
        if self.as_mut().rust_mut().fetching.insert((url.clone(), large)) {
            let qt = self.qt_thread();
            std::thread::spawn(move || {
                if get("cover", &format!("{edge} {url}")).starts_with('"') {
                    let _ = qt.queue(move |t| t.covered(&QString::from(&url)));
                }
            });
        }
        QString::default()
    }
}
