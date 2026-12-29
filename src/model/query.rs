use super::{Item, VaultFolder};

pub(crate) struct VaultQuery {
    pub text: String,
    filters: Vec<(String, String)>,
}

impl VaultQuery {
    pub fn parse(input: &str) -> Self {
        let mut terms = vec![];
        let mut filters = vec![];
        for word in input.split_whitespace() {
            let lower = word.to_lowercase();
            if let Some((key, value)) = lower.split_once(':')
                && !value.is_empty()
                && matches!(
                    (key, value),
                    ("has", "totp" | "passkey")
                        | ("is", "favorite" | "shared" | "personal")
                        | ("type" | "folder" | "org" | "collection", _)
                )
            {
                filters.push((key.into(), value.into()));
            } else {
                terms.push(word);
            }
        }
        Self {
            text: terms.join(" "),
            filters,
        }
    }

    pub fn matches_summary(&self, item: &Item) -> bool {
        self.text
            .split_whitespace()
            .all(|word| item.matches_summary(&word.to_lowercase()))
    }

    pub fn matches_filters(&self, item: &Item, folders: &[VaultFolder]) -> bool {
        self.filters.iter().all(|(key, value)| {
            let contains = |name: &str| name.to_lowercase().contains(value);
            match (key.as_str(), value.as_str()) {
                ("has", "totp") => item.has_totp,
                ("has", "passkey") => item.has_passkey,
                ("is", "favorite") => item.favorite,
                ("is", "shared") => item.organization.is_some(),
                ("is", "personal") => item.organization.is_none(),
                ("type", _) => item.kind == *value,
                ("folder", _) => folders
                    .iter()
                    .any(|f| item.folder.as_ref() == Some(&f.id) && contains(&f.name)),
                ("org", _) => item
                    .organization
                    .as_ref()
                    .is_some_and(|o| contains(&o.name)),
                ("collection", _) => item
                    .organization
                    .as_ref()
                    .is_some_and(|o| o.collections.iter().any(|(_, name)| contains(name))),
                _ => false,
            }
        })
    }
}

impl Item {
    pub fn in_scope(&self, filter: &str) -> bool {
        if filter == "Personal vault" {
            return self.organization.is_none();
        }
        if let Some(id) = filter.strip_prefix("org:") {
            return self.organization.as_ref().is_some_and(|o| o.id == id);
        }
        if let Some(id) = filter.strip_prefix("collection:") {
            return self
                .organization
                .as_ref()
                .is_some_and(|o| o.collections.iter().any(|(key, _)| key == id));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filters_compose_and_leave_unrecognized_terms_for_fts() {
        let mut item = super::super::demo_items()
            .into_iter()
            .find(|i| i.id == "github")
            .unwrap();
        item.favorite = true;
        item.folder = Some("f1".into());
        let folders = [VaultFolder {
            id: "f1".into(),
            name: "Work/Tools".into(),
        }];
        let query = VaultQuery::parse("is:favorite github has:totp type:login folder:work");
        assert_eq!(query.text, "github");
        assert!(query.matches_filters(&item, &folders) && query.matches_summary(&item));
        assert!(!query.matches_filters(&item, &[]));
        assert_eq!(
            VaultQuery::parse("https://example.org is:unknown").text,
            "https://example.org is:unknown"
        );
        item.organization = Some(plicowarden_sdk::service::VaultScope {
            editable: true,
            id: "o1".into(),
            name: "Team".into(),
            collections: vec![("c1".into(), "Engineering".into())],
        });
        assert!(item.in_scope("collection:c1") && !item.in_scope("Personal vault"));
        assert!(
            VaultQuery::parse("org:team collection:eng is:shared").matches_filters(&item, &folders)
        );
    }
}
