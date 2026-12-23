//! TRUMPF TruTops GEO part files (`.geo`) and the geometry of TruTops Laser sheet programs
//! (`.tmt`), read as 2D drawings. The format is text: each part (`#~3`) has its own point table
//! (`#~31`, `P` / id / `x y z`) and contours (`#~33` header, `#~331` elements). An element is
//! `LIN` (two point ids), `ARC` (centre, start, end ids, then `1` counter-clockwise or `-1`
//! clockwise) or `CIR` (centre id, then the radius). A contour of type 24 is cut; type 25 is
//! not cut (marking, engraving, bend lines). A sheet program places each part with a 4×4 matrix
//! (row vectors, translation in the last row); its sheet outline (`*TAFEL*`) and its cutting
//! paths (`#~332` and on) are left out.
//!
//! The reader is for the shape: technology, material and the cutting order are not kept.

use crate::sketch2d::Geom2;
use crate::{IoError, Result};
use solidcore_record::Vec2;

/// The most entities one file may give, so a hostile file cannot make the import endless.
const MAX_ENTITIES: usize = 2_000_000;

/// Which kind of contour an entity came from: what it is for on the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeoContour {
    /// Type 24: cut (white in TruTops).
    Cut,
    /// Type 25: not cut, such as marking, engraving and bend lines (yellow in TruTops).
    Mark,
    /// Any other type, with its number.
    Other(u32),
}

impl GeoContour {
    fn from_type(t: u32) -> GeoContour {
        match t {
            24 => GeoContour::Cut,
            25 => GeoContour::Mark,
            n => GeoContour::Other(n),
        }
    }

    /// The DXF layer the entity goes on.
    pub fn layer(self) -> String {
        match self {
            GeoContour::Cut => "GEO_CUT".into(),
            GeoContour::Mark => "GEO_MARK".into(),
            GeoContour::Other(n) => format!("GEO_{n}"),
        }
    }
}

/// One entity of a GEO file, in millimetres.
#[derive(Clone, Debug, PartialEq)]
pub struct GeoEntity {
    pub kind: GeoContour,
    pub geom: Geom2,
}

/// Whether a file name is a TRUMPF GEO part or TruTops sheet program, by its extension.
pub fn is_trumpf_geo_path(path: &str) -> bool {
    std::path::Path::new(path).extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("geo") || e.eq_ignore_ascii_case("tmt"))
}

/// Whether text looks like a GEO file (or holds GEO data, as a sheet program does).
pub fn looks_like_trumpf_geo(text: &str) -> bool {
    text.lines().take(40).any(|l| l.trim_start().starts_with("#~1")) && text.contains("#~31")
}

/// A part's placement: `p · M` with row vectors, so `x' = x·m00 + y·m10 + m30`.
#[derive(Clone, Copy, Debug)]
struct Place {
    m: [[f64; 2]; 3],
}

impl Place {
    const IDENTITY: Place = Place { m: [[1.0, 0.0], [0.0, 1.0], [0.0, 0.0]] };

    fn apply(&self, p: Vec2) -> Vec2 {
        let [r0, r1, t] = self.m;
        Vec2::new(p.x * r0[0] + p.y * r1[0] + t[0], p.x * r0[1] + p.y * r1[1] + t[1])
    }

    /// A mirroring placement turns arcs the other way round.
    fn mirrors(&self) -> bool {
        let [r0, r1, _] = self.m;
        r0[0] * r1[1] - r0[1] * r1[0] < 0.0
    }
}

/// The numbers on a line (the first `n` whitespace-separated ones), if they all parse and are finite.
fn numbers(line: &str, n: usize) -> Option<Vec<f64>> {
    let v: Vec<f64> = line.split_whitespace().take(n).map(str::parse::<f64>).collect::<std::result::Result<_, _>>().ok()?;
    (v.len() == n && v.iter().all(|x| x.is_finite())).then_some(v)
}

/// The keyword of a line: its first token (TruTops writes object addresses after some).
fn keyword(line: &str) -> &str {
    line.split_whitespace().next().unwrap_or("")
}

fn bad(line: usize, what: &str) -> IoError {
    IoError::Invalid(format!("GEO line {}: {what}", line + 1))
}

