//! From value and uncertainty to what the shader draws.
//!
//! Every display cell of a view carries four numbers (a texel of the view texture):
//!
//! - `R`: the value, normalised to 0..1 on the legend scale (for class maps the class index);
//! - `G`: the uncertainty amount 0..1: 0 is certain, 1 is unknown. The shader desaturates the
//!   colour and draws hatching in proportion to it;
//! - `B`: the source [`Kind`] as a code;
//! - `A`: 1 inside the catchment, 0 outside.

use super::table::Scale;

/// Where the number of a cell comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    /// The quantity does not exist here (no karst, no lake): plain terrain is drawn.
    NotApplicable = 0,
    /// Nothing is known.
    Unknown = 1,
    /// Estimated from neighbouring measurements.
    Estimated = 2,
    /// Measured by a station.
    Measured = 3,
    /// Model estimate with the uncertainty of the owned knowledge.
    Model = 4,
    /// Region data (geology).
    Static = 5,
    /// Visible from the ground, no measurement.
    Visible = 6,
}

impl Kind {
    pub fn code(self) -> f32 {
        f32::from(self as u8)
    }

    /// Name for the legend and the inspector.
    pub fn label(self) -> &'static str {
        match self {
            Kind::NotApplicable => "not applicable",
            Kind::Unknown => "unknown",
            Kind::Estimated => "estimated",
            Kind::Measured => "measured",
            Kind::Model => "model estimate",
            Kind::Static => "map data",
            Kind::Visible => "visible",
        }
    }
}

/// Position of `v` on the legend scale, 0..1 (clamped). A logarithmic scale needs a
/// positive lower bound.
pub fn normalise(v: f64, lo: f64, hi: f64, scale: Scale) -> f32 {
    let t = match scale {
        Scale::Linear => (v - lo) / (hi - lo),
        Scale::Log => (v.max(lo) / lo).ln() / (hi / lo).ln(),
    };
    t.clamp(0.0, 1.0) as f32
}

/// Half width of the interval `v +- sigma` on the legend scale (0..1 units).
pub fn normalised_sigma(v: f64, sigma: f64, lo: f64, hi: f64, scale: Scale) -> f64 {
    if !sigma.is_finite() {
        return 1.0;
    }
    let a = f64::from(normalise(v - sigma, lo, hi, scale));
    let b = f64::from(normalise(v + sigma, lo, hi, scale));
    0.5 * (b - a)
}

/// Half-saturation of the uncertainty mapping: an interval of half width 0.05 of the legend
/// range gives an amount of 0.5.
pub const UNCERTAINTY_HALF: f64 = 0.05;

/// Uncertainty amount 0..1 from the half width of the uncertainty interval on the legend
/// scale: `u / (u + 0.05)`, 0 for a certain value, towards 1 for an interval as wide as the
/// legend.
pub fn uncertainty_amount(normalised_sigma: f64) -> f32 {
    let u = normalised_sigma.max(0.0);
    (u / (u + UNCERTAINTY_HALF)) as f32
}

