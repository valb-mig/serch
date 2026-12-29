use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use gtk4::{Align, Button, EventControllerMotion, Image, Label, Overlay, ProgressBar, glib, pango};
use serch_core::address;

const WIDTH: i32 = 280;
const STAY: Duration = Duration::from_secs(3);
const EMPTY: &str = "Buscar ou digitar endereço";

#[derive(Clone, Copy)]
pub enum Tone {
    Plain,
    Good,
    Bad,
}

pub struct Notice {
    pub icon: &'static str,
    pub tone: Tone,
    pub text: String,
    pub note: String,
    pub run: Box<dyn Fn()>,
}

#[derive(Clone)]
pub struct Island(Rc<Parts>);

struct Parts {
    frame: Overlay,
    button: Button,
    icon: Image,
    text: Label,
    note: Label,
    line: ProgressBar,
    url: RefCell<String>,
    aside: RefCell<Option<String>>,
    notice: RefCell<Option<Notice>>,
    round: Cell<u32>,
    near: Cell<bool>,
}

impl Island {
    pub fn new() -> Self {
        let icon = Image::new();
        let text = Label::builder()
            .ellipsize(pango::EllipsizeMode::End)
            .max_width_chars(48)
            .build();
        let note = Label::builder().css_classes(["detail"]).build();
        let row = gtk4::Box::builder()
            .spacing(8)
            .halign(Align::Center)
            .build();
        row.append(&icon);
        row.append(&text);
        row.append(&note);
        let button = Button::builder()
            .child(&row)
            .css_classes(["island"])
            .width_request(WIDTH)
            .build();
        button.set_cursor_from_name(Some("text"));
        let line = ProgressBar::builder()
            .valign(Align::End)
            .can_target(false)
            .build();
        let frame = Overlay::builder()
            .child(&button)
            .valign(Align::Center)
            .build();
        frame.add_overlay(&line);

        let island = Self(Rc::new(Parts {
            frame,
            button,
            icon,
            text,
            note,
            line,
            url: RefCell::default(),
            aside: RefCell::default(),
            notice: RefCell::default(),
            round: Cell::default(),
            near: Cell::default(),
        }));
        let motion = EventControllerMotion::new();
        let shown = island.clone();
        motion.connect_enter(move |_, _, _| shown.approach(true));
        let shown = island.clone();
        motion.connect_leave(move |_| shown.approach(false));
        island.0.button.add_controller(motion);
        island.draw();
        island
    }

    pub fn frame(&self) -> &Overlay {
        &self.0.frame
    }

    pub fn listen(&self, usual: impl Fn() + 'static) {
        let island = self.clone();
        self.0.button.connect_clicked(move |_| {
            match island.0.notice.take() {
                Some(notice) => (notice.run)(),
                None => usual(),
            }
            island.draw();
        });
    }

    pub fn site(&self, url: &str) {
        self.0.url.replace(url.into());
        self.draw();
    }

    pub fn progress(&self, part: f64) {
        self.0.line.set_fraction(part);
    }

    pub fn aside(&self, text: Option<String>) {
        self.0.aside.replace(text);
        self.draw();
    }

    pub fn tell(&self, notice: Notice) {
        self.0.notice.replace(Some(notice));
        self.draw();
        let round = self.0.round.get().wrapping_add(1);
        self.0.round.set(round);
        let island = self.clone();
        glib::timeout_add_local_once(STAY, move || {
            if island.0.round.get() == round {
                island.0.notice.take();
                island.draw();
            }
        });
    }

    fn approach(&self, near: bool) {
        self.0.near.set(near);
        self.draw();
    }

    fn draw(&self) {
        let parts = &self.0;
        let notice = parts.notice.borrow();
        let url = parts.url.borrow();
        let aside = parts.aside.borrow();
        let (icon, tone, text, note) = match notice.as_ref() {
            Some(notice) => (
                Some(notice.icon),
                notice.tone,
                notice.text.as_str(),
                notice.note.as_str(),
            ),
            None => {
                let text = match url.as_str() {
                    "" => EMPTY,
                    url if parts.near.get() => address::brief(url),
                    url => address::host(url),
                };
                let (icon, tone) = if address::exposed(&url) {
                    (Some("serch-exposed-symbolic"), Tone::Bad)
                } else {
                    (None, Tone::Plain)
                };
                (icon, tone, text, aside.as_deref().unwrap_or_default())
            }
        };
        parts.icon.set_visible(icon.is_some());
        parts.icon.set_icon_name(icon);
        parts.icon.set_css_classes(match tone {
            Tone::Plain => &[],
            Tone::Good => &["good"],
            Tone::Bad => &["bad"],
        });
        parts.text.set_label(text);
        parts.note.set_label(note);
        parts.note.set_visible(!note.is_empty());
        if notice.is_some() {
            parts.button.add_css_class("telling");
        } else {
            parts.button.remove_css_class("telling");
        }
    }
}
