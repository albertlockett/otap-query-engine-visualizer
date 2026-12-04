//! The JSON trace model.
//!
//! A [`Trace`] is what the visualizer renders: the query, its signal, and one expression tree
//! of [`TraceNode`]s. Each node carries its plan structure and, once evaluated, a
//! [`RuntimeResult`] describing what it produced on the sample batch.

use serde::Serialize;

/// A full planned-and-evaluated expression, ready to render.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trace {
    /// The query text the expression was parsed from.
    pub query: String,

    /// The signal the expression was planned for ("logs", "metrics", "traces", or "all").
    pub signal: String,

    /// The root of the expression tree.
    pub root: TraceNode,
}

/// One node in the expression tree.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceNode {
    /// Stable id, assigned in traversal order ("n0", "n1", ...).
    pub id: String,

    /// The `ScopedExpr` variant: "Eval", "JoinAndEval", "BitmapAnd", "BitmapOr", "BitmapNot".
    pub kind: String,

    /// Rendered `DataScope` for the node, when it has one (Eval nodes).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,

    /// Leaf evaluation detail, for Eval and JoinAndEval nodes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eval: Option<LeafDetail>,

    /// Child nodes.
    pub children: Vec<TraceNode>,

    /// What the node produced at runtime, if it was evaluated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runtime: Option<RuntimeResult>,
}

/// The leaf evaluation carried by an Eval or JoinAndEval node.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeafDetail {
    /// "DatafusionExpr" or "BatchEval".
    pub kind: String,

    /// The DataFusion logical expression text, for a DatafusionExpr leaf.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logical_expr: Option<String>,

    /// The short-circuit strategy, for a JoinAndEval node that has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub short_circuit: Option<String>,

    /// Whether children are forced into root row order before the join.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align_children_to_record: Option<bool>,
}

/// What a node produced when evaluated against the sample batch.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeResult {
    /// "array", "scalar", or "absent".
    pub result_kind: String,

    /// A short rendering of the value (truncated arrays, the scalar, or "absent").
    pub value_preview: String,

    /// Number of rows in an array result.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub row_count: Option<usize>,

    /// Number of rows that pass, for a boolean array result.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pass_count: Option<usize>,

    /// Summary of the id mask the node produced, when evaluated in id-mask mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id_mask: Option<IdMaskSummary>,
}

/// A compact view of an `IdMask`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdMaskSummary {
    /// "All", "None", "Some", or "NotSome".
    pub variant: String,

    /// The ids named by the mask, for "Some"/"NotSome".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ids: Option<Vec<u32>>,
}
