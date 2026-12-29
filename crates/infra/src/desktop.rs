const TILING: [&str; 6] = ["hyprland", "sway", "i3", "bspwm", "niri", "river"];

pub fn tiling() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|names| tiled(&names))
}

fn tiled(names: &str) -> bool {
    names
        .split(':')
        .any(|name| TILING.contains(&name.to_lowercase().as_str()))
}

#[cfg(test)]
mod tests {
    use super::tiled;

    #[test]
    fn by_name() {
        assert!(tiled("Hyprland"));
        assert!(tiled("sway:wlroots"));
        assert!(!tiled("ubuntu:GNOME"));
        assert!(!tiled("KDE"));
        assert!(!tiled(""));
    }
}
