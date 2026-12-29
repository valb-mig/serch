use crate::address::{Address, host};
use crate::history::Visit;
use crate::server::Server;

const TABS: usize = 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    pub id: u64,
    pub url: String,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Suggestion {
    Go(Address),
    Tab(Open),
    Server(Server),
    Visit(Visit),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Address,
    Open,
    Past,
    Search,
}

impl Suggestion {
    pub fn group(&self) -> Group {
        match self {
            Self::Go(Address::Page(_)) => Group::Address,
            Self::Go(Address::Search { .. }) => Group::Search,
            Self::Tab(_) | Self::Server(_) => Group::Open,
            Self::Visit(_) => Group::Past,
        }
    }

    fn starts(&self, text: &str) -> bool {
        let begins = |name: &str| name.to_lowercase().starts_with(&text.to_lowercase());
        match self {
            Self::Tab(tab) => begins(&tab.title) || begins(host(&tab.url)),
            Self::Server(server) => begins(&server.name()) || begins(host(&server.url())),
            Self::Go(_) | Self::Visit(_) => false,
        }
    }
}

pub fn gather(
    text: &str,
    tabs: &[Open],
    servers: &[Server],
    visits: Vec<Visit>,
) -> Vec<Suggestion> {
    let go = Address::parse(text).map(Suggestion::Go);
    let (address, search) = match go {
        Some(go) if go.group() == Group::Address => (Some(go), None),
        go => (None, go),
    };
    let tabs: Vec<_> = tabs
        .iter()
        .filter(|tab| matches(text, &[&tab.title, &tab.url]))
        .take(TABS)
        .cloned()
        .collect();
    let servers = servers
        .iter()
        .filter(|server| server.folder.is_some() || !text.is_empty())
        .filter(|server| matches(text, &[&server.name(), &server.url()]))
        .cloned()
        .map(Suggestion::Server);
    let visits = visits
        .into_iter()
        .filter(|visit| tabs.iter().all(|tab| tab.url != visit.url))
        .map(Suggestion::Visit)
        .collect::<Vec<_>>();
    address
        .into_iter()
        .chain(tabs.iter().cloned().map(Suggestion::Tab))
        .chain(servers)
        .chain(visits)
        .chain(search)
        .collect()
}

pub fn best(text: &str, found: &[Suggestion]) -> Option<usize> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let of = |group| found.iter().position(|item| item.group() == group);
    of(Group::Address)
        .or_else(|| found.iter().position(|item| item.starts(text)))
        .or_else(|| of(Group::Search))
        .or(Some(0))
}

fn matches(text: &str, fields: &[&str]) -> bool {
    let fields: Vec<_> = fields.iter().map(|field| field.to_lowercase()).collect();
    text.to_lowercase()
        .split_whitespace()
        .all(|word| fields.iter().any(|field| field.contains(word)))
}

#[cfg(test)]
mod tests {
    use super::{Group, Open, Suggestion, best, gather};
    use crate::history::Visit;
    use crate::server::Server;

    fn tab(id: u64, url: &str, title: &str) -> Open {
        Open {
            id,
            url: url.into(),
            title: title.into(),
        }
    }

    fn visit(url: &str) -> Visit {
        Visit {
            url: url.into(),
            title: String::new(),
        }
    }

    fn server() -> Server {
        Server {
            port: 5173,
            program: "node".into(),
            folder: Some("about".into()),
        }
    }

    #[test]
    fn open_before_search() {
        let tabs = [tab(1, "https://github.com/valb-mig/about", "about")];
        let found = gather(
            "about",
            &tabs,
            &[server()],
            vec![visit("https://about.com")],
        );
        let groups: Vec<_> = found.iter().map(Suggestion::group).collect();
        assert_eq!(
            groups,
            [Group::Open, Group::Open, Group::Past, Group::Search]
        );
    }

    #[test]
    fn enter() {
        let tabs = [tab(1, "https://docs.rs/gtk4", "gtk4 em Rust")];
        let chosen = |text| {
            let found = gather(text, &tabs, &[server()], vec![]);
            best(text, &found).map(|at| found[at].clone())
        };
        assert_eq!(chosen(""), None);
        assert_eq!(chosen("abo"), Some(Suggestion::Server(server())));
        assert_eq!(chosen("gtk4"), Some(Suggestion::Tab(tabs[0].clone())));
        assert_eq!(chosen("rust").map(|item| item.group()), Some(Group::Search));
        assert_eq!(
            chosen("docs.rs").map(|item| item.group()),
            Some(Group::Address)
        );
    }

    #[test]
    fn empty_text() {
        let tabs = [tab(1, "https://a.dev", "A")];
        let found = gather("", &tabs, &[server()], vec![visit("https://b.dev")]);
        assert_eq!(found.len(), 3);
    }

    #[test]
    fn service_only_when_typed() {
        let service = Server {
            folder: None,
            ..server()
        };
        assert!(gather("", &[], std::slice::from_ref(&service), vec![]).is_empty());
        assert_eq!(gather("node", &[], &[service], vec![]).len(), 2);
    }

    #[test]
    fn every_word() {
        let tabs = [
            tab(1, "https://github.com/x", "Tri"),
            tab(2, "https://b.dev", "Tri"),
        ];
        let found = gather("TRI github", &tabs, &[], vec![]);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0], Suggestion::Tab(tabs[0].clone()));
    }

    #[test]
    fn open_once() {
        let tabs = [tab(1, "https://a.dev", "A")];
        let found = gather("", &tabs, &[], vec![visit("https://a.dev")]);
        assert_eq!(found, [Suggestion::Tab(tabs[0].clone())]);
    }
}
