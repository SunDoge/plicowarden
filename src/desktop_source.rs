//! Keep vault activity tied to native input while TreeSource drives the UI.
use crate::host::Host;
use plico_renderer::{
    EffectCompletion, EffectRequest, EventResponse, FrameSource, FrameSourceError, ImeEvent,
    ImeState, KeyPhase, MultiClickSettings, Point, PointerButton, PointerPhase, Scene,
    SemanticAction, SemanticSnapshot, TextContext, UiEvent, WakeCallback, source::GpuContext,
};
use plico_tree::TreeSource;
use std::{ops::Range, sync::Arc, time::Instant};

pub struct DesktopSource<V: plico_tree::TreeView = Host>(pub(crate) TreeSource<V>);

impl DesktopSource {
    pub fn new(host: Host) -> Self {
        Self(TreeSource::with_clock(host, plico::SystemClock::default()))
    }
}

macro_rules! forward_to_tree {
    ($(fn $name:ident($receiver:ident: $self_ty:ty $(, $arg:ident: $ty:ty)*) $(-> $ret:ty)?;)*) => {
        $(
            fn $name($receiver: $self_ty $(, $arg: $ty)*) $(-> $ret)? {
                $receiver.0.$name($($arg),*)
            }
        )*
    };
}

pub(crate) trait NativeView: plico_tree::TreeView {
    fn activity(&self) {}
    fn observe(&mut self, event: &mut UiEvent) -> bool;
}
impl NativeView for Host {
    fn activity(&self) {
        self.note_activity();
    }
    fn observe(&mut self, event: &mut UiEvent) -> bool {
        let mut changed = false;
        if let UiEvent::WindowMetrics(metrics) = event
            && let Some(scheme) = metrics.color_scheme
        {
            let app = &mut self.app;
            let dark = scheme == plico_renderer::ColorScheme::Dark;
            changed = app.system_dark != dark
                && app.appearance.theme == crate::appearance::ThemeMode::System;
            app.system_dark = dark;
        }
        if let UiEvent::Focus(active) = event {
            let app = &mut self.app;
            changed = app.custom_titlebar && app.window_active != *active;
            app.window_active = *active;
        }
        changed
    }
}

impl<V: NativeView> FrameSource for DesktopSource<V> {
    fn handle_event(&mut self, mut event: UiEvent) -> EventResponse {
        if is_activity(&event) {
            self.0.view.activity();
        }
        let changed = self.0.view.observe(&mut event);
        let mut response = self.0.handle_event(event);
        if changed {
            self.0.request_rebuild();
            response.request_redraw = true;
        }
        response
    }

    fn handle_semantic_action(&mut self, action: SemanticAction) -> bool {
        let handled = self.0.handle_semantic_action(action);
        if handled {
            self.0.view.activity();
        }
        handled
    }

