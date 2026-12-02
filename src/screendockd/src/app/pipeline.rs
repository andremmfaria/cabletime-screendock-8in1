//! The pipeline handle of a running daemon: changes reach the video loop through the pipeline state.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub use super::types::EncoderPipeline;
use super::types::{APPLY_TIMEOUT, CYCLE_APPLY_TIMEOUT, VERIFY_MESSAGES, VERIFY_WINDOW};
use crate::app::supervisor::PipelineHandle;
use crate::core::reconfig::{ChangeClass, LiveSettings, PlanOptions, ReconfigAction, ReconfigPlan};
use screendock_link::pipeline::{probe_build, PipelineKnobs, PipelineState};
use screendock_link::ports::frame_source::CaptureArea;

impl From<&LiveSettings> for PipelineKnobs {
    /// The knobs a set of live settings asks for. The captured area is the whole source.
    fn from(settings: &LiveSettings) -> Self {
        Self {
            bitrate_kbps: settings.bitrate_kbps,
            vbv_buffer_ms: settings.vbv_buffer_ms,
            keyframe_interval: settings.keyframe_interval,
            geometry: settings.geometry,
            fps: settings.fps,
            preset: settings.preset,
            tune_zerolatency: settings.tune_zerolatency,
            area: CaptureArea::Whole,
        }
    }
}

impl EncoderPipeline {
    pub fn new(state: Arc<PipelineState>) -> Self {
        Self {
            state,
            baseline: None,
            area: None,
        }
    }

    /// Sets the capture area later changes carry, until another one is set.
    pub fn set_area(&mut self, area: CaptureArea) {
        self.area = Some(area);
    }

    /// Publishes `knobs`, waits for the video loop to apply them and, when that fails, puts
    /// the loop's previous knobs back.
    fn publish_and_wait(
        &self,
        knobs: PipelineKnobs,
        cycle: bool,
        timeout: Duration,
    ) -> Result<(), String> {
        let previous = self.state.knobs();
        let version = if cycle {
            self.state.publish_with_cycle(knobs)
        } else {
            self.state.publish(knobs)
        };
        if let Err(reason) = self.state.wait_applied(version, timeout) {
            // Put the old values back so the loop and the supervisor agree again.
            let back = self.state.publish(previous);
            let _ = self.state.wait_applied(back, timeout);
            return Err(reason);
        }
        Ok(())
    }

    fn knobs_of(&self, settings: &LiveSettings) -> PipelineKnobs {
        PipelineKnobs {
            area: self.area.unwrap_or_else(|| self.state.knobs().area),
            ..PipelineKnobs::from(settings)
        }
    }
}

impl PipelineHandle for EncoderPipeline {
    fn display_fields(&self) -> BTreeMap<String, String> {
        self.state.display_fields()
    }

    fn supported(&self) -> Vec<ReconfigAction> {
        let mut actions = vec![
            ReconfigAction::SetKeyframeInterval,
            ReconfigAction::SetFollow,
        ];
        if self.state.live_rate() {
            actions.push(ReconfigAction::SetRate);
        }
        if self.state.builder().is_some() {
            actions.extend([
                ReconfigAction::RebuildEncoder,
                ReconfigAction::RetargetCapture,
                ReconfigAction::RunDockCycle,
            ]);
        }
        actions
    }

    fn options(&self) -> PlanOptions {
        PlanOptions {
            live_rate: self.state.live_rate(),
        }
    }

    fn apply(&mut self, plan: &ReconfigPlan, settings: &LiveSettings) -> Result<(), String> {
        let touches_encoder = plan.actions().iter().any(|a| {
            matches!(
                a,
                ReconfigAction::SetRate
                    | ReconfigAction::SetKeyframeInterval
                    | ReconfigAction::RebuildEncoder
                    | ReconfigAction::RetargetCapture
                    | ReconfigAction::RunDockCycle
            )
        });
        if !touches_encoder {
            return Ok(());
        }
        if let Some(session) = self.state.session() {
            self.baseline = Some((session.losses(), self.state.written()));
        }
        let timeout = if plan.class() == ChangeClass::Live {
            APPLY_TIMEOUT
        } else {
            CYCLE_APPLY_TIMEOUT
        };
        self.publish_and_wait(self.knobs_of(settings), false, timeout)?;
        Ok(())
    }

