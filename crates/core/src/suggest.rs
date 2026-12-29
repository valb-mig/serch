use crate::address::Address;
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

pub fn gather(
    text: &str,
    tabs: &[Open],
    servers: &[Server],
    visits: Vec<Visit>,
) -> Vec<Suggestion> {
    let go = Address::parse(text).map(Suggestion::Go);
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
    go.into_iter()
        .chain(servers)
        .chain(tabs.iter().cloned().map(Suggestion::Tab))
        .chain(visits)
        .collect()
}

fn matches(text: &str, fields: &[&str]) -> bool {
    let fields: Vec<_> = fields.iter().map(|field| field.to_lowercase()).collect();
    text.to_lowercase()
        .split_whitespace()
        .all(|word| fields.iter().any(|field| field.contains(word)))
}

#[cfg(test)]
mod tests {
    use super::{Open, Suggestion, gather};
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
    fn typed_first() {
        let found = gather("about", &[], &[server()], vec![]);
        assert!(matches!(found[0], Suggestion::Go(_)));
        assert_eq!(found[1], Suggestion::Server(server()));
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
        assert_eq!(found[1], Suggestion::Tab(tabs[0].clone()));
    }

    #[test]
    fn open_once() {
        let tabs = [tab(1, "https://a.dev", "A")];
        let found = gather("", &tabs, &[], vec![visit("https://a.dev")]);
        assert_eq!(found, [Suggestion::Tab(tabs[0].clone())]);
    }
}
