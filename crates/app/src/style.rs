use std::fs;

use gtk4::prelude::*;
use gtk4::{
    CssProvider, IconTheme, Label, STYLE_PROVIDER_PRIORITY_APPLICATION, Settings, gdk, gio, glib,
};
use serch_core::image::Color;

use crate::NAME;

const ASSETS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/serch.gresource"));
const FONTS: &str = "/serch/fonts/";

pub fn load() {
    let Some(display) = gdk::Display::default() else {
        return;
    };
    if let Err(fault) = assets(&display) {
        eprintln!("Ícones e fontes do Serch não carregaram: {fault}");
    }
    let provider = CssProvider::new();
    if let Some(settings) = Settings::default() {
        settings
            .bind_property(
                "gtk-interface-color-scheme",
                &provider,
                "prefers-color-scheme",
            )
            .sync_create()
            .build();
    }
    provider.load_from_string(include_str!("style.css"));
    add(&display, &provider, 0);
}

pub struct Tint(CssProvider);

impl Tint {
    pub fn new() -> Self {
        let provider = CssProvider::new();
        if let Some(display) = gdk::Display::default() {
            add(&display, &provider, 1);
        }
        Self(provider)
    }

    pub fn wear(&self, color: Option<Color>) {
        let css = color.map_or_else(String::new, |color| {
            let ink = if color.dark() { "#ededeb" } else { "#14202b" };
            let Color { red, green, blue } = color;
            format!(":root {{ --top: rgb({red} {green} {blue}); --on-top: {ink}; }}")
        });
        self.0.load_from_string(&css);
    }
}

pub fn tone(widget: &impl IsA<gtk4::Widget>, color: Option<Color>) {
    let dark = color.map(Color::dark);
    for (class, wanted) in [("dark", true), ("light", false)] {
        if dark == Some(wanted) {
            widget.add_css_class(class);
        } else {
            widget.remove_css_class(class);
        }
    }
}

fn add(display: &gdk::Display, provider: &CssProvider, above: u32) {
    gtk4::style_context_add_provider_for_display(
        display,
        provider,
        STYLE_PROVIDER_PRIORITY_APPLICATION + above,
    );
}

fn assets(display: &gdk::Display) -> serch_core::Result<()> {
    gio::resources_register(&gio::Resource::from_data(&glib::Bytes::from_static(
        ASSETS,
    ))?);
    IconTheme::for_display(display).add_resource_path("/serch/icons");

    let folder = glib::user_cache_dir().join(NAME).join("fonts");
    fs::create_dir_all(&folder)?;
    let map = Label::new(None).pango_context().font_map();
    for name in gio::resources_enumerate_children(FONTS, gio::ResourceLookupFlags::NONE)? {
        let file = folder.join(name.as_str());
        if !file.exists() {
            let path = format!("{FONTS}{name}");
            fs::write(
                &file,
                gio::resources_lookup_data(&path, gio::ResourceLookupFlags::NONE)?,
            )?;
        }
        if let Some(map) = &map {
            map.add_font_file(&file)?;
        }
    }
    Ok(())
}
