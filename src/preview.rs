//! Scripted captures of the application's synthetic fixtures.
use crate::PreviewConfig;
use plico_desktop::{CaptureSession, CapturedFrame, PreviewError, PreviewScenario};

pub fn render(
    scenario: PreviewScenario<PreviewConfig>,
    session: &mut CaptureSession,
) -> Result<CapturedFrame, PreviewError> {
    scenario.render_tree_in(session, |config| config.app())
}
