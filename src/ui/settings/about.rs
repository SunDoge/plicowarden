use super::*;

impl Warden {
    #[component]
    pub(super) fn about_product(&mut self, ui: &mut Ui) {
        let version = env!("CARGO_PKG_VERSION");
        row()
            .width_full()
            .align(Align::Center)
            .gap(12.)
            .show(ui, |ui| {
                column()
                    .size(44., 44.)
                    .shrink(0.)
                    .radius(12.)
                    .corner_smoothing(1.)
                    .background(Color::Literal(0x0f172a))
                    .border(1., Color::Literal(0x3b82f6))
                    .center()
                    .show(ui, |ui| {
                        glyph(ui, "shield", 22., Color::Literal(0x93c5fd));
                    });
                column()
                    .width(0.)
                    .grow(1.)
                    .min_width(0.)
                    .gap(3.)
                    .show(ui, |ui| {
                        row().align(Align::Center).gap(8.).show(ui, |ui| {
                            TextRole::Title3
                                .emphasized()
                                .text("Plicowarden")
                                .color(INK)
                                .show(ui);
                            row()
                                .padding_x(7.)
                                .padding_y(2.)
                                .radius(4.)
                                .background(Color::Selection)
                                .border(1., ui.theme().subtle_border(Color::Accent))
                                .show(ui, |ui| {
                                    TextRole::Subheadline
                                        .text(format!("v{version}"))
                                        .weight(600)
                                        .font_family("monospace")
                                        .color(Color::Accent)
                                        .show(ui);
                                });
                        });
                        TextRole::Callout
                            .text(env!("CARGO_PKG_DESCRIPTION"))
                            .color(MUTED)
                            .show(ui);
                    });
            });
    }

    #[component]
    pub(super) fn about_build(&mut self, ui: &mut Ui) {
        let repository = env!("CARGO_PKG_REPOSITORY");

        TextRole::Label.text(ui.msg("Build & runtime")).show(ui);
        let platform = format!("{} · {}", std::env::consts::OS, std::env::consts::ARCH);
        for (caption, value) in [
            ("Version", env!("CARGO_PKG_VERSION")),
            ("License", "GPL-3.0-only"),
            ("UI framework", "Plico (Apache-2.0)"),
            ("Platform", platform.as_str()),
            ("Repository", repository),
        ] {
            row()
                .key(caption)
                .width_full()
                .align(Align::Center)
                .gap(8.)
                .show(ui, |ui| {
                    let copy = caption == "Repository";
                    TextRole::Callout
                        .text(ui.msg(caption))
                        .color(MUTED)
                        .grow(if copy { 0. } else { 1. })
                        .show(ui);
                    TextRole::Callout
                        .text(value)
                        .grow(if copy { 1. } else { 0. })
                        .ellipsis(true)
                        .show(ui);
                    if copy && tool(ui, "copy", "Copy repository URL", self.busy) {
                        self.copy_text(zeroize::Zeroizing::new(repository.to_owned()));
                    }
                });
        }
    }
}
