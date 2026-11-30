//! `laya-rs` decision-model adapter, RLCD fine-tuning pipeline, and
//! Random Forest distillation for PBMA feasibility evaluation.

#![deny(missing_docs)]

/// Random Forest distillation adapter backed by `smartcore`.
pub mod distill;

/// Canonical ecological state feature extraction and Laya question mapping.
pub mod features;

/// `laya-rs` `RLAgent` behavior adapter and calibration/latency telemetry.
pub mod laya_adapter;

/// Ecological RLCD training dataset generation and checkpoint fine-tuning.
pub mod trainer;

pub use distill::{ForestTelemetrySummary, RandomForestBehavior};
pub use features::{
    EcoStateFeatures, GROWTH_INSTRUCTIONS, SCORE_CRITERIA, SCORE_RATE_ANCHORS,
    growth_score_question, rate_to_soft_score_target, reference_per_capita_rate,
    score_probs_to_rate,
};
pub use laya_adapter::{
    LayaBehavior, LayaDecisionRecord, LayaQueryOutput, LayaTelemetrySummary, summarize_records,
};
pub use trainer::{
    FinetuneReport, finetune_laya_checkpoint, generate_ecological_samples, write_rlcd_jsonl,
};
