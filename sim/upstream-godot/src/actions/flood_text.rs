//! What a flood cost, in words: an amount that would round to 0 million EUR stands in thousand EUR, and a flood without damage says so.

/// Amount with its unit; `None` when it rounds to nothing in thousand EUR.
fn amount(meur: f64) -> Option<String> {
    if meur >= 0.9995 {
        Some(format!("{meur:.0} million EUR"))
    } else if meur >= 0.0005 {
        Some(format!("{:.0} thousand EUR", 1e3 * meur))
    } else {
        None
    }
}

/// Sentence on the damage of a flood and what the water fund pays of it.
pub(super) fn damage(damage_meur: f64, fund_meur: f64) -> String {
    match (amount(damage_meur), amount(fund_meur)) {
        (None, _) => "No damage arose.".into(),
        (Some(damage), None) => {
            format!("Damage {damage} across the region; nothing of it falls to the water fund.")
        }
        (Some(damage), Some(fund)) => {
            format!("Damage {damage} across the region; the water fund pays {fund} for repairs.")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::damage;

    #[test]
    fn a_small_damage_is_not_rounded_to_zero() {
        assert_eq!(
            damage(5.2, 1.0),
            "Damage 5 million EUR across the region; the water fund pays 1 million EUR for repairs."
        );
        assert_eq!(
            damage(0.32, 0.08),
            "Damage 320 thousand EUR across the region; the water fund pays 80 thousand EUR for repairs."
        );
        assert_eq!(damage(0.0, 0.0), "No damage arose.");
        for (d, f) in [(1.2, 0.0), (0.9996, 0.4), (0.0006, 0.0001), (0.0004, 0.0)] {
            assert!(!damage(d, f).contains(" 0 "), "{}", damage(d, f));
        }
    }
}
