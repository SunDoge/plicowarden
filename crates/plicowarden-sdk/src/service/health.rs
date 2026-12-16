//! On-demand vault checks. Only item IDs and issue classes leave the worker.
use super::{CipherRepromptType, CipherType, VaultService, locked, touch};
use chrono::{Datelike, Utc};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use zeroize::{Zeroize, Zeroizing};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Issue {
    Reused,
    Weak,
    Duplicate,
    Http,
    Expiring,
}

#[derive(Default)]
pub struct Report {
    pub checked: usize,
    pub skipped: usize,
    pub findings: HashMap<Issue, HashSet<String>>,
}

impl Report {
    pub fn flag(&mut self, issue: Issue, id: &str) {
        self.findings
            .entry(issue)
            .or_default()
            .insert(id.to_owned());
    }
}

struct Scan {
    report: Report,
    salt: Zeroizing<[u8; 32]>,
    passwords: HashMap<[u8; 32], String>,
    accounts: HashMap<(String, String), String>,
}

impl Scan {
    fn new() -> Self {
        Self {
            report: Report::default(),
            salt: Zeroizing::new(rand::random()),
            passwords: HashMap::new(),
            accounts: HashMap::new(),
        }
    }

    fn password(&mut self, id: &str, password: &str) {
        let fingerprint: [u8; 32] = Sha256::new()
            .chain_update(self.salt.as_slice())
            .chain_update(password.as_bytes())
            .finalize()
            .into();
        if let Some(previous) = self.passwords.insert(fingerprint, id.into()) {
            self.report.flag(Issue::Reused, &previous);
            self.report.flag(Issue::Reused, id);
        }
    }

    fn site(&mut self, id: &str, username: &str, uri: &str) {
        let Ok(url) = url::Url::parse(uri) else {
            return;
        };
        if url.scheme() == "http" {
            self.report.flag(Issue::Http, id);
        }
        if !matches!(url.scheme(), "http" | "https") || username.trim().is_empty() {
            return;
        }
        let Some(host) = url.host_str() else { return };
        let key = (
            format!("{}:{}", host, url.port().unwrap_or(0)),
            username.trim().to_owned(),
        );
        if let Some(previous) = self.accounts.insert(key, id.into())
            && previous != id
        {
            self.report.flag(Issue::Duplicate, &previous);
            self.report.flag(Issue::Duplicate, id);
        }
    }
}

fn expires_soon(year: &str, month: &str, now: chrono::NaiveDate) -> bool {
    let (Ok(year), Ok(month @ 1..=12)) = (year.parse::<i32>(), month.parse::<i32>()) else {
        return false;
    };
    (1000..=9999).contains(&year) && (year - now.year()) * 12 + month - now.month() as i32 <= 1
}

// Use a separate anonymous SDK client so an account token can never be
// attached to the range query. The endpoint is fixed outside of unit tests.
async fn exposure_count(
    login: bitwarden_vault::CipherLoginDetails,
    #[cfg(test)] base: Option<String>,
) -> Result<u32, String> {
    use bitwarden_vault::{CipherRiskOptions, ExposedPasswordResult, VaultClientExt};
    const UNAVAILABLE: &str = "Could not check Pwned Passwords. Try again later.";
    let client = bitwarden_core::Client::new(None);
    let risk = client.vault().cipher_risk();
    let options = CipherRiskOptions {
        password_map: None,
        check_exposed: true,
        #[cfg(test)]
        hibp_base_url: base,
        #[cfg(not(test))]
        hibp_base_url: None,
    };
    let mut reports = tokio::time::timeout(
        std::time::Duration::from_secs(12),
        risk.compute_risk(vec![login], options),
    )
    .await
    .map_err(|_| UNAVAILABLE)?
    .map_err(|_| UNAVAILABLE)?;
    match reports.pop().map(|r| r.exposed_result) {
        Some(ExposedPasswordResult::Found(count)) => Ok(count),
        _ => Err(UNAVAILABLE.into()),
    }
}
impl VaultService {
    pub(crate) async fn check_exposure(&self, id: &str) -> Result<u32, String> {
        let view = self.decrypt_one(id).await?;
        if !view.view_password || view.deleted_date.is_some() || view.archived_date.is_some() {
            return Err("This password cannot be checked.".into());
        }
        let login = bitwarden_vault::CipherLoginDetails {
            id: view.id.ok_or("Missing item ID.")?,
            username: None,
            password: view
                .login
                .and_then(|l| l.password)
                .filter(|p| !p.is_empty())
                .ok_or("This item has no password.")?,
        };
        exposure_count(
            login,
            #[cfg(test)]
            None,
        )
        .await
    }

