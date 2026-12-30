use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gtk4::prelude::*;
use gtk4::{EventControllerKey, GestureClick, PropagationPhase, gdk, glib};
use serch_core::popup::{self, Popup};
use webkit6::prelude::*;
use webkit6::{NavigationAction, NavigationType, WebView};

use super::Window;
use crate::island::{Notice, Tone};
use crate::site;
use crate::tab::Tab;

impl Window {
    pub(super) fn popups(&self, tab: &Rc<Tab>) {
        let typed = keyboard(&tab.view);
        let opened = Cell::new(None::<Instant>);
        let (window, own) = (self.clone(), Rc::downgrade(tab));
        tab.view.connect_create(move |_, action| {
            let opener = own.upgrade()?;
            let asked = Popup {
                clicked: clicked(action, typed.get()),
                ..request(&opener, &target(action))
            };
            let crowded = popup::crowded(opened.get().map(|at| at.elapsed()));
            if window.guards(&asked) && (crowded || !asked.wanted()) {
                window.refuse(asked);
                return None;
            }
            opened.set(Some(Instant::now()));
            Some(window.welcome(&opener, asked.to.is_none()).upcast())
        });
    }

    fn welcome(&self, opener: &Rc<Tab>, blank: bool) -> WebView {
        let tab = Tab::popup(self.number(), opener, self.0.shield.manager());
        let view = tab.view.clone();
        if blank {
            self.suspect(opener, tab.id, &view);
        }
        let (window, tab) = (self.clone(), Cell::new(Some(tab)));
        view.connect_ready_to_show(move |_| {
            if let Some(tab) = tab.take() {
                window.show(tab, true);
            }
        });
        view
    }

    fn suspect(&self, opener: &Rc<Tab>, id: u64, view: &WebView) {
        let (window, own) = (self.clone(), Rc::downgrade(opener));
        let settled = Cell::new(false);
        view.connect_uri_notify(move |view| {
            if settled.get() {
                return;
            }
            let Some(opener) = own.upgrade() else {
                return;
            };
            let asked = request(&opener, &view.uri().unwrap_or_default());
            settled.set(asked.to.is_some());
            if window.guards(&asked) && !asked.wanted() {
                view.stop_loading();
                let window = window.clone();
                glib::idle_add_local_once(move || {
                    if let Some(tab) = window.find(|tab| tab.id == id) {
                        window.close(&tab);
                    }
                    window.refuse(asked);
                });
            }
        });
    }

    fn guards(&self, asked: &Popup) -> bool {
        let pair = (asked.from.clone(), asked.to.clone());
        self.0.shield.raised() && !self.0.trusted.borrow().contains(&pair)
    }

    fn refuse(&self, asked: Popup) {
        let window = self.clone();
        let name = asked.to.clone().unwrap_or_default();
        self.0.island.tell(Notice {
            icon: "serch-shield-symbolic",
            tone: Tone::Plain,
            text: "Popup bloqueado".into(),
            note: format!("abrir {name}"),
            run: Box::new(move || {
                let pair = (asked.from.clone(), asked.to.clone());
                window.0.trusted.borrow_mut().insert(pair);
                window.load(&asked.url, true);
            }),
        });
    }
}

fn request(opener: &Tab, url: &str) -> Popup {
    Popup {
        from: site::of(&opener.url()),
        to: site::of(url),
        url: url.into(),
        clicked: false,
    }
}

fn target(action: &NavigationAction) -> String {
    action
        .request()
        .and_then(|request| request.uri())
        .map_or_else(String::new, Into::into)
}

fn clicked(action: &NavigationAction, typed: bool) -> bool {
    let followed = matches!(
        action.navigation_type(),
        NavigationType::LinkClicked | NavigationType::FormSubmitted
    );
    !action.is_user_gesture() || followed && (action.mouse_button() != 0 || typed)
}

fn keyboard(view: &WebView) -> Rc<Cell<bool>> {
    let typed = Rc::new(Cell::new(false));
    let own = typed.clone();
    let keys = EventControllerKey::new();
    keys.set_propagation_phase(PropagationPhase::Capture);
    keys.connect_key_pressed(move |_, key, _, _| {
        own.set(matches!(key, gdk::Key::Return | gdk::Key::KP_Enter));
        glib::Propagation::Proceed
    });
    view.add_controller(keys);

    let own = typed.clone();
    let press = GestureClick::builder()
        .button(0)
        .propagation_phase(PropagationPhase::Capture)
        .build();
    press.connect_pressed(move |_, _, _, _| own.set(false));
    view.add_controller(press);
    typed
}
