//! A box with a lid, printed in one piece ([`crate::FeatureKind::PrintBox`]).
//!
//! The box is made in its own frame — X along the hinge (a sliding lid: the way it slides), Y
//! across it, Z up to the lid, the lowest corner at the origin — and then turned so that its
//! sizes lie along the world X, Y and Z it was given, the lid facing `top`.
//!
//! - A hinged lid: the box is parted at a height; a lip of the box's inner wall reaches up into
//!   a rebate of the lid's, and press studs (a spherical cap on the lip, a hole in the lid's
//!   wall) keep it shut. The hinge is a row of knuckles behind the back wall, the box's on a pin
//!   that runs through the lid's, every gap the clearance: it prints closed and moves. With the
//!   parting at half the height (less half the clearance) the lid turned open lies flat beside
//!   the box, so the two print without supports.
//! - A sliding lid: a plate whose flange runs in grooves of the long walls and the closed end,
//!   out over the open end, flush with the top; a cap on the open end's wall clicks into a hole
//!   in the lid.

use solidcraft_geom::prelude::*;
use std::collections::BTreeMap;
use std::f64::consts::PI;

use solidcore_record::Vec3;
use solidcraft_kernel as kernel;
use solidcraft_kernel::{Body, BoolOp};

use crate::document::{BoxLid, BoxTop, FeatureKind};
use crate::eval::val;
use crate::expr::{Expr, Kind, Value};
use crate::{DocError, Result};

/// The default clearance between moving parts, mm.
pub const CLEARANCE: f64 = 0.4;
/// The default knuckle diameter, mm.
pub const HINGE: f64 = 6.0;
/// The lid's wall left between its edge and a press stud's hole, mm.
pub const STUD_EDGE: f64 = 2.0;

/// A box worked out from its feature's values.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    /// The outside sizes along the world X, Y and Z.
    pub size: [f64; 3],
    pub lid: BoxLid,
    pub top: BoxTop,
    pub hinge_short: bool,
    pub wall: f64,
    /// The parting line's height above the bottom (a hinged lid).
    pub split: Option<f64>,
    pub clearance: f64,
    pub hinge: f64,
    pub snaps: usize,
    pub open: bool,
}

fn bad<T>(m: impl Into<String>) -> Result<T> {
    Err(DocError::Invalid(m.into()))
}

/// The box a PrintBox feature makes and its base point (`None`: another feature).
pub(crate) fn spec(vals: &BTreeMap<String, Value>, kind: &FeatureKind) -> Result<Option<(Vec3, Spec)>> {
    let FeatureKind::PrintBox { base, size_x, size_y, size_z, lid, top, hinge_short, wall, split, clearance, hinge, snaps, open } = kind else {
        return Ok(None);
    };
    let opt = |e: &Option<Expr>, kind: Kind| -> Result<Option<f64>> { e.as_ref().map(|e| val(vals, e, kind)).transpose() };
    let snaps = match opt(snaps, Kind::Unitless)? {
        None => 1,
        Some(n) if n.is_finite() && (n - n.round()).abs() < 1e-6 && (0.0..=4.0).contains(&n) => n.round() as usize,
        Some(_) => return bad("the press studs must be a whole number from 0 to 4"),
    };
    let s = Spec {
        size: [val(vals, size_x, Kind::Length)?, val(vals, size_y, Kind::Length)?, val(vals, size_z, Kind::Length)?],
        lid: *lid,
        top: *top,
        hinge_short: *hinge_short,
        wall: val(vals, wall, Kind::Length)?,
        split: opt(split, Kind::Length)?,
        clearance: opt(clearance, Kind::Length)?.unwrap_or(CLEARANCE),
        hinge: opt(hinge, Kind::Length)?.unwrap_or(HINGE),
        snaps,
        open: *open,
    };
    Ok(Some((crate::eval::point(vals, base)?, s)))
}

/// The box in its own frame: length (along the hinge), width and height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub length: f64,
    pub width: f64,
    pub height: f64,
    /// The world axes of the frame's X, Y and Z, and whether its Y runs against its world axis
    /// (to keep the turn a rotation, not a mirror).
    pub axes: [usize; 3],
    pub y_flipped: bool,
}

impl Spec {
    /// The box's own frame in the world's.
    pub fn frame(&self) -> Frame {
        let k = match self.top {
            BoxTop::X => 0,
            BoxTop::Y => 1,
            BoxTop::Z => 2,
        };
        let (i, j) = match k {
            0 => (1, 2),
            1 => (0, 2),
            _ => (0, 1),
        };
        let (long, short) = if self.size[j] > self.size[i] { (j, i) } else { (i, j) };
        let (a, b) = if self.hinge_short { (short, long) } else { (long, short) };
        // the sign of the permutation (a, b, k): an odd one would mirror the box
        let even = matches!((a, b, k), (0, 1, 2) | (1, 2, 0) | (2, 0, 1));
        Frame { length: self.size[a], width: self.size[b], height: self.size[k], axes: [a, b, k], y_flipped: !even }
    }

