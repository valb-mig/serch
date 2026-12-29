mod command;
mod tabs;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use gtk4::{
    AlertDialog, Application, ApplicationWindow, Button, Label, Notebook, Orientation, Overlay,
    PackType, PositionType, ProgressBar, gio, glib, pango,
};
use serch_infra::store::Store;
use webkit6::NetworkSession;
use webkit6::prelude::*;

use crate::downloads::Downloads;
use crate::palette::{Mode, Palette};
use crate::shield::Shield;
use crate::tab::Tab;
use crate::{NAME, network};

const IDLE: Duration = Duration::from_secs(5 * 60);
const PACE: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub struct Window(Rc<Parts>);

struct Parts {
    frame: ApplicationWindow,
    pages: Notebook,
    tabs: RefCell<Vec<Rc<Tab>>>,
    count: Cell<u64>,
    front: Cell<u64>,
    quiet: Cell<bool>,
    unsaved: Cell<bool>,
    idle: Duration,
    address: Label,
    progress: ProgressBar,
    back: Button,
    forward: Button,
    guard: Button,
    palette: Palette,
    downloads: Downloads,
    session: NetworkSession,
    shield: Shield,
    store: Store,
}

impl Window {
    pub fn open(app: &Application) -> Self {
        let back = button("go-previous-symbolic", "Voltar", "win.back");
        let forward = button("go-next-symbolic", "Avançar", "win.forward");
        let guard = button(GUARDED, "Bloqueio de anúncios ligado", "win.shield");
        let address = Label::builder()
            .ellipsize(pango::EllipsizeMode::End)
            .max_width_chars(1)
            .xalign(0.0)
            .hexpand(true)
            .build();
        let progress = ProgressBar::new();
        let palette = Palette::new();
        let downloads = Downloads::new();

        let row = gtk4::Box::new(Orientation::Horizontal, 4);
        row.append(&back);
        row.append(&forward);
        row.append(&button("view-refresh-symbolic", "Recarregar", "win.reload"));
        row.append(&gtk4::Box::builder().hexpand(true).build());
        row.append(&guard);
        row.append(downloads.button());
        row.append(&button("list-add-symbolic", "Nova aba", "win.new"));
        let side = gtk4::Box::new(Orientation::Vertical, 8);
        side.add_css_class("side");
        side.append(&row);
        side.append(
            &Button::builder()
                .child(&address)
                .action_name("win.address")
                .css_classes(["address"])
                .build(),
        );
        side.append(&progress);

        let pages = Notebook::builder()
            .tab_pos(PositionType::Left)
            .scrollable(true)
            .show_border(false)
            .build();
        pages.set_action_widget(&side, PackType::Start);
        let overlay = Overlay::builder().child(&pages).build();
        overlay.add_overlay(palette.frame());

        let frame = ApplicationWindow::builder()
            .application(app)
            .title("Serch")
            .default_width(1280)
            .default_height(820)
            .child(&overlay)
            .titlebar(&gtk4::Box::builder().visible(false).build())
            .build();

        let window = Self(Rc::new(Parts {
            frame,
            pages,
            tabs: RefCell::default(),
            count: Cell::default(),
            front: Cell::default(),
            quiet: Cell::default(),
            unsaved: Cell::default(),
            idle: idle(),
            address,
            progress,
            back,
            forward,
            guard,
            palette,
            downloads,
            session: network::open(),
            shield: Shield::raise(),
            store: store(),
        }));
        window.listen();
        window.converse();
        window.restore();
        window
    }

    pub fn present(&self) {
        self.0.frame.present();
    }

    fn listen(&self) {
        let window = self.clone();
        self.0
            .pages
            .connect_switch_page(move |_, page, _| window.arrive(page));
        let window = self.clone();
        self.0
            .pages
            .connect_page_reordered(move |_, _, _| window.keep());

        let window = self.clone();
        self.0.session.connect_download_started(move |_, download| {
            window.0.downloads.track(download);
            window.discard(download);
        });

        let window = self.clone();
        glib::timeout_add_local(PACE.min(self.0.idle), move || {
            window.rest();
            glib::ControlFlow::Continue
        });

        let window = self.clone();
        self.0.frame.connect_close_request(move |_| window.quit());

        self.action("new", |window| window.ask(Mode::New));
        self.action("address", |window| window.ask(Mode::Here));
        self.action("history", |window| window.ask(Mode::Past));
        self.action("downloads", |window| window.0.downloads.button().popup());
        self.action("shield", Self::guard);
        self.action("next", |window| window.turn(1));
        self.action("previous", |window| window.turn(-1));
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
        let (icon, state) = if self.0.shield.toggle() {
            (GUARDED, "Bloqueio de anúncios ligado")
        } else {
            (OPEN, "Bloqueio de anúncios desligado")
        };
        self.0.guard.set_icon_name(icon);
        self.0.guard.set_tooltip_text(Some(state));
        if let Some(tab) = self.current() {
            tab.view.reload();
        }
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

const GUARDED: &str = "security-high-symbolic";
const OPEN: &str = "security-low-symbolic";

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

fn button(icon: &str, name: &str, action: &str) -> Button {
    Button::builder()
        .icon_name(icon)
        .tooltip_text(name)
        .action_name(action)
        .build()
}
