//! Keeps the most recent SPS and PPS around so a keyframe packet that omits them can still be
//! bundled correctly by [`messages_from_packet`](crate::adapters::encode::messages_from_packet).
//!
//! The H.264 encoder MFT is documented to repeat the sequence header (SPS/PPS) on every
//! keyframe it produces, but nothing in the Media Foundation contract requires a particular
//! driver to do so on every subsequent IDR; some only send it once, relying on the decoder
//! having cached it. [`ParameterSetCache`] makes that safe for the dock either way: pure byte
//! handling over Annex-B NAL units, no Media Foundation calls, so it runs on every platform.

use crate::protocol::annexb::{nal_type, split_nals, AnnexBError};

/// H.264 NAL unit types this module cares about (ITU-T H.264 Table 7-1).
const NAL_SPS: u8 = 7;
const NAL_PPS: u8 = 8;
const NAL_SLICE_IDR: u8 = 5;

use super::types::ParameterSetCache;

impl ParameterSetCache {
    /// An empty cache: the first keyframe packet without parameter sets of its own cannot be
    /// fixed and is returned unchanged.
    pub fn new() -> Self {
        Self::default()
    }

    /// Caches any SPS/PPS seen in `data`, then, if `data` contains an IDR slice but is missing
    /// its own SPS or PPS, prepends the cached ones that are missing. Returns `data` unchanged
    /// when it already carries both, or carries no IDR at all. Errors when `data` has no
    /// Annex-B start code at all, the same condition
    /// [`messages_from_packet`](crate::adapters::encode::messages_from_packet) would reject.
    pub fn ensure_before_idr(&mut self, data: &[u8]) -> Result<Vec<u8>, AnnexBError> {
        let nals = split_nals(data)?;
        let mut has_sps = false;
        let mut has_pps = false;
        let mut has_idr = false;
        for nal in &nals {
            match nal_type(nal) {
                Some(NAL_SPS) => {
                    self.sps = Some(nal.to_vec());
                    has_sps = true;
                }
                Some(NAL_PPS) => {
                    self.pps = Some(nal.to_vec());
                    has_pps = true;
                }
                Some(NAL_SLICE_IDR) => has_idr = true,
                _ => {}
            }
        }

        if !has_idr || (has_sps && has_pps) {
            return Ok(data.to_vec());
        }

        let mut fixed = Vec::new();
        if !has_sps {
            if let Some(sps) = &self.sps {
                fixed.extend_from_slice(sps);
            }
        }
        if !has_pps {
            if let Some(pps) = &self.pps {
                fixed.extend_from_slice(pps);
            }
        }
        fixed.extend_from_slice(data);
        Ok(fixed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nal(ty: u8, body: usize) -> Vec<u8> {
        let mut v = vec![0, 0, 0, 1, 0x60 | ty];
        v.extend(std::iter::repeat_n(0xAB, body));
        v
    }

    #[test]
    fn a_packet_that_already_carries_both_parameter_sets_is_unchanged() {
        let mut cache = ParameterSetCache::new();
        let mut packet = nal(NAL_SPS, 5);
        packet.extend(nal(NAL_PPS, 3));
        packet.extend(nal(NAL_SLICE_IDR, 20));
        assert_eq!(cache.ensure_before_idr(&packet).unwrap(), packet);
    }

    #[test]
    fn a_later_idr_missing_parameter_sets_gets_the_cached_ones_prepended() {
        let mut cache = ParameterSetCache::new();
        let mut first = nal(NAL_SPS, 5);
        first.extend(nal(NAL_PPS, 3));
        first.extend(nal(NAL_SLICE_IDR, 20));
        cache.ensure_before_idr(&first).unwrap();

        let second_idr = nal(NAL_SLICE_IDR, 15);
        let fixed = cache.ensure_before_idr(&second_idr).unwrap();
        let fixed_nals = split_nals(&fixed).unwrap();
        assert_eq!(
            fixed_nals.iter().map(|n| nal_type(n)).collect::<Vec<_>>(),
            [Some(NAL_SPS), Some(NAL_PPS), Some(NAL_SLICE_IDR)]
        );
    }

    #[test]
    fn an_inter_frame_packet_is_never_touched() {
        let mut cache = ParameterSetCache::new();
        let inter = nal(1, 30);
        assert_eq!(cache.ensure_before_idr(&inter).unwrap(), inter);
    }

    #[test]
    fn a_keyframe_with_no_cache_at_all_is_returned_as_is() {
        let mut cache = ParameterSetCache::new();
        let idr = nal(NAL_SLICE_IDR, 10);
        assert_eq!(cache.ensure_before_idr(&idr).unwrap(), idr);
    }

    #[test]
    fn only_the_missing_one_of_the_pair_is_prepended() {
        let mut cache = ParameterSetCache::new();
        let mut first = nal(NAL_SPS, 5);
        first.extend(nal(NAL_PPS, 3));
        first.extend(nal(NAL_SLICE_IDR, 20));
        cache.ensure_before_idr(&first).unwrap();

        // This keyframe already carries its own PPS, so only the SPS should be added.
        let mut second = nal(NAL_PPS, 4);
        second.extend(nal(NAL_SLICE_IDR, 15));
        let fixed = cache.ensure_before_idr(&second).unwrap();
        let types: Vec<_> = split_nals(&fixed)
            .unwrap()
            .iter()
            .map(|n| nal_type(n))
            .collect();
        assert_eq!(types, [Some(NAL_SPS), Some(NAL_PPS), Some(NAL_SLICE_IDR)]);
    }

    #[test]
    fn rejects_input_without_a_start_code() {
        let mut cache = ParameterSetCache::new();
        assert_eq!(
            cache.ensure_before_idr(&[1, 2, 3]).unwrap_err(),
            AnnexBError::NoStartCode
        );
    }
}
