//! Calibrated (importance-matrix, "imatrix") quantization.
//!
//! An importance matrix holds, per quantized weight, the mean squared input
//! activation of each input column (`E[x_j^2]` over a calibration set). A
//! linear layer's output error from quantizing `W` is `sum_j x_j (W - Q(W))_ij`,
//! so columns that see large activations matter more; the calibrated block
//! quantizers pick block scales that minimise the activation-weighted error
//! instead of the plain error.
//!
//! - Collect in-process with [`Imatrix::accumulate`] (feed each linear's input
//!   activations over the calibration set), or load a llama.cpp `.imatrix`
//!   file with [`Imatrix::load_llama_file`] (GGUF tensor names are mapped to
//!   HF SafeTensors names).
//! - Use with [`crate::engine::quantize_calibrated`]. K-quants (`Q4_K`,
//!   `Q5_K`, `Q6_K`) use Candle's imatrix block search; `Q8_0` uses
//!   [`quantize_q8_0_weighted`] below. Tensors with no imatrix entry quantize
//!   exactly as the uncalibrated path does.

use crate::error::QuantizeError;
use candle_core::quantized::{GgmlDType, QTensor};
use candle_core::{Device, Tensor};
use std::collections::HashMap;
use std::path::Path;

/// Per-tensor column importance (`E[x^2]` per input feature).
#[derive(Debug, Clone, Default)]
pub struct Imatrix {
    sums: HashMap<String, Vec<f64>>,
    counts: HashMap<String, u64>,
}

impl Imatrix {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Add one batch of input activations (`rows x in_dim`, row-major) for the
    /// weight named `name` (its last dim must be `in_dim`).
    pub fn accumulate(
        &mut self,
        name: &str,
        activations: &[f32],
        in_dim: usize,
    ) -> Result<(), QuantizeError> {
        if in_dim == 0 || !activations.len().is_multiple_of(in_dim) {
            return Err(QuantizeError::PolicyViolation(format!(
                "imatrix: {} activations not a multiple of in_dim {in_dim} for `{name}`",
                activations.len()
            )));
        }
        let sums = self
            .sums
            .entry(name.to_string())
            .or_insert_with(|| vec![0.0; in_dim]);
        if sums.len() != in_dim {
            return Err(QuantizeError::PolicyViolation(format!(
                "imatrix: `{name}` in_dim changed {} -> {in_dim}",
                sums.len()
            )));
        }
        for row in activations.chunks_exact(in_dim) {
            for (s, &x) in sums.iter_mut().zip(row) {
                *s += f64::from(x) * f64::from(x);
            }
        }
        *self.counts.entry(name.to_string()).or_insert(0) += (activations.len() / in_dim) as u64;
        Ok(())
    }

    /// Mean squared activation per column for `name`, if collected.
    #[must_use]
    pub fn weights(&self, name: &str) -> Option<Vec<f32>> {
        let sums = self.sums.get(name)?;
        let n = (*self.counts.get(name)?).max(1) as f64;
        Some(sums.iter().map(|s| (s / n) as f32).collect())
    }

    /// Insert precomputed per-column importances (count 1).
    pub fn insert(&mut self, name: &str, weights: Vec<f32>) {
        self.sums.insert(
            name.to_string(),
            weights.into_iter().map(f64::from).collect(),
        );
        self.counts.insert(name.to_string(), 1);
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.sums.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.sums.is_empty()
    }

    /// Load a llama.cpp `.imatrix` file (from `llama-imatrix`). GGUF names
    /// (`blk.N.attn_q.weight`) are stored under their HF SafeTensors name
    /// (`model.layers.N.self_attn.q_proj.weight`) as well as the original.
    pub fn load_llama_file(path: &Path) -> Result<Self, QuantizeError> {
        let raw = candle_core::quantized::imatrix_file::load_imatrix(path)?;
        let mut out = Self::new();
        for (name, w) in raw {
            if let Some(hf) = gguf_to_hf_name(&name) {
                out.insert(&hf, w.clone());
            }
            out.insert(&name, w);
        }
        Ok(out)
    }

