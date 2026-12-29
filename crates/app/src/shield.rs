use std::cell::{Cell, RefCell};
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gtk4::{gio, glib};
use webkit6::prelude::*;
use webkit6::soup::{Message, Session, Status};
use webkit6::{UserContentFilter, UserContentFilterStore, UserContentManager};

use crate::NAME;

const LIST: &str = "https://easylist-downloads.adblockplus.org/easylist_min_content_blocker.json";
const ID: &str = "ads";
const WEEK: Duration = Duration::from_secs(7 * 24 * 60 * 60);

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

    pub fn toggle(&self) -> bool {
        let raised = !self.0.raised.get();
        self.0.raised.set(raised);
        self.apply();
        raised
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
        let list = glib::user_cache_dir().join(NAME).join("ads.json");
        if !stored || old(&list) {
            fetch(&list).await?;
            let filter = store()
                .save_from_file_future(ID, &gio::File::for_path(&list))
                .await?;
            self.adopt(filter);
        }
        Ok(())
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

fn old(list: &PathBuf) -> bool {
    fs::metadata(list)
        .and_then(|data| data.modified())
        .ok()
        .and_then(|time| time.elapsed().ok())
        .is_none_or(|age| age > WEEK)
}

async fn fetch(list: &PathBuf) -> serch_core::Result<()> {
    let message = Message::new("GET", LIST)?;
    let body = Session::new()
        .send_and_read_future(&message, glib::Priority::LOW)
        .await?;
    if message.status() != Status::Ok {
        return Err(format!("o servidor respondeu {:?}", message.status()).into());
    }
    if let Some(folder) = list.parent() {
        fs::create_dir_all(folder)?;
    }
    Ok(fs::write(list, body)?)
}
