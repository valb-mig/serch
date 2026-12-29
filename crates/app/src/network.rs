use gtk4::glib;
use webkit6::{CookiePersistentStorage, NetworkSession};

use crate::NAME;

pub fn open() -> NetworkSession {
    let data = glib::user_data_dir().join(NAME);
    let cache = glib::user_cache_dir().join(NAME);
    let session = NetworkSession::new(data.to_str(), cache.to_str());
    if let Some(cookies) = session.cookie_manager()
        && let Some(file) = data.join("cookies.sqlite").to_str()
    {
        cookies.set_persistent_storage(file, CookiePersistentStorage::Sqlite);
    }
    if let Some(manager) = session.website_data_manager() {
        manager.set_favicons_enabled(true);
    }
    session
}
