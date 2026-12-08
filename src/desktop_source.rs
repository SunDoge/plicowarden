//! Keep vault activity tied to native input while TreeSource drives the UI.
use crate::host::Host;
use plico_renderer::{
    EffectCompletion, EffectRequest, EventResponse, FrameSource, FrameSourceError, ImeEvent,
    ImeState, KeyPhase, MultiClickSettings, Point, PointerButton, PointerPhase, Scene,
    SemanticAction, SemanticSnapshot, TextContext, UiEvent, WakeCallback, layout::PlacedNode,
    source::GpuContext,
};
use plico_tree::TreeSource;
use std::{ops::Range, sync::Arc, time::Instant};

pub struct DesktopSource(TreeSource<Host>);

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

impl FrameSource for DesktopSource {
    fn handle_event(&mut self, event: UiEvent) -> EventResponse {
        if is_activity(&event) {
            self.0.view.note_activity();
        }
        self.0.handle_event(event)
    }

    fn handle_semantic_action(&mut self, action: SemanticAction) -> bool {
        let handled = self.0.handle_semantic_action(action);
        if handled {
            self.0.view.note_activity();
        }
        handled
    }

    forward_to_tree! {
        fn set_multi_click_settings(self: &mut Self, settings: MultiClickSettings);
        fn set_gpu_context(self: &mut Self, context: Option<GpuContext>);
        fn prepare_for_event(self: &mut Self, text: &mut TextContext) -> Result<(), FrameSourceError>;
        fn prepare_for_input(self: &mut Self, text: &mut TextContext, event: &UiEvent) -> Result<(), FrameSourceError>;
        fn build_frame(self: &mut Self, text: &mut TextContext, width: u32, height: u32) -> Vec<PlacedNode>;
        fn try_build_frame(self: &mut Self, text: &mut TextContext, width: u32, height: u32) -> Result<Vec<PlacedNode>, FrameSourceError>;
        fn render_frame(self: &mut Self, scene: &mut Scene, text: &mut TextContext, size: (u32, u32), scale: f64) -> Result<(usize, f64, f64), FrameSourceError>;
        fn render_logical_frame(self: &mut Self, scene: &mut Scene, text: &mut TextContext, size: (f32, f32), scale: f64) -> Result<(usize, f64, f64), FrameSourceError>;
        fn set_semantics_enabled(self: &mut Self, enabled: bool);
        fn take_accessibility_announcements(self: &mut Self) -> Vec<String>;
        fn semantic_snapshot(self: &Self) -> Option<Arc<SemanticSnapshot>>;
        fn pointer_target(self: &Self, position: Point, button: PointerButton) -> Option<(u64, Option<u64>)>;
        fn pointer_cursor(self: &Self) -> plico::CursorStyle;
        fn has_primary_pointer_capture(self: &Self) -> bool;
        fn ime_state(self: &Self) -> Option<ImeState>;
        fn ime_text_for_range(self: &Self, range: Range<usize>) -> Option<String>;
        fn ime_bounds_for_range(self: &Self, range: Range<usize>) -> Option<[f64; 4]>;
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
