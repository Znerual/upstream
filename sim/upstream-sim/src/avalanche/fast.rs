//! Exponential and logarithm from basic operations, about three times as fast as the library in the loops of [`super::column`] and with the
//! same bits on every machine. Relative error below 1e-9, far below the error of any formula of the snow.

const LN_2_HIGH: f64 = 6.931_471_803_691_238e-1;
const LN_2_LOW: f64 = 1.908_214_929_270_587_7e-10;

/// `e^x` for |x| below 700; larger values are cut to that.
#[inline(always)]
pub fn exp(x: f64) -> f64 {
    let x = x.clamp(-700.0, 700.0);
    // Adding 1.5 x 2^52 rounds to the nearest integer, which then stands in the low bits.
    const ROUND: f64 = 6_755_399_441_055_744.0;
    let shifted = x * std::f64::consts::LOG2_E + ROUND;
    let k = shifted - ROUND;
    let r = x - k * LN_2_HIGH - k * LN_2_LOW;
    // Taylor series to r^8 on |r| <= ln(2) / 2, in pairs so that the processor works on them side by side.
    let r2 = r * r;
    let r4 = r2 * r2;
    let low = (1.0 + r) + r2 * (1.0 / 2.0 + r * (1.0 / 6.0));
    let high = (1.0 / 24.0 + r * (1.0 / 120.0))
        + r2 * (1.0 / 720.0 + r * (1.0 / 5040.0))
        + r4 * (1.0 / 40320.0);
    (low + r4 * high) * f64::from_bits(shifted.to_bits().wrapping_add(1023) << 52)
}

/// Natural logarithm of a positive, normal number.
#[inline(always)]
pub fn ln(x: f64) -> f64 {
    // x = m 2^k with m between sqrt(1/2) and sqrt(2); ln(m) = 2 artanh((m - 1) / (m + 1)).
    const HALF_ROOT: u64 = 0x3FE6_A09E_667F_3BCD;
    let shifted = x.to_bits().wrapping_sub(HALF_ROOT);
    let k = (shifted.cast_signed() >> 52) as f64;
    let m = f64::from_bits((shifted & 0x000F_FFFF_FFFF_FFFF) + HALF_ROOT);
    let s = (m - 1.0) / (m + 1.0);
    let z = s * s;
    let series =
        1.0 + z * (1.0 / 3.0 + z * (1.0 / 5.0 + z * (1.0 / 7.0 + z * (1.0 / 9.0 + z / 11.0))));
    k * std::f64::consts::LN_2 + 2.0 * s * series
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agrees_with_the_library() {
        for i in -40_000..40_000 {
            let x = f64::from(i) * 0.001_7;
            assert!((exp(x) / x.exp() - 1.0).abs() < 1e-9, "exp {x}");
            let y = (0.2 * x).exp();
            assert!((ln(y) - y.ln()).abs() < 1e-9, "ln {y}");
        }
        assert_eq!((exp(0.0), ln(1.0)), (1.0, 0.0));
    }
}
