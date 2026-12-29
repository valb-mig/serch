use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use gtk4::{gdk, glib};
use serch_core::history::{self, History};
use serch_core::session::{Saved, Session};
use webkit6::prelude::*;
use webkit6::{
    Download, LoadEvent, NavigationPolicyDecision, NavigationType, PolicyDecision,
    PolicyDecisionType, ResponsePolicyDecision, WebProcessTerminationReason, WebView,
};

use super::Window;
use crate::style;
use crate::tab::Tab;

const MIDDLE: u32 = 2;
const DELAY: Duration = Duration::from_secs(1);
const PAINT: [Duration; 2] = [Duration::from_millis(250), Duration::from_secs(2)];
const CRASH: &str = "<meta name=color-scheme content='light dark'><title>A página travou</title>\
    <body style='font:16px sans-serif;margin:20vh auto;max-width:30em'>\
    <h1>A página travou</h1><p>Recarregue com Ctrl+R.";

impl Window {
    pub fn visit(&self, url: &str) {
        match self.current() {
            Some(tab) if tab.url().is_empty() => self.replace(url),
            _ => self.load(url, true),
        }
    }

    pub fn fill(&self) {
        if self.0.tabs.borrow().is_empty() {
            self.locals();
            self.show(self.blank(), true);
        }
    }

    pub(super) fn restore(&self) {
        let saved = self.0.store.load().unwrap_or_default();
        let front = saved.iter().position(|tab| tab.front).unwrap_or_default();
        self.0.quiet.set(true);
        for tab in saved {
            self.show(self.blank().restore(tab), false);
        }
        self.0.quiet.set(false);
        self.0.pages.set_current_page(u32::try_from(front).ok());
        if let Some(page) = self.0.pages.nth_page(self.0.pages.current_page()) {
            self.arrive(&page);
        }
    }

    pub(super) fn current(&self) -> Option<Rc<Tab>> {
        self.find(|tab| tab.id == self.0.front.get())
    }

    pub(super) fn focus(&self, id: u64) {
        if let Some(tab) = self.find(|tab| tab.id == id) {
            self.0
                .pages
                .set_current_page(self.0.pages.page_num(&tab.view));
            self.enter(&tab);
        }
    }

    pub(super) fn enter(&self, tab: &Tab) {
        if tab.url().is_empty() {
            self.0.start.focus();
        } else {
            tab.view.grab_focus();
        }
    }

    pub(super) fn pick_tab(&self, at: usize) {
        let view = self.0.pages.nth_page(u32::try_from(at).ok());
        if let Some(tab) = self.find(|tab| view.as_ref() == Some(tab.view.upcast_ref())) {
            self.focus(tab.id);
        }
    }

    pub(super) fn reorder(&self, id: u64, at: usize) {
        if let Some(tab) = self.find(|tab| tab.id == id) {
            self.0
                .pages
                .reorder_child(&tab.view, u32::try_from(at).ok());
            self.0.sidebar.place(&tab.row, at);
            if let Some(front) = self.current() {
                self.0.sidebar.choose(&front.row);
            }
            self.keep();
        }
    }

    pub(super) fn arrive(&self, page: &gtk4::Widget) {
        if self.0.quiet.get() {
            return;
        }
        let Some(tab) = self.find(|tab| tab.view.upcast_ref::<gtk4::Widget>() == page) else {
            return;
        };
        let left = self.current().filter(|left| left.id != tab.id);
        self.0.front.set(tab.id);
        if let Some(left) = left {
            left.leave();
            self.heard(&left);
        }
        self.0.recent.borrow_mut().touch(tab.id);
        self.0.sidebar.choose(&tab.row);
        tab.wake();
        self.reflect(&tab);
        self.keep();
    }

    pub(super) fn close(&self, tab: &Rc<Tab>) {
        self.0.tabs.borrow_mut().retain(|open| open.id != tab.id);
        self.0.recent.borrow_mut().drop(tab.id);
        let next = self.0.recent.borrow().order().first().copied();
        if let Some(next) = next.filter(|_| tab.id == self.0.front.get()) {
            self.focus(next);
        }
        self.0.sidebar.remove(&tab.row);
        self.0.pages.remove_page(self.0.pages.page_num(&tab.view));
        tab.view.try_close();
        if self.0.pages.n_pages() == 0 {
            self.0.frame.close();
        }
        self.keep();
    }

