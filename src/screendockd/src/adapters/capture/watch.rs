//! Reports a captured stream that renegotiates its size.

use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use super::types::{StreamWatch, WatchedSource, STREAM_MISMATCH_FRAMES, STREAM_SETTLE};
use crate::ports::command::Command;
use crate::ports::display::DisplayEvent;
use screendock_link::ports::frame_source::Rect;
use screendock_link::ports::frame_source::{
    CaptureArea, CaptureTarget, Frame, FrameError, FrameSource,
};

impl<S: FrameSource> WatchedSource<S> {
    /// Wraps `inner`, which captures `area` now. A stream that starts on a node gets no
    /// `retarget` before its first frame, so the area is given here. A changed stream size is
    /// sent to `events` as a display event.
    pub fn new(inner: S, area: CaptureArea, events: Option<Sender<Command>>) -> Self {
        Self {
            inner,
            watch: StreamWatch {
                area,
                since: Instant::now(),
                mismatched: 0,
                reported: None,
                settle: STREAM_SETTLE,
            },
            events,
        }
    }

    /// Changes how long frames at the old size are ignored after the capture area changed.
    pub fn set_settle(&mut self, settle: Duration) {
        self.watch.settle = settle;
    }

    /// A frame of `width` by `height` arrived. When the capture area is a stream and the frames
    /// keep another size than the one asked for, the compositor renegotiated the stream, and
    /// the new size is reported once as a display event. Frames still at the old size right
    /// after the area changed are not a change.
    fn note_frame_size(&mut self, width: u32, height: u32) {
        let watch = &mut self.watch;
        let CaptureArea::Stream {
            width: asked_width,
            height: asked_height,
            ..
        } = watch.area
        else {
            return;
        };
        if (width, height) == (asked_width, asked_height) {
            watch.mismatched = 0;
            watch.reported = None;
            return;
        }
        if watch.since.elapsed() < watch.settle {
            return;
        }
        watch.mismatched += 1;
        if watch.mismatched < STREAM_MISMATCH_FRAMES || watch.reported == Some((width, height)) {
            return;
        }
        watch.reported = Some((width, height));
        if let Some(events) = self.events.as_ref() {
            let rect = Rect::new(0, 0, width, height);
            let _ = events.send(Command::Display(DisplayEvent::Changed {
                rect,
                resized: true,
                moved: false,
            }));
        }
    }
}

impl<S: FrameSource> FrameSource for WatchedSource<S> {
    fn name(&self) -> &'static str {
        self.inner.name()
    }

    fn next_frame(&mut self) -> Result<Frame, FrameError> {
        let frame = self.inner.next_frame()?;
        self.note_frame_size(frame.width, frame.height);
        Ok(frame)
    }

    /// Retargets the wrapped source. The watch starts over for the new area only when that
    /// succeeded, and its settle period starts then.
    fn retarget(&mut self, target: CaptureTarget) -> Result<(), FrameError> {
        self.inner.retarget(target)?;
        self.watch = StreamWatch {
            area: target.area,
            since: Instant::now(),
            mismatched: 0,
            reported: None,
            settle: self.watch.settle,
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use screendock_link::ports::frame_source::PixelFormat;
    use std::sync::mpsc::Receiver;

    /// A stand-in source that serves frames of one size and refuses retargets on demand.
    struct Sized {
        size: (u32, u32),
        refuse_retarget: bool,
    }

    impl FrameSource for Sized {
        fn name(&self) -> &'static str {
            "sized"
        }
        fn next_frame(&mut self) -> Result<Frame, FrameError> {
            let (width, height) = self.size;
            Frame::new(
                width,
                height,
                PixelFormat::Bgrx8888,
                width as usize * 4,
                vec![0; width as usize * height as usize * 4],
            )
        }
        fn retarget(&mut self, _target: CaptureTarget) -> Result<(), FrameError> {
            if self.refuse_retarget {
                Err(FrameError::Source("refused".into()))
            } else {
                Ok(())
            }
        }
    }

    fn sized(width: u32, height: u32) -> Sized {
        Sized {
            size: (width, height),
            refuse_retarget: false,
        }
    }

    fn stream(width: u32, height: u32) -> CaptureArea {
        CaptureArea::Stream {
            node: 7,
            width,
            height,
        }
    }

    fn stream_state(settle: Duration) -> (WatchedSource<Sized>, Receiver<Command>) {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut watched = WatchedSource::new(sized(1600, 900), stream(1280, 720), Some(tx));
        watched.set_settle(settle);
        (watched, rx)
    }

    #[test]
    fn a_stream_that_keeps_another_size_is_reported_once() {
        let (mut state, rx) = stream_state(Duration::ZERO);
        for _ in 0..20 {
            state.note_frame_size(1600, 900);
        }
        let Ok(Command::Display(DisplayEvent::Changed {
            rect,
            resized,
            moved,
        })) = rx.try_recv()
        else {
            panic!("no display event");
        };
        assert_eq!(
            (rect, resized, moved),
            (Rect::new(0, 0, 1600, 900), true, false)
        );
        assert!(rx.try_recv().is_err(), "reported twice");
    }

    #[test]
    fn a_few_frames_at_another_size_are_not_a_renegotiation() {
        let (mut state, rx) = stream_state(Duration::ZERO);
        for _ in 0..4 {
            state.note_frame_size(1600, 900);
        }
        state.note_frame_size(1280, 720);
        for _ in 0..4 {
            state.note_frame_size(1600, 900);
        }
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn frames_at_the_old_size_after_the_daemon_changed_the_area_are_not_reported() {
        let (mut state, rx) = stream_state(Duration::from_secs(60));
        for _ in 0..20 {
            state.note_frame_size(1600, 900);
        }
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn sizes_are_not_watched_unless_a_stream_is_captured() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut state = WatchedSource::new(sized(1600, 900), CaptureArea::Whole, Some(tx));
        state.set_settle(Duration::ZERO);
        for _ in 0..20 {
            state.note_frame_size(1600, 900);
        }
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn frames_read_through_the_wrapper_are_counted_like_any_other() {
        let (mut state, rx) = stream_state(Duration::ZERO);
        for _ in 0..STREAM_MISMATCH_FRAMES {
            state.next_frame().unwrap();
        }
        assert!(matches!(
            rx.try_recv(),
            Ok(Command::Display(DisplayEvent::Changed { .. }))
        ));
    }

    #[test]
    fn a_retarget_starts_the_settle_period_again() {
        let (mut state, rx) = stream_state(Duration::from_millis(500));
        std::thread::sleep(Duration::from_millis(600));
        state
            .retarget(CaptureTarget {
                area: stream(1280, 720),
                fps: 25,
            })
            .unwrap();
        for _ in 0..20 {
            state.next_frame().unwrap();
        }
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn a_refused_retarget_leaves_the_watch_as_it_was() {
        let (mut state, rx) = stream_state(Duration::ZERO);
        state.inner.refuse_retarget = true;
        let refused = state.retarget(CaptureTarget {
            area: CaptureArea::Whole,
            fps: 25,
        });
        assert!(refused.is_err());
        for _ in 0..STREAM_MISMATCH_FRAMES {
            state.next_frame().unwrap();
        }
        assert!(rx.try_recv().is_ok());
    }
}
