//! QDoRA: weight-decomposed low-rank adaptation over a (dequantized) 4-bit base.
//!
//! DoRA (Liu et al. 2024, arXiv:2402.09353) splits the adapted weight into a
//! per-output magnitude and a unit direction:
//!
//! ```text
//! W' = m * (W + s*B*A) / ||W + s*B*A||_row
//! ```
//!
//! `m` (shape `[out]`) is trainable and initialised to `||W||_row`, so at
//! init (`B = 0`) `W' == W` exactly, the same starting point as LoRA. As in the
//! paper and PEFT, the row norm is treated as a constant in backward
//! (detached), which keeps the extra memory to one `[out]` vector per layer.
//! The forward is computed without materialising `W'`:
//!
//! ```text
//! y = (m / ||W + s*B*A||) * (x W^T + s * dropout(x) A^T B^T)
//! ```
//!
//! so a QLoRA layer only needs its usual `base + lora` output plus the
//! detached norm. Recipe used by `LoraTrainingConfig::with_qdora_recipe`:
//! rank 16, dropout 0.05 (accepted range 0.05..=0.10).
//!
//! When to turn it on: see [`qdora_triggered`] and
//! `docs/src/how-to/mens-qdora-osft-imatrix.md` (the `CANARY-03` 3-seed
//! calibration spread rule).

use candle_core::{D, DType, Result, Tensor, Var};

/// QDoRA recipe rank.
pub const QDORA_RANK: usize = 16;
/// QDoRA recipe dropout bounds (inclusive).
pub const QDORA_DROPOUT_MIN: f64 = 0.05;
pub const QDORA_DROPOUT_MAX: f64 = 0.10;
/// `CANARY-03` trigger (3-seed spread above 7.7 pp): single source in `vox_eval`, re-exported here.
pub use vox_eval::canary_ladder::{QDORA_SEED_SPREAD_TRIGGER_PP, qdora_triggered};

const NORM_EPS: f64 = 1e-8;

/// Per-output-row L2 norm of `w` (`[out, in]` -> `[out]`): the DoRA magnitude init.
pub fn magnitude_init(w: &Tensor) -> Result<Tensor> {
    w.to_dtype(DType::F32)?.sqr()?.sum(D::Minus1)?.sqrt()
}

/// `W + s * B * A` (the LoRA-merged weight). `a: [r, in]`, `b: [out, r]`.
pub fn merge_lora(w: &Tensor, a: &Tensor, b: &Tensor, scale: f64) -> Result<Tensor> {
    w.to_dtype(DType::F32)?.add(&(b.matmul(a)? * scale)?)
}

/// Detached `||W + s*B*A||_row` (`[out]`).
pub fn weight_norm_detached(w: &Tensor, a: &Tensor, b: &Tensor, scale: f64) -> Result<Tensor> {
    magnitude_init(&merge_lora(w, &a.detach(), &b.detach(), scale)?)
}

/// Merged DoRA weight `m * (W + s*B*A) / ||W + s*B*A||_row` for export/serving.
pub fn merge_dora(w: &Tensor, a: &Tensor, b: &Tensor, scale: f64, m: &Tensor) -> Result<Tensor> {
    let combined = merge_lora(w, a, b, scale)?;
    let norm = (magnitude_init(&combined)? + NORM_EPS)?;
    let factor = m.to_dtype(DType::F32)?.div(&norm)?.unsqueeze(1)?;
    combined.broadcast_mul(&factor)
}

/// Rescale a layer output `[.., out]` (base + LoRA) by `m / norm`.
pub fn rescale_output(out: &Tensor, m: &Tensor, norm: &Tensor) -> Result<Tensor> {
    let factor = m.div(&(norm + NORM_EPS)?)?.to_dtype(out.dtype())?;
    out.broadcast_mul(&factor)
}

/// A trainable DoRA linear over a frozen base weight (the dequantized NF4
/// weight in QDoRA). Trainable: `a`, `b`, `magnitude`.
pub struct DoraLinear {
    pub base: Tensor,
    pub a: Var,
    pub b: Var,
    pub magnitude: Var,
    pub scale: f64,
    pub dropout: f32,
}