    /// Look `name` up directly or, for `model.language_model.` names, under
    /// the plain `model.` prefix that [`gguf_to_hf_name`] produces.
    #[must_use]
    pub fn weights_for_tensor(&self, name: &str) -> Option<Vec<f32>> {
        self.weights(name).or_else(|| {
            name.strip_prefix("model.language_model.")
                .and_then(|rest| self.weights(&format!("model.{rest}")))
        })
    }
}

/// Map a llama-architecture GGUF tensor name to its HF name.
#[must_use]
pub fn gguf_to_hf_name(name: &str) -> Option<String> {
    let rest = name.strip_prefix("blk.")?;
    let (layer, tail) = rest.split_once('.')?;
    let (module, suffix) = tail.split_once('.')?;
    let hf = match module {
        "attn_q" => "self_attn.q_proj",
        "attn_k" => "self_attn.k_proj",
        "attn_v" => "self_attn.v_proj",
        "attn_output" => "self_attn.o_proj",
        "ffn_gate" => "mlp.gate_proj",
        "ffn_up" => "mlp.up_proj",
        "ffn_down" => "mlp.down_proj",
        _ => return None,
    };
    Some(format!("model.layers.{layer}.{hf}.{suffix}"))
}

/// `true` when [`quantize_with_imatrix`] has a calibrated path for `dtype`.
#[must_use]
pub fn supports_imatrix(dtype: GgmlDType) -> bool {
    matches!(
        dtype,
        GgmlDType::Q4K | GgmlDType::Q5K | GgmlDType::Q6K | GgmlDType::Q8_0
    )
}

/// Quantize `t` (CPU, f32) to `dtype` using column importances `w`
/// (`len == last dim`). Falls back to plain quantization for dtypes without a
/// calibrated path.
pub fn quantize_with_imatrix(
    t: &Tensor,
    w: &[f32],
    dtype: GgmlDType,
    dev: &Device,
) -> Result<QTensor, QuantizeError> {
    match dtype {
        GgmlDType::Q8_0 => quantize_q8_0_weighted(t, w, dev),
        d if supports_imatrix(d) => Ok(QTensor::quantize_imatrix_onto(t, w, d, dev)?),
        d => Ok(QTensor::quantize_onto(t, d, dev)?),
    }
}

/// Q8_0 with an importance-weighted per-block scale search.
///
/// Candidate scales are `amax/127 * f` for `f` in `[0.80, 1.00]`; `f = 1.0` is
/// exactly the uncalibrated scale, so the chosen block's weighted error is never
/// larger than the uncalibrated one. Every candidate has `d <= amax/127`, so the
/// block's largest element always lands on `+-127`: re-quantizing the
/// reconstruction `d*q` with Candle's standard Q8_0 recovers the same `d` and
/// `q`, which is how the block is written without hand-packing f16 bytes.
pub fn quantize_q8_0_weighted(
    t: &Tensor,
    w: &[f32],
    dev: &Device,
) -> Result<QTensor, QuantizeError> {
    const BLK: usize = 32;
    let dims = t.dims().to_vec();
    let n_per_row = *dims.last().unwrap_or(&0);
    if w.len() != n_per_row || !n_per_row.is_multiple_of(BLK) {
        return Err(QuantizeError::PolicyViolation(format!(
            "q8_0 imatrix: weights len {} vs last dim {n_per_row}",
            w.len()
        )));
    }
    let xs = t.flatten_all()?.to_vec1::<f32>()?;
    let mut recon = vec![0f32; xs.len()];
    for (bi, (blk, out)) in xs
        .as_chunks::<BLK>()
        .0
        .iter()
        .zip(recon.as_chunks_mut::<BLK>().0.iter_mut())
        .enumerate()
    {
        let col0 = (bi * BLK) % n_per_row;
        let bw = &w[col0..col0 + BLK];
        let amax = blk.iter().fold(0f32, |a, x| a.max(x.abs()));
        if amax == 0.0 {
            continue;
        }
        let err = |d: f32| -> f32 {
            blk.iter()
                .zip(bw)
                .map(|(&x, &wi)| {
                    let q = (x / d).round().clamp(-127.0, 127.0);
                    wi * (x - q * d).powi(2)
                })
                .sum()
        };
        let base = amax / 127.0;
        let mut best = (err(base), base);
        for step in 0..20 {
            let d = base * (0.80 + 0.01 * step as f32);
            let e = err(d);
            if e < best.0 {
                best = (e, d);
            }
        }
        let d = best.1;
        for (o, &x) in out.iter_mut().zip(blk) {
            *o = (x / d).round().clamp(-127.0, 127.0) * d;
        }
    }
    let rt = Tensor::from_vec(recon, dims, &Device::Cpu)?;
    Ok(QTensor::quantize_onto(&rt, GgmlDType::Q8_0, dev)?)
}

