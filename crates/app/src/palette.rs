use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{
    Align, Entry, EventControllerFocus, EventControllerKey, Image, Label, ListBox, ListBoxRow,
    Orientation, PropagationPhase, ScrolledWindow, gdk, glib, pango,
};
use serch_core::address::{Address, WEB};
use serch_core::history::Visit;
use serch_core::suggest::{self, Group, Suggestion};

use crate::button;

const WIDTH: i32 = 680;
const HEIGHT: i32 = 440;
const MARGIN: i32 = 6;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Here,
    New,
    Past,
}

#[derive(Clone)]
pub struct Palette(Rc<Parts>);

struct Parts {
    frame: gtk4::Box,
    entry: Entry,
    list: ListBox,
    scroll: ScrolledWindow,
    found: RefCell<Vec<Suggestion>>,
    mode: Cell<Mode>,
}

impl Palette {
    pub fn new() -> Self {
        let entry = Entry::new();
        let list = ListBox::new();
        let scroll = ScrolledWindow::builder()
            .child(&list)
            .max_content_height(HEIGHT)
            .propagate_natural_height(true)
            .build();
        let frame = gtk4::Box::builder()
            .orientation(Orientation::Vertical)
            .spacing(8)
            .width_request(WIDTH)
            .halign(Align::Center)
            .valign(Align::Start)
            .visible(false)
            .css_classes(["palette", "glass"])
            .build();
        frame.append(&entry);
        frame.append(&scroll);
        Self(Rc::new(Parts {
            frame,
            entry,
            list,
            scroll,
            found: RefCell::default(),
            mode: Cell::default(),
        }))
    }

    pub fn frame(&self) -> &gtk4::Box {
        &self.0.frame
    }

    pub fn veil(&self) -> gtk4::Box {
        let veil = gtk4::Box::builder()
            .css_classes(["veil"])
            .can_target(false)
            .build();
        self.0
            .frame
            .bind_property("visible", &veil, "visible")
            .sync_create()
            .build();
        veil
    }

    pub fn mode(&self) -> Mode {
        self.0.mode.get()
    }

