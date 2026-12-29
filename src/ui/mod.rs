pub(crate) use crate::i18n::Messages;
mod accounts;
mod detail;
mod editor;
pub(crate) mod effects;
mod generator;
pub(crate) mod health;
mod item_action;
mod list;
mod login;
mod modals;
mod notifications;
mod overlays;
mod palette;
pub(crate) use palette::quick::Bridge;

pub(crate) mod sends;
pub(crate) mod settings;
mod sidebar;
mod toolbar;
mod totp;
mod vault_layout;
pub(crate) mod vault_style;
mod widgets;

pub(crate) use widgets::*;

use crate::model::{HostCommand, Page, Warden};
pub(crate) use list::VisibleItems;
use plico_tree::prelude::*;
use plicowarden_sdk::Request;

mod panes;

#[derive(Clone, Copy)]
struct VaultContentLayout {
    hide_list: bool,
    hide_detail: bool,
    single: bool,
    narrow: bool,
    viewport_width: f32,
    list_width: f32,
    compact: bool,
}

impl Warden {
    #[rustfmt::skip]
    #[component]
    pub fn show_ui(&mut self, ui: &mut Ui) {
        if !self.router.show(Page::Generator)
            && let Some(key) = self.session.generator.forward_key.take()
        {
            key.clear();
        }
        let design = vault_layout::layout();
        ui.provide(design.style, |ui| self.show_layout(ui, design));
    }

    #[rustfmt::skip]
    #[component]
    fn show_layout(&mut self, ui: &mut Ui, design: &crate::vault_schema::VaultLayout) {
        let visible = self.prepare_workspace(ui);
        column().position(plico::Position::Relative).size_full().background(Color::Surface).show(ui, |ui| {
            if self.router.show(Page::Login) {
                self.show_login_workspace(ui);
                return;
            }
            self.show_workspace(ui, design, &visible);
        });
    }
    fn prepare_workspace(&mut self, ui: &mut Ui) -> std::rc::Rc<VisibleItems> {
        self.apply_deferred_snapshot();
        if !self.router.show(Page::Send) {
            self.session.sends.close_editor();
        }
        self.update_local_search();
        let visible = self.visible_items(ui);
        self.session.bulk.selected.retain(|id| {
            visible
                .iter()
                .any(|row| &self.session.items[row.index].id == id)
        });
        if self.session.editor.is_none()
            && !self.busy
            && !visible.is_empty()
            && !visible
                .iter()
                .any(|row| self.session.items[row.index].id == self.session.selected)
        {
            self.select(&self.session.items[visible[0].index].id.clone());
        }
        if self.session.refresh_detail_on_return
            && self.router.show(Page::Vault)
            && !self.busy
            && self.session.editor.is_none()
            && !self.session.selected.is_empty()
        {
            self.request(Request::Details(self.session.selected.clone()));
        }
        visible
    }

    #[rustfmt::skip]
    #[component]
    fn show_login_workspace(&mut self, ui: &mut Ui) {
        self.show_account(ui);
        self.show_accounts_modal(ui);
        self.show_flight_recorder_modal(ui);
        if self.custom_titlebar {
            let bar = self.header_bar(ui);
            column().absolute(0., 0.).width_full().show(ui, |ui| {
                if let Some(command) = bar.show(ui, |ui| {
                    row().width_full().height((44. / self.zoom.factor()) as f32)
                        .show(ui, |ui| self.show_window_drag_region(ui, false));
                }) {
                    self.commands.push(HostCommand::Window(command));
                }
            });
        }
    }

