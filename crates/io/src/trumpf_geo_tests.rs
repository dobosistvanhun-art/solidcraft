#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use super::*;

/// A 100 × 50 plate: three straight sides, a counter-clockwise half circle on the right, a
/// Ø10 hole, and a marking line (type 25). Written the way TruTops writes a part.
const PLATE: &str = "#~1\n1.03\n1\n01.01.2025\n0 0 0\n100 50 0\n5000\n1\n0.001\n0\n1\n##~~\n#~11\n\n\nnone\nAC1018\n\
*BELEGT*\nSt37-20\n2.0\n##~~\n#~END\n#~3\n\nLASER\n\n0 0 1\n1 0 0 0\n0 1 0 0\n0 0 1 0\n0 0 0 1\n0 0 0\n100 50 0\n50 25 0\n5000\n\
1\n0\n0\n0\n0\n##~~\n#~31\nP\n1\n0 0 0\n|~\nP\n2\n75 0 0\n|~\nP\n3\n75 50 0\n|~\nP\n4\n0 50 0\n|~\nP\n5\n75 25 0\n|~\n\
P\n6\n20 25 0\n|~\nP\n7\n10 10 0\n|~\nP\n8\n40 10 0\n|~\n##~~\n#~33\n\n1 24 0\n1\n0 0 1\n0 0 0\n100 50 0\n50 25 0\n5000\n0\n##~~\n\
#~331\nLIN\n1 0\n1 2\n|~\nARC          0p123\n1 0\n5 2 3\n1\n|~\nLIN\n1 0\n3 4\n|~\nLIN\n1 0\n4 1\n|~\n##~~\n#~KONT_END\n\
#~33\n\n2 24 1\n0\n0 0 -1\n15 20 0\n25 30 0\n20 25 0\n78.5\n1\n##~~\n#~331\nCIR\n1 0\n6\n5.0\n|~\n##~~\n#~KONT_END\n\
#~33\n\n3 25 1\n0\n0 0 0\n10 10 0\n40 10 0\n0 0 0\n0\n1\n##~~\n#~331\nLIN\n3 0\n7 8\n|~\n##~~\n#~KONT_END\n#~END\n#~EOF\n";

#[test]
fn a_part_reads_as_lines_arcs_and_circles_with_cut_and_mark_apart() {
    assert!(looks_like_trumpf_geo(PLATE));
    let e = read_trumpf_geo(PLATE).unwrap();
    assert_eq!(e.len(), 6);
    let v = |x: f64, y: f64| Vec2::new(x, y);
    assert_eq!(e[0].geom, Geom2::Line(v(0.0, 0.0), v(75.0, 0.0)));
    // `1` runs counter-clockwise: from (75,0) round the right to (75,50).
    assert_eq!(e[1].geom, Geom2::Arc { c: v(75.0, 25.0), a: v(75.0, 0.0), b: v(75.0, 50.0) });
    assert_eq!(e[4].geom, Geom2::Circle(v(20.0, 25.0), 5.0));
    assert!(e[..5].iter().all(|x| x.kind == GeoContour::Cut));
    assert_eq!(e[5].kind, GeoContour::Mark);
    let dxf = geo_to_dxf(PLATE).unwrap();
    assert!(dxf.contains("GEO_CUT") && dxf.contains("GEO_MARK"));
    // The DXF reads back as the same six entities.
    assert_eq!(crate::read_dxf(&dxf).unwrap().len(), 6);
}

#[test]
fn a_clockwise_arc_is_turned_into_a_counter_clockwise_one() {
    let cw = PLATE.replace("5 2 3\n1\n", "5 3 2\n-1\n");
    let e = read_trumpf_geo(&cw).unwrap();
    // Clockwise from (75,50) to (75,0) is the same half circle as counter-clockwise the other way.
    assert_eq!(e[1].geom, Geom2::Arc { c: Vec2::new(75.0, 25.0), a: Vec2::new(75.0, 0.0), b: Vec2::new(75.0, 50.0) });
}

#[test]
fn a_sheet_program_places_its_parts_and_leaves_the_sheet_out() {
    // A sheet program: the sheet outline (*TAFEL*), then the plate turned by -90° and moved.
    let sheet = "#~1\n1.03\n#~3\n*TAFEL*\nLASER\n\n0 0 1\n1 0 0 0\n0 1 0 0\n0 0 1 0\n0 0 0 1\n##~~\n#~31\nP\n1\n0 0 0\n|~\nP\n2\n2000 0 0\n|~\n##~~\n\
#~33\n\n1 24 0\n##~~\n#~331\nLIN\n1 0\n1 2\n|~\n##~~\n#~KONT_END\n#~END\n";
    let placed = PLATE.replace("0 0 1\n1 0 0 0\n0 1 0 0\n0 0 1 0\n0 0 0 1\n", "0 0 1\n0 -1 0 0\n1 0 0 0\n0 0 1 0\n10 200 0 1\n");
    let text = format!("bereich Geo {{\n[DB_GEO]\n{sheet}{placed}");
    let e = read_trumpf_geo(&text).unwrap();
    assert_eq!(e.len(), 6, "the sheet outline is left out");
    // (75, 0) → x' = y + 10, y' = -x + 200.
    match &e[0].geom {
        Geom2::Line(a, b) => {
            assert!((a.x - 10.0).abs() < 1e-9 && (a.y - 200.0).abs() < 1e-9);
            assert!((b.x - 10.0).abs() < 1e-9 && (b.y - 125.0).abs() < 1e-9);
        }
        g => panic!("{g:?}"),
    }
}

#[test]
fn hostile_geo_text_is_an_error_never_a_panic() {
    for t in [
        "",
        "#~31\nP\n",
        "#~31\nP\nx\n1 2 3\n",
        "#~31\nP\n1\nNaN 2 0\n##~~",
        "#~331\nLIN\n1 0\n1 2\n|~\n##~~",
        "#~331\nARC\n1 0\n\n|~",
        "#~331\nCIR\n",
        "#~3\n#~33\n#~331\n",
        &"#~331\nLIN\n".repeat(1000),
    ] {
        let _ = read_trumpf_geo(t);
        let _ = geo_to_dxf(t);
    }
    assert!(geo_to_dxf("#~1\n#~31\n##~~\n").is_err(), "nothing to draw is an error");
    assert!(is_trumpf_geo_path("C:/x/Part.GEO") && is_trumpf_geo_path("a.tmt") && !is_trumpf_geo_path("a.dxf"));
}
