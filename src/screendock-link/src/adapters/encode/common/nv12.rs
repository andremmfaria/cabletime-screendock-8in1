//! BGRA/RGBA to NV12 conversion: the pixel format every native platform encoder in this crate
//! (Media Foundation, VideoToolbox) accepts on its input side. Pure byte arithmetic (BT.601
//! limited range), no platform encoder calls, so it runs on every platform. Moved here,
//! unchanged, from the Media Foundation adapter, which was its first user.

use crate::ports::frame_source::{Frame, PixelFormat};

/// Clamps a fixed-point luma or chroma value to a byte.
fn clamp_u8(value: i32) -> u8 {
    value.clamp(0, 255) as u8
}

/// BT.601 luma from 8-bit R, G, B.
fn luma(r: i32, g: i32, b: i32) -> u8 {
    clamp_u8(((66 * r + 129 * g + 25 * b + 128) >> 8) + 16)
}

/// BT.601 chroma pair from 8-bit R, G, B.
fn chroma(r: i32, g: i32, b: i32) -> (u8, u8) {
    let u = clamp_u8(((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128);
    let v = clamp_u8(((112 * r - 94 * g - 18 * b + 128) >> 8) + 128);
    (u, v)
}

/// Reads one pixel's (R, G, B) out of a row at the given byte offset, honouring the frame's
/// byte order. Alpha (present in every supported [`PixelFormat`]) is ignored, matching the
/// `encode-ffmpeg` adapter's BGRA/RGBA handling.
fn read_rgb(format: PixelFormat, row: &[u8], at: usize) -> (i32, i32, i32) {
    let px = &row[at..at + 4];
    match format {
        PixelFormat::Bgrx8888 | PixelFormat::Bgra8888 => {
            (i32::from(px[2]), i32::from(px[1]), i32::from(px[0]))
        }
        PixelFormat::Rgbx8888 | PixelFormat::Rgba8888 => {
            (i32::from(px[0]), i32::from(px[1]), i32::from(px[2]))
        }
    }
}

/// Converts one [`Frame`] to a tightly packed NV12 buffer: a full-resolution luma plane
/// followed by a half-resolution, 4:2:0 subsampled, interleaved U/V plane. A trailing odd row
/// or column is dropped from the chroma plane (the dock's picture sizes are macroblock aligned
/// and therefore always even, see `MIN_DIMENSION`), so chroma sampling never reads past the
/// frame's own data.
pub fn frame_to_nv12(frame: &Frame) -> Vec<u8> {
    let width = frame.width as usize;
    let height = frame.height as usize;
    let chroma_width = width / 2;
    let chroma_height = height / 2;
    let mut out = vec![0u8; width * height + chroma_width * chroma_height * 2];
    let (y_plane, uv_plane) = out.split_at_mut(width * height);

    for row in 0..height {
        let src = &frame.data[row * frame.stride..row * frame.stride + width * 4];
        for col in 0..width {
            let (r, g, b) = read_rgb(frame.format, src, col * 4);
            y_plane[row * width + col] = luma(r, g, b);
        }
    }

    for cy in 0..chroma_height {
        let row0 = &frame.data[(cy * 2) * frame.stride..(cy * 2) * frame.stride + width * 4];
        let row1 =
            &frame.data[(cy * 2 + 1) * frame.stride..(cy * 2 + 1) * frame.stride + width * 4];
        for cx in 0..chroma_width {
            let (r0, g0, b0) = read_rgb(frame.format, row0, cx * 2 * 4);
            let (r1, g1, b1) = read_rgb(frame.format, row0, (cx * 2 + 1) * 4);
            let (r2, g2, b2) = read_rgb(frame.format, row1, cx * 2 * 4);
            let (r3, g3, b3) = read_rgb(frame.format, row1, (cx * 2 + 1) * 4);
            let r = (r0 + r1 + r2 + r3) / 4;
            let g = (g0 + g1 + g2 + g3) / 4;
            let b = (b0 + b1 + b2 + b3) / 4;
            let (u, v) = chroma(r, g, b);
            let at = (cy * chroma_width + cx) * 2;
            uv_plane[at] = u;
            uv_plane[at + 1] = v;
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid_frame(format: PixelFormat, bgra: [u8; 4]) -> Frame {
        let width = 4u32;
        let height = 4u32;
        let stride = width as usize * 4;
        let mut data = vec![0u8; stride * height as usize];
        for px in data.chunks_mut(4) {
            match format {
                PixelFormat::Bgrx8888 | PixelFormat::Bgra8888 => px.copy_from_slice(&bgra),
                PixelFormat::Rgbx8888 | PixelFormat::Rgba8888 => {
                    px.copy_from_slice(&[bgra[2], bgra[1], bgra[0], bgra[3]]);
                }
            }
        }
        Frame::new(width, height, format, stride, data).unwrap()
    }

    #[test]
    fn output_size_is_luma_plus_quarter_resolution_chroma() {
        let nv12 = frame_to_nv12(&solid_frame(PixelFormat::Bgra8888, [0, 0, 0, 255]));
        assert_eq!(nv12.len(), 4 * 4 + 2 * 2 * 2);
    }

    #[test]
    fn solid_white_is_near_full_luma_and_neutral_chroma() {
        let nv12 = frame_to_nv12(&solid_frame(PixelFormat::Bgra8888, [255, 255, 255, 255]));
        assert!(nv12[0] >= 234 && nv12[0] <= 236, "luma: {}", nv12[0]);
        let uv = &nv12[16..];
        assert!(uv[0].abs_diff(128) <= 1, "u: {}", uv[0]);
        assert!(uv[1].abs_diff(128) <= 1, "v: {}", uv[1]);
    }

    #[test]
    fn solid_black_is_the_studio_swing_floor_and_neutral_chroma() {
        let nv12 = frame_to_nv12(&solid_frame(PixelFormat::Bgra8888, [0, 0, 0, 255]));
        assert_eq!(nv12[0], 16);
        let uv = &nv12[16..];
        assert_eq!(uv[0], 128);
        assert_eq!(uv[1], 128);
    }

    #[test]
    fn bgra_and_rgba_of_the_same_colour_produce_the_same_plane() {
        let bgra = frame_to_nv12(&solid_frame(PixelFormat::Bgra8888, [40, 90, 180, 255]));
        let rgba = frame_to_nv12(&solid_frame(PixelFormat::Rgba8888, [40, 90, 180, 255]));
        assert_eq!(bgra, rgba);
    }

    #[test]
    fn red_has_higher_v_than_u() {
        let nv12 = frame_to_nv12(&solid_frame(PixelFormat::Bgra8888, [0, 0, 255, 255]));
        let uv = &nv12[16..];
        assert!(uv[1] > uv[0], "u={} v={}", uv[0], uv[1]);
    }
}
