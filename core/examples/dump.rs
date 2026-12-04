//! Prints the trace JSON for a scalar expression against a sample logs batch.

use expr_visualizer_core::trace_scalar;
use otel_arrow_dfe_pdata::OtapArrowRecords;
use otel_arrow_dfe_pdata::proto::OtlpProtoMessage;
use otel_arrow_dfe_pdata::proto::opentelemetry::common::v1::{
    AnyValue, InstrumentationScope, KeyValue,
};
use otel_arrow_dfe_pdata::proto::opentelemetry::logs::v1::{
    LogRecord, LogsData, ResourceLogs, ScopeLogs,
};
use otel_arrow_dfe_pdata::proto::opentelemetry::resource::v1::Resource;
use otel_arrow_dfe_pdata::testing::round_trip::otlp_to_otap;
use otel_arrow_dfe_query_engine::pipeline::{SignalContext, SignalKind};

fn batch() -> OtapArrowRecords {
    otlp_to_otap(&OtlpProtoMessage::Logs(LogsData::new(vec![
        ResourceLogs::new(
            Resource::default(),
            vec![ScopeLogs::new(
                InstrumentationScope::default(),
                vec![
                    LogRecord::build()
                        .severity_number(13)
                        .severity_text("WARN")
                        .attributes(vec![KeyValue::new("http.status", AnyValue::new_int(200))])
                        .finish(),
                    LogRecord::build()
                        .severity_number(17)
                        .severity_text("ERROR")
                        .attributes(vec![KeyValue::new("http.status", AnyValue::new_int(500))])
                        .finish(),
                ],
            )],
        ),
    ])))
}

fn main() {
    let query = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "severity_number".to_string());
    let batch = batch();
    let trace = trace_scalar(&query, SignalContext::Single(SignalKind::Logs), &batch)
        .expect("tracing should succeed");
    println!("{}", serde_json::to_string_pretty(&trace).unwrap());
}
