use plicowarden::{Warden, i18n::Language};

// Semantic selectors in the UI suites use English regardless of the host locale.
pub fn english_app() -> Warden {
    let mut app = Warden::default();
    app.appearance.language = Language::English;
    app
}
