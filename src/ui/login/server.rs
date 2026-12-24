use super::*;
#[rustfmt::skip]
#[component]
fn region_selector(ui: &mut Ui, selected: &mut usize, disabled: bool) {
    let tr = ui.translator();
    row().width_full().gap(2.).padding(4.).radius(RADIUS).background(Color::Control).show(ui, |ui| {
        for (index, label) in ["Self-hosted", "Bitwarden US", "Bitwarden EU"].iter().enumerate()
        {
            ui.keyed(index as u64, |ui| {
                let control = radix::form_button(tr(label)).grow(1.).padding_x(8.).radius(RADIUS)
                    .font_size(TextRole::Body.style().size);
                let control = if *selected == index {
                    control.background(Color::Panel).border(1., EDGE)
                } else {
                    control.ghost()
                };
                if control.disabled(disabled).show(ui).clicked() {
                    *selected = index;
                }
            });
        }
    });
}

fn compact_server_target(value: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        return "Choose a server".into();
    }
    plicowarden_sdk::server::validate_url(value)
        .unwrap_or_else(|_| value.trim_end_matches('/').to_owned())
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_owned()
}

#[rustfmt::skip]
#[component]
pub(super) fn login_server_identity(
    ui: &mut Ui,
    target: &str,
    description: &str,
    disabled: bool,
) -> bool {
    let tr = ui.translator();
    let mut change = false;
    row().width_full().align(Align::Center).gap(10.).show(ui, |ui| {
        glyph(ui, "globe", 18., MUTED);
        column().width(0.).grow(1.).min_width(0.).gap(2.).show(ui, |ui| {
            TextRole::Headline.text(target).color(INK).ellipsis(true).show(ui);
            TextRole::Subheadline.text(description).color(MUTED).ellipsis(true).show(ui);
        });
        if radix::form_button(tr("Change server")).font_size(TextRole::Subheadline.style().size).padding_x(8.)
            .disabled(disabled).show(ui).clicked()
        {
            change = true;
        }
    });
    change
}

pub(super) enum ServerAction {
    CopyError,
    Done,
}
impl LoginState {
    pub(crate) fn login_server_target(&self) -> String {
        match self.region.as_str() {
            "us" => "bitwarden.com".into(),
            "eu" => "bitwarden.eu".into(),
            _ => compact_server_target(if !self.server.trim().is_empty() {
                &self.server
            } else if !self.identity_url.trim().is_empty() {
                &self.identity_url
            } else {
                &self.api_url
            }),
        }
    }

    pub(super) fn login_server_description(&self) -> &'static str {
        match self.region.as_str() {
            "us" => "Bitwarden · United States",
            "eu" => "Bitwarden · Europe",
            _ if self.server.trim().is_empty() => "Self-hosted · custom endpoints",
            _ => "Self-hosted server",
        }
    }

    pub(super) fn sync_persisted_login_identity(&mut self, ui: &mut Ui, authenticated: bool) {
        // Login identity persists across launches (the host's persisted
        // state file): the remembered email, the chosen region and the
        // self-hosted server URL with its endpoint overrides. The secret
        // never persists - only what the user would retype anyway.
        if self.lock_screen || authenticated || self.password_step || self.adding_account {
            return;
        }
        let remembered_email = ui.persisted_state("login.email", String::new);
        if self.email.is_empty() {
            self.email = remembered_email.read().clone();
        }
        let region = ui.persisted_state("login.region", || "us".to_owned());
        if self.region == "us" {
            self.region = region.read().clone();
        }
        let server = ui.persisted_state("login.server", String::new);
        if self.server.is_empty() {
            self.server = server.read().clone();
        }
        let advanced_urls = ui.persisted_state("login.endpoints", || {
            (String::new(), String::new(), String::new())
        });
        if self.api_url.is_empty() && self.identity_url.is_empty() && self.icons_url.is_empty() {
            (self.api_url, self.identity_url, self.icons_url) = advanced_urls.read().clone();
        }
        // Persist only real changes. Writing the same value every frame
        // rebuilds the login view and drops an input selection (Ctrl+A)
        // between a focus and the following edit key.
        if self.persist_login_email {
            remembered_email.set(self.email.clone());
            self.persist_login_email = false;
        }
        if self.persist_login_settings {
            region.set(self.region.clone());
            server.set(self.server.clone());
            advanced_urls.set((
                self.api_url.clone(),
                self.identity_url.clone(),
                self.icons_url.clone(),
            ));
            self.persist_login_settings = false;
        }
    }

    #[rustfmt::skip]
    #[component]
    pub(super) fn server_config(&mut self, ui: &mut Ui, busy: bool) -> Option<ServerAction> {
        let tr = ui.translator();
        let mut action = None;
        surface().width_full().radius(14.).padding(20.).gap(12.).show(ui, |ui| {
            TextRole::Title1.emphasized().text(tr("Server")).show(ui);
            let mut region = match self.region.as_str() {
                "us" => 1,
                "eu" => 2,
                _ => 0,
            };
            region_selector(ui, &mut region, busy);
            let next_region = ["self-hosted", "us", "eu"][region.min(2)];
            if self.region != next_region {
                self.environment_error.clear();
            }
            self.region = next_region.into();
            if self.region == "self-hosted" {
                TextRole::Label.text(tr("Server URL")).show(ui);
                radix::form_field(text_input(tr("Server URL"), &mut self.server))
                    .placeholder("https://vault.example.com").width_full().disabled(busy).show(ui);
                checkbox(tr("Custom service endpoints"), &mut self.advanced).show(ui);
                if self.advanced {
                    for (label, value) in [
                        ("API URL", &mut self.api_url),
                        ("Identity URL", &mut self.identity_url),
                        ("Icons URL", &mut self.icons_url),
                    ] {
                        TextRole::Body.text(tr(label)).color(MUTED).show(ui);
                        radix::form_field(text_input(tr(label), value)).placeholder(tr("Optional override"))
                            .width_full().disabled(busy).show(ui);
                    }
                }
            }
            if copyable_error(ui, &self.environment_error) {
                action = Some(ServerAction::CopyError);
            }
            if radix::form_button(tr("Done")).primary().radius(RADIUS).icon(icons::get("check")).width_full()
                .show(ui).clicked()
            {
                action = Some(ServerAction::Done);
            }
        });
        action
    }
}
