use gtk4::prelude::*;
use gtk4::{Button, accessible};

pub fn icon(name: &str, label: &str) -> Button {
    let button = Button::builder()
        .icon_name(name)
        .tooltip_text(label)
        .build();
    button.update_property(&[accessible::Property::Label(label)]);
    hand(&button);
    button
}

pub fn action(name: &str, label: &str, action: &str) -> Button {
    let button = icon(name, label);
    button.set_action_name(Some(action));
    button
}

pub fn hand(widget: &impl IsA<gtk4::Widget>) {
    widget.set_cursor_from_name(Some("pointer"));
    widget.connect_sensitive_notify(|widget| {
        widget.set_cursor_from_name(widget.get_sensitive().then_some("pointer"));
    });
}