    pub fn listen(
        &self,
        typed: impl Fn(&str) -> Vec<Suggestion> + 'static,
        picked: impl Fn(Suggestion) + 'static,
        forgotten: impl Fn(&Visit) + 'static,
        closed: impl Fn() + 'static,
    ) {
        let (palette, typed) = (self.clone(), Rc::new(typed));
        let search = typed.clone();
        self.0.entry.connect_changed(move |entry| {
            if palette.0.frame.is_visible() {
                let text = entry.text();
                let found = typed(&text);
                let chosen = suggest::best(&text, &found);
                palette.fill(found, chosen);
            }
        });

        let (palette, closed) = (self.clone(), Rc::new(closed));
        let close = closed.clone();
        let pick = Rc::new(move |suggestion| {
            palette.0.frame.set_visible(false);
            close();
            picked(suggestion);
        });
        let (palette, choose) = (self.clone(), pick.clone());
        self.0.list.connect_row_activated(move |_, row| {
            if let Some(suggestion) = palette.at(row) {
                choose(suggestion);
            }
        });
        let palette = self.clone();
        self.0.entry.connect_activate(move |entry| {
            let selected = palette.selected();
            let written = || Address::parse(&entry.text()).map(Suggestion::Go);
            if let Some(suggestion) = selected.or_else(written) {
                pick(suggestion);
            }
        });

        let (palette, close) = (self.clone(), closed.clone());
        let keys = EventControllerKey::new();
        keys.set_propagation_phase(PropagationPhase::Capture);
        keys.connect_key_pressed(move |_, key, _, held| {
            match key {
                gdk::Key::Escape => {
                    palette.0.frame.set_visible(false);
                    close();
                }
                gdk::Key::Down => palette.step(1),
                gdk::Key::Up => palette.step(-1),
                gdk::Key::Delete if held.contains(gdk::ModifierType::SHIFT_MASK) => {
                    let Some(Suggestion::Visit(visit)) = palette.selected() else {
                        return glib::Propagation::Proceed;
                    };
                    forgotten(&visit);
                    palette.fill(search(&palette.0.entry.text()), Some(0));
                }
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
        self.0.frame.add_controller(keys);

        let palette = self.clone();
        self.0.list.set_header_func(move |row, before| {
            row.set_header(palette.heading(row, before).as_ref())
        });

        let palette = self.clone();
        let focus = EventControllerFocus::new();
        focus.connect_leave(move |_| {
            let window = palette.0.frame.root().and_downcast::<gtk4::Window>();
            if window.is_some_and(|window| window.is_active()) {
                palette.0.frame.set_visible(false);
            }
        });
        self.0.frame.add_controller(focus);
    }

    pub fn show(&self, mode: Mode, text: &str, found: Vec<Suggestion>) {
        let parts = &self.0;
        parts.mode.set(mode);
        parts.frame.set_visible(false);
        parts.entry.set_text(text);
        parts.entry.set_placeholder_text(Some(match mode {
            Mode::Here | Mode::New => "Buscar, digitar endereço, gh, npm ou mdn",
            Mode::Past => "Buscar no histórico (Shift+Delete apaga)",
        }));
        parts.frame.set_visible(true);
        self.center();
        parts.entry.grab_focus();
        self.fill(found, None);
    }

    fn center(&self) {
        let parts = &self.0;
        let room = parts.frame.parent().map_or(0, |root| root.height());
        let (_, field, _, _) = parts.entry.measure(Orientation::Vertical, -1);
        let top = (room - field - HEIGHT) / 2;
        parts.frame.set_margin_top(top.max(MARGIN));
    }

    pub fn write(&self, text: &str) {
        self.0.entry.set_text(text);
        self.0.entry.set_position(-1);
    }

    fn fill(&self, found: Vec<Suggestion>, chosen: Option<usize>) {
        let list = &self.0.list;
        list.remove_all();
        for suggestion in &found {
            let line = line(suggestion);
            button::hand(&line);
            list.append(&line);
        }
        self.0.scroll.set_visible(!found.is_empty());
        self.0.found.replace(found);
        list.invalidate_headers();
        self.0.scroll.vadjustment().set_value(0.0);
        let row = chosen
            .and_then(|at| i32::try_from(at).ok())
            .and_then(|at| list.row_at_index(at));
        list.select_row(row.as_ref());
    }

    fn step(&self, by: i32) {
        let list = &self.0.list;
        let next = list.selected_row().map_or(0, |row| row.index() + by);
        if let Some(row) = list.row_at_index(next) {
            list.select_row(Some(&row));
            self.reveal(&row);
        }
    }

    fn reveal(&self, row: &ListBoxRow) {
        if let Some(bounds) = row.compute_bounds(&self.0.list) {
            let (top, height) = (f64::from(bounds.y()), f64::from(bounds.height()));
            self.0.scroll.vadjustment().clamp_page(top, top + height);
        }
    }

    fn heading(&self, row: &ListBoxRow, before: Option<&ListBoxRow>) -> Option<Label> {
        let group = self.at(row)?.group();
        let above = before.and_then(|row| self.at(row)).map(|item| item.group());
        (self.mode() != Mode::Past && above != Some(group)).then(|| {
            Label::builder()
                .label(match group {
                    Group::Address => "Endereço",
                    Group::Open => "Aberto agora",
                    Group::Past => "Já visitado",
                    Group::Search => "Buscar",
                })
                .xalign(0.0)
                .css_classes(["heading"])
                .build()
        })
    }

    fn selected(&self) -> Option<Suggestion> {
        self.0.list.selected_row().and_then(|row| self.at(&row))
    }

    fn at(&self, row: &ListBoxRow) -> Option<Suggestion> {
        let index = usize::try_from(row.index()).ok()?;
        self.0.found.borrow().get(index).cloned()
    }
}

fn line(suggestion: &Suggestion) -> gtk4::Box {
    let (icon, title, detail) = match suggestion {
        Suggestion::Go(Address::Page(url)) => ("serch-go-symbolic", url.clone(), "Abrir".into()),
        Suggestion::Go(Address::Search { engine, words }) => (
            "serch-search-symbolic",
            words.clone(),
            format!("Buscar em {}", host(engine)),
        ),
        Suggestion::Tab(tab) => (
            "serch-page-symbolic",
            tab.title.clone(),
            "Aba aberta".into(),
        ),
        Suggestion::Server(server) => (
            "serch-server-symbolic",
            server.name(),
            format!("localhost:{}", server.port),
        ),
        Suggestion::Visit(visit) if visit.title.is_empty() => {
            (HISTORY, visit.url.clone(), String::new())
        }
        Suggestion::Visit(visit) => (HISTORY, visit.title.clone(), visit.url.clone()),
    };
    let row = gtk4::Box::new(Orientation::Horizontal, 10);
    row.append(&Image::from_icon_name(icon));
    row.append(&text(&title, 0.0, true));
    let detail = text(&detail, 1.0, false);
    detail.add_css_class("detail");
    detail.set_max_width_chars(36);
    row.append(&detail);
    row
}

const HISTORY: &str = "serch-history-symbolic";

fn text(value: &str, align: f32, wide: bool) -> Label {
    Label::builder()
        .label(value)
        .ellipsize(pango::EllipsizeMode::End)
        .single_line_mode(true)
        .xalign(align)
        .hexpand(wide)
        .build()
}

fn host(engine: &str) -> &str {
    if engine == WEB {
        return "DuckDuckGo";
    }
    engine
        .trim_start_matches("https://")
        .trim_start_matches("www.")
        .split('/')
        .next()
        .unwrap_or(engine)
}
