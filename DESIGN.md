# Expression Plan & Evaluation Visualizer -- Design

## Problem

Changes to expression planning/evaluation in the `query-engine` crate
(`otel-arrow-dfe-query-engine`) frequently break query patterns that were not
anticipated. Diagnosing these regressions requires manually re-reading the
planner (`pipeline/expr/planner.rs`), the evaluation code (`pipeline/expr/eval.rs`),
the bitmap path (`pipeline/expr/bitmap.rs`), and the scope/join logic to
reconstruct what the engine is doing for a given query. This is slow and easy
to forget.

## Goal

An interactive tool that, given an OPL query and a sample telemetry batch,
shows:

1. The planned `ScopedExpr` tree (structure, scopes, DataFusion expressions).
2. What each node produces at runtime when evaluated against the sample batch.

So a developer can see *where* a change diverges from the expected behavior
instead of reverse-engineering it from source.

## Key facts about the code being visualized

- A `Pipeline` holds a `PipelineExpression` (AST). On first `execute`, a
  `PipelinePlanner` compiles it into `Vec<Box<dyn PipelineStage>>`.
- The interesting expression trees are `ScopedExpr` values embedded *inside*
  stages (e.g. `FilterPipelineStage { predicate: ScopedExpr, .. }`, assignments,
  conditional-branch predicates).
- `ScopedExpr` variants: `Eval { scope, eval }`, `JoinAndEval { children, eval,
  .. }`, `BitmapAnd`, `BitmapOr`, `BitmapNot`.
- Each node carries a `DataScope` (Signal root / attributes / raw attributes /
  static scalar / resource|scope struct field) and a `LeafEval`
  (`DatafusionExpr { logical_expr, .. }` or `BatchEval(Box<dyn BatchEval>)`).
- Nodes are dual-mode: `execute_as_value` -> `Option<ScopedValue>`, and
  `execute_as_id_mask` -> `ScopedIdMask`. Both take `&mut self`,
  `&OtapArrowRecords`, `&EvalContext`. `execute_as_value` lazily caches a
  `PhysicalExprRef` in the node on first call.
- Evaluation is self-contained per subtree: calling `execute_as_value` on any
  node evaluates that whole subtree against the batch. This is what makes a
  non-invasive tree walk feasible.
- This surface was `pub(crate)`; it is now public API (see "Public API"), so the
  trace-producing decorator lives in this project rather than in `query-engine`.

## Architecture

The decorator and everything above it live OUTSIDE the repo. `query-engine`
only exposes the expression surface as public API; it carries no visualizer
code and no `visualizer` cargo feature. The tracing decorator is just a
`ScopedExpr::Custom` node implemented in the standalone project.

```
otel-arrow-2/rust/otap-dataflow/crates/query-engine/
  (no new module; makes an existing surface public -- see "Public API" below)
    - ScopedExpr (+ Custom), ScopedExprExt, TreeNode impl
    - execute_as_value / execute_as_id_mask / effective_value_scope
    - ScopedValue, ScopedIdMask, DataScope and the types it embeds
    - EvalContext (+ constructor), a session-context builder
    - plan_expression(expr, signal, options) -> ScopedExpr  (new, defaulted)

~/Development/expr-visualizer/         (standalone, OUTSIDE the repo)
  core/      TracingNode: impl ScopedExprExt that wraps a node, delegates the
             real eval, and records per-node results into a shared sink; plus
             a pass that wraps every node and builds a matching Trace skeleton,
             and serde serialization
  backend/   axum server; depends on query-engine as a git dep; serves the OTel
             .proto files under /proto; POST /api/trace
             {query, signal_type, data: base64(protobuf)} -> Trace JSON
  frontend/  Vite + React + TypeScript; encodes OTLP/JSON to protobuf in the
             browser (protobuf.js) and renders the collapsible trace tree
  proto/     opentelemetry-proto, a git submodule pinned to the repo's commit
```

Data input borrows the query-engine playground's approach: the browser loads
the `.proto` files the backend serves, encodes user-authored OTLP/JSON into
protobuf, and posts it base64-encoded. The backend decodes with prost and
converts to OTAP. This keeps the wire format faithful OTLP while letting the UI
hand-author batches, and covers logs, metrics, and traces with no bespoke
format.

