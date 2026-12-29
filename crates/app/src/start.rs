use gtk4::prelude::*;
use gtk4::{Align, Button, EventControllerKey, Image, Label, Orientation, gdk, glib, pango};
use serch_core::address;
use serch_core::history::Visit;
use serch_core::server::Server;

use crate::button;

const WIDTH: i32 = 640;
const COLUMNS: usize = 3;

pub struct Start {
    frame: gtk4::Box,
    search: Button,
    servers: gtk4::Box,
    visits: gtk4::Box,
}

impl Start {
    pub fn new() -> Self {
        let row = gtk4::Box::new(Orientation::Horizontal, 12);
        row.append(&Image::from_icon_name("serch-search-symbolic"));
        row.append(&Label::new(Some("Buscar ou digitar endereço")));
        let search = Button::builder()
            .child(&row)
            .css_classes(["search"])
            .build();
        search.set_cursor_from_name(Some("text"));
        let section = || gtk4::Box::new(Orientation::Vertical, 10);
        let (servers, visits) = (section(), section());
        let frame = gtk4::Box::builder()
            .orientation(Orientation::Vertical)
            .spacing(28)
            .width_request(WIDTH)
            .halign(Align::Center)
            .valign(Align::Center)
            .css_classes(["home"])
            .visible(false)
            .build();
        frame.append(&search);
        frame.append(&servers);
        frame.append(&visits);
        Self {
            frame,
            search,
            servers,
            visits,
        }
    }

    pub fn frame(&self) -> &gtk4::Box {
        &self.frame
    }

    pub fn listen(&self, ask: impl Fn(&str) + Clone + 'static) {
        let asked = ask.clone();
        self.search.connect_clicked(move |_| asked(""));
        let keys = EventControllerKey::new();
        keys.connect_key_pressed(move |_, key, _, held| {
            let plain =
                !held.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK);
            match key.to_unicode() {
                Some(letter) if plain && !letter.is_control() && letter != ' ' => {
                    ask(&letter.to_string());
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            }
        });
        self.frame.add_controller(keys);
    }

    pub fn show(&self, shown: bool) {
        self.frame.set_visible(shown);
    }

    pub fn focus(&self) {
        self.search.grab_focus();
    }

    pub fn fill(&self, servers: &[Server], visits: &[Visit], go: impl Fn(&str) + Clone + 'static) {
        let cards = servers.iter().map(|server| {
            let name = server.folder.as_ref().unwrap_or(&server.program);
            let place = address::brief(&server.url()).to_owned();
            card(
                "serch-server-symbolic",
                name,
                &place,
                server.url(),
                go.clone(),
            )
        });
        section(&self.servers, "Rodando aqui", cards.collect());
        let cards = visits.iter().map(|visit| {
            let place = address::host(&visit.url);
            let name = if visit.title.is_empty() {
                place
            } else {
                &visit.title
            };
            card(
                "serch-history-symbolic",
                name,
                place,
                visit.url.clone(),
                go.clone(),
            )
        });
        section(&self.visits, "Visitado há pouco", cards.collect());
    }
}

fn section(place: &gtk4::Box, title: &str, cards: Vec<Button>) {
    while let Some(child) = place.first_child() {
        place.remove(&child);
    }
    place.set_visible(!cards.is_empty());
    place.append(
        &Label::builder()
            .label(title)
            .xalign(0.0)
            .css_classes(["heading"])
            .build(),
    );
    for line in cards.chunks(COLUMNS) {
        let row = gtk4::Box::builder().spacing(12).homogeneous(true).build();
        for at in 0..COLUMNS {
            match line.get(at) {
                Some(card) => row.append(card),
                None => row.append(&gtk4::Box::builder().build()),
            }
        }
        place.append(&row);
    }
}

fn card(icon: &str, name: &str, place: &str, url: String, go: impl Fn(&str) + 'static) -> Button {
    let label = |text: &str, class: &str| {
        Label::builder()
            .label(text)
            .ellipsize(pango::EllipsizeMode::End)
            .max_width_chars(1)
            .hexpand(true)
            .xalign(0.0)
            .css_classes([class])
            .build()
    };
    let texts = gtk4::Box::builder()
        .orientation(Orientation::Vertical)
        .valign(Align::Center)
        .build();
    texts.append(&label(name, "name"));
    texts.append(&label(place, "detail"));
    let row = gtk4::Box::new(Orientation::Horizontal, 12);
    row.append(&Image::from_icon_name(icon));
    row.append(&texts);
    let button = Button::builder().child(&row).css_classes(["card"]).build();
    button::hand(&button);
    button.connect_clicked(move |_| go(&url));
    button
}
