# Expression Visualizer

Plan an OPL expression and watch each node evaluate against a sample
OpenTelemetry batch. Given a query and some telemetry, it shows the planned
`ScopedExpr` tree and what every node produced at runtime, so you can see where
a change diverges from expected behavior instead of reading the planner by hand.

See [DESIGN.md](DESIGN.md) for the rationale and the query-engine API it builds
on.

## Layout

- `core/` -- the tracing library. Plans an expression, wraps every node of the
  resulting `ScopedExpr` tree in a tracing decorator (the engine's public
  `ScopedExpr::Custom` extension point), runs the real evaluation, and emits a
  `Trace`: plan structure plus each node's recorded runtime result.
- `backend/` -- an axum server. Serves the OTel `.proto` files so the browser
  can encode OTLP, and exposes `POST /api/trace`, which decodes the posted
  protobuf, traces the expression, and returns the `Trace` as JSON.
- `frontend/` -- a Vite + React + TypeScript app. Encodes user-authored
  OTLP/JSON into protobuf in the browser (protobuf.js), posts it with the query,
  and renders the trace as a collapsible tree.
- `proto/opentelemetry-proto` -- the OTel proto definitions, a git submodule
  pinned to the same commit the otel-arrow repo uses so the field numbers match
  the engine's generated types.

The Rust crates depend on the query-engine as a git dependency on the
`albert/query-engine-expr-extensions` branch of
<https://github.com/albertlockett/otel-arrow>, which carries the public
expression-planning API this project builds on.

## Running

Clone with the submodule, or initialize it after cloning:

```bash
git submodule update --init
```

Start the backend:

```bash
cargo run -p expr-visualizer-backend
```

Start the frontend (in another terminal):

```bash
cd frontend
npm install
npm run dev
```

Open the Vite URL (default <http://localhost:5173>). The dev server proxies
`/api` and `/proto` to the backend on port 4747. Override the backend port with
`--port <N>` or the `EXPR_VISUALIZER_PORT` env var (update the Vite proxy to
match).

## Using it

Pick a signal, which loads a built-in sample batch and a starter expression.
Edit the OTLP/JSON batch or the expression, then press Trace. Each tree node
shows its kind, scope, the DataFusion expression it runs, and a runtime badge
with the value preview and row/pass counts. Click a node to collapse it.

Expressions are scalar OPL expressions, the same form the OPL parser produces
for a value or a comparison (for example `severity_number > 9` or
`attributes["http.status"] == 500 and severity_number > 15`).
