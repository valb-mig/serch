use std::cell::{Cell, RefCell};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, UNIX_EPOCH};

use gtk4::{gio, glib};
use webkit6::prelude::*;
use webkit6::soup::{self, DateFormat, Message, Session, Status};
use webkit6::{UserContentFilter, UserContentFilterStore, UserContentManager};

use crate::NAME;

const LISTS: &str = "https://github.com/bnema/ublock-webkit-filters/releases/latest/download";
const NAMES: [&str; 4] = [
    "easylist",
    "ublock-filters",
    "ublock-quick-fixes",
    "ublock-unbreak",
];
const ID: &str = "ads";
const WEEK: i64 = 7 * 24 * 60 * 60;

#[derive(Clone)]
pub struct Shield(Rc<Parts>);

struct Parts {
    manager: UserContentManager,
    filter: RefCell<Option<UserContentFilter>>,
    raised: Cell<bool>,
}

impl Shield {
    pub fn raise() -> Self {
        let shield = Self(Rc::new(Parts {
            manager: UserContentManager::new(),
            filter: RefCell::default(),
            raised: Cell::new(true),
        }));
        let stored = glib::MainContext::default().block_on(shield.stored());
        let loading = shield.clone();
        glib::spawn_future_local(async move {
            if let Err(fault) = loading.renew(stored).await {
                eprintln!("Lista de anúncios não atualizada: {fault}");
            }
        });
        shield
    }

    pub fn manager(&self) -> &UserContentManager {
        &self.0.manager
    }

    pub fn raised(&self) -> bool {
        self.0.raised.get()
    }

    pub fn toggle(&self) {
        self.0.raised.set(!self.raised());
        self.apply();
    }

    pub fn date(&self) -> Option<glib::GString> {
        self.0.filter.borrow().as_ref()?;
        let moment = glib::DateTime::from_unix_utc(dated(&list())?).ok()?;
        moment.to_local().ok()?.format("%d/%m/%Y").ok()
    }

    fn apply(&self) {
        self.0.manager.remove_all_filters();
        if let Some(filter) = self.0.filter.borrow().as_ref()
            && self.0.raised.get()
        {
            self.0.manager.add_filter(filter);
        }
    }

    async fn stored(&self) -> bool {
        match store().load_future(ID).await {
            Ok(filter) => {
                self.adopt(filter);
                true
            }
            Err(_) => false,
        }
    }

    async fn renew(&self, stored: bool) -> serch_core::Result<()> {
        let list = list();
        let known = dated(&list).filter(|_| stored);
        if known.is_some_and(|date| now() - date < WEEK) {
            return Ok(());
        }
        let Some((date, mut parts)) = fetch(known).await? else {
            return Ok(());
        };
        let fresh = list.with_extension("new");
        if let Some(folder) = list.parent() {
            fs::create_dir_all(folder)?;
        }
        let filter = loop {
            fs::write(&fresh, merge(&parts))?;
            let file = gio::File::for_path(&fresh);
            match store().save_from_file_future(ID, &file).await {
                Ok(filter) => break filter,
                Err(_) if parts.len() > 1 => parts.remove(1),
                Err(fault) => return Err(fault.into()),
            };
        };
        self.adopt(filter);
        let moment = UNIX_EPOCH + Duration::from_secs(date.try_into()?);
        fs::File::options()
            .write(true)
            .open(&fresh)?
            .set_modified(moment)?;
        Ok(fs::rename(&fresh, &list)?)
    }

    fn adopt(&self, filter: UserContentFilter) {
        self.0.filter.replace(Some(filter));
        self.apply();
    }
}

fn store() -> UserContentFilterStore {
    let folder = glib::user_data_dir().join(NAME).join("filters");
    UserContentFilterStore::new(&folder.to_string_lossy())
}

fn list() -> PathBuf {
    glib::user_cache_dir().join(NAME).join("shield.json")
}

fn dated(list: &Path) -> Option<i64> {
    let moment = fs::metadata(list).and_then(|data| data.modified()).ok()?;
    let age = moment.duration_since(UNIX_EPOCH).ok()?;
    age.as_secs().try_into().ok()
}

fn now() -> i64 {
    glib::real_time() / 1_000_000
}

async fn fetch(known: Option<i64>) -> serch_core::Result<Option<(i64, Vec<glib::Bytes>)>> {
    let session = Session::new();
    let mut parts = Vec::new();
    let mut date = now();
    for name in NAMES {
        let message = Message::new("GET", &format!("{LISTS}/{name}.json"))?;
        let first = parts.is_empty();
        if let Some(known) = known.filter(|_| first)
            && let Some(headers) = message.request_headers()
        {
            let known = glib::DateTime::from_unix_utc(known)?;
            if let Some(known) = soup::date_time_to_string(&known, DateFormat::Http) {
                headers.append("If-Modified-Since", &known);
            }
        }
        let body = session
            .send_and_read_future(&message, glib::Priority::LOW)
            .await?;
        match message.status() {
            Status::Ok => parts.push(body),
            Status::NotModified if first => return Ok(None),
            status => return Err(format!("{name}: o servidor respondeu {status:?}").into()),
        }
        if first {
            date = message
                .response_headers()
                .and_then(|headers| headers.one("Last-Modified"))
                .and_then(|text| soup::date_time_new_from_http_string(&text))
                .map_or(date, |moment| moment.to_unix());
        }
    }
    Ok(Some((date, parts)))
}

fn merge(parts: &[glib::Bytes]) -> Vec<u8> {
    let rules: Vec<_> = parts
        .iter()
        .map(|part| part.trim_ascii())
        .filter_map(|part| part.strip_prefix(b"[")?.strip_suffix(b"]"))
        .filter(|part| !part.trim_ascii().is_empty())
        .collect();
    [b"[".as_slice(), &rules.join(&b','), b"]"].concat()
}

#[cfg(test)]
mod tests {
    use super::merge;
    use gtk4::glib::Bytes;

    #[test]
    fn merged() {
        let parts =
            ["[{1},{2}]\n", " [] ", "[{3}]"].map(|part| Bytes::from_static(part.as_bytes()));
        assert_eq!(merge(&parts), b"[{1},{2},{3}]");
        assert_eq!(merge(&[]), b"[]");
    }
}