    /// The parting line's height (a hinged lid): as given, else where the lid turned open lies
    /// on the bed.
    pub fn parting(&self) -> f64 {
        let h = self.frame().height;
        self.split.unwrap_or((h - self.clearance) / 2.0)
    }

    fn check(&self) -> Result<()> {
        let f = self.frame();
        for (v, name) in self.size.iter().zip(["X", "Y", "Z"]) {
            if !(v.is_finite() && (10.0..=2000.0).contains(v)) {
                return bad(format!("the box's size along {name} must be from 10 to 2000 mm"));
            }
        }
        let least = f.length.min(f.width).min(f.height);
        let g = self.clearance;
        if !(g.is_finite() && (0.1..=1.5).contains(&g)) {
            return bad("the clearance must be from 0.1 to 1.5 mm");
        }
        let t = self.wall;
        let thinnest = if self.lid == BoxLid::Hinged { 1.2 + g } else { 1.2 };
        if !(t.is_finite() && t >= thinnest && t <= least / 4.0) {
            return bad(format!("the wall must be from {thinnest:.1} mm to a quarter of the box's smallest size ({:.1} mm)", least / 4.0));
        }
        if !(self.hinge.is_finite() && (3.0..=30.0).contains(&self.hinge)) {
            return bad("the hinge diameter must be from 3 to 30 mm");
        }
        Ok(())
    }

    /// The box and its lid, placed at `base`.
    pub fn bodies(&self, base: Vec3) -> Result<Vec<Body>> {
        self.check()?;
        let f = self.frame();
        let local = match self.lid {
            BoxLid::Hinged => hinged(self, &f)?,
            BoxLid::Sliding => sliding(self, &f)?,
        };
        let m = placement(&f, base);
        local.iter().map(|b| Ok(kernel::transform_matrix(b, m)?)).collect()
    }
}

/// Each face's name in a box's or lid's body (`part`: `box` or `lid`), so that a sketch on it
/// (text on the lid) stays attached through every rebuild. A flat face is named by the way it
/// faces and its place among the faces facing that way, outermost first (`lid_pz0` is the lid's
/// top); pieces on one plane, and curved faces, are told apart by their order in the body.
pub(crate) fn roles(part: &str, body: &Body) -> Vec<Vec<String>> {
    let n = body.face_count();
    // (direction label, offset along it) of each flat face
    let flat: Vec<Option<(String, f64)>> = (0..n)
        .map(|i| {
            let plane = body.planar_face(i)?;
            let k = plane.normal();
            let axes = [(k.x, "x"), (k.y, "y"), (k.z, "z")];
            let label = axes.iter().find_map(|(c, a)| {
                if (*c - 1.0).abs() < 1e-9 {
                    Some(format!("p{a}"))
                } else if (*c + 1.0).abs() < 1e-9 {
                    Some(format!("n{a}"))
                } else {
                    None
                }
            })?;
            Some((label, plane.origin.dot(k)))
        })
        .collect();
    let mut names = vec![String::new(); n];
    for i in 0..n {
        let Some((label, offset)) = &flat[i] else {
            // the curved faces before this one
            let curved = flat[..i].iter().filter(|f| f.is_none()).count();
            names[i] = format!("{part}_c{curved}");
            continue;
        };
        let same: Vec<f64> = flat.iter().flatten().filter(|(l, _)| l == label).map(|(_, o)| *o).collect();
        let mut planes: Vec<f64> = Vec::new();
        for o in same {
            if !planes.iter().any(|p| (p - o).abs() < 1e-6) {
                planes.push(o);
            }
        }
        planes.sort_by(|a, b| b.total_cmp(a));
        let rank = planes.iter().position(|p| (p - offset).abs() < 1e-6).unwrap_or(0);
        // the pieces on this plane before this one
        let piece = (0..i).filter(|j| flat[*j].as_ref().is_some_and(|(l, o)| l == label && (o - offset).abs() < 1e-6)).count();
        names[i] = if piece == 0 { format!("{part}_{label}{rank}") } else { format!("{part}_{label}{rank}_{piece}") };
    }
    names.into_iter().map(|n| vec![n]).collect()
}

/// The matrix (row vectors) from the box's frame to the world.
fn placement(f: &Frame, base: Vec3) -> [[f64; 4]; 4] {
    let unit = |i: usize, s: f64| {
        let mut r = [0.0; 4];
        r[i] = s;
        r
    };
    let sy = if f.y_flipped { -1.0 } else { 1.0 };
    let mut t = [base.x, base.y, base.z, 1.0];
    if f.y_flipped {
        t[f.axes[1]] += f.width;
    }
    [unit(f.axes[0], 1.0), unit(f.axes[1], sy), unit(f.axes[2], 1.0), t]
}

