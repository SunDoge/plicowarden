//! A transient native window. The only outgoing operation is an item ID and field.
//! The host checks current session state before sending it to the ordinary SDK path.
use super::*;
use crate::desktop_source::{DesktopSource, NativeView};
use plico_desktop::{
    EffectPayload, EffectQueue, FrameSourceFactory, WakeCallback, WindowCommand, WindowOptions,
};
use plico_renderer::{UiEvent, platform::WindowCreateRequest};
use std::{cell::RefCell, rc::Rc};

type Choice = (String, &'static str);

struct Snapshot {
    items: Vec<Item>,
    folders: Vec<plicowarden_sdk::service::VaultFolder>,
    language: crate::i18n::Language,
    theme: plico::Theme,
    wake: WakeCallback,
}

#[derive(Default)]
struct State {
    snapshot: Option<Snapshot>,
    selection: Option<Choice>,
    child_wake: Option<WakeCallback>,
}

#[derive(Clone, Default)]
pub(crate) struct Bridge(Rc<RefCell<State>>);
impl Bridge {
    pub fn factory(&self) -> FrameSourceFactory {
        let link = self.clone();
        Rc::new(move |_, _| {
            if link.0.borrow().snapshot.is_none() {
                return Err("Quick Access is no longer available".into());
            }
            let view = Quick::new(link.clone());
            Ok(Box::new(DesktopSource(plico_tree::TreeSource::new(view))))
        })
    }

    pub fn open(&self, app: &Warden, wake: WakeCallback, effects: &mut EffectQueue) {
        let mut state = self.0.borrow_mut();
        if state.snapshot.is_some() || state.child_wake.is_some() {
            return;
        }
        state.snapshot = Some(Snapshot {
            items: app
                .session
                .items
                .iter()
                .filter(|i| i.kind == "login" && !i.deleted && !i.archived)
                .cloned()
                .collect(),
            folders: app.session.folders.clone(),
            language: app.appearance.language,
            theme: app.theme(),
            wake,
        });
        let options = WindowOptions::new()
            .title("Plicowarden · Quick Access")
            .initial_inner_size(540, 416)
            .centered(true)
            .resizable(false)
            .decorations(false)
            .corner_radius(14)
            .window_level(plico_desktop::WindowLevel::AlwaysOnTop);
        effects.push(EffectPayload::WindowCreate(WindowCreateRequest { options }));
    }

    pub fn dismiss(&self) {
        let mut state = self.0.borrow_mut();
        state.selection = None;
        if state.snapshot.take().is_some()
            && let Some(wake) = &state.child_wake
        {
            wake();
        }
    }
    pub fn selection(&self) -> Option<Choice> {
        self.0.borrow_mut().selection.take()
    }
}

struct Quick {
    link: Bridge,
    palette: PaletteState,
    effects: EffectQueue,
    closing: bool,
    focused: bool,
    field: Option<&'static str>,
    pending: Option<Option<Choice>>,
}

impl Quick {
    fn new(link: Bridge) -> Self {
        Self {
            link,
            palette: Default::default(),
            effects: Default::default(),
            closing: false,
            focused: false,
            field: None,
            pending: None,
        }
    }
    fn finish(&mut self, choice: Option<Choice>) {
        if self.closing {
            return;
        }
        self.closing = true;
        let mut state = self.link.0.borrow_mut();
        if let Some(snapshot) = state.snapshot.take() {
            state.selection = choice;
            (snapshot.wake)();
        }
        self.palette.query.clear();
        self.effects.push(EffectPayload::WindowControl {
            window_id: None,
            command: WindowCommand::Close,
        });
        if let Some(wake) = &state.child_wake {
            wake();
        }
    }

    #[component]
    fn panel(&mut self, ui: &mut Ui, data: &Snapshot) {
        let tr = ui.translator();
        let palette = &mut self.palette;
        let mut style = vault_style::dialog_style(ui);
        style.list_height = 282;
        let props = Props {
            items: &data.items,
            commands: &[],
            folders: &data.folders,
            show_item_id: false,
        };
        let results = Results::filter(ui, &palette.query, props, style);
        palette.index = palette.index.min(results.entries.len().saturating_sub(1));
        column()
            .size_full()
            .background(Color::Panel)
            .border(1., EDGE)
            .radius(14.)
            .padding(14.)
            .gap(8.)
            .show(ui, |ui| {
                let mut input = palette.search(ui, &results, true);
                if input.cancel {
                    self.pending = Some(None);
                    return;
                }
                column().height(0.).grow(1.).width_full().show(ui, |ui| {
                    if let Some(index) = results.show(ui, palette.index, input.scroll_to) {
                        palette.index = index;
                        input.activate = true;
                    }
                });
                hairline_divider(ui);
                let selected = results
                    .entries
                    .get(palette.index)
                    .and_then(|entry| match entry {
                        PaletteEntry::Item(index) => Some(&data.items[*index]),
                        _ => None,
                    });
                let mut action = input
                    .activate
                    .then_some(self.field.take().unwrap_or("password"));
                row().gap(6.).align(Align::Center).show(ui, |ui| {
                    for (field, label, key) in [
                        ("password", "Password", "↵"),
                        ("username", "Username", "⇧↵"),
                        (
                            "totp",
                            "TOTP",
                            if cfg!(target_os = "macos") {
                                "⌘↵"
                            } else {
                                "Ctrl ↵"
                            },
                        ),
                    ] {
                        let disabled =
                            selected.is_none_or(|item| field == "totp" && !item.has_totp);
                        ui.keyed(field, |ui| {
                            let caption = format!("{}  {key}", tr(label));
                            if shadcn::button(&caption)
                                .ghost()
                                .disabled(disabled)
                                .show(ui)
                                .clicked()
                            {
                                action = Some(field);
                            }
                        });
                    }
                });
                if let (Some(item), Some(field)) = (selected, action)
                    && (field != "totp" || item.has_totp)
                {
                    self.pending = Some(Some((item.id.clone(), field)));
                }
            });
    }
}

impl NativeView for Quick {
    fn observe(&mut self, event: &mut UiEvent) -> bool {
        match event {
            UiEvent::Focus(true) => self.focused = true,
            UiEvent::Focus(false) if self.focused => self.finish(None),
            UiEvent::Key(k) if k.phase == plico::KeyPhase::Down && !k.synthetic => {
                match k.key.as_str() {
                    "Escape" => self.finish(None),
                    "Enter" if !k.repeat => {
                        // Let the plain Enter submission path respect the focused input and IME.
                        if k.modifiers == plico::Modifiers::PRIMARY
                            || k.modifiers == plico::Modifiers::SHIFT
                        {
                            self.field = Some(if k.modifiers == plico::Modifiers::PRIMARY {
                                "totp"
                            } else {
                                "username"
                            });
                            k.modifiers = plico::Modifiers::empty();
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        self.closing
    }
}

impl TreeView for Quick {
    fn set_wake_callback(&mut self, wake: WakeCallback) {
        self.link.0.borrow_mut().child_wake = Some(wake);
    }
    fn theme(&self) -> plico::Theme {
        self.link
            .0
            .borrow()
            .snapshot
            .as_ref()
            .map(|s| s.theme)
            .unwrap_or_default()
    }
    fn show(&mut self, ui: &mut Ui) {
        let link = self.link.clone();
        let state = link.0.borrow();
        if let Some(data) = &state.snapshot {
            data.language.provide(ui, |ui| {
                ui.provide(vault_layout::layout().style, |ui| self.panel(ui, data))
            });
        }
    }
    fn commit_declaration(&mut self) -> bool {
        if let Some(choice) = self.pending.take() {
            self.finish(choice);
            return true;
        }
        false
    }
    fn discard_declaration(&mut self) {
        self.pending = None;
    }
    fn poll_updates(&mut self) -> bool {
        if !self.closing && self.link.0.borrow().snapshot.is_none() {
            self.finish(None);
            return true;
        }
        false
    }
    fn take_effect(&mut self) -> Option<plico_renderer::EffectRequest> {
        self.effects.pop()
    }
}
impl Drop for Quick {
    fn drop(&mut self) {
        let mut state = self.link.0.borrow_mut();
        state.snapshot = None;
        state.child_wake = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> (Bridge, plico_tree::TreeTester<Quick>) {
        let bridge = Bridge::default();
        let mut effects = EffectQueue::default();
        bridge.open(&Warden::default(), std::sync::Arc::new(|| {}), &mut effects);
        assert!(matches!(
            effects.pop().unwrap().payload,
            EffectPayload::WindowCreate(_)
        ));
        let ui = plico_tree::TreeTester::with_viewport(Quick::new(bridge.clone()), (540., 416.));
        (bridge, ui)
    }
    #[test]
    fn quick_copy_targets_the_filtered_login() {
        for (mods, field) in [
            (plico::Modifiers::empty(), "password"),
            (plico::Modifiers::SHIFT, "username"),
            (plico::Modifiers::PRIMARY, "totp"),
        ] {
            let (bridge, mut ui) = setup();
            ui.type_text("github");
            let mut event = UiEvent::key_down("Enter", mods);
            ui.view_mut().observe(&mut event);
            ui.dispatch_event(event);
            ui.view_mut().commit_declaration();
            assert_eq!(bridge.selection(), Some(("github".into(), field)));
            assert!(bridge.selection().is_none());
        }
    }

    #[test]
    fn revoked_results_cannot_copy() {
        let (bridge, mut ui) = setup();
        ui.type_text("github");
        bridge.dismiss();
        ui.view_mut().poll_updates();
        ui.press_key("Enter");
        ui.view_mut().commit_declaration();
        assert!(bridge.selection().is_none());
    }
}