    fn prepare(&mut self, plan: &ReconfigPlan, settings: &LiveSettings) -> Result<(), String> {
        let no_cycle = plan.actions().contains(&ReconfigAction::RunDockCycle)
            && self
                .state
                .session()
                .is_some_and(|session| !session.can_renegotiate());
        if no_cycle {
            return Err(
                "the session runs without a handshake, so the dock cycle is unavailable".into(),
            );
        }
        if !plan.actions().contains(&ReconfigAction::RebuildEncoder) {
            return Ok(());
        }
        let builder = self
            .state
            .builder()
            .ok_or("this pipeline cannot rebuild the encoder")?;
        let knobs = self.knobs_of(settings);
        probe_build(builder, &knobs).map(drop)
    }

    fn verify(&mut self, plan: &ReconfigPlan, _settings: &LiveSettings) -> Result<(), String> {
        let Some(session) = self.state.session() else {
            return Ok(());
        };
        if plan.class() == ChangeClass::Live {
            return Ok(());
        }
        let (losses, written) = self
            .baseline
            .take()
            .unwrap_or((session.losses(), self.state.written()));
        let deadline = Instant::now() + VERIFY_WINDOW;
        loop {
            if session.losses() > losses {
                return Err("the dock lost the session after the change".into());
            }
            if let Some(reason) = session.fatal() {
                return Err(format!("the session ended after the change: {reason}"));
            }
            if Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        if !session.is_armed() {
            return Err("the session is not armed after the change".into());
        }
        if self.state.written().saturating_sub(written) < VERIFY_MESSAGES {
            return Err("video did not flow after the change".into());
        }
        Ok(())
    }

    fn restore(&mut self, plan: &ReconfigPlan, settings: &LiveSettings) -> Result<(), String> {
        let cycle = plan.actions().contains(&ReconfigAction::RunDockCycle);
        self.publish_and_wait(self.knobs_of(settings), cycle, CYCLE_APPLY_TIMEOUT)
    }

    fn resync(&mut self, settings: &LiveSettings) -> Result<(), String> {
        self.publish_and_wait(self.knobs_of(settings), true, CYCLE_APPLY_TIMEOUT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::reconfig::plan_change;
    use crate::core::reconfig::SettingsPatch;
    use screendock_link::protocol::display::DisplayGeometry;

    fn knobs() -> PipelineKnobs {
        PipelineKnobs::for_geometry(
            DisplayGeometry::new(
                1280,
                720,
                screendock_link::protocol::display::Orientation::Landscape,
            )
            .unwrap(),
        )
    }

    fn shipped() -> LiveSettings {
        crate::core::reconfig::fixtures::shipped_settings()
    }

    /// A stand-in video loop: applies every published change, failing when told to.
    fn video_loop(
        state: Arc<PipelineState>,
        refuse_bitrate_below: u32,
    ) -> std::thread::JoinHandle<()> {
        std::thread::spawn(move || {
            let mut seen = 0;
            let deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < deadline {
                if let Some((version, knobs, _)) = state.pending(seen) {
                    seen = version;
                    let result = if knobs.bitrate_kbps < refuse_bitrate_below {
                        Err("encoder refused".to_string())
                    } else {
                        Ok(())
                    };
                    state.complete(version, result);
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        })
    }

    #[test]
    fn rate_support_decides_which_steps_the_pipeline_offers() {
        let live = EncoderPipeline::new(PipelineState::new(knobs(), true));
        assert!(live.supported().contains(&ReconfigAction::SetRate));
        assert!(live.options().live_rate);
        let fixed = EncoderPipeline::new(PipelineState::new(knobs(), false));
        assert!(!fixed.supported().contains(&ReconfigAction::SetRate));
        assert!(!fixed.options().live_rate);
    }

    #[test]
    fn encoder_refusal_is_reported_and_the_old_knobs_come_back() {
        let state = PipelineState::new(knobs(), true);
        let looper = video_loop(Arc::clone(&state), 1000);
        let mut pipeline = EncoderPipeline::new(Arc::clone(&state));
        let old = shipped();
        let new = SettingsPatch {
            bitrate_kbps: Some(500),
            ..SettingsPatch::default()
        }
        .apply_to(&old)
        .unwrap();
        let plan = plan_change(&old, &new);
        assert_eq!(pipeline.apply(&plan, &new), Err("encoder refused".into()));
        assert_eq!(state.knobs(), knobs());
        drop(looper);
    }

    #[test]
    fn follow_only_change_does_not_touch_the_loop() {
        let state = PipelineState::new(knobs(), true);
        let mut pipeline = EncoderPipeline::new(Arc::clone(&state));
        let old = shipped();
        let new = SettingsPatch {
            follow_system_changes: Some(false),
            ..SettingsPatch::default()
        }
        .apply_to(&old)
        .unwrap();
        assert_eq!(pipeline.apply(&plan_change(&old, &new), &new), Ok(()));
        assert!(state.pending(0).is_none());
    }
}