Rationale: the repo change is a visibility promotion plus one small planning
entry point -- no tool-specific code in the library. The decorator, server, and
UI are entirely standalone. The cost is that the promoted surface becomes public
API; this is a deliberate decision to expose the expression engine as a library.

## Public API promoted in query-engine (deliberate commitment)

Grain: single-expression planning first (one `ScopedExpr` tree per call). A
whole-pipeline, per-stage view can come later and reuse the same eval surface;
it is deferred to avoid adding stage accessors and exposing the stage layer now.

Types promoted to `pub`:

- `ScopedExpr` (incl. the `Custom` variant) and `ScopedExprExt`
- `ScopedValue`, `ScopedIdMask`
- `DataScope` and the types it embeds: `RecordScope`, `AttributesIdentifier`,
  `RootParentStruct`, `ChildRecordKind` (`SerializedValuePathElement` is pdata)
- `LeafEval` (so the tool can read the DataFusion logical expr text)
- `EvalContext` and a public constructor
- `RecordType` (needed by `effective_value_scope`)

Methods promoted to `pub`:

- `ScopedExpr::execute_as_value`, `execute_as_id_mask`, `effective_value_scope`

New public entry point (`pipeline::plan_expr`):

- `plan_scalar_expression(expr, functions, options) -> Result<ScopedExpr>` for
  value expressions and comparisons, and `plan_logical_expression(..)` for
  boolean predicates. `PlanOptions` is `Default`-able (signal `All`,
  case-sensitive keys, default node bindings). The parsed expression and its
  `PipelineFunction` definitions are passed in, so the engine stays
  parser-agnostic; the backend parses with the OPL parser.
- `build_session_context()` so callers can construct an `EvalContext` without
  reaching engine internals.

Already public (no change): `SignalContext`, `SignalKind`, `ExecutionState`,
`Pipeline`, `SignalType`, `NodeBindings` (from the engine crate).

## JSON trace model (v0 draft)

```jsonc
{
  "query": "logs | where severity_text == \"ERROR\"",
  "signal": "logs",
  "stages": [
    {
      "index": 0,
      "kind": "filter",                // filter | assign | conditional | ...
      "label": "where severity_text == \"ERROR\"",
      "exprTree": { /* ScopedExprNode */ },
      "input": { "rows": 3, "payloads": ["Logs", "LogAttrs"] },
      "output": { "rows": 1 }
    }
  ]
}

// ScopedExprNode
{
  "id": "n0",
  "kind": "Eval",                      // Eval | JoinAndEval | BitmapAnd | ...
  "scope": "Record(Signal)",           // rendered DataScope
  "eval": {
    "kind": "DatafusionExpr",
    "logicalExpr": "severity_text = Utf8(\"ERROR\")",
    "shortCircuit": null,              // And | Or | NotAnd | NotOr | null
    "alignChildrenToRecord": false
  },
  "children": [ /* ScopedExprNode */ ],
  "runtime": {                         // null if not evaluated / absent
    "resultKind": "array",            // array | scalar | absent | shortCircuited
    "valuePreview": "[false, true, false]",
    "rowCount": 3,
    "passCount": 1,                    // for boolean results
    "idMask": { "variant": "Some", "ids": [1] },
    "event": null                      // "short-circuited:false" | "absent-child:false" | null
  }
}
```

## Trace detail -- phased

Implement now (v0):

1. Node structure + DataScope + DataFusion expr text.
2. Runtime value preview per node (array truncated / scalar / absent).
3. Which rows pass + IdMask summary (variant + matching ids).
4. Short-circuit / absent-child events.

TODO -- deferred (track here so we do not forget):

5. Join details (chosen join type/alignment, input scopes, joined schema) for
   `JoinAndEval` nodes.
6. Timing per node (rough wall-clock to spot expensive subexpressions).
7. (stretch) step-through / "evaluate from this node" interaction in the UI.

## Eval hook -- decided

Per-node runtime results come from a decorator, not a hook. `ScopedExpr` gained
a `Custom(Box<dyn ScopedExprExt>)` variant and a `TreeNode` impl. The tool wraps
every node in a `Custom(TracingNode { inner, .. })` via `transform`, then runs
the real top-down eval. Each `TracingNode` delegates to the node it wraps and
records the result it sees -- so short-circuit, absent-child, and join context
are faithful, because the eval that produces them is the real one.

The decorator lives in the standalone project. The only in-repo support is the
public surface above.
