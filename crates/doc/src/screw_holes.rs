//! Holes for metric screws, from the standards' tables: the clearance hole of a bolt size in a
//! close, normal or loose fit (ISO 273), and the counterbore that sinks a socket head cap
//! screw's head (ISO 4762, DIN 974-1 row 1).

/// ISO 273 clearance holes: (nominal diameter, close, normal, loose), mm.
const CLEARANCE: &[(f64, f64, f64, f64)] = &[
    (1.6, 1.7, 1.8, 2.0),
    (2.0, 2.2, 2.4, 2.6),
    (2.5, 2.7, 2.9, 3.1),
    (3.0, 3.2, 3.4, 3.6),
    (4.0, 4.3, 4.5, 4.8),
    (5.0, 5.3, 5.5, 5.8),
    (6.0, 6.4, 6.6, 7.0),
    (8.0, 8.4, 9.0, 10.0),
    (10.0, 10.5, 11.0, 12.0),
    (12.0, 13.0, 13.5, 14.5),
    (14.0, 15.0, 15.5, 16.5),
    (16.0, 17.0, 17.5, 18.5),
    (20.0, 21.0, 22.0, 24.0),
    (24.0, 25.0, 26.0, 28.0),
    (30.0, 31.0, 33.0, 35.0),
    (36.0, 37.0, 39.0, 42.0),
    (42.0, 43.0, 45.0, 48.0),
    (48.0, 50.0, 52.0, 56.0),
    (56.0, 58.0, 62.0, 66.0),
    (60.0, 62.0, 66.0, 70.0),
    (64.0, 66.0, 70.0, 74.0),
];

/// The counterbore for an ISO 4762 socket head cap screw's head, DIN 974-1 row 1: (nominal
/// diameter, counterbore diameter, depth), mm. The depth is the head's height (the screw's
/// diameter) and an allowance, so the head sits just below the face.
const HEAD_COUNTERBORE: &[(f64, f64, f64)] = &[
    (3.0, 6.5, 3.4),
    (4.0, 8.0, 4.4),
    (5.0, 10.0, 5.4),
    (6.0, 11.0, 6.4),
    (8.0, 15.0, 8.6),
    (10.0, 18.0, 10.6),
    (12.0, 20.0, 12.6),
    (14.0, 24.0, 14.6),
    (16.0, 26.0, 16.6),
    (20.0, 33.0, 20.6),
    (24.0, 40.0, 24.8),
];

/// The fits of a clearance hole, closest first, as the commands name them.
pub const FITS: &[&str] = &["close", "normal", "loose"];

/// A bolt size's nominal diameter: `M6`, `m6`, `M6x1` (the pitch is not the hole's business).
fn nominal(size: &str) -> Option<f64> {
    let t = size.trim().trim_start_matches(['M', 'm']);
    t.split(['x', 'X', '×']).next()?.trim().replace(',', ".").parse().ok()
}

/// A bolt size as the dialogs list it: `M1.6`, `M6`.
fn name(d: f64) -> String {
    format!("M{d}")
}

/// Every bolt size with a clearance hole, smallest first.
pub fn clearance_sizes() -> Vec<String> {
    CLEARANCE.iter().map(|r| name(r.0)).collect()
}

/// The clearance hole of a bolt size in a fit (`close`/`fine`, `normal`/`medium`,
/// `loose`/`coarse`), mm.
pub fn clearance_diameter(size: &str, fit: &str) -> Option<f64> {
    let d = nominal(size)?;
    let row = CLEARANCE.iter().find(|r| (r.0 - d).abs() < 1e-9)?;
    match fit {
        "close" | "fine" => Some(row.1),
        "normal" | "medium" => Some(row.2),
        "loose" | "coarse" => Some(row.3),
        _ => None,
    }
}

/// The counterbore that sinks an ISO 4762 screw's head: (diameter, depth), mm; `None` for a size
/// the table has not (below M3, past M24).
pub fn head_counterbore(size: &str) -> Option<(f64, f64)> {
    let d = nominal(size)?;
    HEAD_COUNTERBORE.iter().find(|r| (r.0 - d).abs() < 1e-9).map(|r| (r.1, r.2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bolt_size_has_its_clearance_hole_and_head_counterbore() {
        assert_eq!(clearance_diameter("M6", "normal"), Some(6.6));
        assert_eq!(clearance_diameter("m8x1", "close"), Some(8.4));
        assert_eq!(clearance_diameter("M10", "loose"), Some(12.0));
        assert_eq!(clearance_diameter("M7", "normal"), None, "no such bolt in the table");
        assert_eq!(clearance_diameter("M6", "snug"), None);
        assert_eq!(head_counterbore("M6"), Some((11.0, 6.4)));
        assert_eq!(head_counterbore("M24"), Some((40.0, 24.8)));
        assert_eq!(head_counterbore("M2"), None);
        assert_eq!(clearance_sizes().first().map(String::as_str), Some("M1.6"));
        // each counterbore takes the head (ISO 4762: dk 1.5 to 1.7 × d) and the clearance hole
        for &(d, cb, depth) in HEAD_COUNTERBORE {
            let hole = clearance_diameter(&name(d), "loose").unwrap_or(f64::INFINITY);
            assert!(cb > 1.5 * d && cb > hole && depth > d, "M{d}: {cb} × {depth}");
        }
    }
}
