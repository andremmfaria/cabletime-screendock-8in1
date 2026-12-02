//! Capture port: the [`CaptureBackend`] trait and its error type.
//!
//! The frame types a backend produces live in the link crate's frame source port.
//! Implementations live in `adapters::capture`.

pub use super::types::{CaptureBackend, CaptureError};
use screendock_link::ports::frame_source::FrameError;

impl From<CaptureError> for FrameError {
    fn from(e: CaptureError) -> Self {
        match e {
            CaptureError::Unsupported(what) => FrameError::Unsupported(what),
            CaptureError::InvalidFrame(m) => FrameError::InvalidFrame(m),
            CaptureError::InvalidTarget(m) => FrameError::InvalidTarget(m),
            CaptureError::Png(m) => FrameError::Png(m),
            CaptureError::Io(e) => FrameError::Io(e),
            other => FrameError::Source(other.to_string()),
        }
    }
}

impl From<FrameError> for CaptureError {
    fn from(e: FrameError) -> Self {
        match e {
            FrameError::Unsupported(what) => CaptureError::Unsupported(what),
            FrameError::InvalidFrame(m) => CaptureError::InvalidFrame(m),
            FrameError::InvalidTarget(m) => CaptureError::InvalidTarget(m),
            FrameError::Png(m) => CaptureError::Png(m),
            FrameError::Io(e) => CaptureError::Io(e),
            FrameError::Source(m) => CaptureError::Stream(m),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use screendock_link::ports::frame_source::{CaptureArea, CaptureTarget, Frame, PixelFormat};

    #[test]
    fn retargeting_is_refused_unless_a_backend_implements_it() {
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
        let target = CaptureTarget {
            area: CaptureArea::Whole,
            fps: 25,
        };
        assert!(matches!(
            Fixed.retarget(target),
            Err(CaptureError::Unsupported(_))
        ));
    }

    /// The trait must stay usable as a boxed trait object.
    #[test]
    fn backend_trait_is_object_safe() {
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
        let mut b: Box<dyn CaptureBackend> = Box::new(Fixed);
        assert_eq!(b.name(), "fixed");
        assert_eq!(b.next_frame().unwrap().pixel_rgb(0, 0), Some((1, 2, 3)));
    }
}
