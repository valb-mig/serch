use std::collections::BTreeSet;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use serch_core::history::History;
use serch_core::server::Server;
use serch_infra::server;
use webkit6::prelude::*;

use super::Window;
use crate::downloads::Event;
use crate::island::{Notice, Tone};
use crate::tab::Tab;

const PACE: Duration = Duration::from_secs(3);
const RECENT: u32 = 6;

pub type Ports = BTreeSet<u16>;

impl Window {
    pub(super) fn watch(&self) {
        let window = self.clone();
        glib::timeout_add_local(PACE, move || {
            if window.0.frame.is_active() {
                window.locals();
            }
            glib::ControlFlow::Continue
        });
    }

    pub(super) fn locals(&self) {
        let ports = server::ports();
        let Some(before) = self.0.ports.replace(Some(ports.clone())) else {
            self.list(&projects());
            return;
        };
        if before == ports {
            return;
        }
        let servers = projects();
        self.list(&servers);
        if let Some(server) = servers.iter().find(|server| !before.contains(&server.port)) {
            let (window, url) = (self.clone(), server.url());
            let name = server.folder.as_ref().unwrap_or(&server.program);
            self.0.island.tell(Notice {
                icon: "serch-done-symbolic",
                tone: Tone::Good,
                text: format!("{name} no ar"),
                note: format!("localhost:{}", server.port),
                run: Box::new(move || window.visit(&url)),
            });
        }
    }

    fn list(&self, servers: &[Server]) {
        let window = self.clone();
        self.0.sidebar.servers(servers, move |url| {
            window.0.sidebar.hide();
            window.visit(url);
        });
        let visits = self.0.store.find("", RECENT).unwrap_or_default();
        let window = self.clone();
        self.0
            .start
            .fill(servers, &visits, move |url| window.replace(url));
    }

    pub(super) fn heard(&self, tab: &Tab) {
        if !tab.view.is_playing_audio() || tab.id == self.0.front.get() {
            return;
        }
        let (window, id) = (self.clone(), tab.id);
        self.0.island.tell(Notice {
            icon: "serch-sound-symbolic",
            tone: Tone::Plain,
            text: tab.name(),
            note: "tocando".into(),
            run: Box::new(move || window.focus(id)),
        });
    }

    pub(super) fn downloaded(&self, event: Event) {
        let progress = self.0.downloads.progress();
        self.0
            .island
            .aside(progress.map(|progress| format!("baixando {progress}")));
        let (icon, tone, text, note) = match event {
            Event::Moved => return,
            Event::Started(name) => ("serch-download-symbolic", Tone::Plain, name, "baixando"),
            Event::Ended { name, state, whole } => {
                let (icon, tone) = if whole {
                    ("serch-done-symbolic", Tone::Good)
                } else {
                    ("serch-failed-symbolic", Tone::Bad)
                };
                (icon, tone, name, state)
            }
        };
        let frame = self.0.frame.clone();
        self.0.island.tell(Notice {
            icon,
            tone,
            text,
            note: note.into(),
            run: Box::new(move || {
                let _ = WidgetExt::activate_action(&frame, "win.downloads", None);
            }),
        });
    }
}

fn projects() -> Vec<Server> {
    server::running()
        .into_iter()
        .filter(|server| server.folder.is_some())
        .collect()
}
