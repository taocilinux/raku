//! Launch glue. Portable logic lives in `raku_core::apps`
//! (`Launch`, `LaunchOutcome`, `resolve_launch`, `spawn`, `launch`);
//! re-exported here for the shell.

pub use raku_core::apps::{Launch, LaunchOutcome, launch, resolve_launch, spawn};
