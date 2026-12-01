//! Ecological RLCD training dataset generation and `laya-rs` fine-tuning.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use candle_core::{DType, Device, Tensor};
use laya::{RlcdConfig, Trainer};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::features::{
    EcoStateFeatures, GROWTH_INSTRUCTIONS, SCORE_CRITERIA, rate_to_soft_score_target,
    reference_per_capita_rate,
};

/// Training log returned after fine-tuning a Laya checkpoint on ecological states.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinetuneReport {
    /// Number of training records generated.
    pub train_records: usize,
    /// Number of epochs completed.
    pub epochs: usize,
    /// Total optimizer steps completed.
    pub optimizer_steps: u64,
    /// Wall-clock training duration in seconds.
    pub training_seconds: f64,
    /// Output directory of the fine-tuned checkpoint.
    pub output_dir: String,
}

/// Generates deterministic ecological `(EcoStateFeatures, species_name)` samples
/// spanning thermal optima, thermal mismatches, light variation, and crowding.
#[must_use]
pub fn generate_ecological_samples(count: usize, seed: u64) -> Vec<(EcoStateFeatures, String)> {
    let mut rng = StdRng::seed_from_u64(seed);
    let mut out = Vec::with_capacity(count);
    let names = ["cryophile", "thermophile", "mesophile", "cyanobacteria"];

    for i in 0..count {
        let species = names[i % names.len()].to_string();
        let opt_temp_k: f64 = match i % 4 {
            0 => 280.0,
            1 => 303.0,
            2 => 290.0,
            _ => 298.0,
        };
        let tolerance_k: f64 = rng.gen_range(6.0..14.0);
        // Sample both near-optimal and thermally mismatched regimes explicitly.
        let z_offset = match i % 5 {
            0 => rng.gen_range(-0.4..0.4),
            1 => rng.gen_range(-1.5..1.5),
            2 => rng.gen_range(-3.5..-1.5),
            3 => rng.gen_range(1.5..3.5),
            _ => rng.gen_range(-2.5..2.5),
        };
        let temp_diff_k = z_offset * tolerance_k;
        let temp_k = (opt_temp_k + temp_diff_k).clamp(245.0, 345.0);
        let light = if i % 9 == 0 {
            rng.gen_range(0.05..0.30)
        } else {
            rng.gen_range(0.45..1.0)
        };
        let crowding_thresh = rng.gen_range(30.0..80.0);
        let crowding_ratio = match i % 4 {
            0 => rng.gen_range(0.05..0.35),
            1 => rng.gen_range(0.35..0.90),
            2 => rng.gen_range(0.90..1.80),
            _ => rng.gen_range(1.80..3.50),
        };
        let population = crowding_ratio * crowding_thresh;
        let total_cell_pop = population + rng.gen_range(0.0..40.0);
        let growth_rate = rng.gen_range(0.18..0.38);

        out.push((
            EcoStateFeatures {
                temp_k,
                opt_temp_k,
                temp_diff_k: temp_k - opt_temp_k,
                temp_z: (temp_k - opt_temp_k).abs() / tolerance_k,
                tolerance_k,
                light,
                o2: rng.gen_range(0.5..25.0),
                co2: rng.gen_range(0.2..8.0),
                population,
                total_cell_pop,
                crowding_thresh,
                crowding_ratio,
                growth_rate,
            },
            species,
        ));
    }
    out
}

/// Writes `samples` as a `laya::batching::Record` JSONL file for [`Trainer::train_jsonl`].
///
/// # Errors
/// Returns an error if serialization or file writing fails.
pub fn write_rlcd_jsonl(
    samples: &[(EcoStateFeatures, String)],
    path: impl AsRef<Path>,
) -> anyhow::Result<()> {
    let mut buf = String::new();
    for (feat, species) in samples {
        let rate = reference_per_capita_rate(feat);
        let (soft, label) = rate_to_soft_score_target(rate);
        let rec = json!({
            "state": feat.to_laya_state(species),
            "qs": [{
                "type": "score",
                "instructions": GROWTH_INSTRUCTIONS,
                "criteria": SCORE_CRITERIA,
                "y": label,
                "soft": soft,
            }],
            "src": "pbma-eco",
        });
        buf.push_str(&serde_json::to_string(&rec)?);
        buf.push('\n');
    }
    if let Some(parent) = path.as_ref().parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, buf)?;
    Ok(())
}

