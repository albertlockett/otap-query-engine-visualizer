//! End-to-end check of the tracing pipeline through the public API.

use expr_visualizer_core::trace_scalar;
use otel_arrow_dfe_pdata::OtapArrowRecords;
use otel_arrow_dfe_pdata::proto::OtlpProtoMessage;
use otel_arrow_dfe_pdata::proto::opentelemetry::common::v1::InstrumentationScope;
use otel_arrow_dfe_pdata::proto::opentelemetry::logs::v1::{
    LogRecord, LogsData, ResourceLogs, ScopeLogs,
};
use otel_arrow_dfe_pdata::proto::opentelemetry::resource::v1::Resource;
use otel_arrow_dfe_pdata::testing::round_trip::otlp_to_otap;
use otel_arrow_dfe_query_engine::pipeline::{SignalContext, SignalKind};

/// Builds a two-record logs batch with severity numbers 13 and 17.
fn logs_batch() -> OtapArrowRecords {
    otlp_to_otap(&OtlpProtoMessage::Logs(LogsData::new(vec![
        ResourceLogs::new(
            Resource::default(),
            vec![ScopeLogs::new(
                InstrumentationScope::default(),
                vec![
                    LogRecord::build().severity_number(13).finish(),
                    LogRecord::build().severity_number(17).finish(),
                ],
            )],
        ),
    ])))
}

/// Scenario: trace a scalar OPL expression end-to-end through the public tracing API against a
/// two-record logs batch.
/// Guarantees: the trace carries the planned root node and a runtime result recorded by the
/// tracing decorator, proving the engine's Custom extension point drives per-node recording
/// during a real evaluation.
#[test]
fn traces_a_scalar_expression() {
    let batch = logs_batch();

    let trace = trace_scalar(
        "severity_number",
        SignalContext::Single(SignalKind::Logs),
        &batch,
    )
    .expect("tracing should succeed");

    assert_eq!(trace.query, "severity_number");
    assert_eq!(trace.root.id, "n0");

    let runtime = trace
        .root
        .runtime
        .as_ref()
        .expect("the root should have a recorded runtime result");
    assert_eq!(runtime.result_kind, "array");
    assert_eq!(runtime.row_count, Some(2));

    let json = serde_json::to_string_pretty(&trace).expect("trace should serialize");
    assert!(json.contains("\"severity_number\""));
}
