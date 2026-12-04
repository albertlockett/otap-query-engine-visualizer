//! The tracing decorator.
//!
//! [`TracingNode`] wraps one `ScopedExpr` and implements [`ScopedExprExt`], so it can stand in
//! for any node as a `ScopedExpr::Custom`. Each method delegates to the wrapped node and
//! records what it saw into a shared [`Sink`] keyed by the node's id.
//!
//! Wrapping every node in a tree (see [`wrap_tree`](crate::wrap::wrap_tree)) and then running
//! the real top-down evaluation drives these records: the engine's own recursion visits each
//! wrapper, so the recorded results reflect real short-circuit and absent-child behavior.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use otel_arrow_dfe_pdata::OtapArrowRecords;
use otel_arrow_dfe_pdata::otap::filter::IdBitmapPool;
use otel_arrow_dfe_query_engine::error::Result;
use otel_arrow_dfe_query_engine::pipeline::RecordType;
use otel_arrow_dfe_query_engine::pipeline::expr::bitmap::ScopedIdMask;
use otel_arrow_dfe_query_engine::pipeline::expr::eval::EvalContext;
use otel_arrow_dfe_query_engine::pipeline::expr::{
    DataScope, ScopedExpr, ScopedExprExt, ScopedValue,
};

/// A value or id-mask result captured from one node during evaluation.
#[derive(Debug)]
pub enum Capture {
    /// Result of `execute_as_value`: `None` means the node's input data was absent.
    Value(Option<CapturedValue>),

    /// Result of `execute_as_id_mask`.
    IdMask(CapturedMask),
}

/// A captured value result, rendered to the pieces the trace needs.
#[derive(Debug)]
pub struct CapturedValue {
    /// "array" or "scalar".
    pub result_kind: &'static str,

    /// Short rendering of the value.
    pub value_preview: String,

    /// Row count for an array result.
    pub row_count: Option<usize>,

    /// Rows that pass, for a boolean array.
    pub pass_count: Option<usize>,
}

/// A captured id-mask result.
#[derive(Debug)]
pub struct CapturedMask {
    /// "All", "None", "Some", or "NotSome".
    pub variant: &'static str,

    /// Named ids for "Some"/"NotSome".
    pub ids: Option<Vec<u32>>,
}

/// Shared store of per-node captures and the id of the node that failed, filled during
/// evaluation.
pub type Sink = Rc<RefCell<SinkInner>>;

/// The contents of a [`Sink`].
#[derive(Debug, Default)]
pub struct SinkInner {
    /// Per-node captures, keyed by node id.
    pub captures: HashMap<String, Capture>,

    /// The id of the node whose evaluation errored. The deepest (innermost) failing node wins,
    /// since the error bubbles up through its ancestors' wrappers.
    pub failed_id: Option<String>,
}

/// Creates an empty [`Sink`].
#[must_use]
pub fn new_sink() -> Sink {
    Rc::new(RefCell::new(SinkInner::default()))
}

/// A `ScopedExpr` node wrapped so its evaluation is recorded.
#[derive(Debug)]
pub struct TracingNode {
    id: String,
    inner: ScopedExpr,
    sink: Sink,
}

impl TracingNode {
    /// Wraps `inner` as a traceable node identified by `id`, recording into `sink`.
    #[must_use]
    pub fn new(id: String, inner: ScopedExpr, sink: Sink) -> Self {
        Self { id, inner, sink }
    }

    /// The node's id.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The wrapped node.
    #[must_use]
    pub fn inner(&self) -> &ScopedExpr {
        &self.inner
    }

    fn record(&self, capture: Capture) {
        let _ = self
            .sink
            .borrow_mut()
            .captures
            .insert(self.id.clone(), capture);
    }

    /// Records this node as the failure point, unless a deeper node already claimed it.
    fn record_failure(&self) {
        let mut sink = self.sink.borrow_mut();
        if sink.failed_id.is_none() {
            sink.failed_id = Some(self.id.clone());
        }
    }
}

