use std::time::Duration;

use gtk4::prelude::*;
use gtk4::{EventControllerKey, PropagationPhase, gdk, glib};
use serch_core::recent;

use super::Window;
use crate::photo;

const HOLD: Duration = Duration::from_millis(150);

pub struct Cycle {
    order: Vec<u64>,
    at: usize,
}

impl Window {
    pub(super) fn rotate(&self) {
        let keys = EventControllerKey::new();
        keys.set_propagation_phase(PropagationPhase::Capture);
        let window = self.clone();
        keys.connect_key_pressed(move |_, key, _, held| {
            let cycling = window.0.cycle.borrow().is_some();
            let by = match key {
                gdk::Key::ISO_Left_Tab => -1,
                gdk::Key::Tab if held.contains(gdk::ModifierType::SHIFT_MASK) => -1,
                gdk::Key::Tab => 1,
                gdk::Key::Right if cycling => 1,
                gdk::Key::Left if cycling => -1,
                gdk::Key::Escape if cycling => {
                    window.stop();
                    return glib::Propagation::Stop;
                }
                _ => return glib::Propagation::Proceed,
            };
            if !held.contains(gdk::ModifierType::CONTROL_MASK) {
                return glib::Propagation::Proceed;
            }
            window.advance(by);
            glib::Propagation::Stop
        });
        let window = self.clone();
        keys.connect_key_released(move |_, key, _, _| {
            if matches!(key, gdk::Key::Control_L | gdk::Key::Control_R) {
                window.land();
            }
        });
        let window = self.clone();
        keys.connect_modifiers(move |_, held| {
            if !held.contains(gdk::ModifierType::CONTROL_MASK) {
                window.land();
            }
            glib::Propagation::Proceed
        });
        self.0.frame.add_controller(keys);

        let window = self.clone();
        self.0.frame.connect_is_active_notify(move |frame| {
            if !frame.is_active() {
                window.stop();
            }
        });
    }

    fn advance(&self, by: isize) {
        if let Some(cycle) = self.0.cycle.borrow_mut().as_mut() {
            cycle.at = recent::turn(cycle.at, by, cycle.order.len());
            if self.0.switcher.visible() {
                self.0.switcher.choose(cycle.at);
            }
            return;
        }
        let order = self.0.recent.borrow().order().to_vec();
        if order.len() < 2 {
            return;
        }
        let at = recent::turn(0, by, order.len());
        self.0.cycle.replace(Some(Cycle { order, at }));

        let window = self.clone();
        glib::spawn_future_local(async move {
            let shot = async {
                if let Some(tab) = window.current() {
                    window.shoot(&tab).await;
                }
            };
            let wait = glib::timeout_future(HOLD);
            both(shot, wait).await;
            window.unfold();
        });
    }

    fn unfold(&self) {
        let cycle = self.0.cycle.borrow();
        let Some(cycle) = cycle.as_ref() else {
            return;
        };
        if self.0.switcher.visible() {
            return;
        }
        let cards = cycle
            .order
            .iter()
            .filter_map(|id| self.find(|tab| tab.id == *id))
            .map(|tab| tab.card())
            .collect();
        let back = self
            .current()
            .and_then(|tab| tab.photo())
            .and_then(|photo| photo::blur(&photo, &self.0.frame));
        self.0.sidebar.hide();
        let window = self.clone();
        self.0
            .switcher
            .show(cards, cycle.at, back.as_ref(), move |at| window.touch(at));
    }

    fn touch(&self, at: usize) {
        let same = match self.0.cycle.borrow_mut().as_mut() {
            Some(cycle) => std::mem::replace(&mut cycle.at, at) == at,
            None => return,
        };
        if same {
            self.land();
        } else {
            self.0.switcher.choose(at);
        }
    }

    fn land(&self) {
        let Some(cycle) = self.0.cycle.take() else {
            return;
        };
        self.0.switcher.hide();
        if let Some(id) = cycle.order.get(cycle.at) {
            self.focus(*id);
        }
    }

    fn stop(&self) {
        self.0.cycle.take();
        self.0.switcher.hide();
    }
}

async fn both(first: impl Future<Output = ()>, second: impl Future<Output = ()>) {
    let (mut first, mut second) = (std::pin::pin!(first), std::pin::pin!(second));
    let (mut one, mut two) = (false, false);
    std::future::poll_fn(|context| {
        one = one || first.as_mut().poll(context).is_ready();
        two = two || second.as_mut().poll(context).is_ready();
        if one && two {
            std::task::Poll::Ready(())
        } else {
            std::task::Poll::Pending
        }
    })
    .await;
}
