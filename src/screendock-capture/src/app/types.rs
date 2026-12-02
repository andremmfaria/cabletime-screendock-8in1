//! Types of the application layer: the supervisor, the pipeline handles and their constants.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use crate::core::reconfig::{LiveSettings, PlanOptions, ReconfigAction, ReconfigPlan};
use crate::ports::command::Command;
use crate::ports::display::{DisplayProvider, VirtualMonitor};
use crate::utils::types::VirtualDisplayConfig;
use screendock_link::pipeline::PipelineState;
use screendock_link::ports::frame_source::CaptureArea;
use screendock_link::ports::frame_source::Rect;

/// Produces the settings the config file holds now, or the reason it cannot.
pub type ReloadFn = Box<dyn FnMut() -> Result<LiveSettings, String> + Send>;

/// What the supervisor drives: the running pipeline, seen as the steps it can execute.
pub trait PipelineHandle: Send {
    /// The steps this pipeline can execute while it runs.
    fn supported(&self) -> Vec<ReconfigAction>;

    /// Facts that change how the supervisor classifies a change.
    fn options(&self) -> PlanOptions;

    /// Executes a plan whose steps are all supported. The error text is shown to the client.
    fn apply(&mut self, plan: &ReconfigPlan, settings: &LiveSettings) -> Result<(), String>;

    /// Builds and checks the new pieces without changing anything visible. The default does
    /// nothing.
    fn prepare(&mut self, _plan: &ReconfigPlan, _settings: &LiveSettings) -> Result<(), String> {
        Ok(())
    }

    /// Checks that the pipeline works after a change was applied. The default accepts.
    fn verify(&mut self, _plan: &ReconfigPlan, _settings: &LiveSettings) -> Result<(), String> {
        Ok(())
    }

    /// Puts the previous settings back; `plan` is the change from the failed settings to
    /// them. The default applies it like any other plan.
    fn restore(&mut self, plan: &ReconfigPlan, settings: &LiveSettings) -> Result<(), String> {
        self.apply(plan, settings)
    }

    /// Read-only facts about the dock's panel for `status` and `get`. The default has none.
    fn display_fields(&self) -> BTreeMap<String, String> {
        BTreeMap::new()
    }

    /// Brings a pipeline in an unknown state back to `settings`, which are the last ones that
    /// worked. The default does nothing.
    fn resync(&mut self, _settings: &LiveSettings) -> Result<(), String> {
        Ok(())
    }

    /// The virtual monitor is at `rect` because something outside the daemon put it there.
    /// The pipeline records it so the monitor is not moved back and the change is not
    /// reported again. The default does nothing.
    fn observed(&mut self, _rect: Rect) {}
}

/// A pipeline that can only record the follow setting; every other step is unsupported.
#[derive(Debug, Clone, Copy, Default)]
pub struct NullPipeline;

/// The single owner of the live settings; see [`supervisor`](super::supervisor).
pub struct Supervisor {
    pub(super) live: LiveSettings,
    pub(super) reload: ReloadFn,
    pub(super) pipeline: Box<dyn PipelineHandle>,
    pub(super) extra: BTreeMap<String, String>,
    pub(super) changes_applied: u64,
    /// Why the daemon is degraded: a change failed and so did putting the old settings back.
    pub(super) degraded: Option<String>,
}

/// Longest the supervisor waits for a change that rebuilds the encoder or runs the dock cycle.
pub(super) const CYCLE_APPLY_TIMEOUT: Duration = Duration::from_secs(15);

/// The pipeline handle of a running daemon: bit rate and keyframe interval changes go through
/// [`PipelineState`] to the video loop.
#[derive(Debug, Clone)]
pub struct EncoderPipeline {
    pub(super) state: Arc<PipelineState>,
    /// Session losses and written messages when the last change was applied.
    pub(super) baseline: Option<(u64, u64)>,
    /// The capture area the monitor management chose; `None` keeps the one in the state.
    pub(super) area: Option<CaptureArea>,
}

/// Owns the virtual monitor of a running daemon: creates it, moves it, resizes it and removes
/// it as the live settings change, and says which area of the desktop to capture.
pub struct MonitorManager {
    pub(super) provider: Box<dyn DisplayProvider>,
    pub(super) base: VirtualDisplayConfig,
    pub(super) monitor: Option<Box<dyn VirtualMonitor>>,
    /// Where the monitor's watcher sends what it sees; `None` follows nothing.
    pub(super) events: Option<std::sync::mpsc::Sender<Command>>,
}

/// An [`EncoderPipeline`] that also manages the virtual monitor, so switching between mirror
/// and extend, moving and resizing the monitor go through the same transaction as every other
/// change.
pub struct MonitorPipeline {
    pub(super) inner: EncoderPipeline,
    pub(super) monitors: MonitorManager,
}

/// How long a changed pipeline is watched for a session loss.
pub(super) const VERIFY_WINDOW: Duration = Duration::from_secs(1);

/// Video messages that must be written after a change before it counts as working.
pub(super) const VERIFY_MESSAGES: u64 = 3;

/// Longest the supervisor waits for the video loop to apply a change.
pub(super) const APPLY_TIMEOUT: Duration = Duration::from_secs(3);