    pub(crate) async fn vault_health(&self) -> Result<Report, String> {
        let session = self.session.as_ref().ok_or_else(locked)?;
        touch(session);
        let mut scan = Scan::new();
        let today = Utc::now().date_naive();
        let ciphers = {
            let capture = session.capture.0.read().await;
            scan.report.skipped = capture.parse_failures;
            capture
                .ciphers
                .iter()
                .filter(|c| {
                    matches!(c.r#type, CipherType::Login | CipherType::Card)
                        && c.deleted_date.is_none()
                        && c.archived_date.is_none()
                })
                .cloned()
                .collect::<Vec<_>>()
        };
        for cipher in ciphers {
            tokio::task::yield_now().await;
            if cipher.reprompt != CipherRepromptType::None
                || !cipher.view_password
                || cipher.id.is_none()
            {
                scan.report.skipped += 1;
                continue;
            }
            let id = cipher.id.unwrap().to_string();
            let Ok(mut view) = session.client.vault().ciphers().decrypt(cipher).await else {
                scan.report.skipped += 1;
                continue;
            };
            if let Some(login) = view.login.as_mut() {
                let user = login.username.as_deref().unwrap_or_default();
                for uri in login.uris.iter().flatten().filter_map(|u| u.uri.as_deref()) {
                    scan.site(&id, user, uri);
                }
                login.totp.zeroize();
                if let Some(password) = login.password.take().filter(|p| !p.is_empty()) {
                    scan.password(&id, &password);
                    if session.client.0.auth().password_strength(
                        password,
                        session.email.clone(),
                        vec![user.to_owned(), view.name.clone()],
                    ) < 3
                    {
                        scan.report.flag(Issue::Weak, &id);
                    }
                }
            } else if let Some(card) = view.card.as_mut() {
                card.number.zeroize();
                card.code.zeroize();
                if let (Some(year), Some(month)) = (&card.exp_year, &card.exp_month)
                    && expires_soon(year, month, today)
                {
                    scan.report.flag(Issue::Expiring, &id);
                }
            } else {
                scan.report.skipped += 1;
                continue;
            }
            scan.report.checked += 1;
        }
        Ok(scan.report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn groups_distinct_items_and_preserves_exact_passwords() {
        let mut scan = Scan::new();
        for (id, pw) in [("a", "test"), ("b", "test"), ("c", "Test"), ("d", "test")] {
            scan.password(id, pw);
        }
        scan.site("a", "user", "https://EXAMPLE.com/a");
        scan.site("a", "user", "https://example.com/b");
        assert!(!scan.report.findings.contains_key(&Issue::Duplicate));
        scan.site("b", "user", "http://example.com/");
        scan.site("c", "other", "https://example.com/");
        scan.site("d", "user", "https://example.com:8080/");
        let issues = scan.report.findings;
        assert_eq!(
            issues[&Issue::Reused],
            HashSet::from(["a".into(), "b".into(), "d".into()])
        );
        assert_eq!(
            issues[&Issue::Duplicate],
            HashSet::from(["a".into(), "b".into()])
        );
        assert_eq!(issues[&Issue::Http], HashSet::from(["b".into()]));
    }
    #[tokio::test]
    async fn anonymous_check_uses_only_hash_prefix_and_reports_count() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut header = Vec::new();
            while !header.ends_with(b"\r\n\r\n") {
                header.push(stream.read_u8().await.unwrap());
            }
            let header = String::from_utf8(header).unwrap();
            assert!(header.starts_with("GET /range/5BAA6 "));
            assert!(!header.to_ascii_lowercase().contains("authorization:"));
            assert!(!header.contains("password"));
            let body = "1E4C9B93F3F0682250B6CF8331B7EE68FD8:42\r\n";
            stream
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
        });
        let login = bitwarden_vault::CipherLoginDetails {
            id: uuid::Uuid::new_v4().to_string().parse().unwrap(),
            username: None,
            password: "password".into(),
        };
        assert_eq!(exposure_count(login, Some(base)).await.unwrap(), 42);
        server.await.unwrap();
    }

    #[test]
    fn card_month_boundary_crosses_years() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        assert!(expires_soon("2025", "11", today));
        assert!(expires_soon("2027", "01", today));
        assert!(!expires_soon("2027", "02", today));
        assert!(!expires_soon("2025", "13", today));
    }
    #[tokio::test]
    async fn locked_worker_rejects_scan() {
        assert!(VaultService::default().vault_health().await.is_err());
    }
}
