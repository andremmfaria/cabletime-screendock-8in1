//! Daemon runs against a simulated dock: MI_00 and MI_01 are Unix datagram socket pairs, and a
//! fake dock thread speaks the session protocol on the far end (see `fake_dock.rs`). No hardware
//! and no display are involved.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use screendock_link::adapters::encode::prerecorded::PrerecordedEncoder;
use screendock_link::core::session::SessionSettings;
use screendock_link::pipeline::dock::run;
use screendock_link::pipeline::{PipelineKnobs, PipelineParams, PipelineReport, PipelineState};
use screendock_link::ports::encode::EncoderSettings;
use screendock_link::ports::frame_source::{Frame, FrameError, FrameSource, PixelFormat};
use screendock_link::ports::transport::EdidStore;
use screendock_link::protocol::display::{DisplayGeometry, Orientation};
use screendock_link::utils::types::EdidSource;
use screendockd::testing::fake_dock::{FakeDock, FakeDockConfig};

struct Solid;

impl FrameSource for Solid {
    fn name(&self) -> &'static str {
        "solid"
    }
    fn next_frame(&mut self) -> Result<Frame, FrameError> {
        std::thread::sleep(Duration::from_millis(5));
        Frame::new(2, 2, PixelFormat::Bgrx8888, 8, vec![0; 16])
    }
}

fn geometry() -> DisplayGeometry {
    DisplayGeometry::new(1280, 720, Orientation::Landscape).unwrap()
}

fn encoder() -> PrerecordedEncoder {
    let settings = EncoderSettings {
        geometry: geometry(),
        fps: 25,
        keyframe_interval: 3,
        bitrate_kbps: 1000,
        preset: screendock_link::utils::config::X264Preset::Ultrafast,
        zerolatency: true,
        vbv_buffer_ms: 200,
    };
    let big = vec![0xAB; 9000];
    let mut key = vec![0, 0, 0, 1, 0x67, 1, 0, 0, 0, 1, 0x68, 2, 0, 0, 0, 1, 0x65];
    key.extend(&big);
    let mut inter = vec![0, 0, 0, 1, 0x41];
    inter.extend(&big);
    PrerecordedEncoder::new(vec![key, inter], settings).unwrap()
}

fn params(max_frames: Option<u64>) -> PipelineParams {
    let mut session = SessionSettings::new(geometry().size(), Duration::from_millis(50));
    session.machine_name = "TESTHOST".into();
    session.ready_timeout = Duration::from_millis(400);
    session.reply_timeout = Duration::from_millis(400);
    session.settle_delay = Duration::from_millis(100);
    session.retry_delay = Duration::from_millis(50);
    PipelineParams {
        geometry: geometry(),
        session,
        max_frames,
        max_consecutive_errors: 50,
        pipeline: PipelineState::new(
            PipelineKnobs {
                bitrate_kbps: 1000,
                vbv_buffer_ms: 200,
                keyframe_interval: 2,
                ..PipelineKnobs::for_geometry(geometry())
            },
            true,
        ),
    }
}

fn non_heartbeat(dock: &FakeDock) -> Vec<String> {
    dock.host_texts()
        .into_iter()
        .filter(|t| !t.contains("\"heartbeat\""))
        .collect()
}