/// Activation-weighted squared error `sum_ij w_j (src - deq)_ij^2`.
pub fn weighted_error(src: &Tensor, q: &QTensor, w: &[f32]) -> Result<f64, QuantizeError> {
    let deq = q.dequantize(&Device::Cpu)?;
    let diff = (src - &deq)?.flatten_all()?.to_vec1::<f32>()?;
    let n = w.len();
    Ok(diff
        .iter()
        .enumerate()
        .map(|(i, d)| f64::from(w[i % n]) * f64::from(*d) * f64::from(*d))
        .sum())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fixture: weights `rows x 256`, plus a skewed importance vector where a
    /// few columns see 100x larger activations (the outlier-channel pattern
    /// that makes imatrix worth it).
    fn fixture() -> (Tensor, Vec<f32>) {
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut rnd = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 40) as f32 / (1u64 << 24) as f32 - 0.5
        };
        let (rows, cols) = (16usize, 256usize);
        let data: Vec<f32> = (0..rows * cols)
            .map(|i| {
                let v = rnd();
                // heavy-tailed: occasional large entries widen block ranges
                if i % 37 == 0 { v * 8.0 } else { v }
            })
            .collect();
        let t = Tensor::from_vec(data, (rows, cols), &Device::Cpu).unwrap();
        let mut im = Imatrix::new();
        let acts: Vec<f32> = (0..64 * cols)
            .map(|i| {
                let c = i % cols;
                let a = rnd();
                if c % 16 == 3 { a * 10.0 } else { a * 0.1 }
            })
            .collect();
        im.accumulate("w", &acts, cols).unwrap();
        (t, im.weights("w").unwrap())
    }

    #[test]
    fn accumulate_is_mean_square_per_column() {
        let mut im = Imatrix::new();
        im.accumulate("w", &[1.0, 2.0, 3.0, 4.0], 2).unwrap();
        im.accumulate("w", &[0.0, 0.0], 2).unwrap();
        let w = im.weights("w").unwrap();
        assert!((w[0] - 10.0 / 3.0).abs() < 1e-6 && (w[1] - 20.0 / 3.0).abs() < 1e-6);
        assert!(im.accumulate("w", &[1.0, 2.0, 3.0], 3).is_err());
    }

    #[test]
    fn calibrated_error_le_uncalibrated_q8_0_and_q4k() {
        let (t, w) = fixture();
        for dtype in [GgmlDType::Q8_0, GgmlDType::Q4K, GgmlDType::Q6K] {
            let plain = QTensor::quantize_onto(&t, dtype, &Device::Cpu).unwrap();
            let cal = quantize_with_imatrix(&t, &w, dtype, &Device::Cpu).unwrap();
            assert_eq!(cal.dtype(), dtype);
            let ep = weighted_error(&t, &plain, &w).unwrap();
            let ec = weighted_error(&t, &cal, &w).unwrap();
            assert!(ec <= ep, "{dtype:?}: calibrated {ec} > uncalibrated {ep}");
        }
    }

    #[test]
    fn gguf_names_map_to_hf() {
        assert_eq!(
            gguf_to_hf_name("blk.3.ffn_down.weight").as_deref(),
            Some("model.layers.3.mlp.down_proj.weight")
        );
        assert_eq!(gguf_to_hf_name("token_embd.weight"), None);
        let mut im = Imatrix::new();
        im.insert("model.layers.0.self_attn.q_proj.weight", vec![1.0; 4]);
        assert!(
            im.weights_for_tensor("model.language_model.layers.0.self_attn.q_proj.weight")
                .is_some()
        );
    }
}
