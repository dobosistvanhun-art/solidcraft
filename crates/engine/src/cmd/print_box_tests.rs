use serde_json::{Value, json};

use crate::Session;

fn run(s: &mut Session, id: &str, p: Value) -> Value {
    match s.execute(id, &p) {
        Ok(v) => v,
        Err(e) => panic!("{id} {p}: {e}"),
    }
}

/// The two bodies a box made, its body's and its lid's names.
fn made(r: &Value) -> (String, String) {
    let names: Vec<String> =
        r["created_bodies"].as_array().cloned().unwrap_or_default().iter().filter_map(|v| v.as_str().map(String::from)).collect();
    assert_eq!(names.len(), 2, "the box and its lid: {r}");
    (names[0].clone(), names[1].clone())
}

/// A body's measures: its volume and bounding box.
fn measure(s: &mut Session, body: &str) -> (f64, [f64; 3], [f64; 3]) {
    let m = run(s, "inspect.measure", json!({"bodies": [body]}));
    let b = &m["bodies"][0];
    let v = |k: &str, i: usize| b["bbox"][k][i].as_f64().unwrap_or(f64::NAN);
    (b["volume_mm3"].as_f64().unwrap_or(f64::NAN), [v("min", 0), v("min", 1), v("min", 2)], [v("max", 0), v("max", 1), v("max", 2)])
}

fn apart(s: &mut Session, a: &str, b: &str) {
    let i = run(s, "inspect.interference", json!({"bodies": [a, b]}));
    assert_eq!(i["interferences"].as_array().map(Vec::len), Some(0), "the box and its lid overlap: {i}");
    assert_eq!(i["unchecked"].as_array().map(Vec::len), Some(0), "{i}");
}

