use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{
    ArrowType, Button, FileLauncher, Label, ListBox, MenuButton, Orientation, Popover, ProgressBar,
    ScrolledWindow, SelectionMode, Window, gio, glib, pango,
};
use serch_core::file;
use webkit6::Download;

use crate::button;

const WIDTH: i32 = 360;
const HEIGHT: i32 = 420;

#[derive(Clone)]
pub struct Downloads(Rc<Parts>);

pub enum Event {
    Started(String),
    Moved,
    Ended {
        name: String,
        state: &'static str,
        whole: bool,
    },
}

const DONE: &str = "Concluído";
const CANCELLED: &str = "Cancelado";

struct Parts {
    button: MenuButton,
    list: ListBox,
    active: RefCell<Vec<Download>>,
}

struct Row {
    name: Label,
    state: Label,
    bar: ProgressBar,
    stop: Button,
    open: Button,
    folder: Button,
}

impl Downloads {
    pub fn new() -> Self {
        let list = ListBox::builder()
            .selection_mode(SelectionMode::None)
            .build();
        list.set_placeholder(Some(&Label::new(Some("Nenhum download nesta sessão"))));
        let scroll = ScrolledWindow::builder()
            .child(&list)
            .width_request(WIDTH)
            .max_content_height(HEIGHT)
            .propagate_natural_height(true)
            .build();
        let button = MenuButton::builder()
            .icon_name("serch-download-symbolic")
            .direction(ArrowType::Up)
            .tooltip_text("Downloads (Ctrl+J)")
            .popover(&Popover::builder().child(&scroll).build())
            .build();
        button::hand(&button);
        Self(Rc::new(Parts {
            button,
            list,
            active: RefCell::default(),
        }))
    }

    pub fn button(&self) -> &MenuButton {
        &self.0.button
    }

    pub fn active(&self) -> usize {
        self.0.active.borrow().len()
    }

    pub fn progress(&self) -> Option<String> {
        let active = self.0.active.borrow();
        let sized = active.iter().all(|download| {
            download
                .response()
                .is_some_and(|answer| answer.content_length() > 0)
        });
        if active.is_empty() {
            None
        } else if sized {
            let sum: f64 = active.iter().map(Download::estimated_progress).sum();
            Some(format!("{:.0}%", sum * 100.0 / active.len() as f64))
        } else {
            let received = active.iter().map(Download::received_data_length).sum();
            Some(glib::format_size(received).into())
        }
    }

    pub fn track(&self, download: &Download, tell: impl Fn(Event) + 'static) {
        download.connect_decide_destination(|download, name| {
            let folder = folder();
            let name = file::free(name, |name| folder.join(name).exists());
            match folder.join(name).to_str() {
                Some(path) => download.set_destination(path),
                None => download.cancel(),
            }
            true
        });

        let row = Rc::new(Row::new());
        self.0.list.prepend(&row.layout());
        self.0.active.borrow_mut().push(download.clone());

        let tell = Rc::new(tell);
        let (shown, started) = (row.clone(), tell.clone());
        download.connect_destination_notify(move |download| {
            if let Some(path) = path(download) {
                shown.name.set_label(&title(&path));
                started(Event::Started(title(&path)));
            }
        });
        let (shown, moved) = (row.clone(), tell.clone());
        download.connect_received_data(move |download, _| {
            shown.bar.set_fraction(download.estimated_progress());
            moved(Event::Moved);
        });

        let failed = Rc::new(Cell::new(None));
        let fault = failed.clone();
        download.connect_failed(move |_, error| {
            let cancelled = error.matches(webkit6::DownloadError::CancelledByUser);
            fault.set(Some(if cancelled { CANCELLED } else { "Falhou" }));
        });
        let (shown, downloads) = (row.clone(), self.clone());
        download.connect_finished(move |download| {
            downloads
                .0
                .active
                .borrow_mut()
                .retain(|other| other != download);
            let state = failed.get().unwrap_or(if cut(download) {
                "Incompleto: a conexão caiu antes do fim"
            } else {
                DONE
            });
            shown.end(state);
            if failed.get().is_none() {
                shown.offer(path(download));
            }
            tell(Event::Ended {
                name: path(download).map(|path| title(&path)).unwrap_or_default(),
                state,
                whole: state == DONE || state == CANCELLED,
            });
        });

        let download = download.clone();
        row.stop.connect_clicked(move |_| download.cancel());
    }
}

impl Row {
    fn new() -> Self {
        Self {
            name: Label::builder()
                .label("Começando")
                .ellipsize(pango::EllipsizeMode::Middle)
                .xalign(0.0)
                .hexpand(true)
                .build(),
            state: Label::builder().xalign(0.0).visible(false).build(),
            bar: ProgressBar::new(),
            stop: button::icon("serch-close-symbolic", "Cancelar"),
            open: hidden("serch-file-symbolic", "Abrir arquivo"),
            folder: hidden("serch-folder-symbolic", "Mostrar na pasta"),
        }
    }

    fn layout(&self) -> gtk4::Box {
        let top = gtk4::Box::new(Orientation::Horizontal, 4);
        top.append(&self.name);
        for button in [&self.stop, &self.open, &self.folder] {
            top.append(button);
        }
        let all = gtk4::Box::new(Orientation::Vertical, 4);
        all.add_css_class("download");
        all.append(&top);
        all.append(&self.bar);
        all.append(&self.state);
        all
    }

    fn end(&self, state: &str) {
        self.state.set_label(state);
        self.state.set_visible(true);
        self.bar.set_visible(false);
        self.stop.set_visible(false);
    }

    fn offer(&self, path: Option<PathBuf>) {
        let Some(path) = path else {
            return;
        };
        let launcher = FileLauncher::new(Some(&gio::File::for_path(path)));
        let file = launcher.clone();
        self.open.connect_clicked(move |button| {
            file.launch(window(button).as_ref(), gio::Cancellable::NONE, report);
        });
        self.folder.connect_clicked(move |button| {
            launcher.open_containing_folder(
                window(button).as_ref(),
                gio::Cancellable::NONE,
                report,
            );
        });
        self.open.set_visible(true);
        self.folder.set_visible(true);
    }
}

fn hidden(icon: &str, name: &str) -> Button {
    let button = button::icon(icon, name);
    button.set_visible(false);
    button
}

fn window(button: &Button) -> Option<Window> {
    button.root().and_downcast()
}

fn report(result: Result<(), glib::Error>) {
    if let Err(fault) = result {
        eprintln!("Não abriu: {fault}");
    }
}

fn cut(download: &Download) -> bool {
    download
        .response()
        .is_some_and(|answer| download.received_data_length() < answer.content_length())
}

fn folder() -> PathBuf {
    glib::user_special_dir(glib::UserDirectory::Downloads).unwrap_or_else(glib::home_dir)
}

fn path(download: &Download) -> Option<PathBuf> {
    download
        .destination()
        .map(|path| PathBuf::from(path.as_str()))
}

fn title(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
