use gtk4::prelude::*;
use gtk4::{CssProvider, STYLE_PROVIDER_PRIORITY_APPLICATION, Settings, gdk};

pub fn load() {
    let Some(display) = gdk::Display::default() else {
        return;
    };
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
    gtk4::style_context_add_provider_for_display(
        &display,
        &provider,
        STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}
