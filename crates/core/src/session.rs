use crate::Result;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Saved {
    pub url: String,
    pub title: String,
    pub state: Vec<u8>,
    pub front: bool,
}

pub trait Session {
    fn save(&self, tabs: &[Saved]) -> Result<()>;
    fn load(&self) -> Result<Vec<Saved>>;
}
