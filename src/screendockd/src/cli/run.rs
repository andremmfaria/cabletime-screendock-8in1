//! The `run` subcommand.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;

use anyhow::{Context, Result};
use signal_hook::consts::SIGHUP;
use signal_hook::iterator::Signals;

use crate::utils::config::Config;
use crate::utils::config::FallbackPolicy;
use screendock_capture::adapters::capture::source::CaptureSource;
use screendock_capture::adapters::capture::{create_backend, create_backend_at, WatchedSource};
use screendock_capture::adapters::display::SystemDisplayProvider;
use screendock_capture::app::monitor::{MonitorManager, MonitorPipeline};
use screendock_capture::app::pipeline::EncoderPipeline;
use screendock_capture::app::supervisor::{PipelineHandle, ReloadFn, Supervisor};
use screendock_capture::core::reconfig::LiveSettings;
use screendock_capture::ports::capture::CaptureError;
use screendock_capture::ports::command::Command;
use screendock_link::adapters::control::{socket_path, ControlServer};
use screendock_link::adapters::encode::create_encoder;
use screendock_link::adapters::transport::edid_cache::{
    default_path as edid_cache_path, FileEdidStore,
};
use screendock_link::adapters::transport::hidraw::HidrawHandle;
use screendock_link::pipeline::dock;
use screendock_link::pipeline::{
    EncoderBuilder, PipelineKnobs, PipelineParams, PipelineState, DEFAULT_MAX_CONSECUTIVE_ERRORS,
};
use screendock_link::ports::control::ControlCall;
use screendock_link::ports::encode::EncoderSettings;
use screendock_link::ports::frame_source::{CaptureArea, CaptureTarget};

use super::support::{
    device_ids, geometry, load_config, resolve_nodes, session_settings, shutdown_flag,
    warn_if_not_char_device,
};
use super::types::{RunArgs, Services, SIGHUP_POLL};

pub(super) fn run(args: RunArgs, config: &Config, config_path: Option<&PathBuf>) -> Result<()> {
    let geometry = geometry(config)?;
    let live = LiveSettings::try_from(config).context("invalid settings")?;
    let (mi00, mi01) = resolve_nodes(&device_ids(config)?, &args.nodes, true, true)?;
    let mi00 = mi00.expect("MI_00 was requested");
    let mi01 = mi01.expect("MI_01 was requested");
    warn_if_not_char_device(&mi00);
    warn_if_not_char_device(&mi01);
    let mi00_handle = HidrawHandle::open_mi00(&mi00).context("failed to open MI_00")?;
    let mi01_handle = HidrawHandle::open_mi01(&mi01).context("failed to open MI_01")?;
    let choice = args.backend.map_or(config.capture.backend, Into::into);
    let (commands, inbox) = mpsc::channel();
    let mut monitors = MonitorManager::new(
        Box::new(SystemDisplayProvider::new()),
        config.virtual_display.clone(),
    );
    monitors.set_events(commands.clone());
    let mut area = monitors.start(&live).map_err(|e| anyhow::anyhow!(e))?;
    // The monitor comes first: a Wayland capture of a monitor's stream attaches to the node
    // and never opens a portal session.
    let mut capture = match create_backend_at(&config.capture, &config.display, choice, area) {
        Ok(capture) => capture,
        Err(e)
            if matches!(area, CaptureArea::Stream { .. })
                && config.virtual_display.fallback == FallbackPolicy::Mirror =>
        {
            tracing::warn!(error = %e, "cannot attach to the monitor's stream; mirroring the desktop instead");
            monitors.release();
            area = CaptureArea::Whole;
            create_backend(&config.capture, &config.display, choice)
                .context("failed to start capture")?
        }
        Err(e) => return Err(e).context("failed to start capture"),
    };
    if area != CaptureArea::Whole {
        let target = CaptureTarget {
            area,
            fps: live.fps,
        };
        match capture.retarget(target) {
            Ok(()) => {}
            Err(CaptureError::Unsupported(what))
                if config.virtual_display.fallback == FallbackPolicy::Mirror =>
            {
                tracing::warn!(
                    capture = capture.name(),
                    what,
                    "capture cannot follow the virtual monitor; mirroring the desktop instead"
                );
                monitors.release();
                area = CaptureArea::Whole;
            }
            Err(e) => return Err(e).context("failed to point capture at the monitor"),
        }
    }
    let settings = EncoderSettings::from_parts(&config.encode, config.capture.fps, geometry);
    let mut encoder =
        create_encoder(&args.encoder.kind(), settings).context("failed to start encoder")?;
    let stop = shutdown_flag()?;
    let kind = args.encoder.kind();
    let pipeline = PipelineState::with_builder(
        PipelineKnobs {
            area,
            ..PipelineKnobs::from(&live)
        },
        encoder.supports_live_rate(),
        EncoderBuilder::new(move |settings| create_encoder(&kind, settings)),
    );
    pipeline.configure_display(
        edid_cache_path().map(|path| {
            Arc::new(FileEdidStore::new(path))
                as Arc<dyn screendock_link::ports::transport::EdidStore>
        }),
        config.virtual_display.edid,
        (geometry.width().0 as u16, geometry.height().0 as u16),
    );
    let services = Services::start(
        config,
        live,
        reload_source(config_path.cloned()),
        (commands.clone(), inbox),
        Box::new(MonitorPipeline::new(
            EncoderPipeline::new(std::sync::Arc::clone(&pipeline)),
            monitors,
        )),
    )?;
    tracing::info!(
        capture = capture.name(),
        encoder = encoder.name(),
        width = geometry.width().0,
        height = geometry.height().0,
        "starting daemon"
    );
    let params = PipelineParams {
        geometry,
        session: session_settings(config, geometry.size(), &args.handshake),
        max_frames: args.max_frames,
        max_consecutive_errors: DEFAULT_MAX_CONSECUTIVE_ERRORS,
        pipeline,
    };
    let mut source = WatchedSource::new(CaptureSource::new(capture), area, Some(commands.clone()));
    let result = dock::run(
        mi00_handle,
        mi01_handle,
        &mut source,
        encoder.as_mut(),
        &params,
        &stop,
    );
    services.stop();
    let report = result.context("daemon failed")?;
    println!("{report:?}");
    Ok(())
}