#[test]
fn fresh_dock_handshake_precedes_video_and_header_layout_is_exact() {
    let (dock, mi00, mi01) = FakeDock::spawn_with_video(FakeDockConfig::fresh());
    let stop = AtomicBool::new(false);
    let report = run(
        mi00,
        mi01,
        &mut Solid,
        &mut encoder(),
        &params(Some(8)),
        &stop,
    )
    .unwrap();
    assert_eq!(report.frames_sent, 8);
    assert_eq!(report.handshakes, 1);

    // Passthrough 103 goes out twice: the reader answers the dock's EDID, the handshake
    // sends its own. Their position relative to the other messages is not fixed.
    let all = non_heartbeat(&dock);
    assert_eq!(all.len(), 6, "{all:?}");
    let texts: Vec<String> = all
        .into_iter()
        .filter(|t| !t.contains("data_passthrough"))
        .collect();
    assert_eq!(texts.len(), 4, "{texts:?}");
    assert!(texts[1].contains("\"app-launched\"") && texts[1].contains("\"id\":1,"));
    assert!(texts[3].contains("\"notify-projection-started\"") && texts[3].contains("\"id\":2,"));

    // Give the fake a moment to drain the socket, then check what reached MI_01.
    let deadline = Instant::now() + Duration::from_secs(2);
    while dock.video_stats().messages < 8 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    let video = dock.video_stats();
    assert_eq!(video.messages, 8);
    assert_eq!(
        video.reports_before_sink, 0,
        "video must not precede the sink"
    );
    assert_eq!(video.layout_violations, 0);
    assert_eq!(video.first_size, Some((1280, 720)));
    assert_eq!(dock.format_violations(), 0);
    assert!(dock.sink_started());
}

#[test]
fn dock_holding_a_session_gets_video_after_the_bounded_wait() {
    let (dock, mi00, mi01) = FakeDock::spawn_with_video(FakeDockConfig::holding_session());
    let stop = AtomicBool::new(false);
    let started = Instant::now();
    let report = run(
        mi00,
        mi01,
        &mut Solid,
        &mut encoder(),
        &params(Some(5)),
        &stop,
    )
    .unwrap();
    assert!(started.elapsed() >= Duration::from_millis(350));
    assert_eq!(report.frames_sent, 5);
    assert_eq!(
        non_heartbeat(&dock).len(),
        4,
        "full sequence without stopped"
    );
    assert!(report.dock_heartbeats_seen > 0);
    let deadline = Instant::now() + Duration::from_secs(2);
    while dock.video_stats().messages < 5 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(dock.video_stats().messages, 5);
    assert_eq!(dock.video_stats().reports_before_sink, 0);
}

#[test]
fn fully_silent_dock_gets_video_in_assumed_active() {
    // No ready announcement, no heartbeat echo and no replies.
    let mut config = FakeDockConfig::holding_session();
    config.heartbeat_interval = None;
    let (dock, mi00, mi01) = FakeDock::spawn_with_video(config);
    let stop = AtomicBool::new(false);
    let report = run(
        mi00,
        mi01,
        &mut Solid,
        &mut encoder(),
        &params(Some(5)),
        &stop,
    )
    .unwrap();
    assert_eq!(report.frames_sent, 5);
    assert_eq!(report.dock_heartbeats_seen, 0);
    let deadline = Instant::now() + Duration::from_secs(2);
    while dock.video_stats().messages < 5 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(dock.video_stats().messages, 5);

    // The silent path still sends app-launched, cursor, passthrough 103 and
    // projection-started, in that order, all before the first video report.
    let texts = non_heartbeat(&dock);
    assert_eq!(texts.len(), 4, "{texts:?}");
    assert!(texts[0].contains("\"app-launched\"") && texts[0].contains("\"id\":1,"));
    assert!(texts[1].contains("app_tx_mouse_icon_change"));
    assert!(texts[2].contains("common.data_passthrough") && texts[2].contains("\"id\":103"));
    assert!(texts[3].contains("\"notify-projection-started\"") && texts[3].contains("\"id\":2,"));
    assert!(!texts
        .iter()
        .any(|t| t.contains("notify-projection-stopped")));
    let beats_and_control = dock.video_stats().control_messages_before_video.unwrap();
    assert!(beats_and_control >= 4);
}