    pub(super) fn discard(&self, download: &Download) {
        let Some(view) = download.web_view() else {
            return;
        };
        let empty = view
            .back_forward_list()
            .is_none_or(|list| list.current_item().is_none());
        if let Some(tab) = self.find(|tab| tab.view == view)
            && empty
            && self.0.pages.n_pages() > 1
        {
            self.close(&tab);
        }
    }

    pub(super) fn rest(&self) {
        let front = self.0.front.get();
        for tab in self.0.tabs.borrow().iter() {
            tab.rest(tab.id == front, self.0.idle);
        }
    }

    pub(super) fn keep(&self) {
        if self.0.quiet.get() || self.0.unsaved.replace(true) {
            return;
        }
        let window = self.clone();
        glib::timeout_add_local_once(DELAY, move || window.save());
    }

    pub(super) fn save(&self) {
        self.0.unsaved.set(false);
        let front = self.0.front.get();
        let pages = &self.0.pages;
        let tabs: Vec<Saved> = (0..pages.n_pages())
            .filter_map(|at| pages.nth_page(Some(at)).and_downcast::<WebView>())
            .filter_map(|view| self.find(|tab| tab.view == view))
            .filter(|tab| !tab.url().is_empty())
            .map(|tab| tab.save(tab.id == front))
            .collect();
        self.report(self.0.store.save(&tabs));
    }

    pub(super) fn find(&self, wanted: impl Fn(&Tab) -> bool) -> Option<Rc<Tab>> {
        self.0.tabs.borrow().iter().find(|tab| wanted(tab)).cloned()
    }

    fn load(&self, url: &str, front: bool) {
        let tab = self.blank();
        tab.view.load_uri(url);
        self.show(tab, front);
    }

    fn blank(&self) -> Tab {
        Tab::new(self.number(), &self.0.session, self.0.shield.manager())
    }

    fn number(&self) -> u64 {
        self.0.count.set(self.0.count.get() + 1);
        self.0.count.get()
    }

    fn show(&self, tab: Tab, front: bool) {
        let tab = Rc::new(tab);
        self.0.tabs.borrow_mut().push(tab.clone());
        self.follow(&tab);
        self.0.recent.borrow_mut().add(tab.id);
        self.0.sidebar.add(tab.id, &tab.row);
        self.0.pages.append_page(&tab.view, gtk4::Widget::NONE);
        if front {
            self.focus(tab.id);
        }
        self.keep();
    }