impl ScopedExprExt for TracingNode {
    fn execute_as_value(
        &mut self,
        otap_batch: &OtapArrowRecords,
        eval_ctx: &EvalContext<'_>,
    ) -> Result<Option<ScopedValue>> {
        let result = self
            .inner
            .execute_as_value(otap_batch, eval_ctx)
            .inspect_err(|_| {
                self.record_failure();
            })?;
        self.record(Capture::Value(result.as_ref().map(capture_value)));
        Ok(result)
    }

    fn execute_as_id_mask(
        &mut self,
        otap_batch: &OtapArrowRecords,
        eval_ctx: &EvalContext<'_>,
        pool: &mut IdBitmapPool,
    ) -> Result<ScopedIdMask> {
        let result = self
            .inner
            .execute_as_id_mask(otap_batch, eval_ctx, pool)
            .inspect_err(|_| {
                self.record_failure();
            })?;
        self.record(Capture::IdMask(capture_mask(&result)));
        Ok(result)
    }

    fn effective_value_scope(&self, record_type: &RecordType) -> Result<Cow<'_, DataScope>> {
        self.inner.effective_value_scope(record_type)
    }

    fn children(&self) -> &[ScopedExpr] {
        // A single wrapped node is the only child; the real children live inside it.
        std::slice::from_ref(&self.inner)
    }
}

/// Renders a captured [`ScopedValue`] into trace-ready pieces.
fn capture_value(value: &ScopedValue) -> CapturedValue {
    use arrow::array::{Array, BooleanArray};
    use datafusion::logical_expr::ColumnarValue;

    match &value.values {
        ColumnarValue::Array(array) => {
            let row_count = array.len();
            let pass_count = array.as_any().downcast_ref::<BooleanArray>().map(|b| {
                (0..b.len())
                    .filter(|&i| b.is_valid(i) && b.value(i))
                    .count()
            });
            CapturedValue {
                result_kind: "array",
                value_preview: preview_array(array),
                row_count: Some(row_count),
                pass_count,
            }
        }
        ColumnarValue::Scalar(scalar) => CapturedValue {
            result_kind: "scalar",
            value_preview: format!("{scalar}"),
            row_count: None,
            pass_count: None,
        },
    }
}

/// Renders up to the first few elements of an array.
fn preview_array(array: &dyn arrow::array::Array) -> String {
    const MAX: usize = 8;
    let shown = array.len().min(MAX);
    let mut parts = Vec::with_capacity(shown);
    for i in 0..shown {
        parts.push(render_cell(array, i));
    }
    let mut out = format!("[{}", parts.join(", "));
    if array.len() > MAX {
        out.push_str(", ...");
    }
    out.push(']');
    out
}

/// Renders one array cell via Arrow's display formatter, falling back to "?".
fn render_cell(array: &dyn arrow::array::Array, index: usize) -> String {
    match arrow::util::display::array_value_to_string(array, index) {
        Ok(s) => s,
        Err(_) => "?".to_string(),
    }
}

/// Summarizes an id-mask result.
fn capture_mask(result: &ScopedIdMask) -> CapturedMask {
    use otel_arrow_dfe_query_engine::pipeline::id_mask::IdMask;

    match &result.mask {
        IdMask::All => CapturedMask {
            variant: "All",
            ids: None,
        },
        IdMask::None => CapturedMask {
            variant: "None",
            ids: None,
        },
        IdMask::Some(bitmap) => CapturedMask {
            variant: "Some",
            ids: Some(collect_ids(bitmap)),
        },
        IdMask::NotSome(bitmap) => CapturedMask {
            variant: "NotSome",
            ids: Some(collect_ids(bitmap)),
        },
    }
}

/// Collects up to the first [`MAX_IDS`] ids named by a bitmap.
fn collect_ids(bitmap: &otel_arrow_dfe_pdata::otap::filter::IdBitmap) -> Vec<u32> {
    const MAX_IDS: usize = 64;
    bitmap.iter().take(MAX_IDS).collect()
}