/// Read the entities of a GEO file or a TruTops sheet program.
pub fn read_trumpf_geo(text: &str) -> Result<Vec<GeoEntity>> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let line = |i: usize| lines.get(i).copied().unwrap_or("");
    let mut out = Vec::new();
    let mut points: std::collections::HashMap<i64, Vec2> = std::collections::HashMap::new();
    let mut place = Place::IDENTITY;
    let mut skip_part = false;
    let mut kind = GeoContour::Cut;
    let mut i = 0;
    while i < lines.len() {
        match keyword(line(i)) {
            // A part: its name, then the machine, a blank line, the normal and the 4×4 placement.
            "#~3" => {
                let name = line(i + 1);
                skip_part = name.eq_ignore_ascii_case("*TAFEL*");
                points.clear();
                // The four matrix rows are the first four lines of four numbers after the normal.
                let rows: Vec<Vec<f64>> = (i + 1..(i + 12).min(lines.len())).filter_map(|j| numbers(line(j), 4)).take(4).collect();
                place = match rows.as_slice() {
                    [r0, r1, _, t] => Place {
                        m: [
                            [r0.first().copied().unwrap_or(1.0), r0.get(1).copied().unwrap_or(0.0)],
                            [r1.first().copied().unwrap_or(0.0), r1.get(1).copied().unwrap_or(1.0)],
                            [t.first().copied().unwrap_or(0.0), t.get(1).copied().unwrap_or(0.0)],
                        ],
                    },
                    _ => Place::IDENTITY,
                };
                i += 1;
            }
            // The point table: P, id, x y z, |~ … until ##~~.
            "#~31" => {
                i += 1;
                while i < lines.len() && line(i) != "##~~" {
                    if keyword(line(i)) == "P" {
                        let id = line(i + 1).parse::<i64>().map_err(|_| bad(i + 1, "a point without an id"))?;
                        let xy = numbers(line(i + 2), 2).ok_or_else(|| bad(i + 2, "a point without coordinates"))?;
                        let (x, y) = (xy.first().copied().unwrap_or(0.0), xy.get(1).copied().unwrap_or(0.0));
                        points.insert(id, place.apply(Vec2::new(x, y)));
                        i += 3;
                    } else {
                        i += 1;
                    }
                }
            }
            // A contour's header: its second line holds the number, the type and a flag.
            "#~33" => {
                let t = line(i + 2).split_whitespace().nth(1).and_then(|t| t.parse::<u32>().ok()).unwrap_or(24);
                kind = GeoContour::from_type(t);
                i += 1;
            }
            // The contour's geometry.
            "#~331" => {
                i += 1;
                while i < lines.len() && line(i) != "##~~" {
                    let k = keyword(line(i));
                    let pt = |id: Option<&str>, at: usize| -> Result<Vec2> {
                        let id = id.and_then(|s| s.parse::<i64>().ok()).ok_or_else(|| bad(at, "a point id is missing"))?;
                        points.get(&id).copied().ok_or_else(|| bad(at, &format!("point {id} is not in the part's point table")))
                    };
                    let refs: Vec<&str> = line(i + 2).split_whitespace().collect();
                    let geom = match k {
                        "LIN" => {
                            let (a, b) = (pt(refs.first().copied(), i + 2)?, pt(refs.get(1).copied(), i + 2)?);
                            i += 3;
                            Some(Geom2::Line(a, b))
                        }
                        "ARC" => {
                            let (c, a, b) = (pt(refs.first().copied(), i + 2)?, pt(refs.get(1).copied(), i + 2)?, pt(refs.get(2).copied(), i + 2)?);
                            let dir = line(i + 3).parse::<i32>().map_err(|_| bad(i + 3, "an arc without its direction"))?;
                            i += 4;
                            // Geom2's arcs run counter-clockwise; a mirroring placement turns them over.
                            let ccw = (dir >= 0) != place.mirrors();
                            Some(if ccw { Geom2::Arc { c, a, b } } else { Geom2::Arc { c, a: b, b: a } })
                        }
                        "CIR" => {
                            let c = pt(refs.first().copied(), i + 2)?;
                            let r = numbers(line(i + 3), 1)
                                .and_then(|v| v.first().copied())
                                .filter(|r| *r > 0.0)
                                .ok_or_else(|| bad(i + 3, "a circle without a radius"))?;
                            i += 4;
                            // A placement only turns and moves, so the radius stays.
                            Some(Geom2::Circle(c, r))
                        }
                        _ => {
                            i += 1;
                            None
                        }
                    };
                    if let Some(geom) = geom
                        && !skip_part
                    {
                        if out.len() >= MAX_ENTITIES {
                            return Err(IoError::Invalid("the GEO file has too many entities".into()));
                        }
                        out.push(GeoEntity { kind, geom });
                    }
                }
            }
            _ => i += 1,
        }
    }
    Ok(out)
}

/// A GEO file (or the parts of a sheet program) as ASCII DXF text, in millimetres: cut contours
/// on layer `GEO_CUT`, marking / engraving / bend lines on `GEO_MARK`.
pub fn geo_to_dxf(text: &str) -> Result<String> {
    let entities = read_trumpf_geo(text)?;
    if entities.is_empty() {
        return Err(IoError::Invalid("the GEO file has no lines, arcs or circles".into()));
    }
    let layers: Vec<String> = entities.iter().map(|e| e.kind.layer()).collect();
    let pairs: Vec<(&str, Geom2)> = layers.iter().zip(entities).map(|(l, e)| (l.as_str(), e.geom)).collect();
    Ok(crate::write_dxf_entities(&pairs, 4))
}

#[cfg(test)]
#[path = "trumpf_geo_tests.rs"]
mod tests;
