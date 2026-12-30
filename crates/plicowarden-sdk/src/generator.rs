//! Local generation and explicit email forwarding requests. This client has no account, token or vault state.
use bitwarden_generators::{
    GeneratorClient, GeneratorClientsExt, PassphraseGeneratorRequest, PasswordGeneratorRequest,
    UsernameGeneratorRequest,
};
use futures_util::FutureExt;
use snafu::Snafu;
use std::sync::LazyLock;
use zeroize::Zeroizing;

static GENERATOR: LazyLock<GeneratorClient> =
    LazyLock::new(|| bitwarden_core::Client::new(None).generator());

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Password,
    Passphrase,
    Username,
}
#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("Choose at least one character set."))]
    Empty,
    #[snafu(display("Increase the password length or reduce the minimum counts."))]
    Length,
    #[snafu(display("Enter valid website password rules."))]
    Rules,
    #[snafu(display("Enter a separator of 1–8 characters."))]
    Separator,
    #[snafu(display("Could not generate a value."))]
    Generation,
    #[snafu(display("Enter a valid email address or catch-all domain and an optional tag."))]
    Alias,
}
#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub enum UsernameKind {
    #[default]
    Words,
    Plus,
    CatchAll,
    Forwarded,
}

#[derive(Clone, PartialEq)]
pub struct Options {
    pub lowercase: bool,
    pub uppercase: bool,
    pub numbers: bool,
    pub avoid_ambiguous: bool,
    pub min_number: f64,
    pub min_special: f64,
    pub use_rules: bool,
    pub rules: String,
    pub separator: String,
    pub capitalize: bool,
    pub include_number: bool,
    pub username_kind: UsernameKind,
    pub provider: Provider,
    pub address: String,
    pub tag: String,
    pub username_capitalize: bool,
    pub username_number: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            lowercase: true,
            uppercase: true,
            numbers: true,
            avoid_ambiguous: true,
            min_number: 1.,
            min_special: 1.,
            use_rules: false,
            rules: String::new(),
            separator: "-".into(),
            capitalize: false,
            include_number: false,
            username_kind: UsernameKind::Words,
            provider: Provider::SimpleLogin,
            address: String::new(),
            tag: String::new(),
            username_capitalize: false,
            username_number: true,
        }
    }
}
impl Options {
    pub fn password(&self, length: usize, symbols: bool) -> Result<Zeroizing<String>, Error> {
        let input = if self.use_rules {
            if self.rules.trim().is_empty() || self.rules.len() > 2048 {
                return Err(Error::Rules);
            }
            GENERATOR
                .password_rules(self.rules.clone())
                .map_err(|_| Error::Rules)?
        } else {
            PasswordGeneratorRequest {
                lowercase: self.lowercase,
                uppercase: self.uppercase,
                numbers: self.numbers,
                special: symbols,
                length: length.clamp(8, 128) as u8,
                avoid_ambiguous: self.avoid_ambiguous,
                min_lowercase: Some(1),
                min_uppercase: Some(1),
                min_number: Some(self.min_number as u8),
                min_special: Some(self.min_special as u8),
                ..Default::default()
            }
        };
        GENERATOR
            .password(input)
            .map(Zeroizing::new)
            .map_err(|e| match e {
                bitwarden_generators::PasswordError::NoCharacterSetEnabled => Error::Empty,
                bitwarden_generators::PasswordError::InvalidLength => Error::Length,
            })
    }
    pub fn passphrase(&self, count: usize) -> Result<Zeroizing<String>, Error> {
        if !(1..=8).contains(&self.separator.chars().count())
            || self.separator.chars().any(char::is_control)
        {
            return Err(Error::Separator);
        }
        GENERATOR
            .passphrase(PassphraseGeneratorRequest {
                num_words: count.clamp(3, 20) as u8,
                word_separator: self.separator.clone(),
                capitalize: self.capitalize,
                include_number: self.include_number,
            })
            .map(Zeroizing::new)
            .map_err(|_| Error::Generation)
    }
    pub fn username(&self) -> Result<Zeroizing<String>, Error> {
        if self.username_kind == UsernameKind::Forwarded {
            return Err(Error::Generation);
        }
        if self.username_kind != UsernameKind::Words {
            return self.alias();
        }
        // SDK Word completes synchronously. Never dispatch a forwarding service here.
        let word = |include_number| {
            GENERATOR
                .username(UsernameGeneratorRequest::Word {
                    capitalize: self.username_capitalize,
                    include_number,
                })
                .now_or_never()
                .and_then(Result::ok)
                .ok_or(Error::Generation)
        };
        let mut second = word(self.username_number)?;
        if self.username_number {
            second.insert(second.len() - 4, '-');
        }
        Ok(Zeroizing::new(format!("{}-{second}", word(false)?)))
    }
    fn alias(&self) -> Result<Zeroizing<String>, Error> {
        let address = self.address.trim();
        let tag = self.tag.trim();
        let valid = |s: &str| {
            !s.is_empty()
                && s.len() <= 64
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
                && !s.starts_with('.')
                && !s.ends_with('.')
                && !s.contains("..")
        };
        let domain = if self.username_kind == UsernameKind::Plus {
            let (user, domain) = address.split_once('@').ok_or(Error::Alias)?;
            if !valid(user) || user.len() + 1 + if tag.is_empty() { 8 } else { tag.len() } > 64 {
                return Err(Error::Alias);
            }
            domain
        } else {
            address
        };
        if !domain.contains('.')
            || domain.len() > 253
            || !domain.split('.').all(|part| {
                !part.is_empty()
                    && part.len() <= 63
                    && !part.starts_with('-')
                    && !part.ends_with('-')
                    && part.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
            })
            || (!tag.is_empty() && !valid(tag))
        {
            return Err(Error::Alias);
        }
        // The pinned SDK exposes UsernameGeneratorRequest but its nested AppendType is private.
        let suffix = if tag.is_empty() {
            serde_json::json!("random")
        } else {
            serde_json::json!({"websiteName": {"website": tag}})
        };
        let request = if self.username_kind == UsernameKind::Plus {
            serde_json::json!({"subaddress":{"type":suffix,"email":address}})
        } else {
            serde_json::json!({"catchall":{"type":suffix,"domain":domain}})
        };
        let request = serde_json::from_value(request).map_err(|_| Error::Generation)?;
        let result = GENERATOR
            .username(request)
            .now_or_never()
            .and_then(Result::ok)
            .ok_or(Error::Generation)?;
        if result.len() > 254 {
            return Err(Error::Alias);
        }
        Ok(Zeroizing::new(result))
    }
}
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Provider {
    SimpleLogin,
    Firefox,
    DuckDuckGo,
}