    forward_to_tree! {
        fn set_multi_click_settings(self: &mut Self, settings: MultiClickSettings);
        fn set_gpu_context(self: &mut Self, context: Option<GpuContext>);
        fn prepare_for_event(self: &mut Self, text: &mut TextContext) -> Result<(), FrameSourceError>;
        fn prepare_for_input(self: &mut Self, text: &mut TextContext, event: &UiEvent) -> Result<(), FrameSourceError>;
        fn prepare_layout(self: &mut Self, text: &mut TextContext, width: u32, height: u32) -> Result<(), FrameSourceError>;
        fn paint_scene(self: &mut Self, scene: &mut Scene, text: &mut TextContext, size: (u32, u32), scale: f64);
        fn render_frame(self: &mut Self, scene: &mut Scene, text: &mut TextContext, size: (u32, u32), scale: f64) -> Result<(usize, f64, f64), FrameSourceError>;
        fn render_logical_frame(self: &mut Self, scene: &mut Scene, text: &mut TextContext, size: (f32, f32), scale: f64) -> Result<(usize, f64, f64), FrameSourceError>;
        fn set_semantics_enabled(self: &mut Self, enabled: bool);
        fn take_accessibility_announcements(self: &mut Self) -> Vec<String>;
        fn semantic_snapshot(self: &Self) -> Option<Arc<SemanticSnapshot>>;
        fn pointer_target(self: &Self, position: Point, button: PointerButton) -> Option<(u64, Option<u64>)>;
        fn pointer_cursor(self: &Self) -> plico::CursorStyle;
        fn has_primary_pointer_capture(self: &Self) -> bool;
        fn ime_state(self: &Self) -> Option<ImeState>;
        fn ime_query_text(self: &Self, range: Range<usize>) -> Option<plico::ImeRangeResult<String>>;
        fn ime_query_bounds(self: &Self, range: Range<usize>) -> Option<plico::ImeRangeResult<[f64; 4]>>;
        fn ime_character_index_for_point(self: &Self, point: Point) -> Option<usize>;
        fn base_color(self: &Self) -> peniko::Color;
        fn has_anim(self: &Self) -> bool;
        fn animation_deadline(self: &Self) -> Option<Instant>;
        fn set_wake_callback(self: &mut Self, wake: WakeCallback);
        fn persisted_snapshot(self: &mut Self) -> Option<Vec<u8>>;
        fn restore_persisted(self: &mut Self, bytes: &[u8]);
        fn poll_async(self: &mut Self) -> bool;
        fn take_effect(self: &mut Self) -> Option<EffectRequest>;
        fn complete_effect(self: &mut Self, completion: EffectCompletion);
    }
}

fn is_activity(event: &UiEvent) -> bool {
    match event {
        UiEvent::Pointer(pointer) => {
            pointer.phase == PointerPhase::Down
                || (pointer.phase == PointerPhase::Move && pointer.buttons != 0)
        }
        UiEvent::Key(key) => key.phase == KeyPhase::Down && !key.synthetic,
        UiEvent::TextInput(text) | UiEvent::Paste(text) => !text.is_empty(),
        UiEvent::Ime(ImeEvent::Commit(text) | ImeEvent::Preedit { text, .. }) => !text.is_empty(),
        UiEvent::Ime(ImeEvent::DeleteSurrounding {
            before_bytes,
            after_bytes,
        }) => *before_bytes != 0 || *after_bytes != 0,
        UiEvent::NativeDrag(plico::NativeDragEvent::Drop { drop: Some(_), .. }) => true,
        UiEvent::Wheel(wheel) => wheel.delta_x != 0. || wheel.delta_y != 0.,
        UiEvent::Gesture(_) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Warden, appearance::ThemeMode};
    use plico_tree::TreeView;
    #[test]
    fn custom_window_controls_follow_activation_without_counting_it_as_activity() {
        let mut app = Warden::default();
        app.custom_titlebar = true;
        let mut source = DesktopSource::new(Host::new(app, false));
        for active in [false, true] {
            let event = UiEvent::Focus(active);
            assert!(!is_activity(&event));
            assert!(source.handle_event(event).request_redraw);
            assert_eq!(source.0.view.app.window_active, active);
        }
    }

    #[test]
    fn system_appearance_tracks_window_metrics_but_manual_mode_wins() {
        let mut source = DesktopSource::new(Host::new(Warden::default(), false));
        let mut metrics = plico_renderer::WindowMetrics {
            color_scheme: Some(plico_renderer::ColorScheme::Dark),
            ..Default::default()
        };
        assert!(
            source
                .handle_event(UiEvent::WindowMetrics(metrics))
                .request_redraw
        );
        assert!(source.0.view.theme().is_dark());
        source.0.view.app.appearance.theme = ThemeMode::Dark;
        metrics.color_scheme = Some(plico_renderer::ColorScheme::Light);
        source.handle_event(UiEvent::WindowMetrics(metrics));
        assert!(source.0.view.theme().is_dark());
        source.0.view.app.appearance.theme = ThemeMode::System;
        assert!(!source.0.view.theme().is_dark());
    }
}
