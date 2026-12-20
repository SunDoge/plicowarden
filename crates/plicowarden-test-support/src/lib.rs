//! Headless test driver using the desktop renderer's semantic command protocol.

use plico::VirtualClock;
use plico_renderer::{
    EffectRequest, EventResponse, FrameSource, FrameSourceError, Scene, SemanticSnapshot,
    TextContext, UiEvent,
    testing::{Command, Error, dispatch},
};
use plico_tree::{
    NodeId, Tree, TreeSource, TreeView, Widget,
    widgets::{ButtonVariant, ButtonWidget, ScrollWidget, TextWidget},
};
use std::{sync::Arc, time::Duration};

pub struct Tester<V: TreeView> {
    source: TreeSource<V>,
    clock: VirtualClock,
    text: TextContext,
    scene: Scene,
    size: (u32, u32),
}

impl<V: TreeView> Tester<V> {
    pub fn new(view: V, width: u32, height: u32) -> Result<Self, Error> {
        if width == 0 || height == 0 {
            return Err(Error::Viewport);
        }
        let clock = VirtualClock::default();
        let mut source = TreeSource::with_clock(view, clock.clone());
        source.set_semantics_enabled(true);
        let mut tester = Self {
            source,
            clock,
            text: TextContext::new(),
            scene: Scene::new(),
            size: (width, height),
        };
        tester.frame()?;
        Ok(tester)
    }

    fn frame(&mut self) -> Result<(), Error> {
        self.source
            .render_frame(&mut self.scene, &mut self.text, self.size, 1.)
            .map(|_| ())
            .map_err(declaration_error)
    }

    pub fn view(&self) -> &V {
        self.source.view()
    }

    pub fn update_view(&mut self, update: impl FnOnce(&mut V)) -> Result<(), Error> {
        self.source.update(update);
        self.frame()
    }

    pub fn update_view_at_size(
        &mut self,
        size: (u32, u32),
        update: impl FnOnce(&mut V),
    ) -> Result<(), Error> {
        self.size = size;
        self.update_view(update)
    }

    pub fn ime_state(&self) -> Option<plico_renderer::ImeState> {
        self.source.ime_state()
    }

    pub fn snapshot(&self) -> Arc<SemanticSnapshot> {
        self.source
            .semantic_snapshot()
            .expect("settled frame has semantics")
    }

    pub fn execute(&mut self, command: Command) -> Result<Arc<SemanticSnapshot>, Error> {
        dispatch(&mut self.source, &mut self.text, &command)?;
        self.frame()?;
        Ok(self.snapshot())
    }

    pub fn dispatch_event(&mut self, event: UiEvent) -> Result<EventResponse, Error> {
        self.source
            .prepare_for_input(&mut self.text, &event)
            .map_err(declaration_error)?;
        let response = self.source.handle_event(event);
        self.frame()?;
        Ok(response)
    }

    pub fn advance(&mut self, duration: Duration) -> Result<Arc<SemanticSnapshot>, Error> {
        self.clock.advance(duration).map_err(|_| Error::Clock)?;
        self.frame()?;
        Ok(self.snapshot())
    }

    pub fn poll_async(&mut self) -> Result<bool, Error> {
        let changed = self.source.poll_async();
        if changed {
            self.frame()?;
        }
        Ok(changed)
    }

    pub fn take_effect(&mut self) -> Option<EffectRequest> {
        self.source.take_effect()
    }

    pub fn has_animation(&self) -> bool {
        self.source.has_anim()
    }

    pub fn animation_deadline(&self) -> Option<std::time::Instant> {
        self.source.animation_deadline()
    }

    pub fn shader_diagnostics(&self) -> impl Iterator<Item = &str> {
        self.source.tree.shader_diagnostics()
    }

    pub fn text_evidence(&self) -> String {
        let snapshot = self.snapshot();
        let mut evidence = self
            .nodes()
            .iter()
            .filter_map(MountedNode::text)
            .collect::<Vec<_>>();
        for node in &snapshot.nodes {
            evidence.extend(node.label.as_deref());
            evidence.extend(node.value.as_deref());
        }
        evidence.join("\n")
    }

    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    pub fn nodes(&self) -> Vec<MountedNode<'_>> {
        mounted_nodes(&self.source.tree)
    }
}

fn declaration_error(error: FrameSourceError) -> Error {
    Error::Declaration {
        message: error.to_string(),
    }
}

pub struct MountedNode<'a> {
    pub id: NodeId,
    pub rect: [f32; 4],
    pub widget: &'a dyn Widget,
}

impl<'a> MountedNode<'a> {
    pub fn text(&self) -> Option<&'a str> {
        let mounted = self.widget.as_any();
        if let Some(text) = mounted.downcast_ref::<TextWidget>() {
            return Some(&text.content);
        }
        if let Some(button) = mounted.downcast_ref::<ButtonWidget>()
            && button.variant != ButtonVariant::CustomBase
        {
            return Some(&button.label);
        }
        self.widget.ime_text()
    }

    pub fn text_style(&self) -> Option<&'a TextWidget> {
        self.widget.as_any().downcast_ref()
    }

    pub fn scroll(&self) -> Option<&'a ScrollWidget> {
        self.widget.as_any().downcast_ref()
    }
}

pub fn mounted_nodes(tree: &Tree) -> Vec<MountedNode<'_>> {
    let mut pending = vec![tree.root()];
    let mut mounted = Vec::new();
    while let Some(id) = pending.pop() {
        let start = pending.len();
        pending.extend(tree.mounted_children(id));
        pending[start..].reverse();
        if !tree.is_projection_scope(id)
            && let (Some(rect), Some(widget)) = (tree.rect_of(id), tree.mounted_widget(id))
        {
            mounted.push(MountedNode {
                id,
                rect: [
                    rect.x0 as f32,
                    rect.y0 as f32,
                    rect.x1 as f32,
                    rect.y1 as f32,
                ],
                widget,
            });
        }
    }
    mounted
}