    fn follow(&self, tab: &Rc<Tab>) {
        let (window, own) = (self.clone(), Rc::downgrade(tab));
        tab.close.connect_clicked(move |_| {
            if let Some(tab) = own.upgrade() {
                window.close(&tab);
            }
        });

        let (window, own) = (self.clone(), Rc::downgrade(tab));
        let update = move |_: &WebView| {
            if let Some(tab) = own.upgrade()
                && window.0.front.get() == tab.id
            {
                window.reflect(&tab);
            }
        };
        let view = &tab.view;
        view.connect_estimated_load_progress_notify(update.clone());
        view.connect_is_loading_notify(update.clone());

        let (window, refresh, own) = (self.clone(), update.clone(), Rc::downgrade(tab));
        view.connect_uri_notify(move |view| {
            if let Some(tab) = own.upgrade() {
                tab.rename();
            }
            refresh(view);
            if !view.is_loading() {
                window.record(view);
            }
        });

        let (window, own) = (self.clone(), Rc::downgrade(tab));
        view.connect_title_notify(move |view| {
            if let Some(tab) = own.upgrade() {
                tab.rename();
            }
            update(view);
            if let (Some(url), Some(title)) = (view.uri(), view.title())
                && !title.is_empty()
            {
                window.report(window.0.store.entitle(&url, &title));
            }
        });

        let (window, own) = (self.clone(), Rc::downgrade(tab));
        view.connect_load_changed(move |view, event| match event {
            LoadEvent::Committed => window.record(view),
            LoadEvent::Finished => {
                window.keep();
                if let Some(tab) = own.upgrade() {
                    window.settle(tab);
                }
            }
            _ => {}
        });

        let (window, own) = (self.clone(), Rc::downgrade(tab));
        view.connect_theme_color_notify(move |_| {
            if let Some(tab) = own.upgrade() {
                tab.wear();
                window.dress(&tab);
            }
        });

        let (window, own) = (self.clone(), Rc::downgrade(tab));
        view.connect_is_playing_audio_notify(move |_| {
            if let Some(tab) = own.upgrade() {
                window.heard(&tab);
            }
        });

        let window = self.clone();
        view.connect_enter_fullscreen(move |_| {
            window.0.bar.set_visible(false);
            window.0.sidebar.hide();
            false
        });
        let window = self.clone();
        view.connect_leave_fullscreen(move |_| {
            window.0.bar.set_visible(true);
            false
        });

        let (window, own) = (self.clone(), Rc::downgrade(tab));
        view.connect_create(move |_, _| {
            let opener = own.upgrade()?;
            let popup = Tab::popup(window.number(), &opener, window.0.shield.manager());
            let view = popup.view.clone();
            let (window, popup) = (window.clone(), std::cell::Cell::new(Some(popup)));
            view.connect_ready_to_show(move |_| {
                if let Some(popup) = popup.take() {
                    window.show(popup, true);
                }
            });
            Some(view.upcast())
        });

        let (window, own) = (self.clone(), Rc::downgrade(tab));
        view.connect_close(move |_| {
            if let Some(tab) = own.upgrade()
                && window.find(|open| open.id == tab.id).is_some()
            {
                window.close(&tab);
            }
        });

        view.connect_web_process_terminated(|view, reason| {
            if reason != WebProcessTerminationReason::TerminatedByApi {
                view.load_alternate_html(CRASH, &view.uri().unwrap_or_default(), None);
            }
        });

        let window = self.clone();
        view.connect_decide_policy(move |_, decision, kind| match kind {
            PolicyDecisionType::NavigationAction => match aside(decision) {
                Some(url) => {
                    decision.ignore();
                    window.load(&url, false);
                    true
                }
                None => false,
            },
            PolicyDecisionType::Response if foreign(decision) => {
                decision.download();
                true
            }
            _ => false,
        });
    }

    fn record(&self, view: &WebView) {
        if let Some(url) = view.uri()
            && history::kept(&url)
        {
            self.report(self.0.store.record(&url));
        }
    }

    fn settle(&self, tab: Rc<Tab>) {
        for wait in PAINT {
            let (window, tab) = (self.clone(), tab.clone());
            glib::timeout_add_local_once(wait, move || {
                glib::spawn_future_local(async move { window.shoot(&tab).await });
            });
        }
    }

    pub(super) async fn shoot(&self, tab: &Tab) {
        if self.0.front.get() == tab.id {
            tab.shoot().await;
            self.dress(tab);
        }
    }

    fn dress(&self, tab: &Tab) {
        if self.0.front.get() == tab.id {
            let tint = tab.tint().filter(|_| !tab.url().is_empty());
            self.0.tint.wear(tint);
            style::tone(self.0.sidebar.panel(), tint);
            style::tone(&self.0.bar, tint);
        }
    }

    fn reflect(&self, tab: &Tab) {
        let (parts, view) = (&self.0, &tab.view);
        let url = tab.url();
        parts.island.site(&url);
        parts.island.progress(if view.is_loading() {
            view.estimated_load_progress()
        } else {
            0.0
        });
        parts.start.show(url.is_empty());
        parts.back.set_sensitive(view.can_go_back());
        parts.forward.set_sensitive(view.can_go_forward());
        parts.frame.set_title(Some(&tab.name()));
        self.dress(tab);
    }
}

fn aside(decision: &PolicyDecision) -> Option<String> {
    let action = decision
        .downcast_ref::<NavigationPolicyDecision>()?
        .navigation_action()?;
    let held = gdk::ModifierType::from_bits_truncate(action.modifiers())
        .contains(gdk::ModifierType::CONTROL_MASK);
    let wanted = action.navigation_type() == NavigationType::LinkClicked
        && (action.mouse_button() == MIDDLE || held);
    wanted
        .then(|| action.request()?.uri().map(Into::into))
        .flatten()
}

fn foreign(decision: &PolicyDecision) -> bool {
    decision
        .downcast_ref::<ResponsePolicyDecision>()
        .is_some_and(|answer| {
            let kind = answer.response().and_then(|response| response.mime_type());
            answer.is_main_frame_main_resource()
                && !answer.is_mime_type_supported()
                && kind.is_some_and(|kind| !kind.is_empty())
        })
}
