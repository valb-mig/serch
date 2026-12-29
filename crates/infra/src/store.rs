use std::fs::DirBuilder;
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;

use rusqlite::{Connection, params, params_from_iter};
use serch_core::Result;
use serch_core::history::{History, Visit};
use serch_core::session::{Saved, Session};

const PRIVATE: u32 = 0o700;
const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS visit (
        url TEXT PRIMARY KEY,
        title TEXT NOT NULL DEFAULT '',
        count INTEGER NOT NULL DEFAULT 1,
        seen INTEGER NOT NULL DEFAULT (unixepoch())
    ) STRICT;
    CREATE TABLE IF NOT EXISTS tab (
        place INTEGER PRIMARY KEY,
        url TEXT NOT NULL,
        title TEXT NOT NULL,
        state BLOB NOT NULL,
        front INTEGER NOT NULL
    ) STRICT;
";

pub struct Store(Connection);

impl Store {
    pub fn open(folder: &Path) -> Result<Self> {
        DirBuilder::new()
            .recursive(true)
            .mode(PRIVATE)
            .create(folder)?;
        let base = Connection::open(folder.join("serch.sqlite"))?;
        base.pragma_update(None, "journal_mode", "WAL")?;
        base.pragma_update(None, "synchronous", "NORMAL")?;
        Self::ready(base)
    }

    pub fn memory() -> Result<Self> {
        Self::ready(Connection::open_in_memory()?)
    }

    fn ready(base: Connection) -> Result<Self> {
        base.execute_batch(SCHEMA)?;
        Ok(Self(base))
    }
}

impl History for Store {
    fn record(&self, url: &str) -> Result<()> {
        self.0.execute(
            "INSERT INTO visit (url) VALUES (?1)
             ON CONFLICT (url) DO UPDATE SET count = count + 1, seen = unixepoch()",
            [url],
        )?;
        Ok(())
    }

    fn entitle(&self, url: &str, title: &str) -> Result<()> {
        self.0
            .execute("UPDATE visit SET title = ?2 WHERE url = ?1", [url, title])?;
        Ok(())
    }

    fn find(&self, text: &str, limit: u32) -> Result<Vec<Visit>> {
        let words: Vec<_> = text.split_whitespace().map(pattern).collect();
        let filter = words
            .iter()
            .enumerate()
            .map(|(at, _)| {
                let at = at + 1;
                format!("(url LIKE ?{at} ESCAPE '\\' OR title LIKE ?{at} ESCAPE '\\')")
            })
            .chain(["1".into()])
            .collect::<Vec<_>>()
            .join(" AND ");
        let order = if words.is_empty() {
            "seen DESC, rowid DESC"
        } else {
            "count * 86400.0 / (86400 + unixepoch() - seen) DESC"
        };
        let mut query = self.0.prepare(&format!(
            "SELECT url, title FROM visit WHERE {filter} ORDER BY {order} LIMIT {limit}"
        ))?;
        let found = query.query_map(params_from_iter(words), |row| {
            Ok(Visit {
                url: row.get(0)?,
                title: row.get(1)?,
            })
        })?;
        Ok(found.collect::<rusqlite::Result<_>>()?)
    }

    fn forget(&self, url: &str) -> Result<()> {
        self.0.execute("DELETE FROM visit WHERE url = ?1", [url])?;
        Ok(())
    }
}

impl Session for Store {
    fn save(&self, tabs: &[Saved]) -> Result<()> {
        let change = self.0.unchecked_transaction()?;
        change.execute("DELETE FROM tab", [])?;
        for tab in tabs {
            change.execute(
                "INSERT INTO tab (url, title, state, front) VALUES (?1, ?2, ?3, ?4)",
                params![tab.url, tab.title, tab.state, tab.front],
            )?;
        }
        Ok(change.commit()?)
    }

    fn load(&self) -> Result<Vec<Saved>> {
        let mut query = self
            .0
            .prepare("SELECT url, title, state, front FROM tab ORDER BY place")?;
        let tabs = query.query_map([], |row| {
            Ok(Saved {
                url: row.get(0)?,
                title: row.get(1)?,
                state: row.get(2)?,
                front: row.get(3)?,
            })
        })?;
        Ok(tabs.collect::<rusqlite::Result<_>>()?)
    }
}

fn pattern(word: &str) -> String {
    let word = word
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{word}%")
}

#[cfg(test)]
mod tests {
    use super::Store;
    use serch_core::Result;
    use serch_core::history::History;
    use serch_core::session::{Saved, Session};

    fn urls(store: &Store, text: &str) -> Result<Vec<String>> {
        Ok(store
            .find(text, 10)?
            .into_iter()
            .map(|visit| visit.url)
            .collect())
    }

    #[test]
    fn most_visited_first() -> Result<()> {
        let store = Store::memory()?;
        for url in ["https://a.dev", "https://b.dev", "https://a.dev"] {
            store.record(url)?;
        }
        assert_eq!(urls(&store, "dev")?, ["https://a.dev", "https://b.dev"]);
        assert_eq!(urls(&store, "")?.len(), 2);
        Ok(())
    }

    #[test]
    fn by_title_and_url() -> Result<()> {
        let store = Store::memory()?;
        store.record("https://a.dev/x_y")?;
        store.entitle("https://a.dev/x_y", "Guia de Rust")?;
        store.record("https://a.dev/xzy")?;
        assert_eq!(urls(&store, "rust a.dev")?, ["https://a.dev/x_y"]);
        assert_eq!(urls(&store, "x_y")?, ["https://a.dev/x_y"]);
        assert!(urls(&store, "100%")?.is_empty());
        Ok(())
    }

    #[test]
    fn forgotten() -> Result<()> {
        let store = Store::memory()?;
        store.record("https://a.dev")?;
        store.forget("https://a.dev")?;
        assert!(urls(&store, "")?.is_empty());
        Ok(())
    }

    #[test]
    fn tabs_in_order() -> Result<()> {
        let store = Store::memory()?;
        let tab = |url: &str, front| Saved {
            url: url.into(),
            title: "T".into(),
            state: vec![0, 1, 255],
            front,
        };
        store.save(&[tab("https://old.dev", true)])?;
        let tabs = [tab("https://b.dev", false), tab("https://a.dev", true)];
        store.save(&tabs)?;
        assert_eq!(store.load()?, tabs);
        Ok(())
    }
}
