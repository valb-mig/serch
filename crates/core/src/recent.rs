#[derive(Debug, Default)]
pub struct Recent(Vec<u64>);

impl Recent {
    pub fn touch(&mut self, id: u64) {
        self.drop(id);
        self.0.insert(0, id);
    }

    pub fn add(&mut self, id: u64) {
        if !self.0.contains(&id) {
            self.0.push(id);
        }
    }

    pub fn drop(&mut self, id: u64) {
        self.0.retain(|other| *other != id);
    }

    pub fn order(&self) -> &[u64] {
        &self.0
    }
}

pub fn turn(at: usize, by: isize, count: usize) -> usize {
    let (Ok(at), Ok(count)) = (isize::try_from(at), isize::try_from(count)) else {
        return at;
    };
    if count == 0 {
        return 0;
    }
    (at + by).rem_euclid(count).unsigned_abs()
}

#[cfg(test)]
mod tests {
    use super::{Recent, turn};

    #[test]
    fn last_used_first() {
        let mut recent = Recent::default();
        recent.touch(1);
        recent.touch(2);
        recent.touch(1);
        recent.add(3);
        recent.add(2);
        assert_eq!(recent.order(), [1, 2, 3]);
        recent.drop(1);
        assert_eq!(recent.order(), [2, 3]);
    }

    #[test]
    fn around() {
        assert_eq!(turn(0, 1, 3), 1);
        assert_eq!(turn(2, 1, 3), 0);
        assert_eq!(turn(0, -1, 3), 2);
        assert_eq!(turn(0, 1, 0), 0);
    }
}
