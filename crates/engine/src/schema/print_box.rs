//! The contract of `solid.print_box` (`cmd/print_box.rs`): a box with a lid, printed in one
//! piece — its outside sizes, the side its lid faces, the lid hinged (knuckle hinge, press studs)
//! or sliding in grooves.

use schemars::JsonSchema;
use serde::Deserialize;

use super::types::{FeatureCommon, LengthExpr, NumberExpr, PointExpr3, feature_common, present};

/// A box's lid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum LidParam {
    /// Hinged on a side, held shut by press studs (the default).
    Hinged,
    /// Sliding in grooves of the walls, out at one end.
    Sliding,
}

/// The world axis a box's lid faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum TopParam {
    X,
    Y,
    /// The default.
    Z,
}

/// The side a box's hinge runs along (a sliding lid: the way it slides).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum HingeSideParam {
    /// The longer side (the default).
    Long,
    /// The shorter side.
    Short,
}

/// Add a box with a lid to print in one piece: two bodies, the box and its lid. A hinged lid
/// prints closed on a print-in-place knuckle hinge and press studs keep it shut; a sliding lid
/// runs in grooves and clicks shut on a detent.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct PrintBoxParams {
    /// The outside size along the world X.
    pub size_x: LengthExpr,
    /// The outside size along the world Y.
    pub size_y: LengthExpr,
    /// The outside size along the world Z.
    pub size_z: LengthExpr,
    /// Hinged (default) or sliding.
    #[serde(default)]
    pub lid: Option<LidParam>,
    /// The world axis the lid faces. Default: z.
    #[serde(default)]
    pub top: Option<TopParam>,
    /// The side the hinge runs along. Default: long.
    #[serde(default)]
    pub hinge_side: Option<HingeSideParam>,
    /// The wall's thickness (the bottom's and the lid's too). Default 2.4 mm.
    #[serde(default)]
    pub wall: Option<LengthExpr>,
    /// A hinged lid: the parting line's height above the bottom. Default: half the box (less
    /// half the clearance), where the lid laid open lies flat beside it.
    #[serde(default)]
    pub split: Option<LengthExpr>,
    /// The gap between parts that move. Default 0.4 mm.
    #[serde(default)]
    pub clearance: Option<LengthExpr>,
    /// The hinge knuckles' diameter. Default 6 mm.
    #[serde(default)]
    pub hinge: Option<LengthExpr>,
    /// How many press studs keep a hinged lid shut (0…4, default 1); a sliding lid's detent (0: none).
    #[serde(default)]
    pub snaps: Option<NumberExpr>,
    /// The lid laid open for printing: a hinged one turned over on its hinge, a sliding one
    /// beside the box. Default false.
    #[serde(default)]
    pub open: Option<bool>,
    /// The box's lowest corner. Default: the origin.
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    #[schemars(with = "PointExpr3")]
    pub base: Option<PointExpr3>,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: FeatureCommon,
}
