use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use gtk4::prelude::*;
use gtk4::{Align, Button, Image, Label, Orientation, gdk, pango};
use serch_core::rest::Activity;
use serch_core::session::Saved;
use serch_core::suggest::Open;
use webkit6::prelude::*;
use webkit6::{
    LoadEvent, MediaCaptureState, NetworkSession, Settings, UserContentManager, WebView,
    WebViewSessionState,
};

const EMPTY: &str = "Nova aba";
const PAGE: &str = "text-html-symbolic";
const ASLEEP: &str = "asleep";
const WIDTH: i32 = 220;

pub struct Tab {
    pub id: u64,
    pub view: WebView,
    pub row: gtk4::Box,
    pub close: Button,
    title: Label,
    saved: RefCell<Saved>,
    asleep: Cell<bool>,
    linked: Cell<bool>,
    inspected: Cell<bool>,
    seen: Cell<Instant>,
}

impl Tab {
    pub fn new(id: u64, session: &NetworkSession, content: &UserContentManager) -> Self {
        let view = WebView::builder()
            .network_session(session)
            .user_content_manager(content)
            .settings(&settings())
            .build();
        Self::around(id, view)
    }

    pub fn popup(id: u64, opener: &Self, content: &UserContentManager) -> Self {
        let view = WebView::builder()
            .related_view(&opener.view)
            .user_content_manager(content)
            .settings(&settings())
            .build();
        let tab = Self::around(id, view);
        tab.linked.set(true);
        opener.linked.set(true);
        tab
    }

    pub fn restore(self, saved: Saved) -> Self {
        if !saved.state.is_empty() {
            let state = WebViewSessionState::new(&saved.state.as_slice().into());
            self.view.restore_session_state(&state);
        }
        self.title.set_label(first([&saved.title, &saved.url]));
        self.saved.replace(saved);
        self.set_asleep(true);
        self
    }

    fn around(id: u64, view: WebView) -> Self {
        let icon = Image::from_icon_name(PAGE);
        let title = Label::builder()
            .label(EMPTY)
            .ellipsize(pango::EllipsizeMode::End)
            .max_width_chars(1)
            .xalign(0.0)
            .hexpand(true)
            .build();
        let close = Button::builder()
            .icon_name("window-close-symbolic")
            .tooltip_text("Fechar aba")
            .valign(Align::Center)
            .build();
        let row = gtk4::Box::builder()
            .orientation(Orientation::Horizontal)
            .spacing(8)
            .width_request(WIDTH)
            .build();
        row.append(&icon);
        row.append(&title);
        row.append(&close);

        view.set_background_color(&gdk::RGBA::TRANSPARENT);
        view.connect_load_changed(|view, event| {
            if event == LoadEvent::Committed {
                view.set_background_color(&gdk::RGBA::WHITE);
            }
        });
        view.connect_favicon_notify(move |view| match view.favicon() {
            Some(picture) => icon.set_paintable(Some(&picture)),
            None if view.uri().is_some_and(|url| !url.is_empty()) => {
                icon.set_icon_name(Some(PAGE));
            }
            None => {}
        });
        Self {
            id,
            view,
            row,
            close,
            title,
            saved: RefCell::default(),
            asleep: Cell::default(),
            linked: Cell::default(),
            inspected: Cell::default(),
            seen: Cell::new(Instant::now()),
        }
    }

    pub fn url(&self) -> String {
        self.view
            .uri()
            .filter(|url| !url.is_empty())
            .map_or_else(|| self.saved.borrow().url.clone(), Into::into)
    }

    pub fn name(&self) -> String {
        let title = self.view.title().unwrap_or_default();
        let saved = self.saved.borrow();
        first([&title, &saved.title, &self.url()]).into()
    }

    pub fn rename(&self) {
        if !self.asleep.get() {
            self.saved.borrow_mut().title.clear();
        }
        self.title.set_label(&self.name());
    }

    pub fn open(&self) -> Open {
        Open {
            id: self.id,
            url: self.url(),
            title: self.name(),
        }
    }

    pub fn save(&self, front: bool) -> Saved {
        let state = self
            .view
            .session_state()
            .and_then(|state| state.serialize())
            .map(|bytes| bytes.to_vec());
        Saved {
            url: self.url(),
            title: self.name(),
            state: state.unwrap_or_else(|| self.saved.borrow().state.clone()),
            front,
        }
    }

    pub fn leave(&self) {
        self.seen.set(Instant::now());
    }

    pub fn inspect(&self) {
        if let Some(inspector) = self.view.inspector() {
            self.inspected.set(true);
            inspector.show();
        }
    }

    pub fn rest(&self, front: bool, limit: Duration) {
        if !self.asleep.get() && !self.url().is_empty() && self.activity(front).due(limit) {
            let saved = self.save(front);
            self.saved.replace(saved);
            self.set_asleep(true);
            self.view.terminate_web_process();
        }
    }

    pub fn wake(&self) -> bool {
        if !self.asleep.get() {
            return false;
        }
        self.set_asleep(false);
        let item = self
            .view
            .back_forward_list()
            .and_then(|list| list.current_item());
        match item {
            Some(item) => self.view.go_to_back_forward_list_item(&item),
            None => self.view.load_uri(&self.saved.borrow().url),
        }
        true
    }

    fn set_asleep(&self, asleep: bool) {
        self.asleep.set(asleep);
        if asleep {
            self.row.add_css_class(ASLEEP);
        } else {
            self.row.remove_css_class(ASLEEP);
        }
    }

    fn activity(&self, front: bool) -> Activity {
        let capturing = [
            self.view.camera_capture_state(),
            self.view.microphone_capture_state(),
            self.view.display_capture_state(),
        ];
        Activity {
            front,
            loading: self.view.is_loading(),
            sounding: self.view.is_playing_audio(),
            capturing: capturing
                .iter()
                .any(|state| *state != MediaCaptureState::None),
            linked: self.linked.get(),
            inspected: self.inspected.get(),
            idle: self.seen.get().elapsed(),
        }
    }
}

fn first<const N: usize>(texts: [&str; N]) -> &str {
    texts
        .into_iter()
        .find(|text| !text.is_empty())
        .unwrap_or(EMPTY)
}

fn settings() -> Settings {
    Settings::builder().enable_developer_extras(true).build()
}
