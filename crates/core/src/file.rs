use std::path::Path;

const UNNAMED: &str = "download";

pub fn free(suggested: &str, taken: impl Fn(&str) -> bool) -> String {
    let path = Path::new(suggested);
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(UNNAMED);
    if !taken(name) {
        return name.into();
    }
    let (stem, end) = match name.rfind('.') {
        Some(dot) if dot > 0 => name.split_at(dot),
        _ => (name, ""),
    };
    (1u32..)
        .map(|number| format!("{stem} ({number}){end}"))
        .find(|name| !taken(name))
        .unwrap_or_else(|| name.into())
}

#[cfg(test)]
mod tests {
    use super::free;

    #[test]
    fn untouched() {
        assert_eq!(free("nota.pdf", |_| false), "nota.pdf");
    }

    #[test]
    fn numbered() {
        let taken = ["nota.pdf", "nota (1).pdf", ".env", "LEIAME"];
        let next = |name| free(name, |name| taken.contains(&name));
        assert_eq!(next("nota.pdf"), "nota (2).pdf");
        assert_eq!(next(".env"), ".env (1)");
        assert_eq!(next("LEIAME"), "LEIAME (1)");
    }

    #[test]
    fn contained() {
        assert_eq!(free("../../.bashrc", |_| false), ".bashrc");
        assert_eq!(free("/etc/passwd", |_| false), "passwd");
        assert_eq!(free("..", |_| false), "download");
        assert_eq!(free("", |_| false), "download");
    }
}
