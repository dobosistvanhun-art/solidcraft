//! A box with a lid, printed in one piece ([`solidcraft_doc::print_box`]).

use serde_json::Value;
use solidcore_record::Vec3;
use solidcraft_doc::expr::{Expr, Kind};
use solidcraft_doc::{BoxLid, BoxTop, FeatureKind};

use super::CommandSpec;
use super::features::{add_feature, check_expr, point_param};
use crate::params::{bad, bool_, expr, str_};
use crate::schema::features::FeatureResult;
use crate::schema::print_box::PrintBoxParams;
use crate::schema::{TypedContract, output_schema_for};
use crate::{Result, Session};

const CONTRACT: TypedContract<PrintBoxParams> = TypedContract::new();

pub static COMMANDS: &[CommandSpec] = &[CommandSpec::new("solid.print_box", "Box with Lid", crate::checked!("solid.print_box", print_box))
    .at("SOLID", "CREATE")
    .icon("box")
    .contract(&CONTRACT)
    .output(output_schema_for::<FeatureResult>)
    .params(
        "size_x, size_y, size_z (outside, along the world axes); lid?: hinged (default) | sliding; top? (x | y | z, default z: \
         the axis the lid faces); hinge_side?: long (default) | short (a sliding lid: the way it slides); wall? (default 2.4 mm); \
         split? (a hinged lid: the parting line's height, default half the box); clearance? (default 0.4 mm); hinge? (knuckle \
         diameter, default 6 mm); snaps? (press studs 0…4, default 1; a sliding lid's detent); open?: bool (laid open for \
         printing); base? (the lowest corner), name? — two bodies, the box and its lid, printed in one piece",
    )];

fn given(s: &Session, p: &Value, key: &str, kind: Kind, cmd: &str) -> Result<Option<Expr>> {
    match expr(p, key).filter(|e| !e.trim().is_empty()) {
        Some(e) => {
            check_expr(s, &e, kind, cmd, key)?;
            Ok(Some(e))
        }
        None => Ok(None),
    }
}

fn needed(s: &Session, p: &Value, key: &str, kind: Kind, cmd: &str) -> Result<Expr> {
    given(s, p, key, kind, cmd)?.ok_or_else(|| bad(cmd, format!("give the `{key}`")))
}

fn print_box(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "solid.print_box";
    let l = Kind::Length;
    let word = |k: &str| str_(p, k).map(|v| v.trim().to_ascii_lowercase()).filter(|v| !v.is_empty());
    let lid = match word("lid").as_deref() {
        None | Some("hinged") => BoxLid::Hinged,
        Some("sliding") => BoxLid::Sliding,
        Some(o) => return Err(bad(cmd, format!("unknown lid `{o}` (hinged or sliding)"))),
    };
    let top = match word("top").as_deref() {
        Some("x") => BoxTop::X,
        Some("y") => BoxTop::Y,
        None | Some("z") => BoxTop::Z,
        Some(o) => return Err(bad(cmd, format!("unknown top `{o}` (x, y or z)"))),
    };
    let hinge_short = match word("hinge_side").as_deref() {
        None | Some("long") => false,
        Some("short") => true,
        Some(o) => return Err(bad(cmd, format!("unknown hinge side `{o}` (long or short)"))),
    };
    let kind = FeatureKind::PrintBox {
        base: point_param(s, p, "base", cmd)?.unwrap_or_else(|| solidcraft_doc::point_expr(Vec3::ZERO)),
        size_x: needed(s, p, "size_x", l, cmd)?,
        size_y: needed(s, p, "size_y", l, cmd)?,
        size_z: needed(s, p, "size_z", l, cmd)?,
        lid,
        top,
        hinge_short,
        wall: given(s, p, "wall", l, cmd)?.unwrap_or_else(|| Expr::new("2.4 mm")),
        split: given(s, p, "split", l, cmd)?,
        clearance: given(s, p, "clearance", l, cmd)?,
        hinge: given(s, p, "hinge", l, cmd)?,
        snaps: given(s, p, "snaps", Kind::Unitless, cmd)?,
        open: bool_(p, "open").unwrap_or(false),
    };
    add_feature(s, p, kind)
}

#[cfg(test)]
#[path = "print_box_tests.rs"]
mod tests;
