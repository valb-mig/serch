use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{
    ArrowType, Button, FileLauncher, Label, ListBox, MenuButton, Orientation, Popover, ProgressBar,
    ScrolledWindow, SelectionMode, Window, gio, glib, pango,
};
use serch_core::file;
use webkit6::Download;

const WIDTH: i32 = 360;
const HEIGHT: i32 = 420;

#[derive(Clone)]
pub struct Downloads(Rc<Parts>);

struct Parts {
    button: MenuButton,
    list: ListBox,
    active: Cell<u32>,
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
            .icon_name("folder-download-symbolic")
            .direction(ArrowType::Up)
            .tooltip_text("Downloads (Ctrl+J)")
            .popover(&Popover::builder().child(&scroll).build())
            .build();
        Self(Rc::new(Parts {
            button,
            list,
            active: Cell::default(),
        }))
    }

    pub fn button(&self) -> &MenuButton {
        &self.0.button
    }

    pub fn active(&self) -> u32 {
        self.0.active.get()
    }

    pub fn track(&self, download: &Download) {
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
        self.0.active.set(self.active() + 1);
        self.0.button.popup();

        let shown = row.clone();
        download.connect_destination_notify(move |download| {
            if let Some(path) = path(download) {
                shown.name.set_label(&title(&path));
            }
        });
        let shown = row.clone();
        download.connect_estimated_progress_notify(move |download| {
            shown.bar.set_fraction(download.estimated_progress());
        });

        let failed = Rc::new(Cell::new(false));
        let (shown, fault) = (row.clone(), failed.clone());
        download.connect_failed(move |_, error| {
            fault.set(true);
            let cancelled = error.matches(webkit6::DownloadError::CancelledByUser);
            shown.end(if cancelled { "Cancelado" } else { "Falhou" });
        });
        let (shown, downloads) = (row.clone(), self.clone());
        download.connect_finished(move |download| {
            downloads.0.active.set(downloads.active().saturating_sub(1));
            if failed.get() {
                return;
            }
            shown.end(if cut(download) {
                "Incompleto: a conexão caiu antes do fim"
            } else {
                "Concluído"
            });
            shown.offer(path(download));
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
            stop: button("process-stop-symbolic", "Cancelar", true),
            open: button("document-open-symbolic", "Abrir arquivo", false),
            folder: button("folder-open-symbolic", "Mostrar na pasta", false),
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

fn button(icon: &str, name: &str, visible: bool) -> Button {
    Button::builder()
        .icon_name(icon)
        .tooltip_text(name)
        .visible(visible)
        .build()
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
