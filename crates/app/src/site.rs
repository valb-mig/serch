use std::net::IpAddr;

use gtk4::glib::{Uri, UriFlags};
use webkit6::soup;

pub fn of(url: &str) -> Option<String> {
    let host = Uri::parse(url, UriFlags::NONE).ok()?.host()?.to_lowercase();
    (!host.is_empty()).then(|| base(&host).into())
}

fn base(host: &str) -> &str {
    if host.parse::<IpAddr>().is_ok() {
        return host;
    }
    let mut site = host;
    while let Some((_, parent)) = site.split_once('.') {
        if parent == "localhost" || soup::tld_domain_is_public_suffix(parent) {
            return site;
        }
        site = parent;
    }
    host
}

#[cfg(test)]
mod tests {
    use super::of;

    #[test]
    fn base() {
        for (url, site) in [
            ("https://player.filmes.com.br/1", Some("filmes.com.br")),
            ("https://FILMES.com.br", Some("filmes.com.br")),
            ("http://localhost:5173/app", Some("localhost")),
            ("http://127.0.0.1:80", Some("127.0.0.1")),
            ("http://[::1]:80/", Some("::1")),
            ("http://api.tri.localhost", Some("tri.localhost")),
            ("https://valb.github.io/a", Some("valb.github.io")),
            ("about:blank", None),
            ("", None),
        ] {
            assert_eq!(of(url).as_deref(), site, "{url}");
        }
    }
}
