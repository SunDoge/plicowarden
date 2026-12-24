use serde::{Deserialize, Serialize};
use std::{borrow::Cow, collections::HashMap, rc::Rc, sync::LazyLock};

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    #[default]
    System,
    English,
    Chinese,
}
impl Language {
    pub fn resolved(self) -> Self {
        static SYSTEM: std::sync::LazyLock<Language> = std::sync::LazyLock::new(|| {
            if sys_locale::get_locale().is_some_and(|tag| {
                tag.split(['-', '_'])
                    .next()
                    .is_some_and(|lang| lang.eq_ignore_ascii_case("zh"))
            }) {
                Language::Chinese
            } else {
                Language::English
            }
        });
        if self == Self::System { *SYSTEM } else { self }
    }
}

type Catalog = HashMap<String, String>;
type Translator = fn(&str) -> &str;
const BUNDLED: &str = include_str!("../assets/locales/zh-CN.json");

fn parse_catalog(source: &str) -> Result<Catalog, serde_json::Error> {
    let mut messages: Catalog = serde_json::from_str(source)?;
    messages.retain(|key, value| !value.trim().is_empty() && same_fields(key, value));
    Ok(messages)
}

// Translators may reorder fields. A typo or a missing field falls back to English.
fn same_fields(source: &str, translated: &str) -> bool {
    fn fields(mut text: &str) -> Option<Vec<&str>> {
        let mut names = Vec::new();
        while let Some((prefix, tail)) = text.split_once('{') {
            let (name, rest) = tail.split_once('}')?;
            if prefix.contains('}') || name.is_empty() || name.contains('{') {
                return None;
            }
            names.push(name);
            text = rest;
        }
        names.sort_unstable();
        (!text.contains('}')).then_some(names)
    }
    matches!((fields(source),fields(translated)), (Some(a), Some(b)) if a==b)
}

// Read translations once, never from a widget's paint or layout loop.
static CHINESE: LazyLock<Catalog> = LazyLock::new(|| {
    #[cfg(debug_assertions)]
    {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/locales/zh-CN.json");
        if let Ok(source) = std::fs::read_to_string(path) {
            match parse_catalog(&source) {
                Ok(messages) => return messages,
                Err(error) => {
                    tracing::warn!(%error, "Invalid development locale, using bundled messages")
                }
            }
        }
    }
    parse_catalog(BUNDLED).unwrap_or_else(|error| {
        tracing::warn!(%error, "Invalid bundled locale, using English");
        Catalog::new()
    })
});

fn translate(source: &str) -> &str {
    CHINESE.get(source).map(String::as_str).unwrap_or(source)
}

impl Language {
    pub(crate) fn translator(self) -> Translator {
        if self.resolved() == Self::Chinese {
            translate
        } else {
            |source| source
        }
    }

    pub(crate) fn provide<R>(
        self,
        ui: &mut plico_tree::Ui<'_>,
        body: impl FnOnce(&mut plico_tree::Ui<'_>) -> R,
    ) -> R {
        // Reuse the catalog handle across frames. The selected locale belongs to the view.
        thread_local! {
            static ZH: Rc<dyn plico::Localizer> = Rc::new(Language::Chinese);
            static EN: Rc<dyn plico::Localizer> = Rc::new(Language::English);
        }
        let language = self.resolved();
        let localizer = if language == Self::Chinese {
            ZH.with(Rc::clone)
        } else {
            EN.with(Rc::clone)
        };
        ui.provide(localizer, body)
    }
}

impl plico::Localizer for Language {
    fn locale(&self) -> &str {
        if self.resolved() == Self::Chinese {
            "zh-CN"
        } else {
            "en"
        }
    }

