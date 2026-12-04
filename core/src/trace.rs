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

    /// An evaluation error, if the plan built but running it failed. The tree still shows the
    /// plan structure and whatever runtime was captured before the error.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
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

    /// Whether this is the node whose evaluation failed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub failed: bool,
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

    /// Projection and evaluation flags, for a DatafusionExpr leaf.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<LeafOptions>,

    /// The short-circuit strategy, for a JoinAndEval node that has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub short_circuit: Option<String>,

    /// Whether children are forced into root row order before the join, for a JoinAndEval node.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align_children_to_record: Option<bool>,

    /// Whether a null placeholder stands in for a child that evaluates to absent, for a
    /// JoinAndEval node.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_null_children: Option<bool>,
}

/// Projection and evaluation flags of a DatafusionExpr leaf.
///
/// These are the switches the planner sets per node that change how the expression reads its
/// batch and handles absent data. They are the properties most likely to explain a surprising
/// result, so they are surfaced on every leaf.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeafOptions {
    /// Downcast dictionary columns to their native type before evaluation.
    pub downcast_dicts: bool,

    /// Sanitize dictionary columns (drop orphaned keys) before evaluation.
    pub sanitize_dicts: bool,

    /// Substitute null placeholders for columns that are absent.
    pub default_null_columns: bool,

    /// Keep AnyValue columns as structs rather than splitting them into typed columns.
    pub eval_anyval_as_struct: bool,

    /// Match attribute keys case-sensitively.
    pub attr_key_case_sensitive: bool,

    /// Treat absent data as a pass rather than a fail.
    pub missing_data_passes: bool,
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
