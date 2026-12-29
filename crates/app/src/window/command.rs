use gtk4::glib;
use gtk4::prelude::*;
use serch_core::address::Address;
use serch_core::history::History;
use serch_core::server::Server;
use serch_core::suggest::{self, Suggestion};
use serch_infra::server;
use webkit6::prelude::*;

use super::Window;
use crate::palette::Mode;

const SHORT: u32 = 8;
const LONG: u32 = 100;

impl Window {
    pub(super) fn converse(&self) {
        let window = self.clone();
        self.0.island.listen(move || window.ask(Mode::Here, ""));
        let window = self.clone();
        self.0
            .start
            .listen(move |typed| window.ask(Mode::Here, typed));
        let (typed, picked, forgotten, closed) =
            (self.clone(), self.clone(), self.clone(), self.clone());
        self.0.palette.listen(
            move |text| typed.suggest(typed.0.palette.mode(), text),
            move |suggestion| picked.pick(suggestion),
            move |visit| forgotten.report(forgotten.0.store.forget(&visit.url)),
            move || {
                if let Some(tab) = closed.current() {
                    closed.enter(&tab);
                }
            },
        );
    }

    pub(super) fn ask(&self, mode: Mode, typed: &str) {
        let url = match mode {
            Mode::Here => self.current().map(|tab| tab.url()).unwrap_or_default(),
            Mode::New | Mode::Past => String::new(),
        };
        self.0.sidebar.hide();
        let found = self.suggest(mode, "");
        self.0.palette.show(mode, &url, found);
        if !typed.is_empty() {
            self.0.palette.write(typed);
        }
    }

    pub(super) fn report(&self, result: serch_core::Result<()>) {
        if let Err(fault) = result {
            eprintln!("Banco local: {fault}");
        }
    }

    fn suggest(&self, mode: Mode, text: &str) -> Vec<Suggestion> {
        let limit = if mode == Mode::Past { LONG } else { SHORT };
        let visits = self.0.store.find(text, limit).unwrap_or_default();
        if mode == Mode::Past {
            return visits.into_iter().map(Suggestion::Visit).collect();
        }
        let front = self.0.front.get();
        let tabs: Vec<_> = self
            .0
            .tabs
            .borrow()
            .iter()
            .filter(|tab| tab.id != front && !tab.url().is_empty())
            .map(|tab| tab.open())
            .collect();
        suggest::gather(text, &tabs, &server::running(), visits)
    }

    fn pick(&self, suggestion: Suggestion) {
        match suggestion {
            Suggestion::Tab(open) => self.focus(open.id),
            Suggestion::Go(Address::Page(url)) => self.go(&url),
            Suggestion::Go(Address::Search { engine, words }) => {
                let words = glib::Uri::escape_string(&words, None, false);
                self.go(&format!("{engine}{words}"));
            }
            Suggestion::Server(server) => self.go(&Server::url(&server)),
            Suggestion::Visit(visit) => self.go(&visit.url),
        }
    }

    fn go(&self, url: &str) {
        let empty = self.current().is_none_or(|tab| tab.url().is_empty());
        if self.0.palette.mode() == Mode::Here || empty {
            self.replace(url);
        } else {
            self.visit(url);
        }
    }

    pub(super) fn replace(&self, url: &str) {
        match self.current() {
            Some(tab) => {
                tab.view.load_uri(url);
                tab.view.grab_focus();
            }
            None => self.visit(url),
        }
    }
}