/// The function the supervisor calls to read the config file again: the file given with
/// `--config`, or the first file of the resolution order.
fn reload_source(path: Option<PathBuf>) -> ReloadFn {
    Box::new(move || {
        let config = load_config(path.as_ref()).map_err(|e| format!("{e:#}"))?;
        LiveSettings::try_from(&config).map_err(|e| e.to_string())
    })
}

impl Services {
    /// Starts the supervisor thread, the SIGHUP thread and, when the config enables it and a
    /// socket path exists, the control socket.
    pub(super) fn start(
        config: &Config,
        live: LiveSettings,
        reload: ReloadFn,
        (commands, inbox): (Sender<Command>, Receiver<Command>),
        pipeline: Box<dyn PipelineHandle>,
    ) -> Result<Self> {
        let halt = Arc::new(AtomicBool::new(false));

        let server = if config.control.enabled {
            match socket_path(&config.control) {
                Some(path) => Some(
                    ControlServer::start(&path, request_sink(commands.clone())).with_context(
                        || format!("failed to start the control socket at {path:?}"),
                    )?,
                ),
                None => {
                    tracing::warn!(
                        "control socket disabled: no control.socket and $XDG_RUNTIME_DIR is unset"
                    );
                    None
                }
            }
        } else {
            None
        };

        let supervisor = Supervisor::new(live, reload, pipeline)
            .with_status_field("version", env!("CARGO_PKG_VERSION"))
            .with_status_field("pid", std::process::id().to_string());
        let supervisor = std::thread::Builder::new()
            .name("supervisor".into())
            .spawn(move || supervisor.run(&inbox))
            .context("failed to start the supervisor")?;
        let sighup = spawn_sighup(commands.clone(), Arc::clone(&halt))?;
        Ok(Self {
            commands: Some(commands),
            server,
            halt,
            sighup: Some(sighup),
            supervisor: Some(supervisor),
        })
    }

    /// Stops the SIGHUP thread, closes the control socket and ends the supervisor.
    pub(super) fn stop(mut self) {
        self.halt.store(true, Ordering::Relaxed);
        if let Some(thread) = self.sighup.take() {
            let _ = thread.join();
        }
        drop(self.server.take());
        // The monitor's watcher holds a sender too, so the supervisor is told to stop.
        if let Some(commands) = self.commands.take() {
            let _ = commands.send(Command::Shutdown);
        }
        if let Some(thread) = self.supervisor.take() {
            let _ = thread.join();
        }
    }
}

/// The control server's sink: every call becomes a [`Command::Request`] for the supervisor, and
/// is handed back when the supervisor is gone.
fn request_sink(
    commands: Sender<Command>,
) -> impl Fn(ControlCall) -> Result<(), ControlCall> + Send + Sync + 'static {
    // A refused command cannot be taken apart again without a catch-all arm, and requests are
    // small and rare, so the call is cloned to be handed back.
    move |call| {
        commands
            .send(Command::Request {
                request: call.request.clone(),
                reply: call.reply.clone(),
            })
            .map_err(|_| call)
    }
}

/// A thread that turns SIGHUP into [`Command::Reload`] until `halt` is set.
fn spawn_sighup(commands: Sender<Command>, halt: Arc<AtomicBool>) -> Result<JoinHandle<()>> {
    let mut signals = Signals::new([SIGHUP]).context("failed to install the SIGHUP handler")?;
    std::thread::Builder::new()
        .name("sighup".into())
        .spawn(move || {
            while !halt.load(Ordering::Relaxed) {
                for _ in signals.pending() {
                    if commands.send(Command::Reload).is_err() {
                        return;
                    }
                }
                std::thread::sleep(SIGHUP_POLL);
            }
        })
        .context("failed to start the SIGHUP thread")
}
