use crate::Result;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Visit {
    pub url: String,
    pub title: String,
}

pub trait History {
    fn record(&self, url: &str) -> Result<()>;
    fn entitle(&self, url: &str, title: &str) -> Result<()>;
    fn find(&self, text: &str, limit: u32) -> Result<Vec<Visit>>;
    fn forget(&self, url: &str) -> Result<()>;
}

pub fn kept(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}
