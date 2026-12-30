use std::time::Duration;

const PAUSE: Duration = Duration::from_secs(1);
const LOGIN: [&str; 10] = [
    "accounts",
    "appleid",
    "auth",
    "authorize",
    "login",
    "oauth",
    "oauth2",
    "saml",
    "signin",
    "sso",
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Popup {
    pub from: Option<String>,
    pub to: Option<String>,
    pub url: String,
    pub clicked: bool,
}

impl Popup {
    pub fn wanted(&self) -> bool {
        self.clicked || self.to.is_none() || self.from == self.to || login(&self.url)
    }
}

pub fn crowded(since: Option<Duration>) -> bool {
    since.is_some_and(|since| since < PAUSE)
}

fn login(url: &str) -> bool {
    let (place, query) = url.split_once('?').unwrap_or((url, ""));
    let named = place
        .split(['/', '.'])
        .any(|part| LOGIN.contains(&part.to_ascii_lowercase().as_str()));
    named || query.split('&').any(|part| part.starts_with("client_id="))
}

#[cfg(test)]
mod tests {
    use super::{Popup, crowded};
    use std::time::Duration;

    fn script(to: &str, url: &str) -> Popup {
        Popup {
            from: Some("filmes.com".into()),
            to: Some(to.into()),
            url: url.into(),
            clicked: false,
        }
    }

    #[test]
    fn advert() {
        let advert = script("premio.xyz", "https://premio.xyz/?zone=1");
        assert!(!advert.wanted());
        assert!(
            Popup {
                clicked: true,
                ..advert
            }
            .wanted()
        );
    }

    #[test]
    fn unknown_opener() {
        let popup = Popup {
            from: None,
            ..script("premio.xyz", "https://premio.xyz")
        };
        assert!(!popup.wanted());
    }

    #[test]
    fn same_site() {
        assert!(script("filmes.com", "https://player.filmes.com/1").wanted());
    }

    #[test]
    fn empty() {
        assert!(Popup::default().wanted());
    }

    #[test]
    fn sign_in() {
        for url in [
            "https://accounts.google.com/o/oauth2/v2/auth?client_id=1",
            "https://github.com/login/oauth/authorize?client_id=1",
            "https://app.firebaseapp.com/__/auth/handler?apiKey=1",
            "https://www.facebook.com/v19.0/dialog/oauth?app_id=1",
            "https://conta.exemplo.com/entrar?state=1&client_id=1",
        ] {
            assert!(script("outro.com", url).wanted(), "{url}");
        }
        for url in [
            "https://authentic-shop.xyz/a",
            "https://premio.xyz/?next=/login",
        ] {
            assert!(!script("premio.xyz", url).wanted(), "{url}");
        }
    }

    #[test]
    fn one_per_click() {
        assert!(!crowded(None));
        assert!(crowded(Some(Duration::from_millis(20))));
        assert!(!crowded(Some(Duration::from_secs(1))));
    }
}
