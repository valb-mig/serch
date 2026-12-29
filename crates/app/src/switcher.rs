use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{
    Align, Button, ContentFit, Fixed, Image, Label, Overflow, Overlay, Picture, Settings, gdk,
    glib, graphene, gsk, pango,
};

const SHARE: f64 = 0.46;
const LIMIT: f64 = 760.0;
const GAP: f64 = 8.0;
const DROP: f64 = 24.0;
const FAR: f64 = 0.84;
const FADE: f64 = 0.45;
const PACE: f64 = 14.0;
const NEAR: f64 = 0.002;
const SECOND: f64 = 1_000_000.0;

pub struct Card {
    pub title: String,
    pub icon: Option<gdk::Texture>,
    pub photo: Option<gdk::Texture>,
}

#[derive(Clone)]
pub struct Switcher(Rc<Parts>);

struct Parts {
    frame: Overlay,
    back: Picture,
    stage: Fixed,
    legend: gtk4::Box,
    icon: Image,
    title: Label,
    count: Label,
    cards: RefCell<Vec<(Button, Card)>>,
    chosen: Cell<usize>,
    place: Cell<f64>,
    clock: Cell<Option<i64>>,
}

impl Switcher {
    pub fn new() -> Self {
        let back = Picture::builder()
            .content_fit(ContentFit::Cover)
            .can_shrink(true)
            .build();
        let veil = gtk4::Box::builder().css_classes(["veil"]).build();
        let stage = Fixed::builder().overflow(Overflow::Hidden).build();
        let icon = Image::new();
        let title = Label::builder()
            .ellipsize(pango::EllipsizeMode::End)
            .max_width_chars(48)
            .build();
        let count = Label::builder().css_classes(["detail"]).build();
        let legend = gtk4::Box::builder()
            .spacing(10)
            .halign(Align::Center)
            .valign(Align::Start)
            .css_classes(["legend"])
            .build();
        legend.append(&icon);
        legend.append(&title);
        legend.append(&count);
        let frame = Overlay::builder()
            .child(&back)
            .visible(false)
            .css_classes(["switcher"])
            .build();
        frame.add_overlay(&veil);
        frame.add_overlay(&stage);
        frame.add_overlay(&legend);
        Self(Rc::new(Parts {
            frame,
            back,
            stage,
            legend,
            icon,
            title,
            count,
            cards: RefCell::default(),
            chosen: Cell::default(),
            place: Cell::default(),
            clock: Cell::default(),
        }))
    }

    pub fn frame(&self) -> &Overlay {
        &self.0.frame
    }

    pub fn visible(&self) -> bool {
        self.0.frame.is_visible()
    }

    pub fn show(
        &self,
        cards: Vec<Card>,
        chosen: usize,
        back: Option<&gdk::Texture>,
        picked: impl Fn(usize) + Clone + 'static,
    ) {
        self.hide();
        self.0.back.set_paintable(back);
        for (at, card) in cards.into_iter().enumerate() {
            let button = sheet(&card);
            let picked = picked.clone();
            button.connect_clicked(move |_| picked(at));
            self.0.stage.put(&button, 0.0, 0.0);
            self.0.cards.borrow_mut().push((button, card));
        }
        self.0.place.set(chosen as f64);
        self.0.frame.set_visible(true);
        self.choose(chosen);
    }

    pub fn hide(&self) {
        self.0.frame.set_visible(false);
        for (button, _) in self.0.cards.take() {
            self.0.stage.remove(&button);
        }
        self.0.back.set_paintable(gdk::Paintable::NONE);
    }

    pub fn choose(&self, at: usize) {
        self.0.chosen.set(at);
        if let Some((_, card)) = self.0.cards.borrow().get(at) {
            self.0.title.set_label(&card.title);
            match &card.icon {
                Some(icon) => self.0.icon.set_paintable(Some(icon)),
                None => self.0.icon.set_icon_name(Some("serch-page-symbolic")),
            }
        }
        let count = self.0.cards.borrow().len();
        self.0.count.set_label(&format!("{} de {count}", at + 1));
        self.run();
    }

    fn run(&self) {
        if self.0.clock.replace(Some(0)).is_some() {
            return;
        }
        let switcher = self.clone();
        self.0.stage.add_tick_callback(move |_, clock| {
            let now = clock.frame_time();
            let last = switcher.0.clock.replace(Some(now)).unwrap_or(now);
            let passed = if last == 0 {
                0.0
            } else {
                (now - last) as f64 / SECOND
            };
            if switcher.visible() && switcher.advance(passed) {
                glib::ControlFlow::Continue
            } else {
                switcher.0.clock.set(None);
                glib::ControlFlow::Break
            }
        });
    }

    fn advance(&self, passed: f64) -> bool {
        let goal = self.0.chosen.get() as f64;
        let left = goal - self.0.place.get();
        let calm = Settings::default().is_some_and(|all| !all.is_gtk_enable_animations());
        let done = calm || left.abs() < NEAR;
        let place = if done {
            goal
        } else {
            goal - left * (-PACE * passed).exp()
        };
        self.0.place.set(place);
        let drawn = self.draw(place);
        !done || !drawn
    }

    fn draw(&self, place: f64) -> bool {
        let (width, height) = (
            f64::from(self.0.frame.width()),
            f64::from(self.0.frame.height()),
        );
        if width < 1.0 || height < 1.0 {
            return false;
        }
        let wide = (width * SHARE).min(LIMIT);
        let tall = wide * height / width;
        self.0
            .legend
            .set_margin_top(((height + tall) / 2.0 + DROP) as i32);
        for (at, (button, _)) in self.0.cards.borrow().iter().enumerate() {
            let away = at as f64 - place;
            let near = away.abs().min(1.0);
            let scale = 1.0 - (1.0 - FAR) * near;
            let x = width / 2.0 + away * (wide + GAP) - wide * scale / 2.0;
            let y = (height - tall * scale) / 2.0;
            button.set_size_request(wide as i32, tall as i32);
            button.set_opacity(1.0 - FADE * near);
            let point = graphene::Point::new(x as f32, y as f32);
            let moved = gsk::Transform::new()
                .translate(&point)
                .scale(scale as f32, scale as f32);
            self.0.stage.set_child_transform(button, Some(&moved));
        }
        true
    }
}

fn sheet(card: &Card) -> Button {
    let button = Button::builder()
        .css_classes(["sheet"])
        .overflow(Overflow::Hidden)
        .focusable(false)
        .build();
    match &card.photo {
        Some(photo) => button.set_child(Some(
            &Picture::builder()
                .paintable(photo)
                .content_fit(ContentFit::Cover)
                .build(),
        )),
        None => button.set_child(Some(
            &Label::builder()
                .label(&card.title)
                .ellipsize(pango::EllipsizeMode::End)
                .css_classes(["detail"])
                .build(),
        )),
    }
    crate::button::hand(&button);
    button
}
