pub const WEB: &str = "https://duckduckgo.com/?q=";
const GITHUB: &str = "https://github.com/search?q=";
const NPM: &str = "https://www.npmjs.com/search?q=";
const MDN: &str = "https://developer.mozilla.org/pt-BR/search?q=";
const OPAQUE: [&str; 3] = ["about:", "data:", "file:"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Address {
    Page(String),
    Search { engine: &'static str, words: String },
}

impl Address {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        if let Some((name, rest)) = text.split_once(char::is_whitespace) {
            let found = shortcut(name, rest.trim());
            return Some(found.unwrap_or_else(|| Self::search(WEB, text)));
        }
        if text.contains("://") || OPAQUE.iter().any(|scheme| text.starts_with(scheme)) {
            return Some(Self::Page(text.into()));
        }
        let (host, port) = split(text);
        if local(host) || port {
            return Some(Self::Page(format!("http://{text}")));
        }
        if domain(host) {
            return Some(Self::Page(format!("https://{text}")));
        }
        Some(Self::search(WEB, text))
    }

    fn search(engine: &'static str, words: &str) -> Self {
        Self::Search {
            engine,
            words: words.into(),
        }
    }
}

pub fn brief(url: &str) -> &str {
    let short = match (url.strip_prefix("https://"), url.strip_prefix("http://")) {
        (Some(rest), _) => rest,
        (_, Some(rest)) if local(split(rest).0) => rest,
        _ => url,
    };
    short.strip_suffix('/').unwrap_or(short)
}

pub fn host(url: &str) -> &str {
    let short = brief(url);
    let start = short.find("://").map_or(0, |at| at + 3);
    match short[start..].find(['/', '?', '#']) {
        Some(end) if !short.starts_with("file:") => &short[..start + end],
        _ => short,
    }
}

pub fn exposed(url: &str) -> bool {
    brief(url).starts_with("http://")
}

fn shortcut(name: &str, rest: &str) -> Option<Address> {
    let single = !rest.contains(char::is_whitespace);
    match name {
        "gh" if single && repository(rest) => {
            Some(Address::Page(format!("https://github.com/{rest}")))
        }
        "gh" => Some(Address::search(GITHUB, rest)),
        "npm" if single => Some(Address::Page(format!(
            "https://www.npmjs.com/package/{rest}"
        ))),
        "npm" => Some(Address::search(NPM, rest)),
        "mdn" => Some(Address::search(MDN, rest)),
        _ => None,
    }
}

fn repository(text: &str) -> bool {
    text.split_once('/')
        .is_some_and(|(owner, name)| !owner.is_empty() && !name.is_empty() && !name.contains('/'))
}

fn split(text: &str) -> (&str, bool) {
    let authority = text.split(['/', '?', '#']).next().unwrap_or(text);
    match authority.split_once(':') {
        Some((host, port)) => (host, !host.is_empty() && port.parse::<u16>().is_ok()),
        None => (authority, false),
    }
}

fn local(host: &str) -> bool {
    host == "localhost"
        || host.ends_with(".localhost")
        || host.parse::<std::net::Ipv4Addr>().is_ok()
}

fn domain(host: &str) -> bool {
    host.rsplit_once('.').is_some_and(|(name, end)| {
        !name.is_empty()
            && !name.starts_with('.')
            && end.len() > 1
            && end.chars().all(char::is_alphabetic)
    })
}

#[cfg(test)]
mod tests {
    use super::Address::{self, Page};
    use super::{GITHUB, MDN, NPM, WEB, brief, exposed, host};

    fn page(text: &str, url: &str) {
        assert_eq!(Address::parse(text), Some(Page(url.into())));
    }

    fn search(text: &str) {
        lookup(text, WEB, text);
    }

    fn lookup(text: &str, engine: &'static str, words: &str) {
        assert_eq!(Address::parse(text), Some(Address::search(engine, words)));
    }

    #[test]
    fn briefly() {
        assert_eq!(brief("https://github.com/"), "github.com");
        assert_eq!(brief("http://localhost:5173/app"), "localhost:5173/app");
        assert_eq!(brief("http://uol.com.br/"), "http://uol.com.br");
        assert_eq!(brief("about:blank"), "about:blank");
    }

    #[test]
    fn only_host() {
        assert_eq!(host("https://github.com/valb-mig/tri"), "github.com");
        assert_eq!(host("https://duckduckgo.com?q=a"), "duckduckgo.com");
        assert_eq!(host("http://localhost:5173/app"), "localhost:5173");
        assert_eq!(host("http://uol.com.br/a"), "http://uol.com.br");
        assert_eq!(host("file:///tmp/a.html"), "file:///tmp/a.html");
        assert!(exposed("http://uol.com.br/a"));
        assert!(!exposed("http://localhost:5173/app"));
    }

    #[test]
    fn shortcuts() {
        page("gh valb-mig/tri", "https://github.com/valb-mig/tri");
        page("npm react", "https://www.npmjs.com/package/react");
        lookup("gh tri", GITHUB, "tri");
        lookup("gh a/b/c", GITHUB, "a/b/c");
        lookup("npm date picker", NPM, "date picker");
        lookup("mdn  grid", MDN, "grid");
        search("gha actions");
        search("gh");
    }

    #[test]
    fn empty() {
        assert_eq!(Address::parse("  "), None);
    }

    #[test]
    fn full() {
        page("https://a.dev/x?y=1", "https://a.dev/x?y=1");
        page("about:blank", "about:blank");
    }

    #[test]
    fn secure() {
        page("github.com/valb-mig", "https://github.com/valb-mig");
        page(" uol.com.br ", "https://uol.com.br");
    }

    #[test]
    fn nearby() {
        page("localhost:5173/app", "http://localhost:5173/app");
        page("127.0.0.1", "http://127.0.0.1");
        page("tri.localhost", "http://tri.localhost");
        page("nas:8080", "http://nas:8080");
    }

    #[test]
    fn words() {
        search("rust");
        search("o que é gtk.org");
        search("std::vec");
        search("versão 2.5");
        search("2.5");
        search(".env");
    }
}
