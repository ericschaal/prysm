//! The preview stream: server-sent events carrying a downscaled JPEG of the
//! latest processed frame and its sampled viewport. The LED colors have their
//! own stream (`colors.rs`).
//!
//! Demand-driven: each open stream holds a [`prysm_runtime::PreviewWatch`], so the session
//! publishes previews only while somebody watches, and a frame is encoded only
//! when a stream is due to send it. Encoding runs on the blocking pool; one
//! encoded event is shared by every viewer of the same frame.
use crate::sampled::Events;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use bytes::Bytes;
use image::ExtendedColorType;
use image::codecs::jpeg::JpegEncoder;
use prysm_core::Viewport;
use prysm_protocol::{PreviewEvent, PreviewFrame, PreviewViewport};
use prysm_runtime::Preview;
use std::sync::{Mutex, PoisonError};
/// The JPEG's longer side, at most; smaller frames are not enlarged.
const LONGEST_SIDE: u32 = 480;
const QUALITY: u8 = 75;

/// The latest encoded preview shared by all viewers.
#[derive(Default)]
pub(crate) struct Previews {
    encoded: Mutex<Option<Encoded>>,
}

/// One preview's event, encoded once for every viewer.
struct Encoded {
    sequence: u64,
    event: Bytes,
}

impl Events for Previews {
    type Sample = Preview;
    type Key = u64;

    fn key(&self, preview: &Preview) -> u64 {
        preview.sequence
    }

    fn idle(&self) -> Bytes {
        sse(&PreviewEvent::Idle)
    }

    async fn encode(&self, preview: Preview, _: &u64) -> Bytes {
        let sequence = preview.sequence;
        if let Some(cached) = &*lock(&self.encoded)
            && cached.sequence == sequence
        {
            return cached.event.clone();
        }
        let event = tokio::task::spawn_blocking(move || sse(&event(&preview)))
            .await
            .unwrap_or_else(|_| {
                sse(&PreviewEvent::Unavailable {
                    message: "preview encoding failed unexpectedly".into(),
                })
            });
        let mut cached = lock(&self.encoded);
        if cached
            .as_ref()
            .is_none_or(|newest| newest.sequence < sequence)
        {
            *cached = Some(Encoded {
                sequence,
                event: event.clone(),
            });
        }
        event
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn sse(event: &PreviewEvent) -> Bytes {
    crate::response::event_data(event).unwrap_or_else(|_| {
        Bytes::from_static(
            b"data: {\"type\":\"unavailable\",\"message\":\"preview serialization failed\"}\n\n",
        )
    })
}

fn event(preview: &Preview) -> PreviewEvent {
    match encode_frame(preview) {
        Ok(frame) => PreviewEvent::Frame(frame),
        Err(message) => PreviewEvent::Unavailable { message },
    }
}

fn encode_frame(preview: &Preview) -> Result<PreviewFrame, String> {
    let frame = &preview.frame;
    let (width, height) = preview_size(frame.width(), frame.height());
    let full = Viewport::full_frame(frame.width(), frame.height());
    let pixels =
        prysm_runtime::sample_rgb(frame, full, width, height).map_err(|error| error.to_string())?;
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, QUALITY)
        .encode(
            pixels.as_flattened(),
            width,
            height,
            ExtendedColorType::Rgb8,
        )
        .map_err(|error| format!("cannot encode the preview: {error}"))?;
    let viewport = preview.viewport;
    Ok(PreviewFrame {
        sequence: preview.sequence,
        source_width: frame.width(),
        source_height: frame.height(),
        width,
        height,
        viewport: PreviewViewport {
            x: viewport.x,
            y: viewport.y,
            width: viewport.width,
            height: viewport.height,
        },
        jpeg: STANDARD.encode(jpeg),
    })
}

fn preview_size(width: u32, height: u32) -> (u32, u32) {
    let longest = u64::from(width.max(height).max(LONGEST_SIDE));
    let scale = |side: u32| {
        let scaled = u64::from(side) * u64::from(LONGEST_SIDE) / longest;
        u32::try_from(scaled.max(1)).expect("preview fits within LONGEST_SIDE")
    };
    (scale(width), scale(height))
}

#[cfg(test)]
mod tests {
    use super::*;
    use prysm_core::{EdgeColors, Frame, PixelFormat};

    fn preview(frame: Frame) -> Preview {
        Preview {
            viewport: Viewport {
                x: 0,
                y: 140,
                width: frame.width(),
                height: 800,
            },
            frame,
            colors: EdgeColors::default(),
            sequence: 3,
        }
    }

    fn frame(event: PreviewEvent) -> PreviewFrame {
        match event {
            PreviewEvent::Frame(frame) => frame,
            other => panic!("expected a frame, got {other:?}"),
        }
    }

    #[test]
    fn encodes_a_decodable_jpeg_at_bounded_size() {
        let mut bgr = Vec::new();
        for _ in 0..(1920 * 1080) {
            bgr.extend_from_slice(&[0, 0, 255]);
        }
        let source = Frame::new(bgr, 1920, 1080, PixelFormat::BGR24).unwrap();
        let encoded = frame(event(&preview(source)));
        assert_eq!((encoded.width, encoded.height), (480, 270));
        assert_eq!((encoded.source_width, encoded.source_height), (1920, 1080));
        assert_eq!(encoded.sequence, 3);
        assert_eq!(
            encoded.viewport,
            PreviewViewport {
                x: 0,
                y: 140,
                width: 1920,
                height: 800
            }
        );
        let jpeg = STANDARD.decode(&encoded.jpeg).unwrap();
        assert_eq!(&jpeg[..2], &[0xFF, 0xD8]);
        assert_eq!(&jpeg[jpeg.len() - 2..], &[0xFF, 0xD9]);
        let decoded = image::load_from_memory_with_format(&jpeg, image::ImageFormat::Jpeg)
            .unwrap()
            .to_rgb8();
        assert_eq!(decoded.dimensions(), (480, 270));
        let [r, g, b] = decoded.get_pixel(100, 100).0;
        assert!(r > 240 && g < 16 && b < 16, "BGR is converted: {r} {g} {b}");
    }

    #[test]
    fn small_and_portrait_frames_keep_their_shape() {
        for (width, height, expected) in [
            (16, 9, (16, 9)),
            (600, 1200, (240, 480)),
            (4000, 1, (480, 1)),
        ] {
            let encoded = frame(event(&preview(Frame::dummy(width, height).unwrap())));
            assert_eq!((encoded.width, encoded.height), expected);
        }
    }

    #[test]
    fn empty_frames_are_unavailable() {
        let empty = Frame::dummy(0, 2).unwrap();
        assert!(matches!(
            event(&preview(empty)),
            PreviewEvent::Unavailable { .. }
        ));
    }
}