pub(crate) async fn forward(
    provider: Provider,
    token: Zeroizing<String>,
) -> Result<Zeroizing<String>, String> {
    use bitwarden_generators::ForwarderServiceType;
    let key = token.trim();
    if key.is_empty() || key.len() > 4096 || key.chars().any(char::is_control) {
        return Err("Enter a valid forwarding service API key.".into());
    }
    let service = match provider {
        Provider::SimpleLogin => ForwarderServiceType::SimpleLogin {
            api_key: key.into(),
            base_url: "https://app.simplelogin.io".into(),
        },
        Provider::Firefox => ForwarderServiceType::Firefox {
            api_token: key.into(),
        },
        Provider::DuckDuckGo => ForwarderServiceType::DuckDuckGo { token: key.into() },
    };
    let value = GENERATOR
        .username(UsernameGeneratorRequest::Forwarded {
            service,
            website: None,
        })
        .await
        .map_err(|_| "Could not create an alias. Check the provider and API key.".to_owned())?;
    if value.len() > 254
        || !value.contains('@')
        || value.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err("The provider returned an invalid alias.".into());
    }
    Ok(Zeroizing::new(value))
}

pub fn generate(length: usize, symbols: bool) -> Result<Zeroizing<String>, Error> {
    Options::default().password(length, symbols)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_aliases() {
        let mut options = Options {
            username_kind: UsernameKind::Plus,
            address: "me@example.org".into(),
            tag: "git".into(),
            ..Default::default()
        };
        assert_eq!(options.username().unwrap().as_str(), "me+git@example.org");
        options.username_kind = UsernameKind::CatchAll;
        assert!(options.username().is_err());
        options.address = "example.org".into();
        assert_eq!(options.username().unwrap().as_str(), "git@example.org");
        options.tag.clear();
        assert_eq!(options.username().unwrap().len(), 8 + "@example.org".len());
        options.address = "https://example.org".into();
        assert!(options.username().is_err());
    }

    #[test]
    fn sdk_options_and_rules_are_enforced() {
        let mut options = Options {
            lowercase: false,
            uppercase: false,
            min_number: 5.,
            min_special: 3.,
            ..Default::default()
        };
        let pw = options.password(16, true).unwrap();
        assert!(pw.bytes().all(|b| !b.is_ascii_alphabetic()));
        assert!(pw.bytes().filter(u8::is_ascii_digit).count() >= 5);
        assert!(pw.bytes().filter(u8::is_ascii_punctuation).count() >= 3);
        options.numbers = false;
        assert!(options.password(12, false).is_err());
        options.use_rules = true;
        assert!(options.password(12, false).is_err());
        options.rules = "minlength: 22; maxlength: 22; required: digit;".into();
        assert_eq!(options.password(8, false).unwrap().len(), 22);
    }
    #[test]
    fn sdk_phrases_use_long_dictionary_and_custom_separator() {
        let options = Options {
            separator: "/".into(),
            capitalize: true,
            include_number: true,
            ..Default::default()
        };
        for count in [3, 6, 20] {
            let phrase = options.passphrase(count).unwrap();
            assert_eq!(phrase.split('/').count(), count);
            assert!(phrase.bytes().any(|ch| ch.is_ascii_digit()));
            for word in phrase.split('/') {
                assert!(word.as_bytes()[0].is_ascii_uppercase());
                let original = word
                    .trim_end_matches(|c: char| c.is_ascii_digit())
                    .to_lowercase();
                assert!(bitwarden_crypto::EFF_LONG_WORD_LIST.contains(&original.as_str()));
            }
        }
    }
}