fn cuboid(lo: [f64; 3], hi: [f64; 3]) -> Result<Body> {
    Ok(kernel::box_solid(Vec3::new(lo[0], lo[1], lo[2]), Vec3::new(hi[0], hi[1], hi[2]))?)
}

fn cut(a: &Body, tools: &[Body], what: &str) -> Result<Body> {
    if tools.is_empty() {
        return Ok(a.clone());
    }
    let refs: Vec<&Body> = tools.iter().collect();
    let tool = kernel::union_all(&refs)?;
    match kernel::boolean(a, &tool, BoolOp::Cut)? {
        Some(b) => Ok(b),
        None => bad(format!("the box's {what} came out empty")),
    }
}

fn join(parts: &[Body]) -> Result<Body> {
    let refs: Vec<&Body> = parts.iter().collect();
    Ok(kernel::union_all(&refs)?)
}

/// A spherical cap of base radius `a` and height `h` on a plane face: the sphere's part beyond
/// the face, and 0.3 mm into it so that it joins. `at` is the base's centre; the cap stands out
/// along the frame's axis `axis` (0, 1, 2), its way `sign` (±1).
fn cap(at: Vec3, axis: usize, sign: f64, a: f64, h: f64) -> Result<Body> {
    let r = (a * a + h * h) / (2.0 * h);
    let mut out = [0.0; 3];
    out[axis] = sign;
    let out = Vec3::new(out[0], out[1], out[2]);
    let sphere = kernel::sphere(at + out * (h - r), r)?;
    let c = at - out * 0.3;
    let e = r + 1.0;
    let mut lo = [c.x - e, c.y - e, c.z - e];
    let mut hi = [c.x + e, c.y + e, c.z + e];
    let mid = [c.x, c.y, c.z][axis];
    if sign > 0.0 {
        lo[axis] = mid;
    } else {
        hi[axis] = mid;
    }
    let half = cuboid(lo, hi)?;
    match kernel::boolean(&sphere, &half, BoolOp::Intersect)? {
        Some(b) => Ok(b),
        None => bad("a press stud came out empty"),
    }
}

/// A press stud's cap: its base radius and height for a clearance (it stands half a millimetre
/// into its hole beyond the gap).
fn stud(g: f64) -> (f64, f64) {
    (1.5, g + 0.5)
}

/// Where the press studs stand along the box: evenly, each in the middle of its share.
fn stud_places(length: f64, n: usize) -> Vec<f64> {
    (0..n).map(|k| length * (k as f64 + 0.5) / n as f64).collect()
}

