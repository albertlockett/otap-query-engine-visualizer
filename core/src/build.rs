//! Planning, evaluating, and emitting a [`Trace`].

use otel_arrow_contrib_data_engine_expressions::{LogicalExpression, PipelineFunction};
use otel_arrow_dfe_pdata::OtapArrowRecords;
use otel_arrow_dfe_pdata::otap::filter::IdBitmapPool;
use otel_arrow_dfe_query_engine::error::Result;
use otel_arrow_dfe_query_engine::pipeline::SignalContext;
use otel_arrow_dfe_query_engine::pipeline::expr::ScopedExpr;
use otel_arrow_dfe_query_engine::pipeline::expr::eval::EvalContext;
use otel_arrow_dfe_query_engine::pipeline::plan_expr::{
    PlanOptions, build_session_context, plan_logical_expression, plan_scalar_expression,
};
use otel_arrow_dfe_query_engine::pipeline::state::ExecutionState;
use otel_arrow_dfe_query_engine_languages::opl::parser::OplParser;

use crate::trace::{IdMaskSummary, RuntimeResult, Trace, TraceNode};
use crate::tracing_node::{Capture, Sink, new_sink};
use crate::wrap::wrap_tree;

/// Plans `query` as a scalar OPL expression, evaluates it against `batch`, and returns the
/// resulting [`Trace`].
///
/// # Errors
///
/// Returns an error if the query cannot be parsed or planned, or if evaluation fails.
pub fn trace_scalar(query: &str, signal: SignalContext, batch: &OtapArrowRecords) -> Result<Trace> {
    let (scalar_expr, functions) = OplParser::parse_expr_with_options(
        query,
        otel_arrow_dfe_query_engine::parser::default_parser_options(),
    )
    .map_err(|errors| parse_error(query, &errors))?;

    let options = PlanOptions {
        signal_context: signal.clone(),
        ..Default::default()
    };
    let planned = plan_scalar_expression(&scalar_expr, &functions, &options)?;
    trace_planned(query, &signal, planned, batch, EvalMode::Value)
}

/// Plans `expr` as a logical (boolean) expression, evaluates it against `batch`, and returns
/// the resulting [`Trace`].
///
/// # Errors
///
/// Returns an error if the expression cannot be planned, or if evaluation fails.
pub fn trace_logical(
    label: &str,
    expr: &LogicalExpression,
    functions: &[PipelineFunction],
    signal: SignalContext,
    batch: &OtapArrowRecords,
) -> Result<Trace> {
    let options = PlanOptions {
        signal_context: signal.clone(),
        ..Default::default()
    };
    let planned = plan_logical_expression(expr, functions, &options)?;
    trace_planned(label, &signal, planned, batch, EvalMode::IdMask)
}

/// Which evaluation mode to drive the wrapped tree with.
enum EvalMode {
    Value,
    IdMask,
}

/// Wraps a planned tree, evaluates it, and builds the trace.
fn trace_planned(
    query: &str,
    signal: &SignalContext,
    planned: ScopedExpr,
    batch: &OtapArrowRecords,
    mode: EvalMode,
) -> Result<Trace> {
    let sink = new_sink();
    let (mut wrapped, mut root) = wrap_tree(planned, &sink);

    let session_ctx = build_session_context();
    let exec_state = ExecutionState::default();
    let eval_ctx = EvalContext::new(&session_ctx, &exec_state);

    // The plan is already built, so an evaluation error is recorded on the trace rather than
    // thrown away: the tree still shows the plan and whatever runtime was captured before the
    // failure.
    let eval_error = match mode {
        EvalMode::Value => wrapped.execute_as_value(batch, &eval_ctx).err(),
        EvalMode::IdMask => {
            let mut pool = IdBitmapPool::new();
            wrapped
                .execute_as_id_mask(batch, &eval_ctx, &mut pool)
                .err()
        }
    };

    let failed_id = sink.borrow().failed_id.clone();
    fill_runtime(&mut root, &sink);
    if let Some(id) = &failed_id {
        mark_failed(&mut root, id);
    }

    Ok(Trace {
        query: query.to_string(),
        signal: render_signal(signal),
        root,
        error: eval_error.map(|e| e.to_string()),
    })
}

/// Walks the skeleton and fills each node's `runtime` from the sink, keyed by id.
pub fn fill_runtime(node: &mut TraceNode, sink: &Sink) {
    node.runtime = runtime_of(&node.id, sink);
    for child in &mut node.children {
        fill_runtime(child, sink);
    }
}

/// Flags the node whose evaluation failed, so the UI can point to it.
fn mark_failed(node: &mut TraceNode, failed_id: &str) {
    if node.id == failed_id {
        node.failed = true;
        return;
    }
    for child in &mut node.children {
        mark_failed(child, failed_id);
    }
}

/// Reads a node's recorded runtime result from the sink.
fn runtime_of(id: &str, sink: &Sink) -> Option<RuntimeResult> {
    let sink = sink.borrow();
    let capture = sink.captures.get(id)?;
    Some(match capture {
        Capture::Value(None) => RuntimeResult {
            result_kind: "absent".to_string(),
            value_preview: "absent".to_string(),
            row_count: None,
            pass_count: None,
            id_mask: None,
        },
        Capture::Value(Some(value)) => RuntimeResult {
            result_kind: value.result_kind.to_string(),
            value_preview: value.value_preview.clone(),
            row_count: value.row_count,
            pass_count: value.pass_count,
            id_mask: None,
        },
        Capture::IdMask(mask) => RuntimeResult {
            result_kind: "idMask".to_string(),
            value_preview: mask_preview(mask.variant, mask.ids.as_deref()),
            row_count: None,
            pass_count: None,
            id_mask: Some(IdMaskSummary {
                variant: mask.variant.to_string(),
                ids: mask.ids.clone(),
            }),
        },
    })
}

/// Short rendering of an id-mask for the value preview field.
fn mask_preview(variant: &str, ids: Option<&[u32]>) -> String {
    match ids {
        Some(ids) => format!("{variant}({ids:?})"),
        None => variant.to_string(),
    }
}

/// Renders a signal context to the short name the trace uses.
fn render_signal(signal: &SignalContext) -> String {
    format!("{signal:?}").to_lowercase()
}

/// Flattens parser errors into a single query-engine error.
fn parse_error(
    query: &str,
    errors: &[otel_arrow_contrib_data_engine_parser_abstractions::ParserError],
) -> otel_arrow_dfe_query_engine::error::Error {
    otel_arrow_dfe_query_engine::error::Error::InvalidPipelineError {
        cause: format!("failed to parse {query:?}: {errors:?}"),
        query_location: None,
    }
}
