//! Wrapping a planned tree for tracing.
//!
//! [`wrap_tree`] rewrites a `ScopedExpr` so every node becomes a
//! `Custom(TracingNode { .. })`, and returns a matching [`TraceNode`] skeleton. The two share
//! node ids, so after evaluation the skeleton's runtime fields can be filled from the sink.
//!
//! The recursion is bottom-up: each node's children are wrapped first, then the node itself is
//! wrapped around its already-wrapped children. Running the real evaluation on the wrapped root
//! then records every node through its `TracingNode`.

use otel_arrow_dfe_query_engine::pipeline::expr::{LeafEval, ScopedExpr};

use crate::trace::{LeafDetail, LeafOptions, TraceNode};
use crate::tracing_node::{Sink, TracingNode};

/// Wraps every node of `expr` in a tracing `Custom` node and builds the matching skeleton.
///
/// The returned [`ScopedExpr`] is the wrapped tree to evaluate; the [`TraceNode`] is its static
/// structure, with `runtime` left unset until [`fill_runtime`](crate::build::fill_runtime)
/// reads the sink.
#[must_use]
pub fn wrap_tree(expr: ScopedExpr, sink: &Sink) -> (ScopedExpr, TraceNode) {
    let mut counter = 0usize;
    wrap_node(expr, sink, &mut counter)
}

/// Wraps one node and its subtree, assigning ids from `counter`.
fn wrap_node(expr: ScopedExpr, sink: &Sink, counter: &mut usize) -> (ScopedExpr, TraceNode) {
    let id = format!("n{}", *counter);
    *counter += 1;

    let kind = variant_name(&expr).to_string();
    let scope = scope_of(&expr);
    let eval = leaf_of(&expr);

    let (inner, children) = wrap_children(expr, sink, counter);

    let node = TraceNode {
        id: id.clone(),
        kind,
        scope,
        eval,
        children,
        runtime: None,
        failed: false,
    };

    let wrapped = ScopedExpr::Custom(Box::new(TracingNode::new(id, inner, sink.clone())));
    (wrapped, node)
}

/// Replaces a node's children with wrapped children, returning the rebuilt node and the child
/// skeletons.
fn wrap_children(
    expr: ScopedExpr,
    sink: &Sink,
    counter: &mut usize,
) -> (ScopedExpr, Vec<TraceNode>) {
    match expr {
        ScopedExpr::Eval { .. } => (expr, Vec::new()),
        ScopedExpr::JoinAndEval {
            children,
            eval,
            default_null_children,
            align_children_to_record,
            short_circuit,
        } => {
            let mut wrapped_children = Vec::with_capacity(children.len());
            let mut skeletons = Vec::with_capacity(children.len());
            for child in children {
                let (w, s) = wrap_node(child, sink, counter);
                wrapped_children.push(w);
                skeletons.push(s);
            }
            (
                ScopedExpr::JoinAndEval {
                    children: wrapped_children,
                    eval,
                    default_null_children,
                    align_children_to_record,
                    short_circuit,
                },
                skeletons,
            )
        }
        ScopedExpr::BitmapAnd(left, right) => {
            let (wl, sl) = wrap_node(*left, sink, counter);
            let (wr, sr) = wrap_node(*right, sink, counter);
            (
                ScopedExpr::BitmapAnd(Box::new(wl), Box::new(wr)),
                vec![sl, sr],
            )
        }
        ScopedExpr::BitmapOr(left, right) => {
            let (wl, sl) = wrap_node(*left, sink, counter);
            let (wr, sr) = wrap_node(*right, sink, counter);
            (
                ScopedExpr::BitmapOr(Box::new(wl), Box::new(wr)),
                vec![sl, sr],
            )
        }
        ScopedExpr::BitmapNot(child) => {
            let (w, s) = wrap_node(*child, sink, counter);
            (ScopedExpr::BitmapNot(Box::new(w)), vec![s])
        }
        ScopedExpr::Custom(_) => (expr, Vec::new()),
    }
}

/// The `ScopedExpr` variant name.
fn variant_name(node: &ScopedExpr) -> &'static str {
    match node {
        ScopedExpr::Eval { .. } => "Eval",
        ScopedExpr::JoinAndEval { .. } => "JoinAndEval",
        ScopedExpr::BitmapAnd(..) => "BitmapAnd",
        ScopedExpr::BitmapOr(..) => "BitmapOr",
        ScopedExpr::BitmapNot(..) => "BitmapNot",
        ScopedExpr::Custom(..) => "Custom",
    }
}

/// Renders the scope of an Eval node.
fn scope_of(node: &ScopedExpr) -> Option<String> {
    match node {
        ScopedExpr::Eval { scope, .. } => Some(format!("{scope:?}")),
        _ => None,
    }
}

/// The join-node flags surfaced on a JoinAndEval's leaf detail.
#[derive(Default)]
struct JoinFlags {
    short_circuit: Option<String>,
    align_children_to_record: Option<bool>,
    default_null_children: Option<bool>,
}

/// Renders the leaf-eval detail of an Eval or JoinAndEval node.
fn leaf_of(node: &ScopedExpr) -> Option<LeafDetail> {
    match node {
        ScopedExpr::Eval { eval, .. } => Some(leaf_detail(eval, JoinFlags::default())),
        ScopedExpr::JoinAndEval {
            eval,
            short_circuit,
            align_children_to_record,
            default_null_children,
            ..
        } => Some(leaf_detail(
            eval,
            JoinFlags {
                short_circuit: short_circuit.as_ref().map(|s| format!("{s:?}")),
                align_children_to_record: Some(*align_children_to_record),
                default_null_children: Some(*default_null_children),
            },
        )),
        _ => None,
    }
}

/// Builds a [`LeafDetail`] from a [`LeafEval`] and its enclosing node's join flags.
fn leaf_detail(eval: &LeafEval, join: JoinFlags) -> LeafDetail {
    let (kind, logical_expr, options) = match eval {
        LeafEval::DatafusionExpr {
            logical_expr,
            projection_opts,
            eval_anyval_as_struct,
            attr_key_case_sensitive,
            missing_data_passes,
            ..
        } => (
            "DatafusionExpr".to_string(),
            Some(logical_expr.to_string()),
            Some(LeafOptions {
                downcast_dicts: projection_opts.downcast_dicts,
                sanitize_dicts: projection_opts.sanitize_dicts,
                default_null_columns: projection_opts.default_null_columns,
                eval_anyval_as_struct: *eval_anyval_as_struct,
                attr_key_case_sensitive: *attr_key_case_sensitive,
                missing_data_passes: *missing_data_passes,
            }),
        ),
        LeafEval::BatchEval(batch_eval) => (
            "BatchEval".to_string(),
            Some(format!("{batch_eval:?}")),
            None,
        ),
    };

    LeafDetail {
        kind,
        logical_expr,
        options,
        short_circuit: join.short_circuit,
        align_children_to_record: join.align_children_to_record,
        default_null_children: join.default_null_children,
    }
}