/// The hinged box and its lid, in the box's frame.
fn hinged(s: &Spec, f: &Frame) -> Result<Vec<Body>> {
    let (l, w, h) = (f.length, f.width, f.height);
    let (t, g) = (s.wall, s.clearance);
    let p = s.parting();
    // the lid's wall below the rebate, and the box's lip: halves of the wall less the gap
    let to = (t - g) / 2.0;
    let (a, sh) = stud(g);
    // a stud's centre above the parting: its hole STUD_EDGE above the lid's edge, the lip
    // 0.4 mm above the stud
    let zc = p + g + STUD_EDGE + a + g;
    let lip = if s.snaps > 0 { zc - p + a + 0.4 } else { 3.0 };
    if p < t + 1.5 {
        return bad(format!("the parting height must be at least {:.1} mm (the wall and 1.5 mm)", t + 1.5));
    }
    if p + lip + g > h - t - 0.4 {
        return bad(format!("the lid is too shallow for its {lip:.1} mm lip: the parting height may be at most {:.1} mm", h - t - 0.4 - lip - g));
    }
    // the hinge: its axis behind the back wall, at the parting line
    let r = s.hinge / 2.0;
    let pin = 0.45 * r;
    let ya = w + r + g;
    let za = p + g / 2.0;
    if za - r < 0.0 || za + r > h {
        return bad(format!("the hinge ({:.1} mm) does not fit beside the parting line", s.hinge));
    }
    let margin = t.max(0.08 * l);
    let (x0, x1) = (margin, l - margin);
    let span = x1 - x0;
    let n = (((span / 10.0).round() as usize) | 1).clamp(3, 9);
    let seg = (span - (n - 1) as f64 * g) / n as f64;
    if seg < 2.0 {
        return bad("the box is too short for its hinge");
    }
    let knuckle = |i: usize| (x0 + i as f64 * (seg + g), x0 + i as f64 * (seg + g) + seg);

    // the box: its shell, the lip, the knuckles with their leaves, the pin, the studs
    let shell = join(&[cuboid([0.0, 0.0, 0.0], [l, w, p])?, cuboid([to + g, to + g, p - 1.0], [l - to - g, w - to - g, p + lip])?])?;
    let shell = cut(&shell, &[cuboid([t, t, t], [l - t, w - t, p + lip + 1.0])?], "inside")?;
    let mut parts = vec![shell];
    for i in (0..n).step_by(2) {
        let (xa, xb) = knuckle(i);
        parts.push(kernel::cylinder(Vec3::new(xa, ya, za), Vec3::X, r, xb - xa)?);
        parts.push(cuboid([xa, w - t / 2.0, za - r], [xb, ya, p])?);
    }
    parts.push(kernel::cylinder(Vec3::new(x0, ya, za), Vec3::X, pin, span)?);
    for x in stud_places(l, s.snaps) {
        parts.push(cap(Vec3::new(x, to + g, zc), 1, -1.0, a, sh)?);
    }
    let body = join(&parts)?;

    // the lid: its shell less the inside and the rebate, the knuckles with their leaves, bored
    // for the pin, the studs' holes
    let shell = cuboid([0.0, 0.0, p + g], [l, w, h])?;
    let shell =
        cut(&shell, &[cuboid([t, t, p + g - 1.0], [l - t, w - t, h - t])?, cuboid([to, to, p + g - 1.0], [l - to, w - to, p + lip + g])?], "lid")?;
    let mut parts = vec![shell];
    for i in (1..n).step_by(2) {
        let (xa, xb) = knuckle(i);
        parts.push(kernel::cylinder(Vec3::new(xa, ya, za), Vec3::X, r, xb - xa)?);
        parts.push(cuboid([xa, w - to / 2.0, p + g], [xb, ya, za + r])?);
    }
    let lid = join(&parts)?;
    let mut holes = vec![kernel::cylinder(Vec3::new(x0 - 1.0, ya, za), Vec3::X, pin + g, span + 2.0)?];
    for x in stud_places(l, s.snaps) {
        holes.push(kernel::cylinder(Vec3::new(x, -1.0, zc), Vec3::Y, a + g, to + 1.5)?);
    }
    let mut lid = cut(&lid, &holes, "lid")?;
    if s.open {
        // turned over on its hinge
        lid = kernel::transform(&lid, Vec3::ZERO, Vec3::new(0.0, ya, za), Vec3::X, PI)?;
    }
    Ok(vec![body, lid])
}

/// The box with a sliding lid and the lid, in the box's frame.
fn sliding(s: &Spec, f: &Frame) -> Result<Vec<Body>> {
    let (l, w, h) = (f.length, f.width, f.height);
    let (t, g) = (s.wall, s.clearance);
    // the lid: a flange in the grooves under a plate between the walls, flush with the top
    let tl = (1.5 * t).max(2.4);
    let flange = tl / 2.0;
    let zg = h - tl - g;
    if zg < t + 2.0 {
        return bad("the box is too low for a sliding lid");
    }
    let body = cut(
        &cuboid([0.0, 0.0, 0.0], [l, w, h])?,
        &[
            cuboid([t, t, t], [l - t, w - t, h + 1.0])?,
            // the grooves, in the long walls and the closed end, open at the other end
            cuboid([t / 2.0, t / 2.0, zg], [l + 1.0, w - t / 2.0, zg + flange + 2.0 * g])?,
            // the open end's wall, down to the grooves
            cuboid([l - t - 1.0, t, zg], [l + 1.0, w - t, h + 1.0])?,
        ],
        "box",
    )?;
    let lid = join(&[
        cuboid([t / 2.0 + g, t / 2.0 + g, zg + g], [l, w - t / 2.0 - g, zg + g + flange])?,
        cuboid([t + g, t + g, zg + g + flange - 0.5], [l, w - t - g, h])?,
    ])?;
    let (body, lid) = if s.snaps > 0 {
        // a detent: a cap on the open end's wall, a hole in the lid it clicks into (the lid
        // rides up out of its grooves' play over it)
        let a = (t / 2.0 - 0.2).min(1.2);
        let at = Vec3::new(l - t / 2.0, w / 2.0, zg);
        let body = join(&[body, cap(at, 2, 1.0, a, 2.0 * g + 0.3)?])?;
        let lid = cut(&lid, &[kernel::cylinder(at - Vec3::Z, Vec3::Z, a + g, h - zg + 2.0)?], "lid")?;
        (body, lid)
    } else {
        (body, lid)
    };
    let lid = if s.open {
        // beside the box, on the bed
        kernel::transform(&lid, Vec3::new(0.0, w + 5.0 - (t / 2.0 + g), -(zg + g)), Vec3::ZERO, Vec3::X, 0.0)?
    } else {
        lid
    };
    Ok(vec![body, lid])
}
