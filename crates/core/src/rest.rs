use std::time::Duration;

#[derive(Clone, Copy, Debug, Default)]
pub struct Activity {
    pub front: bool,
    pub loading: bool,
    pub sounding: bool,
    pub capturing: bool,
    pub linked: bool,
    pub inspected: bool,
    pub idle: Duration,
}

impl Activity {
    pub fn due(&self, limit: Duration) -> bool {
        let busy = self.front
            || self.loading
            || self.sounding
            || self.capturing
            || self.linked
            || self.inspected;
        !busy && self.idle >= limit
    }
}

#[cfg(test)]
mod tests {
    use super::Activity;
    use std::time::Duration;

    const LIMIT: Duration = Duration::from_secs(300);

    fn still() -> Activity {
        Activity {
            idle: LIMIT,
            ..Activity::default()
        }
    }

    #[test]
    fn idle() {
        assert!(still().due(LIMIT));
        assert!(!Activity::default().due(LIMIT));
    }

    #[test]
    fn busy() {
        let busy = [
            Activity {
                front: true,
                ..still()
            },
            Activity {
                loading: true,
                ..still()
            },
            Activity {
                sounding: true,
                ..still()
            },
            Activity {
                capturing: true,
                ..still()
            },
            Activity {
                linked: true,
                ..still()
            },
            Activity {
                inspected: true,
                ..still()
            },
        ];
        assert!(busy.iter().all(|tab| !tab.due(LIMIT)));
    }
}