    #[rustfmt::skip]
    #[component]
    fn show_workspace(
        &mut self,
        ui: &mut Ui,
        design: &crate::vault_schema::VaultLayout,
        visible: &VisibleItems,
    ) {
        use crate::vault_schema::PaneSet;
        let view = self.workspace(ui);
        let viewport_width = ui.viewport_width();
        let navigation_width = design.navigation.width(viewport_width);
        let list_width = design.list.width(viewport_width);
        let (single, narrow, compact) = (view.single, view.narrow, view.compact);
        let hide_list = matches!(view.panes, PaneSet::Utility | PaneSet::Detail);
        let hide_detail = view.panes == PaneSet::List;
        let layout = VaultContentLayout {
            hide_list,
            hide_detail,
            single,
            narrow,
            viewport_width,
            list_width,
            compact,
        };
        // The custom window controls keep OS point size, so at UI zoom
        // levels below 100% the header must grow in logical units to keep
        // the panes clear of them.
        let header_height = if self.custom_titlebar { 50_f32.max(36. / self.zoom.factor() as f32 + 6.) } else { 44. };
        let extent = if narrow {
            if self.session.compact_sidebar { viewport_width } else { 0. }
        } else {
            navigation_width
                * ui.animate_to_keyed("vault.sidebar.visibility", if self.sidebar { 1. } else { 0. },
                    Animation::tween(std::time::Duration::from_millis(250), Easing::EaseOut))
        };
        column().size_full().gap(0.).show(ui, |ui| {
            column().width_full().position(plico::Position::Relative).shrink(0.).background(vault_style::canvas(ui)).show(ui, |ui| {
                if extent > f32::EPSILON {
                    box_().absolute(0., 0.).width(extent).height_full().background(sidebar::surface(ui)).show(ui);
                }
                let bar = self.custom_titlebar.then(|| self.header_bar(ui));
                plico_ui::SurfaceRole::Toolbar.show(ui, |ui| {
                    let mut content = |ui: &mut Ui| {
                        self.show_vault_header(ui, header_height, !visible.is_empty(), &view)
                    };
                    if let Some(bar) = bar {
                        if let Some(command) = bar.show(ui, content) {
                            self.commands.push(HostCommand::Window(command));
                        }
                    } else {
                        content(ui);
                    }
                });
            });
            row().position(plico::Position::Relative).width_full().height(0.).grow(1.).show(ui, |ui| {
                // The backdrop and the three panes share the same body bounds.
                if extent > f32::EPSILON {
                    column().absolute(0., 0.).width(extent).height_full().clip(true).background(sidebar::surface(ui)).show(ui, |ui| {
                        let prefs = ui.display_preferences();
                        if !prefs.high_contrast && !prefs.reduce_transparency {
                            effects::sidebar_wash(ui, design.wash);
                        }
                    });
                }
                if narrow && self.session.compact_sidebar {
                    self.show_sidebar(ui, true, design);
                } else {
                    if !narrow && extent > f32::EPSILON {
                        column().key("vault-sidebar-slot").width(extent).height_full().shrink(0.)
                            .clip(true).show(ui, |ui| {
                                column().width(navigation_width).height_full().shrink(0.)
                                    .translate(extent - navigation_width, 0.)
                                    .show(ui, |ui| self.show_sidebar(ui, self.sidebar, design));
                            });
                    }
                    self.show_vault_content(ui, visible, layout);
                }
            });
        });

        self.show_overlays(ui, header_height, design);
    }

    #[rustfmt::skip]
    #[component]
    fn show_overlays(
        &mut self,
        ui: &mut Ui,
        header_height: f32,
        design: &crate::vault_schema::VaultLayout,
    ) {
        if !self.settings.open
            && self.session.editor.is_none()
            && self.session.sync_progress_open
            && !self.login.progress.steps.is_empty()
        {
            self.show_sync_progress_float(ui, header_height);
        }
        let toast = self.session.sends.take_copy_toast(ui);
        let tr = ui.translator();
        shadcn::toast_region(toast, tr("Close toast"), crate::icons::get("close")).show(ui);
        if let Some(action) = self.notifications.show(ui, header_height) {
            self.apply_notification(action);
        }
        if self.show_settings_modal(ui) {
            self.settings.open = false;
        }
        self.show_pin_setup(ui);
        self.show_biometric_confirmation(ui);
        self.show_item_confirmation(ui);
        if let Some(selection) = self.session.palette.show(
            ui,
            palette::Props {
                folders: &self.session.folders,
                commands: &design.commands,
                items: &self.session.items,
                show_item_id: self.session.show_item_id,
            },
        ) {
            self.apply_palette(selection, ui.viewport_width() < 640.);
        }
        self.show_accounts_modal(ui);
        self.show_transfer_modal(ui);
        self.show_move_dialog(ui);
        self.show_folder_manager(ui);
        self.show_confirm_modal(ui);
        self.show_bulk_confirmation(ui);
        self.show_ssh_approval(ui);
        self.show_auth_request(ui);
        self.show_browser_approval(ui);
    }
}