impl DoraLinear {
    /// LoRA-style init: `a` small random, `b = 0`, `magnitude = ||W||_row`.
    pub fn new(base: &Tensor, rank: usize, alpha: f64, dropout: f32) -> Result<Self> {
        let base = base.to_dtype(DType::F32)?.detach();
        let (out, inp) = base.dims2()?;
        let dev = base.device();
        let bound = (1.0 / inp as f64).sqrt();
        let a = Var::from_tensor(
            &Tensor::rand(-bound, bound, (rank, inp), dev)?.to_dtype(DType::F32)?,
        )?;
        let b = Var::zeros((out, rank), DType::F32, dev)?;
        let magnitude = Var::from_tensor(&magnitude_init(&base)?)?;
        Ok(Self {
            base,
            a,
            b,
            magnitude,
            scale: alpha / rank as f64,
            dropout,
        })
    }

    #[must_use]
    pub fn trainable_vars(&self) -> Vec<Var> {
        vec![self.a.clone(), self.b.clone(), self.magnitude.clone()]
    }

    /// `x: [n, in]` -> `[n, out]`. Dropout applies to the LoRA branch input only
    /// (as in PEFT), and only when `train`.
    pub fn forward(&self, x: &Tensor, train: bool) -> Result<Tensor> {
        let base_out = x.matmul(&self.base.t()?)?;
        let xd = if train && self.dropout > 0.0 {
            candle_nn::ops::dropout(x, self.dropout)?
        } else {
            x.clone()
        };
        let lora = (xd
            .matmul(&self.a.as_tensor().t()?)?
            .matmul(&self.b.as_tensor().t()?)?
            * self.scale)?;
        let norm = weight_norm_detached(
            &self.base,
            self.a.as_tensor(),
            self.b.as_tensor(),
            self.scale,
        )?;
        rescale_output(&(base_out + lora)?, self.magnitude.as_tensor(), &norm)
    }

