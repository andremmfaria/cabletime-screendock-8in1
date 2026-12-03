//! Peak signal-to-noise ratio between two equally sized 8-bit sample planes (used for the
//! luma/Y plane of a decoded frame compared with its source). Pure arithmetic, no decoder or
//! encoder calls, so it runs and is unit tested on every platform; the native encoder adapters'
//! own CI jobs (Media Foundation, VideoToolbox) decode their output and call this to check
//! round-trip quality.

/// PSNR in dB between `reference` and `candidate`. Returns `f64::INFINITY` for a zero mean
/// squared error (identical planes, or two empty ones), the usual PSNR convention rather than
/// dividing by zero.
///
/// # Panics
///
/// Panics if the two slices are not the same length: comparing planes of different sizes is a
/// caller mistake (mismatched geometry between the source and the decoded frame), not a
/// measurement this function can produce a meaningful number for.
pub fn psnr(reference: &[u8], candidate: &[u8]) -> f64 {
    assert_eq!(
        reference.len(),
        candidate.len(),
        "PSNR needs two planes of the same size, got {} and {}",
        reference.len(),
        candidate.len()
    );
    if reference.is_empty() {
        return f64::INFINITY;
    }
    let sum_squared_error: f64 = reference
        .iter()
        .zip(candidate)
        .map(|(&a, &b)| {
            let diff = f64::from(a) - f64::from(b);
            diff * diff
        })
        .sum();
    let mean_squared_error = sum_squared_error / reference.len() as f64;
    if mean_squared_error == 0.0 {
        return f64::INFINITY;
    }
    10.0 * (255.0 * 255.0 / mean_squared_error).log10()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_planes_have_infinite_psnr() {
        let plane = [10u8, 20, 30, 200, 255, 0];
        assert_eq!(psnr(&plane, &plane), f64::INFINITY);
    }

    #[test]
    fn two_empty_planes_have_infinite_psnr() {
        assert_eq!(psnr(&[], &[]), f64::INFINITY);
    }

    #[test]
    fn a_constant_difference_matches_the_hand_computed_value() {
        // Every sample differs by exactly 10: MSE = 100, PSNR = 10 * log10(65025 / 100).
        let reference = [100u8; 16];
        let candidate = [110u8; 16];
        let expected = 10.0 * (65025.0_f64 / 100.0).log10();
        assert!(
            (psnr(&reference, &candidate) - expected).abs() < 1e-9,
            "got {}, expected {expected}",
            psnr(&reference, &candidate)
        );
    }

    #[test]
    fn a_larger_difference_gives_a_lower_psnr() {
        let reference = [128u8; 32];
        let small_diff: Vec<u8> = reference.iter().map(|&v| v + 2).collect();
        let large_diff: Vec<u8> = reference.iter().map(|&v| v + 40).collect();
        assert!(psnr(&reference, &small_diff) > psnr(&reference, &large_diff));
    }

    #[test]
    #[should_panic(expected = "PSNR needs two planes of the same size")]
    fn mismatched_plane_sizes_panic_instead_of_returning_a_meaningless_number() {
        psnr(&[1, 2, 3], &[1, 2]);
    }
}
