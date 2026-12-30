mod command;
mod cycle;
mod popup;
mod tabs;
mod watch;

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use gtk4::{
    AlertDialog, Application, ApplicationWindow, Button, EventControllerMotion, HeaderBar,
    Notebook, Orientation, Overlay, gdk, gio, glib,
};
use serch_core::recent::Recent;
use serch_infra::desktop;
use serch_infra::store::Store;
use webkit6::NetworkSession;
use webkit6::prelude::*;

use crate::downloads::Downloads;
use crate::island::Island;
use crate::palette::{Mode, Palette};
use crate::shield::Shield;
use crate::sidebar::Sidebar;
use crate::start::Start;
use crate::style::Tint;
use crate::switcher::Switcher;
use crate::tab::Tab;
use crate::{NAME, button, network};

const IDLE: Duration = Duration::from_secs(5 * 60);
const PACE: Duration = Duration::from_secs(10);
const EDGE: f64 = 4.0;
const AWAY: f64 = f64::MAX;
const LINGER: Duration = Duration::from_millis(400);
const DWELL: Duration = Duration::from_millis(120);
const GUARDED: &str = "serch-shield-symbolic";
const OPEN: &str = "serch-shield-off-symbolic";

type Pair = (Option<String>, Option<String>);

#[derive(Clone)]
pub struct Window(Rc<Parts>);

struct Parts {
    frame: ApplicationWindow,
    bar: HeaderBar,
    pages: Notebook,
    tabs: RefCell<Vec<Rc<Tab>>>,
    recent: RefCell<Recent>,
    cycle: RefCell<Option<cycle::Cycle>>,
    ports: RefCell<Option<watch::Ports>>,
    count: Cell<u64>,
    front: Cell<u64>,
    quiet: Cell<bool>,
    unsaved: Cell<bool>,
    pointer: Cell<f64>,
    idle: Duration,
    tint: Tint,
    island: Island,
    back: Button,
    forward: Button,
    guard: Button,
    sidebar: Sidebar,
    start: Start,
    palette: Palette,
    switcher: Switcher,
    downloads: Downloads,
    session: NetworkSession,
    shield: Shield,
    trusted: RefCell<HashSet<Pair>>,
    store: Store,
}

impl Window {
    pub fn open(app: &Application) -> Self {
        let back = button::action("serch-back-symbolic", "Voltar", "win.back");
        let forward = button::action("serch-forward-symbolic", "Avançar", "win.forward");
        let reload = button::action("serch-reload-symbolic", "Recarregar", "win.reload");
        let guard = button::action(GUARDED, "Bloqueio de anúncios", "win.shield");
        let downloads = Downloads::new();
        let sidebar = Sidebar::new(&[
            back.upcast_ref(),
            forward.upcast_ref(),
            reload.upcast_ref(),
            guard.upcast_ref(),
            downloads.button().upcast_ref(),
        ]);
        let island = Island::new();
        let bar = HeaderBar::builder()
            .title_widget(island.frame())
            .show_title_buttons(!desktop::tiling())
            .build();
        bar.pack_end(&button::action("serch-tabs-symbolic", "Abas", "win.tabs"));

        let pages = Notebook::builder()
            .show_tabs(false)
            .show_border(false)
            .vexpand(true)
            .build();
        let start = Start::new();
        let body = Overlay::builder().child(&pages).build();
        body.add_overlay(start.frame());
        let layout = gtk4::Box::new(Orientation::Vertical, 0);
        layout.append(&bar);
        layout.append(&body);

        let palette = Palette::new();
        let switcher = Switcher::new();
        let root = Overlay::builder().child(&layout).build();
        root.add_overlay(sidebar.frame());
        root.add_overlay(&palette.veil());
        root.add_overlay(palette.frame());
        root.add_overlay(switcher.frame());

        let frame = ApplicationWindow::builder()
            .application(app)
            .title("Serch")
            .default_width(1280)
            .default_height(820)
            .child(&root)
            .titlebar(&gtk4::Box::builder().visible(false).build())
            .build();

        let window = Self(Rc::new(Parts {
            frame,
            bar,
            pages,
            tabs: RefCell::default(),
            recent: RefCell::default(),
            cycle: RefCell::default(),
            ports: RefCell::default(),
            count: Cell::default(),
            front: Cell::default(),
            quiet: Cell::default(),
            unsaved: Cell::default(),
            pointer: Cell::new(AWAY),
            idle: idle(),
            tint: Tint::new(),
            island,
            back,
            forward,
            guard,
            sidebar,
            start,
            palette,
            switcher,
            downloads,
            session: network::open(),
            shield: Shield::raise(),
            trusted: RefCell::default(),
            store: store(),
        }));
        window.listen(&root);
        window.converse();
        window.rotate();
        window.watch();
        window.restore();
        window
    }

    pub fn present(&self) {
        self.0.frame.present();
    }