fn near(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

/// A hinged box: two closed bodies that never touch (every gap the clearance), within its
/// outside sizes but for the hinge behind its back wall.
#[test]
fn a_hinged_box_prints_in_one_piece() {
    let mut s = Session::default();
    let r = run(&mut s, "solid.print_box", json!({"size_x": 100, "size_y": 60, "size_z": 40}));
    let (body, lid) = made(&r);
    let (vb, lo, hi) = measure(&mut s, &body);
    let (vl, llo, lhi) = measure(&mut s, &lid);
    assert!(vb > 0.0 && vl > 0.0, "closed bodies: {vb} {vl}");
    assert!(near(lo[0], 0.0, 1e-6) && near(lo[1], 0.0, 1e-6) && near(lo[2], 0.0, 1e-6), "{lo:?}");
    assert!(near(hi[0], 100.0, 1e-6), "{hi:?}");
    // the knuckles stand behind the back wall: 2 × 3 mm and the clearance
    assert!(near(hi[1], 60.0 + 6.4, 1e-3), "{hi:?}");
    // the lid up from the parting line (19.8 mm), its knuckles round the axis 0.2 mm above it
    assert!(near(lhi[2], 40.0, 1e-6) && near(llo[2], 20.0 - 3.0, 1e-3), "{llo:?} {lhi:?}");
    apart(&mut s, &body, &lid);
}

/// Laid open, the lid turned over on its hinge lies on the bed beside the box (the parting line
/// at half the height): both print without supports.
#[test]
fn a_hinged_box_laid_open_lies_flat() {
    let mut s = Session::default();
    let r = run(&mut s, "solid.print_box", json!({"size_x": 80, "size_y": 50, "size_z": 30, "open": true, "snaps": 2}));
    let (body, lid) = made(&r);
    let (_, llo, lhi) = measure(&mut s, &lid);
    assert!(near(llo[2], 0.0, 1e-6), "the lid on the bed: {llo:?}");
    assert!(llo[1] > 50.0 && lhi[2] < 30.0, "behind the box, lower than it: {llo:?} {lhi:?}");
    apart(&mut s, &body, &lid);
}

/// A sliding lid runs in the grooves clear of the walls, flush with the top.
#[test]
fn a_sliding_lid_box_prints_in_one_piece() {
    let mut s = Session::default();
    let r = run(&mut s, "solid.print_box", json!({"size_x": 120, "size_y": 70, "size_z": 35, "lid": "sliding"}));
    let (body, lid) = made(&r);
    let (_, lo, hi) = measure(&mut s, &body);
    assert!(near(lo[0], 0.0, 1e-6) && near(hi[0], 120.0, 1e-6) && near(hi[1], 70.0, 1e-6) && near(hi[2], 35.0, 1e-6), "{lo:?} {hi:?}");
    let (_, _, lhi) = measure(&mut s, &lid);
    assert!(near(lhi[2], 35.0, 1e-6) && near(lhi[0], 120.0, 1e-6), "flush with the top and the open end: {lhi:?}");
    apart(&mut s, &body, &lid);
}

/// The sizes stay on the world axes whichever side the lid faces: the lid facing X, the hinge
/// on the short side, the box from its base to its base and sizes.
#[test]
fn the_lid_faces_the_side_asked() {
    let mut s = Session::default();
    let r =
        run(&mut s, "solid.print_box", json!({"size_x": 40, "size_y": 90, "size_z": 60, "top": "x", "hinge_side": "short", "base": [10, 20, 30]}));
    let (body, lid) = made(&r);
    let (_, lo, hi) = measure(&mut s, &body);
    let (_, llo, lhi) = measure(&mut s, &lid);
    // the lid at the +X end, the box below it
    assert!(near(lhi[0], 50.0, 1e-6) && llo[0] > 10.0 + 15.0, "{llo:?} {lhi:?}");
    assert!(near(lo[0], 10.0, 1e-6) && hi[0] < 50.0, "{lo:?} {hi:?}");
    // the hinge along the short side (Z, 60): the knuckles stick out along Y
    assert!(near(lo[2], 30.0, 1e-6) && near(hi[2], 90.0, 1e-6), "{lo:?} {hi:?}");
    assert!(lo[1] < 20.0 - 1.0 || hi[1] > 110.0 + 1.0, "the knuckles beside a long side across Y: {lo:?} {hi:?}");
    apart(&mut s, &body, &lid);
}

#[test]
fn a_box_too_small_for_its_wall_is_refused() {
    let mut s = Session::default();
    let e =
        s.execute("solid.print_box", &json!({"size_x": 30, "size_y": 30, "size_z": 30, "wall": 9})).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(e.contains("wall"), "{e}");
    let e = s.execute("solid.print_box", &json!({"size_x": 5, "size_y": 30, "size_z": 30})).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(e.contains("size"), "{e}");
}

/// Text can be drawn on the box: a sketch on the lid's top face stays attached (each face of the
/// box and the lid has a name), its letters cut into the lid, and still into its top when the box
/// is made taller and longer. (Sketching on a box's face used to be refused: "this face can't
/// keep an attachment".)
#[test]
fn text_on_the_lid_stays_on_it() {
    let lid_volume = |s: &mut Session| measure(s, "Body2").0;
    let mut s = Session::default();
    run(&mut s, "parameters.add", json!({"name": "h", "expression": "40 mm"}));
    run(&mut s, "parameters.add", json!({"name": "a", "expression": "100 mm"}));
    run(&mut s, "solid.print_box", json!({"size_x": "a", "size_y": 60, "size_z": "h"}));
    let plain = lid_volume(&mut s);
    run(&mut s, "sketch.create", json!({"plane": {"face": [50, 30, 40]}}));
    run(&mut s, "sketch.text", json!({"text": "DEVILS", "at": [10, 20], "height": 10}));
    run(&mut s, "sketch.finish", json!({}));
    let id = run(&mut s, "solid.extrude", json!({"distance": -1, "operation": "cut"}))["feature"].as_u64().unwrap_or(0);
    let letters = plain - lid_volume(&mut s);
    assert!(letters > 100.0, "the letters cut into the lid: {letters} mm³");
    run(&mut s, "parameters.change", json!({"name": "h", "expression": "55 mm"}));
    run(&mut s, "parameters.change", json!({"name": "a", "expression": "120 mm"}));
    assert!(s.model.result(id).is_some_and(|r| r.error.is_none()), "the cut still works");
    let mut fresh = Session::default();
    run(&mut fresh, "solid.print_box", json!({"size_x": 120, "size_y": 60, "size_z": 55}));
    let taken = measure(&mut fresh, "Body2").0 - lid_volume(&mut s);
    assert!((taken - letters).abs() < 0.01, "the same letters in the taller lid's top: {taken} against {letters} mm³");
    // the box's side too
    let mut s = Session::default();
    run(&mut s, "solid.print_box", json!({"size_x": 100, "size_y": 60, "size_z": 40}));
    let plain = measure(&mut s, "Body1").0;
    run(&mut s, "sketch.create", json!({"plane": {"face": [50, 0, 8]}}));
    run(&mut s, "sketch.text", json!({"text": "MC", "at": [0, 0], "height": 8}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"distance": -0.6, "operation": "cut"}));
    assert!(measure(&mut s, "Body1").0 < plain - 10.0, "letters cut into the box's front");
}
