//! HTTP backend for the expression visualizer.
//!
//! Serves the OTel `.proto` schema files so the browser can encode user-authored OTLP/JSON into
//! protobuf (via protobuf.js), and exposes `POST /api/trace`, which decodes that protobuf, plans
//! the given OPL expression, evaluates it against the decoded batch, and returns the per-node
//! [`Trace`](expr_visualizer_core::Trace).
//!
//! The proto-serving and protobuf-ingest path mirrors the query-engine playground; the
//! difference is the response, which is an expression trace rather than a pipeline result.

#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::net::SocketAddr;

use axum::Json;
use axum::Router;
use axum::extract::Path;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use otel_arrow_dfe_pdata::proto::OtlpProtoMessage;
use otel_arrow_dfe_pdata::proto::opentelemetry::logs::v1::LogsData;
use otel_arrow_dfe_pdata::proto::opentelemetry::metrics::v1::MetricsData;
use otel_arrow_dfe_pdata::proto::opentelemetry::trace::v1::TracesData;
use otel_arrow_dfe_pdata::testing::round_trip::otlp_to_otap;
use otel_arrow_dfe_query_engine::pipeline::{MetricTypeContext, SignalContext, SignalKind};
use prost::Message;
use serde::{Deserialize, Serialize};
use tower_http::cors::CorsLayer;

use expr_visualizer_core::{Trace, trace_scalar};

// OTel `.proto` schema files embedded at compile time, served to the browser so protobuf.js can
// parse them. Paths match the `import` statements inside the proto files.
const PROTO_COMMON: &str =
    include_str!("../../proto/opentelemetry-proto/opentelemetry/proto/common/v1/common.proto");
const PROTO_RESOURCE: &str =
    include_str!("../../proto/opentelemetry-proto/opentelemetry/proto/resource/v1/resource.proto");
const PROTO_LOGS: &str =
    include_str!("../../proto/opentelemetry-proto/opentelemetry/proto/logs/v1/logs.proto");
const PROTO_TRACE: &str =
    include_str!("../../proto/opentelemetry-proto/opentelemetry/proto/trace/v1/trace.proto");
const PROTO_METRICS: &str =
    include_str!("../../proto/opentelemetry-proto/opentelemetry/proto/metrics/v1/metrics.proto");

/// JSON body for `POST /api/trace`.
#[derive(Deserialize)]
struct TraceRequest {
    /// The OPL scalar expression to trace.
    query: String,
    /// The signal type: `"logs"`, `"metrics"`, or `"traces"`.
    signal_type: String,
    /// Base64-encoded protobuf bytes of the OTLP export request.
    data: String,
}

/// JSON response from `POST /api/trace`.
#[derive(Serialize)]
struct TraceResponse {
    /// The expression trace, or `null` on error.
    trace: Option<Trace>,
    /// Error message, if any.
    error: Option<String>,
}

/// Default port when `--port` / `EXPR_VISUALIZER_PORT` is not set.
const DEFAULT_PORT: u16 = 3000;

#[tokio::main]
async fn main() {
    let port = std::env::args()
        .skip_while(|a| a != "--port")
        .nth(1)
        .or_else(|| std::env::var("EXPR_VISUALIZER_PORT").ok())
        .and_then(|v| v.parse::<u16>().ok())
        .unwrap_or(DEFAULT_PORT);

    let app = Router::new()
        .route("/proto/{*path}", get(serve_proto))
        .route("/api/trace", post(handle_trace))
        .layer(CorsLayer::permissive());

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    println!("Expression visualizer backend listening on http://{addr}");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind");
    axum::serve(listener, app).await.expect("server error");
}

/// Serve an embedded `.proto` file, matched against the import paths used inside the protos.
async fn serve_proto(Path(path): Path<String>) -> impl IntoResponse {
    let path = path.strip_prefix('/').unwrap_or(&path);
    let content = match path {
        "opentelemetry/proto/common/v1/common.proto" => Some(PROTO_COMMON),
        "opentelemetry/proto/resource/v1/resource.proto" => Some(PROTO_RESOURCE),
        "opentelemetry/proto/logs/v1/logs.proto" => Some(PROTO_LOGS),
        "opentelemetry/proto/trace/v1/trace.proto" => Some(PROTO_TRACE),
        "opentelemetry/proto/metrics/v1/metrics.proto" => Some(PROTO_METRICS),
        _ => None,
    };

    match content {
        Some(body) => (
            StatusCode::OK,
            [
                (
                    header::CONTENT_TYPE,
                    HeaderValue::from_static("text/plain; charset=utf-8"),
                ),
                (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
            ],
            body,
        )
            .into_response(),
        None => (StatusCode::NOT_FOUND, "not found").into_response(),
    }
}

/// Trace an OPL expression against user-provided OTLP data.
///
/// Runs on a blocking task because the query engine uses `Rc`-based internals that are not
/// `Send`.
async fn handle_trace(Json(req): Json<TraceRequest>) -> Json<TraceResponse> {
    let result = tokio::task::spawn_blocking(move || build_trace(&req)).await;

    let resp = match result {
        Ok(Ok(trace)) => TraceResponse {
            trace: Some(trace),
            error: None,
        },
        Ok(Err(msg)) => TraceResponse {
            trace: None,
            error: Some(msg),
        },
        Err(e) => TraceResponse {
            trace: None,
            error: Some(format!("task panic: {e}")),
        },
    };
    Json(resp)
}

/// Decodes the request's OTLP data and traces the expression against it.
fn build_trace(req: &TraceRequest) -> Result<Trace, String> {
    let proto_bytes = BASE64
        .decode(&req.data)
        .map_err(|e| format!("base64 decode error: {e}"))?;

    let (otlp_msg, signal) = match req.signal_type.as_str() {
        "logs" => {
            let data = LogsData::decode(proto_bytes.as_slice())
                .map_err(|e| format!("protobuf decode error: {e}"))?;
            (
                OtlpProtoMessage::Logs(data),
                SignalContext::Single(SignalKind::Logs),
            )
        }
        "traces" => {
            let data = TracesData::decode(proto_bytes.as_slice())
                .map_err(|e| format!("protobuf decode error: {e}"))?;
            (
                OtlpProtoMessage::Traces(data),
                SignalContext::Single(SignalKind::Traces),
            )
        }
        "metrics" => {
            let data = MetricsData::decode(proto_bytes.as_slice())
                .map_err(|e| format!("protobuf decode error: {e}"))?;
            (
                OtlpProtoMessage::Metrics(data),
                SignalContext::Single(SignalKind::Metrics(MetricTypeContext::All)),
            )
        }
        other => return Err(format!("unknown signal_type: {other:?}")),
    };

    let otap_batch = otlp_to_otap(&otlp_msg);

    trace_scalar(&req.query, signal, &otap_batch).map_err(|e| format!("{e}"))
}
