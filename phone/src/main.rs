//! Lemon for the phone.
//!   lemon                      the window
//!   lemon --daemon             the service: what sounds, the queue, the library
//!   lemon --do ORDER [A [B]]   an order, for the shell (toggle, heart, lyrics...)
//! The window only talks to the service (D-Bus, org.nx769j.Lemon).

mod daemon;
mod deck;
mod store;
mod ui;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

pub const BUS: &str = "org.nx769j.Lemon";
pub const PATH: &str = "/org/nx769j/Lemon";
pub const IFACE: &str = "org.nx769j.Lemon1";

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn,lemon=info")).init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let end = |r: anyhow::Result<()>| {
        if let Err(e) = r {
            log::error!("{e:#}");
            std::process::exit(1);
        }
    };
    match args.first().map(String::as_str) {
        Some("--daemon") => {
            // no client may be built before this
            let _ = rustls::crypto::ring::default_provider().install_default();
            return end(daemon::run());
        }
        Some("--do") => {
            let arg = |n: usize| args.get(n).cloned().unwrap_or_default();
            return end(ui::order(&arg(1), &arg(2), &arg(3)).map_err(Into::into));
        }
        _ => {}
    }
    if !ui::claim() {
        return;
    }
    let mut app = QGuiApplication::new();
    QGuiApplication::set_desktop_file_name(&QString::from("lemon"));
    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/qt/qml/LemonUi/qml/Main.qml"));
    }
    if let Some(app) = app.as_mut() {
        app.exec();
    }
}