    fn listen(&self, root: &Overlay) {
        let window = self.clone();
        self.0
            .pages
            .connect_switch_page(move |_, page, _| window.arrive(page));

        let (picked, moved) = (self.clone(), self.clone());
        self.0.sidebar.listen(
            move |at| picked.pick_tab(at),
            move |id, at| moved.reorder(id, at),
        );
        self.edge(root);

        let window = self.clone();
        self.0.session.connect_download_started(move |_, download| {
            let teller = window.clone();
            window
                .0
                .downloads
                .track(download, move |event| teller.downloaded(event));
            window.discard(download);
        });

        let window = self.clone();
        glib::timeout_add_local(PACE.min(self.0.idle), move || {
            window.rest();
            glib::ControlFlow::Continue
        });

        let window = self.clone();
        self.0.frame.connect_close_request(move |_| window.quit());

        self.action("new", |window| window.ask(Mode::New, ""));
        self.action("address", |window| window.ask(Mode::Here, ""));
        self.action("history", |window| window.ask(Mode::Past, ""));
        self.action("tabs", |window| {
            if window.0.sidebar.open() {
                window.0.sidebar.hide();
            } else {
                window.reveal(true);
            }
        });
        self.action("downloads", |window| {
            window.reveal(true);
            window.0.downloads.button().popup();
        });
        self.action("shield", Self::guard);
        self.page("close", Self::close);
        self.page("reload", |_, tab| {
            if !tab.wake() {
                tab.view.reload();
            }
        });
        self.page("back", |_, tab| tab.view.go_back());
        self.page("forward", |_, tab| tab.view.go_forward());
        self.page("inspect", |_, tab| tab.inspect());
    }

    fn edge(&self, root: &Overlay) {
        let motion = EventControllerMotion::new();
        motion.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let window = self.clone();
        let area = root.clone();
        motion.connect_motion(move |motion, x, y| {
            let gap = f64::from(area.width()) - x;
            window.0.sidebar.follow(gap);
            let open = window.0.sidebar.open();
            let pressed = motion
                .current_event_state()
                .contains(gdk::ModifierType::BUTTON1_MASK);
            let busy = pressed || y <= f64::from(window.0.bar.height());
            let gap = if busy && !open { AWAY } else { gap };
            let before = window.0.pointer.replace(gap);
            if gap > EDGE || before <= EDGE || open {
                return;
            }
            let window = window.clone();
            glib::timeout_add_local_once(DWELL, move || {
                if window.0.pointer.get() <= EDGE && !window.0.switcher.visible() {
                    window.reveal(false);
                }
            });
        });
        let window = self.clone();
        motion.connect_leave(move |_| {
            window.0.pointer.set(AWAY);
            let window = window.clone();
            glib::timeout_add_local_once(LINGER, move || {
                let busy = window.0.downloads.button().is_active();
                if window.0.pointer.get() == AWAY && !busy {
                    window.0.sidebar.follow(AWAY);
                }
            });
        });
        root.add_controller(motion);
    }

    pub(super) fn reveal(&self, held: bool) {
        self.locals();
        self.guarded();
        self.0.sidebar.show(held);
        if let Some(tab) = self.current() {
            let window = self.clone();
            glib::spawn_future_local(async move { window.shoot(&tab).await });
        }
    }

    fn action(&self, name: &str, run: impl Fn(&Self) + 'static) {
        let window = self.clone();
        let action = gio::SimpleAction::new(name, None);
        action.connect_activate(move |_, _| run(&window));
        self.0.frame.add_action(&action);
    }

    fn page(&self, name: &str, run: impl Fn(&Self, &Rc<Tab>) + 'static) {
        self.action(name, move |window| {
            if let Some(tab) = window.current() {
                run(window, &tab);
            }
        });
    }

    fn guard(&self) {
        self.0.shield.toggle();
        self.guarded();
        if let Some(tab) = self.current() {
            tab.view.reload();
        }
    }

    fn guarded(&self) {
        let (icon, state) = if self.0.shield.raised() {
            (GUARDED, "ligado")
        } else {
            (OPEN, "desligado")
        };
        let list = self
            .0
            .shield
            .date()
            .map_or_else(|| "sem lista".into(), |date| format!("lista de {date}"));
        let text = format!("Bloqueio de anúncios {state}, {list}");
        self.0.guard.set_icon_name(icon);
        self.0.guard.set_tooltip_text(Some(&text));
    }

    fn quit(&self) -> glib::Propagation {
        self.save();
        let active = self.0.downloads.active();
        if active == 0 {
            return glib::Propagation::Proceed;
        }
        let question = AlertDialog::builder()
            .message("Fechar e cancelar os downloads?")
            .detail(format!("Em andamento: {active}"))
            .buttons(["Continuar baixando", "Fechar"])
            .cancel_button(0)
            .default_button(0)
            .build();
        let frame = self.0.frame.clone();
        glib::spawn_future_local(async move {
            if question.choose_future(Some(&frame)).await == Ok(1) {
                frame.destroy();
            }
        });
        glib::Propagation::Stop
    }
}

fn store() -> Store {
    let folder = glib::user_data_dir().join(NAME);
    Store::open(&folder)
        .or_else(|fault| {
            eprintln!("Histórico e abas não serão salvos: {fault}");
            Store::memory()
        })
        .expect("SQLite em memória")
}

fn idle() -> Duration {
    std::env::var("SERCH_IDLE")
        .ok()
        .and_then(|seconds| seconds.parse().ok())
        .filter(|seconds| *seconds > 0)
        .map_or(IDLE, Duration::from_secs)
}
