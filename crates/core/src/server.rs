#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Server {
    pub port: u16,
    pub program: String,
    pub folder: Option<String>,
}

impl Server {
    pub fn url(&self) -> String {
        format!("http://localhost:{}", self.port)
    }

    pub fn name(&self) -> String {
        match &self.folder {
            Some(folder) => format!("{folder} ({})", self.program),
            None => self.program.clone(),
        }
    }
}