    /// Merged weight for export (`[out, in]`).
    pub fn merged(&self) -> Result<Tensor> {
        merge_dora(
            &self.base,
            self.a.as_tensor(),
            self.b.as_tensor(),
            self.scale,
            self.magnitude.as_tensor(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use candle_core::Device;

    fn max_abs_diff(a: &Tensor, b: &Tensor) -> f32 {
        (a - b)
            .unwrap()
            .abs()
            .unwrap()
            .max_all()
            .unwrap()
            .to_scalar::<f32>()
            .unwrap()
    }

    fn w() -> Tensor {
        Tensor::randn(0f32, 1.0, (6, 8), &Device::Cpu).unwrap()
    }

    #[test]
    fn magnitude_init_is_row_l2_norm() {
        let w = Tensor::new(&[[3f32, 4.0], [0.0, 2.0]], &Device::Cpu).unwrap();
        let m = magnitude_init(&w).unwrap().to_vec1::<f32>().unwrap();
        assert_eq!(m, vec![5.0, 2.0]);
    }

    #[test]
    fn at_init_dora_equals_lora_equals_base() {
        let base = w();
        let layer = DoraLinear::new(&base, QDORA_RANK, 32.0, 0.05).unwrap();
        let lora =
            merge_lora(&base, layer.a.as_tensor(), layer.b.as_tensor(), layer.scale).unwrap();
        assert!(max_abs_diff(&layer.merged().unwrap(), &lora) < 1e-5);
        assert!(max_abs_diff(&lora, &base) < 1e-6);
        let x = Tensor::randn(0f32, 1.0, (4, 8), &Device::Cpu).unwrap();
        let y = layer.forward(&x, false).unwrap();
        assert!(max_abs_diff(&y, &x.matmul(&base.t().unwrap()).unwrap()) < 1e-4);
    }

    #[test]
    fn merge_matches_lora_when_magnitude_tracks_norm_and_forward_matches_merge() {
        let base = w();
        let layer = DoraLinear::new(&base, 4, 8.0, 0.0).unwrap();
        layer
            .b
            .set(&Tensor::randn(0f32, 0.3, (6, 4), &Device::Cpu).unwrap())
            .unwrap();
        // Arbitrary trained magnitude: forward == x @ merged^T.
        layer
            .magnitude
            .set(&Tensor::rand(0.5f32, 2.0, 6, &Device::Cpu).unwrap())
            .unwrap();
        let x = Tensor::randn(0f32, 1.0, (3, 8), &Device::Cpu).unwrap();
        let y = layer.forward(&x, false).unwrap();
        let merged = layer.merged().unwrap();
        assert!(max_abs_diff(&y, &x.matmul(&merged.t().unwrap()).unwrap()) < 1e-4);
        // m == ||W + sBA||: DoRA reduces to LoRA.
        let lora =
            merge_lora(&base, layer.a.as_tensor(), layer.b.as_tensor(), layer.scale).unwrap();
        layer
            .magnitude
            .set(&magnitude_init(&lora).unwrap())
            .unwrap();
        assert!(max_abs_diff(&layer.merged().unwrap(), &lora) < 1e-4);
    }

    #[test]
    fn gradients_reach_magnitude_and_b_with_norm_detached() {
        let layer = DoraLinear::new(&w(), 4, 8.0, 0.1).unwrap();
        let x = Tensor::randn(0f32, 1.0, (5, 8), &Device::Cpu).unwrap();
        let loss = layer
            .forward(&x, true)
            .unwrap()
            .sqr()
            .unwrap()
            .sum_all()
            .unwrap();
        let grads = loss.backward().unwrap();
        for v in [&layer.magnitude, &layer.b] {
            let g = grads.get(v.as_tensor()).expect("grad present");
            assert!(
                g.abs()
                    .unwrap()
                    .sum_all()
                    .unwrap()
                    .to_scalar::<f32>()
                    .unwrap()
                    > 0.0
            );
        }
    }

    /// The production trainer layer (`qlora_rs::QuantizedLinear::from_weight_with_varbuilder`,
    /// the call both Candle plugins make) with `use_dora` must equal the reference DoRA math,
    /// train its magnitude through the VarMap, and drop out only on grad-tracked forwards.
    #[test]
    fn qlora_training_layer_applies_dora_and_dropout_like_the_reference() {
        use candle_nn::{VarBuilder, VarMap};
        use qlora_rs::quantization::ComputeDType;
        use qlora_rs::{QLoraConfig, QuantizedLinear};

        let dev = Device::Cpu;
        let (out_f, in_f, rank) = (6usize, 64usize, 4usize);
        let mut cfg = QLoraConfig::preset_all_bf16(rank, 2 * rank);
        cfg.quantization.compute_dtype = ComputeDType::F32;
        cfg.cache_dequantized = true;
        cfg.use_dora = true;
        let w = Tensor::randn(0f32, 1.0, (out_f, in_f), &dev).unwrap();
        let vm = VarMap::new();
        let vb = VarBuilder::from_varmap(&vm, DType::F32, &dev);
        let layer =
            QuantizedLinear::from_weight_with_varbuilder(&w, None, &cfg, vb.pp("l0")).unwrap();
        let w_deq = layer
            .cached_weight()
            .expect("cached dequantized base")
            .clone();
        let x = Tensor::randn(0f32, 1.0, (3, in_f), &dev).unwrap();

        let var = |k: &str| vm.data().lock().unwrap().get(k).expect(k).clone();
        // peft-rs builds lora_b with kaiming; the trainer zeroes it right after the build.
        var("l0.lora_b.weight")
            .set(&Tensor::zeros((out_f, rank), DType::F32, &dev).unwrap())
            .unwrap();
        // Init: B = 0 and delta = 0, so the layer is the dequantized base.
        let y0 = layer.forward(&x).unwrap();
        assert!(max_abs_diff(&y0, &x.matmul(&w_deq.t().unwrap()).unwrap()) < 1e-3);

        let (a, b, delta) = (
            var("l0.lora_a.weight"),
            var("l0.lora_b.weight"),
            var("l0.dora_magnitude_delta.weight"),
        );
        b.set(&Tensor::randn(0f32, 0.3, (out_f, rank), &dev).unwrap())
            .unwrap();
        delta
            .set(&Tensor::rand(0.1f32, 0.9, out_f, &dev).unwrap())
            .unwrap();
        let (m0, _) = layer.dora_magnitude().expect("dora state");
        let m = (m0 + delta.as_tensor()).unwrap();
        let merged = merge_dora(
            &w_deq,
            a.as_tensor(),
            b.as_tensor(),
            layer.lora().scaling(),
            &m,
        )
        .unwrap();
        let y = layer.forward(&x).unwrap();
        assert!(
            max_abs_diff(&y, &x.matmul(&merged.t().unwrap()).unwrap()) < 1e-3,
            "trainer layer forward must equal x @ merge_dora(W, A, B, s, m)^T"
        );

        // The magnitude delta is trained through the same VarMap the optimizer owns.
        let grads = y.sqr().unwrap().sum_all().unwrap().backward().unwrap();
        let g = grads
            .get(delta.as_tensor())
            .expect("grad reaches the magnitude delta");
        assert!(
            g.abs()
                .unwrap()
                .sum_all()
                .unwrap()
                .to_scalar::<f32>()
                .unwrap()
                > 0.0
        );

        // Dropout: stochastic when grads are tracked, identity under no_grad (validation).
        let mut dcfg = cfg.clone();
        dcfg.use_dora = false;
        dcfg.train_dropout = 0.5;
        let vm2 = VarMap::new();
        let dl = QuantizedLinear::from_weight_with_varbuilder(
            &w,
            None,
            &dcfg,
            VarBuilder::from_varmap(&vm2, DType::F32, &dev).pp("l0"),
        )
        .unwrap();
        vm2.data()
            .lock()
            .unwrap()
            .get("l0.lora_b.weight")
            .unwrap()
            .set(&Tensor::randn(0f32, 0.3, (out_f, rank), &dev).unwrap())
            .unwrap();
        let eval1 = candle_core::with_no_grad(|| dl.forward(&x).unwrap());
        let eval2 = candle_core::with_no_grad(|| dl.forward(&x).unwrap());
        assert!(
            max_abs_diff(&eval1, &eval2) < 1e-6,
            "no_grad forward is deterministic"
        );
        let train1 = dl.forward(&x).unwrap();
        let train2 = dl.forward(&x).unwrap();
        assert!(
            max_abs_diff(&train1, &train2) > 1e-6,
            "tracked forward applies dropout"
        );
    }

    #[test]
    fn consolidate_applies_dora_and_osft_and_refuses_both() {
        use crate::merge::consolidate_weight;
        let base = w();
        let a = Tensor::randn(0f32, 0.5, (4, 8), &Device::Cpu).unwrap();
        let b = Tensor::randn(0f32, 0.5, (6, 4), &Device::Cpu).unwrap();
        // DoRA: magnitude delta 0 => rows keep their base norm.
        let zero = Tensor::zeros(6, DType::F32, &Device::Cpu).unwrap();
        let dora = consolidate_weight(&base, &a, &b, 8.0, 4, Some(&zero), None).unwrap();
        let (n_base, n_dora) = (
            magnitude_init(&base).unwrap(),
            magnitude_init(&dora).unwrap(),
        );
        assert!(max_abs_diff(&n_base, &n_dora) < 1e-4);
        // OSFT: freezing every direction (ratio -> tiny) leaves W unchanged.
        let frozen = consolidate_weight(&base, &a, &b, 8.0, 4, None, Some(1e-9)).unwrap();
        assert!(max_abs_diff(&frozen, &base) < 1e-4);
        // OSFT with ratio 1.0 freezes nothing: plain LoRA merge.
        let plain = consolidate_weight(&base, &a, &b, 8.0, 4, None, None).unwrap();
        let open = consolidate_weight(&base, &a, &b, 8.0, 4, None, Some(1.0)).unwrap();
        assert!(max_abs_diff(&plain, &open) < 1e-4);
        assert!(consolidate_weight(&base, &a, &b, 8.0, 4, Some(&zero), Some(0.5)).is_err());
    }

    #[test]
    fn canary_trigger_needs_three_seeds_and_spread_over_threshold() {
        assert!(!qdora_triggered(&[40.0, 50.0]));
        assert!(!qdora_triggered(&[40.0, 44.0, 47.6]));
        assert!(qdora_triggered(&[40.0, 44.0, 47.9]));
    }
}
