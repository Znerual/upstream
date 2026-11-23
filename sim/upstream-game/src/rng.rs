//! Small deterministic random number generator (SplitMix64) so that every random draw of the
//! game rules depends only on the seed stored in the country state.

/// Advance `state` and return the next 64 random bits.
pub fn next_u64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Uniform number in [0, 1).
pub fn next_f64(state: &mut u64) -> f64 {
    (next_u64(state) >> 11) as f64 / (1u64 << 53) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_and_in_range() {
        let (mut a, mut b) = (7u64, 7u64);
        for _ in 0..1000 {
            let x = next_f64(&mut a);
            assert_eq!(x, next_f64(&mut b));
            assert!((0.0..1.0).contains(&x));
        }
    }

    #[test]
    fn mean_is_near_half() {
        let mut s = 1u64;
        let m: f64 = (0..20000).map(|_| next_f64(&mut s)).sum::<f64>() / 20000.0;
        assert!((m - 0.5).abs() < 0.01);
    }
}
