use std::cell::Cell;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{
    Align, Button, DragSource, DropTarget, Image, Label, ListBox, ListBoxRow, Orientation,
    PolicyType, Revealer, RevealerTransitionType, ScrolledWindow, gdk, glib, pango,
};
use serch_core::server::Server;

use crate::button;

pub const REACH: f64 = 290.0;

#[derive(Clone)]
pub struct Sidebar(Rc<Parts>);

struct Parts {
    slide: Revealer,
    panel: gtk4::Box,
    list: ListBox,
    local: gtk4::Box,
    title: Label,
    held: Cell<bool>,
    dragging: Cell<bool>,
}

impl Sidebar {
    pub fn new(tools: &[&gtk4::Widget]) -> Self {
        let list = ListBox::builder().css_classes(["tabs"]).build();
        let scroll = ScrolledWindow::builder()
            .child(&list)
            .hscrollbar_policy(PolicyType::Never)
            .propagate_natural_height(true)
            .build();
        let title = Label::builder()
            .label("Rodando aqui")
            .xalign(0.0)
            .css_classes(["heading"])
            .build();
        let local = gtk4::Box::new(Orientation::Vertical, 2);
        let foot = gtk4::Box::builder()
            .homogeneous(true)
            .valign(Align::End)
            .vexpand(true)
            .build();
        for tool in tools {
            foot.append(*tool);
        }

        let panel = gtk4::Box::builder()
            .orientation(Orientation::Vertical)
            .spacing(2)
            .css_classes(["sidebar", "glass"])
            .build();
        panel.append(&fresh());
        panel.append(&scroll);
        panel.append(&title);
        panel.append(&local);
        panel.append(&foot);
        let slide = Revealer::builder()
            .child(&panel)
            .halign(Align::End)
            .transition_type(RevealerTransitionType::SlideLeft)
            .transition_duration(240)
            .build();
        Self(Rc::new(Parts {
            slide,
            panel,
            list,
            local,
            title,
            held: Cell::default(),
            dragging: Cell::default(),
        }))
    }

    pub fn frame(&self) -> &Revealer {
        &self.0.slide
    }

    pub fn panel(&self) -> &gtk4::Box {
        &self.0.panel
    }

    pub fn listen(&self, picked: impl Fn(usize) + 'static, moved: impl Fn(u64, usize) + 'static) {
        self.0.list.connect_row_activated(move |_, row| {
            if let Ok(at) = usize::try_from(row.index()) {
                picked(at);
            }
        });
        let target = DropTarget::new(glib::Type::U64, gdk::DragAction::MOVE);
        let list = self.0.list.clone();
        target.connect_drop(move |_, value, _, y| {
            let at = list.row_at_y(y as i32).map(|row| row.index());
            match (value.get::<u64>(), at.map(usize::try_from)) {
                (Ok(id), Some(Ok(at))) => {
                    moved(id, at);
                    true
                }
                _ => false,
            }
        });
        self.0.list.add_controller(target);
    }

    pub fn add(&self, id: u64, content: &gtk4::Box) {
        let row = ListBoxRow::builder().child(content).build();
        button::hand(&row);
        let drag = DragSource::builder().actions(gdk::DragAction::MOVE).build();
        drag.connect_prepare(move |_, _, _| Some(gdk::ContentProvider::for_value(&id.to_value())));
        let sidebar = self.clone();
        drag.connect_drag_begin(move |_, _| sidebar.0.dragging.set(true));
        let sidebar = self.clone();
        drag.connect_drag_end(move |_, _, _| sidebar.0.dragging.set(false));
        row.add_controller(drag);
        self.0.list.append(&row);
    }

    pub fn remove(&self, content: &gtk4::Box) {
        if let Some(row) = row(content) {
            row.set_child(gtk4::Widget::NONE);
            self.0.list.remove(&row);
        }
    }

    pub fn place(&self, content: &gtk4::Box, at: usize) {
        if let (Some(row), Ok(at)) = (row(content), i32::try_from(at)) {
            self.0.list.remove(&row);
            self.0.list.insert(&row, at);
        }
    }

    pub fn choose(&self, content: &gtk4::Box) {
        self.0.list.select_row(row(content).as_ref());
    }

    pub fn servers(&self, servers: &[Server], visit: impl Fn(&str) + Clone + 'static) {
        while let Some(child) = self.0.local.first_child() {
            self.0.local.remove(&child);
        }
        for server in servers {
            let button = local(server);
            let (visit, url) = (visit.clone(), server.url());
            button.connect_clicked(move |_| visit(&url));
            self.0.local.append(&button);
        }
        self.0.title.set_visible(!servers.is_empty());
    }

    pub fn open(&self) -> bool {
        self.0.slide.reveals_child()
    }

    pub fn show(&self, held: bool) {
        self.0.held.set(held);
        self.0.slide.set_reveal_child(true);
    }

    pub fn hide(&self) {
        self.0.held.set(false);
        self.0.slide.set_reveal_child(false);
    }

    pub fn follow(&self, gap: f64) {
        if gap <= REACH {
            self.0.held.set(false);
        } else if self.open() && !self.0.held.get() && !self.0.dragging.get() {
            self.hide();
        }
    }
}

fn row(content: &gtk4::Box) -> Option<ListBoxRow> {
    content.parent().and_downcast()
}

fn fresh() -> Button {
    let row = gtk4::Box::new(Orientation::Horizontal, 10);
    row.append(&Image::from_icon_name("serch-add-symbolic"));
    row.append(&Label::new(Some("Nova aba")));
    let button = Button::builder()
        .child(&row)
        .action_name("win.new")
        .css_classes(["line", "faded"])
        .build();
    button::hand(&button);
    button
}

fn local(server: &Server) -> Button {
    let name = server.folder.as_ref().unwrap_or(&server.program);
    let name = Label::builder()
        .label(name)
        .ellipsize(pango::EllipsizeMode::End)
        .xalign(0.0)
        .hexpand(true)
        .build();
    let port = Label::builder()
        .label(server.port.to_string())
        .css_classes(["detail"])
        .build();
    let row = gtk4::Box::new(Orientation::Horizontal, 10);
    row.append(&Image::from_icon_name("serch-server-symbolic"));
    row.append(&name);
    row.append(&port);
    let button = Button::builder().child(&row).css_classes(["line"]).build();
    button::hand(&button);
    button
}
