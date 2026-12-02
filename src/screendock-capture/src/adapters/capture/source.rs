//! Bridge from a [`CaptureBackend`] to the [`FrameSource`] port.

use crate::ports::capture::CaptureBackend;
use screendock_link::ports::frame_source::{CaptureTarget, Frame, FrameError, FrameSource};

/// Owns a capture backend and serves its frames through the frame source port.
pub struct CaptureSource {
    backend: Box<dyn CaptureBackend>,
}

impl CaptureSource {
    pub fn new(backend: Box<dyn CaptureBackend>) -> Self {
        Self { backend }
    }
}

impl FrameSource for CaptureSource {
    fn name(&self) -> &'static str {
        self.backend.name()
    }

    fn next_frame(&mut self) -> Result<Frame, FrameError> {
        self.backend.next_frame().map_err(FrameError::from)
    }

    fn retarget(&mut self, target: CaptureTarget) -> Result<(), FrameError> {
        self.backend.retarget(target).map_err(FrameError::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::capture::CaptureError;
    use screendock_link::ports::frame_source::{CaptureArea, PixelFormat};

    struct Fixed;

    impl CaptureBackend for Fixed {
        fn name(&self) -> &'static str {
            "fixed"
        }
        fn next_frame(&mut self) -> Result<Frame, CaptureError> {
            Ok(Frame::new(
                1,
                1,
                PixelFormat::Rgba8888,
                4,
                vec![1, 2, 3, 4],
            )?)
        }
    }

    #[test]
    fn a_backend_boxed_as_a_capture_backend_serves_frames_through_the_frame_source_port() {
        let mut source: Box<dyn FrameSource> = Box::new(CaptureSource::new(Box::new(Fixed)));
        assert_eq!(source.name(), "fixed");
        assert_eq!(
            source.next_frame().unwrap().pixel_rgb(0, 0),
            Some((1, 2, 3))
        );
        let target = CaptureTarget {
            area: CaptureArea::Whole,
            fps: 25,
        };
        assert!(matches!(
            source.retarget(target),
            Err(FrameError::Unsupported(_))
        ));
    }

    #[test]
    fn capture_errors_keep_their_display_text_when_they_become_frame_errors() {
        let errors = [
            CaptureError::NoSession,
            CaptureError::BackendUnavailable {
                backend: "x11-shm",
                reason: "no display".into(),
            },
            CaptureError::Connection("refused".into()),
            CaptureError::Shm("attach".into()),
            CaptureError::Portal("denied".into()),
            CaptureError::Stream("ended".into()),
            CaptureError::InvalidFrame("empty frame 0x0".into()),
            CaptureError::Png("bad".into()),
            CaptureError::Unsupported("retargeting while running"),
            CaptureError::InvalidTarget("outside".into()),
            CaptureError::Io(std::io::Error::other("disk")),
        ];
        for error in errors {
            let shown = error.to_string();
            let converted = FrameError::from(error);
            assert_eq!(converted.to_string(), shown);
        }
        assert!(matches!(
            FrameError::from(CaptureError::Unsupported("x")),
            FrameError::Unsupported("x")
        ));
    }
}