    fn text(&self, id: &str, fallback: &'static str) -> Cow<'_, str> {
        if self.resolved() == Self::Chinese
            && let Some(value) = CHINESE.get(id).or_else(|| CHINESE.get(fallback))
        {
            return Cow::Borrowed(value);
        }
        Cow::Borrowed(fallback)
    }

    fn month_year(&self, date: plico::CalendarDate) -> String {
        if self.resolved() == Self::Chinese {
            format!("{}年{}月", date.year(), date.month())
        } else {
            plico::english().month_year(date)
        }
    }

    fn weekday(&self, day: usize) -> Cow<'_, str> {
        if self.resolved() == Self::Chinese {
            ["日", "一", "二", "三", "四", "五", "六"][day % 7].into()
        } else {
            plico::english().weekday(day)
        }
    }
}

/// Replace named fields in one pass. A value is always data, even if it contains braces.
pub(crate) fn interpolate(mut template: &str, fields: &[(&str, &dyn std::fmt::Display)]) -> String {
    use std::fmt::Write;
    let mut output = String::with_capacity(template.len());
    while let Some((prefix, tail)) = template.split_once('{') {
        output.push_str(prefix);
        let Some((key, rest)) = tail.split_once('}') else {
            output.push('{');
            output.push_str(tail);
            return output;
        };
        if let Some((_, value)) = fields.iter().find(|(name, _)| *name == key) {
            write!(output, "{value}").expect("format into String");
        } else {
            output.push('{');
            output.push_str(key);
            output.push('}');
        }
        template = rest;
    }
    output.push_str(template);
    output
}

pub(crate) trait Messages {
    fn translator(&self) -> Translator;
}
impl Messages for plico_tree::Ui<'_> {
    fn translator(&self) -> Translator {
        if self.localizer().locale() == "zh-CN" {
            Language::Chinese
        } else {
            Language::English
        }
        .translator()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plico_tree::{TreeTester, prelude::*};

    #[test]
    fn catalog_accepts_runtime_edits_and_rejects_invalid_values() {
        let bundled = parse_catalog(BUNDLED).unwrap();
        assert_eq!(bundled["Appearance"], "外观");
        assert_eq!(bundled["Settings"], "设置");
        let custom = parse_catalog(r#"{"Settings":"偏好设置","Blank":"  "}"#).unwrap();
        assert_eq!(custom["Settings"], "偏好设置");
        assert!(!custom.contains_key("Blank"));
        assert!(parse_catalog(r#"{"Settings": 3}"#).is_err());
    }

    #[test]
    fn catalog_keeps_the_fields_of_every_application_message() {
        let raw: Catalog = serde_json::from_str(BUNDLED).unwrap();
        let catalog = parse_catalog(BUNDLED).unwrap();
        for source in raw.keys() {
            assert!(
                catalog.contains_key(source),
                "invalid translation for {source}"
            );
        }
        let partial = parse_catalog(r#"{"{a}":"{b}", "{n} items":"条目", "Save":"保存"}"#).unwrap();
        assert_eq!(partial.len(), 1);
        assert_eq!(partial["Save"], "保存");
    }

    #[test]
    fn translated_templates_reorder_fields_without_reinterpreting_values() {
        let template = "{second} then {first}";
        assert!(same_fields("{first} before {second}", template));
        let text = interpolate(template, &[("first", &42), ("second", &"literal {first}")]);
        assert_eq!(text, "literal {first} then 42");
    }

    struct Nested;
    impl TreeView for Nested {
        fn show(&mut self, ui: &mut Ui) {
            Language::Chinese.provide(ui, |ui| {
                let tr = ui.translator();
                assert_eq!(tr("Settings"), "设置");
                assert_eq!(tr("Missing fallback"), "Missing fallback");
                assert_eq!(crate::ui::relative_time(ui, 3600, 0), "1 小时前");
                assert_eq!(crate::ui::minutes_label(ui, 1), "1 分钟");
                assert_eq!(ui.tr("settings.title", "Settings"), "设置");
                Language::English.provide(ui, |ui| {
                    let tr = ui.translator();
                    assert_eq!(tr("Settings"), "Settings");
                    assert_eq!(crate::ui::relative_time(ui, 3600, 0), "1 hr");
                    assert_eq!(crate::ui::minutes_label(ui, 1), "1 minute");
                    assert_eq!(ui.tr("settings.title", "Settings"), "Settings");
                });
                let tr = ui.translator();
                assert_eq!(tr("Settings"), "设置");
                button(tr("Settings")).show(ui);
            });
        }
    }

    #[test]
    fn nested_locales_restore_the_parent_and_allow_mutable_ui_calls() {
        let mut t = TreeTester::new(Nested);
        t.click("设置");
    }
}
