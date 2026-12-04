//! Tracing a query engine expression for the visualizer.
//!
//! Planning an OPL expression yields a `ScopedExpr` tree. This crate wraps every node of that
//! tree in a tracing decorator (via the engine's public `ScopedExpr::Custom` extension point),
//! runs the real evaluation against a sample batch, and emits a [`Trace`](trace::Trace): the
//! plan structure plus each node's recorded runtime result.

pub mod build;
pub mod trace;
pub mod tracing_node;
pub mod wrap;

pub use build::{trace_logical, trace_scalar};
pub use trace::Trace;