/// Fine-tunes a `laya-rs` checkpoint via RLCD on `samples`, saving a complete
/// self-contained checkpoint directory to `output_dir`.
///
/// Copies `encoder/config.json`, `tokenizer/`, and writes an updated
/// `rl_agent_config.json` (with `temperature` reset to 1.0 for the newly
/// calibrated checkpoint) alongside the fine-tuned `model.safetensors`.
///
/// # Errors
/// Returns an error if loading the base checkpoint, training, or saving fails.
pub fn finetune_laya_checkpoint(
    base_dir: impl AsRef<Path>,
    output_dir: impl AsRef<Path>,
    samples: &[(EcoStateFeatures, String)],
    epochs: usize,
    rlcd: &RlcdConfig,
) -> anyhow::Result<FinetuneReport> {
    let base = base_dir.as_ref();
    let out = output_dir.as_ref();
    fs::create_dir_all(out)?;
    let f32_base = ensure_f32_checkpoint(base)?;
    let jsonl_path = out.join("train_records.jsonl");
    write_rlcd_jsonl(samples, &jsonl_path)?;

    let t0 = std::time::Instant::now();
    let mut trainer = Trainer::load(&f32_base, rlcd)?;
    trainer.train_jsonl(&jsonl_path, epochs, rlcd)?;
    let elapsed = t0.elapsed().as_secs_f64();

    // Save fine-tuned weights and copy structural metadata so RLAgent::load works cleanly.
    trainer.save(out.join("model.safetensors"))?;
    copy_checkpoint_metadata(base, out)?;

    Ok(FinetuneReport {
        train_records: samples.len(),
        epochs,
        optimizer_steps: trainer.step,
        training_seconds: elapsed,
        output_dir: out.display().to_string(),
    })
}

/// Converts an F16/BF16 checkpoint to F32 for `laya::Trainer::load`, which
/// initializes its `VarMap` in `DType::F32` and requires matching tensor dtypes.
fn ensure_f32_checkpoint(base: &Path) -> anyhow::Result<PathBuf> {
    let f32_dir = base.with_file_name(format!(
        "{}-f32",
        base.file_name().and_then(|s| s.to_str()).unwrap_or("laya")
    ));
    let target_weights = f32_dir.join("model.safetensors");
    if target_weights.is_file() {
        return Ok(f32_dir);
    }

    fs::create_dir_all(&f32_dir)?;
    copy_checkpoint_metadata(base, &f32_dir)?;
    // Restore original rl_agent_config.json without resetting temperatures on the f32 base.
    fs::copy(
        base.join("rl_agent_config.json"),
        f32_dir.join("rl_agent_config.json"),
    )?;

    let loaded = candle_core::safetensors::load(base.join("model.safetensors"), &Device::Cpu)?;
    let mut converted: HashMap<String, Tensor> = HashMap::with_capacity(loaded.len());
    for (name, tensor) in loaded {
        let f32_t = if tensor.dtype() == DType::F32 {
            tensor
        } else {
            tensor.to_dtype(DType::F32)?
        };
        converted.insert(name, f32_t);
    }
    candle_core::safetensors::save(&converted, &target_weights)?;
    Ok(f32_dir)
}

fn copy_checkpoint_metadata(base: &Path, out: &Path) -> anyhow::Result<()> {
    fs::create_dir_all(out.join("encoder"))?;
    fs::create_dir_all(out.join("tokenizer"))?;
    fs::copy(
        base.join("encoder").join("config.json"),
        out.join("encoder").join("config.json"),
    )?;
    fs::copy(
        base.join("tokenizer").join("tokenizer.json"),
        out.join("tokenizer").join("tokenizer.json"),
    )?;
    fs::copy(
        base.join("tokenizer").join("tokenizer_config.json"),
        out.join("tokenizer").join("tokenizer_config.json"),
    )?;

    // Reset temperatures to 1.0 since RLCD optimizes proper scoring rules directly.
    let mut cfg: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(base.join("rl_agent_config.json"))?)?;
    if let Some(obj) = cfg.as_object_mut() {
        obj.insert("temperature".to_string(), json!([1.0, 1.0, 1.0]));
        obj.insert(
            "temperature_by_options".to_string(),
            json!({ "score:3-5": 1.0 }),
        );
        obj.insert("fine_tuned".to_string(), json!(true));
    }
    fs::write(
        out.join("rl_agent_config.json"),
        serde_json::to_string_pretty(&cfg)?,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_jsonl_records() {
        let samples = generate_ecological_samples(8, 123);
        assert_eq!(samples.len(), 8);
        let dir = std::env::temp_dir().join("pbma_laya_test_jsonl");
        let path = dir.join("train.jsonl");
        write_rlcd_jsonl(&samples, &path).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.lines().count(), 8);
        let _ = fs::remove_dir_all(&dir);
    }
}
