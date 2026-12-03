//! AVCC (length-prefixed) to Annex-B (start-code prefixed) NAL unit conversion.
//!
//! VideoToolbox's compression session hands back each encoded access unit as a `CMSampleBuffer`
//! whose `CMBlockBuffer` holds AVCC: a 4-byte big-endian length, then that many NAL bytes,
//! repeated; the SPS and PPS are not in that buffer at all, only in the sample's
//! `CMFormatDescription` (one copy, not keyframe by keyframe). The dock's protocol - and every
//! other encoder adapter in this crate - speaks Annex-B: a start code before every NAL,
//! parameter sets included inline on a keyframe. [`avcc_to_annex_b`] and
//! [`parameter_sets_to_annex_b`] do that conversion; both are pure byte handling with no
//! VideoToolbox or CoreMedia calls, so they run on every platform, Linux included - only
//! `encoder.rs` (`cfg(target_os = "macos")`) calls into the real APIs that produce their input.

/// Converts one AVCC-encoded buffer (a run of `[big-endian length][NAL bytes]` entries, the
/// length always `nal_length_size` bytes) to Annex-B: each NAL gets a 4-byte start code in
/// place of its length. Stops (returning whatever was converted so far) on a length that would
/// run past the end of `data`, rather than panicking on a truncated or malformed buffer.
pub fn avcc_to_annex_b(data: &[u8], nal_length_size: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + 4);
    let mut offset = 0;
    while nal_length_size > 0 && offset + nal_length_size <= data.len() {
        let mut len: usize = 0;
        for &byte in &data[offset..offset + nal_length_size] {
            len = (len << 8) | usize::from(byte);
        }
        offset += nal_length_size;
        if offset + len > data.len() {
            break;
        }
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(&data[offset..offset + len]);
        offset += len;
    }
    out
}

/// Builds an Annex-B byte string out of a list of raw NAL unit bodies (no start code, no
/// length prefix - the shape `CMVideoFormatDescriptionGetH264ParameterSetAtIndex` returns),
/// each one getting its own 4-byte start code. Used to turn a format description's SPS/PPS
/// into the same Annex-B shape the dock's keyframe bundles already carry for every other
/// encoder.
pub fn parameter_sets_to_annex_b(sets: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    for set in sets {
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(set);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn avcc_nal(body: &[u8]) -> Vec<u8> {
        let mut out = (body.len() as u32).to_be_bytes().to_vec();
        out.extend_from_slice(body);
        out
    }

    #[test]
    fn a_single_nal_gets_a_start_code_in_place_of_its_length() {
        let body = [0x65, 1, 2, 3, 4];
        let avcc = avcc_nal(&body);
        assert_eq!(
            avcc_to_annex_b(&avcc, 4),
            [&[0, 0, 0, 1][..], &body[..]].concat()
        );
    }

    #[test]
    fn several_nals_each_get_their_own_start_code() {
        let mut avcc = avcc_nal(&[0x67, 0xAA]);
        avcc.extend(avcc_nal(&[0x68, 0xBB]));
        avcc.extend(avcc_nal(&[0x65, 0xCC, 0xDD]));
        let annex_b = avcc_to_annex_b(&avcc, 4);
        let mut expected = vec![0, 0, 0, 1, 0x67, 0xAA];
        expected.extend([0, 0, 0, 1, 0x68, 0xBB]);
        expected.extend([0, 0, 0, 1, 0x65, 0xCC, 0xDD]);
        assert_eq!(annex_b, expected);
    }

    #[test]
    fn an_empty_buffer_converts_to_nothing() {
        assert!(avcc_to_annex_b(&[], 4).is_empty());
    }

    #[test]
    fn a_length_that_overruns_the_buffer_stops_instead_of_panicking() {
        let mut avcc = avcc_nal(&[0x67, 0xAA]);
        // A second entry claiming a body far larger than what actually follows.
        avcc.extend((100u32).to_be_bytes());
        avcc.push(0x11);
        let annex_b = avcc_to_annex_b(&avcc, 4);
        assert_eq!(annex_b, [0, 0, 0, 1, 0x67, 0xAA]);
    }

    #[test]
    fn a_trailing_partial_length_prefix_is_dropped() {
        let mut avcc = avcc_nal(&[0x67, 0xAA]);
        avcc.extend([0, 0]); // fewer than nal_length_size bytes left
        let annex_b = avcc_to_annex_b(&avcc, 4);
        assert_eq!(annex_b, [0, 0, 0, 1, 0x67, 0xAA]);
    }

    #[test]
    fn parameter_sets_each_get_a_start_code() {
        let sps: &[u8] = &[0x67, 1, 2];
        let pps: &[u8] = &[0x68, 3];
        let annex_b = parameter_sets_to_annex_b(&[sps, pps]);
        let mut expected = vec![0, 0, 0, 1, 0x67, 1, 2];
        expected.extend([0, 0, 0, 1, 0x68, 3]);
        assert_eq!(annex_b, expected);
    }

    #[test]
    fn no_parameter_sets_builds_an_empty_prefix() {
        assert!(parameter_sets_to_annex_b(&[]).is_empty());
    }
}