/// Colour of a legend ramp (low, middle, high) at `t` in 0..1.
pub fn ramp_color(ramp: &[[f32; 3]; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    let (a, b, f) = if t < 0.5 {
        (ramp[0], ramp[1], t * 2.0)
    } else {
        (ramp[1], ramp[2], t * 2.0 - 1.0)
    };
    std::array::from_fn(|k| a[k] * (1.0 - f) + b[k] * f)
}

/// Colour as the shader shows it: the ramp colour desaturated towards its grey by
/// `0.85 * amount`. Used for the legend swatches and by the tests; the shader does the same.
pub fn displayed_color(base: [f32; 3], amount: f32) -> [f32; 3] {
    let grey = 0.299 * base[0] + 0.587 * base[1] + 0.114 * base[2];
    let k = 0.85 * amount.clamp(0.0, 1.0);
    std::array::from_fn(|i| base[i] * (1.0 - k) + grey * k)
}

/// Parses `#rrggbb`.
pub fn parse_hex(text: &str) -> Option<[f32; 3]> {
    let t = text.strip_prefix('#')?;
    if t.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(t, 16).ok()?;
    Some([
        ((v >> 16) & 255) as f32 / 255.0,
        ((v >> 8) & 255) as f32 / 255.0,
        (v & 255) as f32 / 255.0,
    ])
}

/// The texel of a cell with a value.
pub fn texel(norm_value: f32, amount: f32, kind: Kind) -> [f32; 4] {
    [norm_value, amount, kind.code(), 1.0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_normalise_and_clamp() {
        assert_eq!(normalise(5.0, 0.0, 10.0, Scale::Linear), 0.5);
        assert_eq!(normalise(-3.0, 0.0, 10.0, Scale::Linear), 0.0);
        assert_eq!(normalise(99.0, 0.0, 10.0, Scale::Linear), 1.0);
        let mid = normalise(1.0, 0.1, 10.0, Scale::Log);
        assert!((mid - 0.5).abs() < 1e-6);
        assert_eq!(normalise(0.0, 0.1, 10.0, Scale::Log), 0.0);
    }

    #[test]
    fn uncertainty_amount_grows_with_sigma() {
        assert_eq!(uncertainty_amount(0.0), 0.0);
        assert!((uncertainty_amount(UNCERTAINTY_HALF) - 0.5).abs() < 1e-6);
        let mut last = -1.0;
        for s in [0.0, 0.01, 0.03, 0.1, 0.5, 5.0] {
            let a = uncertainty_amount(s);
            assert!(a > last && a <= 1.0);
            last = a;
        }
        assert!(uncertainty_amount(f64::MAX) > 0.99);
        // Unknown sigma on the legend scale counts as the whole range.
        assert!(
            uncertainty_amount(normalised_sigma(1.0, f64::NAN, 0.0, 10.0, Scale::Linear)) > 0.9
        );
    }

    #[test]
    fn wells_are_surer_than_estimates_by_the_same_scale() {
        // Groundwater depth legend 0..150 m: a well reading (0.5 m systematic error) against
        // an interpolated value (5 m).
        let well = uncertainty_amount(normalised_sigma(40.0, 0.5, 0.0, 150.0, Scale::Linear));
        let est = uncertainty_amount(normalised_sigma(40.0, 5.0, 0.0, 150.0, Scale::Linear));
        let model = uncertainty_amount(normalised_sigma(40.0, 1.2, 0.0, 150.0, Scale::Linear));
        assert!(well < model && model < est, "{well} {model} {est}");
    }

    #[test]
    fn log_sigma_is_relative() {
        // 30 percent on a log scale spanning three decades looks the same at 1 and 10 m3/s.
        let a = normalised_sigma(1.0, 0.3, 0.1, 100.0, Scale::Log);
        let b = normalised_sigma(10.0, 3.0, 0.1, 100.0, Scale::Log);
        assert!((a - b).abs() < 0.02, "{a} {b}");
    }

    #[test]
    fn desaturation_is_proportional_to_the_amount() {
        let base = [0.2, 0.6, 0.9];
        assert_eq!(displayed_color(base, 0.0), base);
        let grey = 0.299 * 0.2 + 0.587 * 0.6 + 0.114 * 0.9;
        let full = displayed_color(base, 1.0);
        let spread = |c: [f32; 3]| c.iter().fold(0.0f32, |m, v| m.max((v - grey).abs()));
        assert!(spread(full) < spread(displayed_color(base, 0.5)));
        assert!(spread(displayed_color(base, 0.5)) < spread(base));
    }

    #[test]
    fn hex_and_ramp() {
        assert_eq!(parse_hex("#ff0000"), Some([1.0, 0.0, 0.0]));
        assert_eq!(parse_hex("ff0000"), None);
        let ramp = [[0.0; 3], [0.5; 3], [1.0; 3]];
        assert_eq!(ramp_color(&ramp, 0.25), [0.25; 3]);
        assert_eq!(ramp_color(&ramp, 1.0), [1.0; 3]);
    }
}