#[test]
fn lost_session_pauses_video_and_is_redone_without_restarting() {
    let (dock, mi00, mi01) = FakeDock::spawn_with_video(FakeDockConfig::fresh());
    let stop = AtomicBool::new(false);
    let params = params(None);
    let report: PipelineReport = std::thread::scope(|scope| {
        let worker =
            scope.spawn(|| run(mi00, mi01, &mut Solid, &mut encoder(), &params, &stop).unwrap());
        let wait = |what: &str, cond: &dyn Fn() -> bool| {
            let start = Instant::now();
            while !cond() {
                assert!(
                    start.elapsed() < Duration::from_secs(10),
                    "timed out: {what}"
                );
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        wait("first video", &|| dock.video_stats().messages >= 3);
        dock.drop_session();
        wait("second handshake", &|| {
            dock.host_texts()
                .iter()
                .filter(|t| t.contains("\"app-launched\""))
                .count()
                == 2
        });
        let before = dock.video_stats().messages;
        wait("video resumes", &|| {
            dock.video_stats().messages >= before + 3
        });
        stop.store(true, Ordering::Relaxed);
        worker.join().unwrap()
    });
    assert_eq!(report.handshakes, 2);
    assert_eq!(report.session_losses, 1);
    assert_eq!(dock.video_stats().layout_violations, 0);
    assert_eq!(dock.format_violations(), 0);
}

const DOCK_EDID: &[u8] = include_bytes!("../../../screendock-link/tests/fixtures/dock_edid.bin");

#[derive(Debug, Default)]
struct MemoryStore(Mutex<Option<Vec<u8>>>);

impl EdidStore for MemoryStore {
    fn load(&self) -> Option<Vec<u8>> {
        self.0.lock().unwrap().clone()
    }
    fn save(&self, bytes: &[u8]) -> std::io::Result<()> {
        *self.0.lock().unwrap() = Some(bytes.to_vec());
        Ok(())
    }
}

fn run_briefly(
    config: FakeDockConfig,
    store: Arc<MemoryStore>,
) -> std::collections::BTreeMap<String, String> {
    let (_dock, mi00, mi01) = FakeDock::spawn_with_video(config);
    let params = params(Some(4));
    params
        .pipeline
        .configure_display(Some(store), EdidSource::Dock, (1280, 720));
    let stop = AtomicBool::new(false);
    run(mi00, mi01, &mut Solid, &mut encoder(), &params, &stop).unwrap();
    params.pipeline.display_fields()
}

#[test]
fn the_dock_edid_is_reported_and_cached_after_a_cold_start() {
    let store = Arc::new(MemoryStore::default());
    let fields = run_briefly(
        FakeDockConfig::fresh().with_edid(DOCK_EDID.to_vec()),
        Arc::clone(&store),
    );
    assert_eq!(fields["edid-source"], "dock");
    assert_eq!(fields["edid-name"], "HDMI Extender");
    assert_eq!(fields["edid-native"], "1920x1080@60");
    assert_eq!(store.load().as_deref(), Some(DOCK_EDID));
}

#[test]
fn a_dock_that_sends_no_edid_falls_back_to_the_cache_then_the_config() {
    let cached = Arc::new(MemoryStore::default());
    cached.save(DOCK_EDID).unwrap();
    let fields = run_briefly(FakeDockConfig::holding_session(), cached);
    assert_eq!(fields["edid-source"], "cache");
    assert_eq!(fields["edid-name"], "HDMI Extender");

    let empty = Arc::new(MemoryStore::default());
    let fields = run_briefly(FakeDockConfig::holding_session(), Arc::clone(&empty));
    assert_eq!(fields["edid-source"], "config");
    assert_eq!(fields["edid-native"], "1280x720");
    assert_eq!(empty.load(), None);
}

#[test]
fn an_unusable_dock_edid_is_neither_reported_nor_cached() {
    let store = Arc::new(MemoryStore::default());
    let fields = run_briefly(FakeDockConfig::fresh(), Arc::clone(&store));
    assert_eq!(fields["edid-source"], "config");
    assert_eq!(store.load(), None);
}
