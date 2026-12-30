mod button;
mod downloads;
mod island;
mod network;
mod palette;
mod photo;
mod shield;
mod sidebar;
mod site;
mod start;
mod style;
mod switcher;
mod tab;
mod window;

use std::cell::OnceCell;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{Application, gio, glib};

use window::Window;

const ID: &str = "io.github.valb-mig.serch";
const NAME: &str = "serch";

const KEYS: [(&str, &[&str]); 11] = [
    ("win.new", &["<Ctrl>t"]),
    ("win.close", &["<Ctrl>w"]),
    ("win.address", &["<Ctrl>l"]),
    ("win.history", &["<Ctrl>h"]),
    ("win.tabs", &["<Ctrl><Shift>s"]),
    ("win.reload", &["<Ctrl>r", "F5"]),
    ("win.back", &["<Alt>Left"]),
    ("win.forward", &["<Alt>Right"]),
    ("win.inspect", &["F12", "<Ctrl><Shift>i"]),
    ("win.shield", &["<Ctrl><Shift>b"]),
    ("win.downloads", &["<Ctrl>j"]),
];

fn main() -> glib::ExitCode {
    let app = Application::builder()
        .application_id(ID)
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();
    app.connect_startup(|app| {
        style::load();
        for (action, keys) in KEYS {
            app.set_accels_for_action(action, keys);
        }
    });
    let window = Rc::new(OnceCell::<Window>::new());
    let shown = window.clone();
    app.connect_activate(move |app| {
        let window = shown.get_or_init(|| Window::open(app));
        window.fill();
        window.present();
    });
    app.connect_open(move |app, files, _| {
        let window = window.get_or_init(|| Window::open(app));
        for file in files {
            window.visit(&file.uri());
        }
        window.present();
    });
    app.run()
}
