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

use crate::trace::{LeafDetail, TraceNode};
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

/// Renders the leaf-eval detail of an Eval or JoinAndEval node.
fn leaf_of(node: &ScopedExpr) -> Option<LeafDetail> {
    match node {
        ScopedExpr::Eval { eval, .. } => Some(leaf_detail(eval, None, None)),
        ScopedExpr::JoinAndEval {
            eval,
            short_circuit,
            align_children_to_record,
            ..
        } => Some(leaf_detail(
            eval,
            short_circuit.as_ref().map(|s| format!("{s:?}")),
            Some(*align_children_to_record),
        )),
        _ => None,
    }
}

/// Builds a [`LeafDetail`] from a [`LeafEval`].
fn leaf_detail(
    eval: &LeafEval,
    short_circuit: Option<String>,
    align_children_to_record: Option<bool>,
) -> LeafDetail {
    match eval {
        LeafEval::DatafusionExpr { logical_expr, .. } => LeafDetail {
            kind: "DatafusionExpr".to_string(),
            logical_expr: Some(logical_expr.to_string()),
            short_circuit,
            align_children_to_record,
        },
        LeafEval::BatchEval(batch_eval) => LeafDetail {
            kind: "BatchEval".to_string(),
            logical_expr: Some(format!("{batch_eval:?}")),
            short_circuit,
            align_children_to_record,
        },
    }
}
