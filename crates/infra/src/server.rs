use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use serch_core::server::Server;

const LISTEN: &str = "0A";
const TABLES: [&str; 2] = ["/proc/net/tcp", "/proc/net/tcp6"];

pub fn running() -> Vec<Server> {
    let Ok(user) = fs::metadata("/proc/self").map(|own| own.uid()) else {
        return vec![];
    };
    let ports: HashMap<u64, u16> = TABLES
        .iter()
        .filter_map(|table| fs::read_to_string(table).ok())
        .flat_map(|table| listening(&table, user))
        .collect();
    let mut found: Vec<_> = fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.metadata().is_ok_and(|data| data.uid() == user))
        .flat_map(|entry| owned(&entry.path(), &ports))
        .collect();
    found.sort_by_key(|server| server.port);
    found.dedup_by_key(|server| server.port);
    found
}

fn listening(table: &str, user: u32) -> Vec<(u64, u16)> {
    table
        .lines()
        .skip(1)
        .filter_map(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            let own = fields.get(7)?.parse() == Ok(user);
            let (_, port) = fields.get(1)?.rsplit_once(':')?;
            let port = u16::from_str_radix(port, 16).ok()?;
            let inode = fields.get(9)?.parse().ok()?;
            (own && *fields.get(3)? == LISTEN).then_some((inode, port))
        })
        .collect()
}

fn owned(process: &Path, ports: &HashMap<u64, u16>) -> Vec<Server> {
    let Ok(files) = fs::read_dir(process.join("fd")) else {
        return vec![];
    };
    files
        .flatten()
        .filter_map(|file| {
            let target = fs::read_link(file.path()).ok()?;
            let inode = target
                .to_str()?
                .strip_prefix("socket:[")?
                .strip_suffix(']')?;
            let port = *ports.get(&inode.parse().ok()?)?;
            Some(Server {
                port,
                program: last(&process.join("exe"))?,
                folder: folder(process),
            })
        })
        .collect()
}

fn folder(process: &Path) -> Option<String> {
    let link = process.join("cwd");
    if std::env::home_dir() == fs::read_link(&link).ok() {
        return None;
    }
    last(&link)
}

fn last(link: &Path) -> Option<String> {
    let path = fs::read_link(link).ok()?;
    Some(path.file_name()?.to_str()?.into())
}

#[cfg(test)]
mod tests {
    use super::{listening, running};
    use std::net::TcpListener;

    const TABLE: &str = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   0: 0100007F:1435 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 111 1
   1: 0100007F:1F90 0100007F:1435 01 00000000:00000000 00:00000000 00000000  1000        0 222 1
   2: 00000000:0050 00000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 333 1
";

    #[test]
    fn own_listeners() {
        assert_eq!(listening(TABLE, 1000), [(111, 5173)]);
    }

    #[test]
    fn finds_itself() -> std::io::Result<()> {
        let socket = TcpListener::bind("127.0.0.1:0")?;
        let port = socket.local_addr()?.port();
        let found = running();
        assert!(found.iter().any(|server| server.port == port));
        Ok(())
    }
}
