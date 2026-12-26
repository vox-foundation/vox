//! OSFT: orthogonal subspace fine-tuning for dense-weight consolidation.
//!
//! Folding a spoke into dense weights can overwrite what the base already
//! knows. OSFT (Nayak et al. 2025, "Sculpting Subspaces") takes a one-time SVD
//! `W = U S V^T` of each target weight, freezes the top `k` singular
//! directions, and constrains every update to the orthogonal complement:
//!
//! ```text
//! dW <- (I - U_k U_k^T) dW (I - V_k V_k^T)
//! ```
//!
//! so `U_k^T dW = 0` and `dW V_k = 0`: the frozen singular triplets
//! `(u_i, s_i, v_i)` stay exact singular triplets of the updated weight and
//! `W x` is unchanged for any `x` in `span(V_k)`.
//!
//! `unfreeze_rank_ratio` is the trainable share of the rank (default 0.25,
//! i.e. the top 75% of directions are frozen).
//!
//! Both the gradient and the optimizer's *update* are projected. Projecting
//! `W_new - W_old` is what guarantees the invariant (Adam's per-element
//! normalisation leaves the subspace, and weight decay does too). Projecting the
//! gradient first keeps Adam's moments inside it, so the projected step still
//! descends; without that the loss could end higher than it started.

use candle_core::backprop::GradStore;
use candle_core::{DType, Result, Tensor, Var};
use candle_nn::Optimizer;

/// Default trainable share of each weight's rank.
pub const OSFT_DEFAULT_UNFREEZE_RANK_RATIO: f64 = 0.25;

/// Thin SVD of a row-major `m x n` matrix by one-sided Jacobi, in f64.
/// Returns `(U [m x r], S [r], V [n x r])`, `r = min(m, n)`, `S` descending.
fn jacobi_svd(a: &[f64], m: usize, n: usize) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    if m < n {
        // SVD of A^T, then swap U and V.
        let mut at = vec![0.0; m * n];
        for i in 0..m {
            for j in 0..n {
                at[j * m + i] = a[i * n + j];
            }
        }
        let (u, s, v) = jacobi_svd(&at, n, m);
        return (v, s, u);
    }
    // Columns of `u` are rotated until mutually orthogonal; `v` accumulates the rotations.
    let mut u = a.to_vec();
    let mut v = vec![0.0; n * n];
    for i in 0..n {
        v[i * n + i] = 1.0;
    }
    for _sweep in 0..60 {
        let mut off = 0.0f64;
        for p in 0..n {
            for q in p + 1..n {
                let (mut alpha, mut beta, mut gamma) = (0.0, 0.0, 0.0);
                for i in 0..m {
                    let (x, y) = (u[i * n + p], u[i * n + q]);
                    alpha += x * x;
                    beta += y * y;
                    gamma += x * y;
                }
                if gamma.abs() <= 1e-15 * (alpha * beta).sqrt() {
                    continue;
                }
                off = off.max(gamma.abs() / (alpha * beta).sqrt());
                let zeta = (beta - alpha) / (2.0 * gamma);
                let t = zeta.signum() / (zeta.abs() + (1.0 + zeta * zeta).sqrt());
                let t = if zeta == 0.0 { 1.0 } else { t };
                let c = 1.0 / (1.0 + t * t).sqrt();
                let s = c * t;
                for i in 0..m {
                    let (x, y) = (u[i * n + p], u[i * n + q]);
                    u[i * n + p] = c * x - s * y;
                    u[i * n + q] = s * x + c * y;
                }
                for i in 0..n {
                    let (x, y) = (v[i * n + p], v[i * n + q]);
                    v[i * n + p] = c * x - s * y;
                    v[i * n + q] = s * x + c * y;
                }
            }
        }
        if off < 1e-12 {
            break;
        }
    }
    let mut sv: Vec<(f64, usize)> = (0..n)
        .map(|j| ((0..m).map(|i| u[i * n + j].powi(2)).sum::<f64>().sqrt(), j))
        .collect();
    sv.sort_by(|x, y| y.0.total_cmp(&x.0));
    let mut uo = vec![0.0; m * n];
    let mut vo = vec![0.0; n * n];
    let mut so = vec![0.0; n];
    for (k, &(s, j)) in sv.iter().enumerate() {
        so[k] = s;
        for i in 0..m {
            uo[i * n + k] = if s > 0.0 { u[i * n + j] / s } else { 0.0 };
        }
        for i in 0..n {
            vo[i * n + k] = v[i * n + j];
        }
    }
    (uo, so, vo)
}

/// Frozen top-`k` singular subspace of one weight.
pub struct OsftProjector {
    /// `[out, k]`
    pub u_k: Tensor,
    /// `[in, k]`
    pub v_k: Tensor,
    /// All singular values (descending), for reporting.
    pub singular_values: Vec<f32>,
}

impl OsftProjector {
    /// One-time SVD of `w` (`[out, in]`, read as FP32) freezing the top
    /// `round(r * (1 - unfreeze_rank_ratio))` directions.
    pub fn new(w: &Tensor, unfreeze_rank_ratio: f64) -> Result<Self> {
        if !(unfreeze_rank_ratio > 0.0 && unfreeze_rank_ratio <= 1.0) {
            candle_core::bail!(
                "osft unfreeze_rank_ratio must be in (0, 1], got {unfreeze_rank_ratio}"
            );
        }
        let (m, n) = w.dims2()?;
        let data: Vec<f64> = w
            .to_dtype(DType::F32)?
            .flatten_all()?
            .to_vec1::<f32>()?
            .into_iter()
            .map(f64::from)
            .collect();
        let (u, s, v) = jacobi_svd(&data, m, n);
        let r = m.min(n);
        let k = ((r as f64) * (1.0 - unfreeze_rank_ratio)).round() as usize;
        let take = |mat: &[f64], rows: usize| -> Result<Tensor> {
            let cols: Vec<f32> = (0..rows)
                .flat_map(|i| (0..k).map(move |j| mat[i * r + j] as f32))
                .collect();
            Tensor::from_vec(cols, (rows, k), w.device())
        };
        Ok(Self {
            u_k: take(&u, m)?,
            v_k: take(&v, n)?,
            singular_values: s.iter().map(|&x| x as f32).collect(),
        })
    }

    #[must_use]
    pub fn frozen_rank(&self) -> usize {
        self.u_k.dims()[1]
    }

    /// `(I - U_k U_k^T) d (I - V_k V_k^T)`.
    pub fn project(&self, d: &Tensor) -> Result<Tensor> {
        if self.frozen_rank() == 0 {
            return Ok(d.clone());
        }
        let d = d.to_dtype(DType::F32)?;
        let left = (&d - self.u_k.matmul(&self.u_k.t()?.matmul(&d)?)?)?;
        &left - left.matmul(&self.v_k)?.matmul(&self.v_k.t()?)?
    }
}

/// Dense-weight consolidation trainer option: wraps any Candle optimizer so
/// every step's update to each target weight stays in its OSFT complement.
pub struct OsftDense<O: Optimizer> {
    pub opt: O,
    pub targets: Vec<(Var, OsftProjector)>,
}

impl<O: Optimizer> OsftDense<O> {
    /// Build projectors (one SVD per target) from the current weights.
    pub fn new(opt: O, targets: Vec<Var>, unfreeze_rank_ratio: f64) -> Result<Self> {
        let targets = targets
            .into_iter()
            .map(|v| {
                let p = OsftProjector::new(v.as_tensor(), unfreeze_rank_ratio)?;
                Ok((v, p))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self { opt, targets })
    }

    pub fn step(&mut self, mut grads: GradStore) -> Result<()> {
        for (v, p) in &self.targets {
            if let Some(g) = grads.remove(v) {
                grads.insert(v, p.project(&g)?.to_dtype(v.dtype())?);
            }
        }
        let before: Vec<Tensor> = self
            .targets
            .iter()
            .map(|(v, _)| v.as_tensor().copy())
            .collect::<Result<_>>()?;
        self.opt.step(&grads)?;
        for ((v, p), old) in self.targets.iter().zip(before) {
            let delta = (v.as_tensor() - &old)?;
            v.set(&(old + p.project(&delta)?.to_dtype(v.dtype())?)?)?;
        }
        Ok(())
    }
}

/// Result of [`consolidate_linear_file`].
#[derive(Debug, Clone, PartialEq)]
pub struct OsftConsolidateReport {
    pub frozen_rank: usize,
    pub loss_before: f32,
    pub loss_after: f32,
}

/// Dense OSFT consolidation of one linear weight (`vox mens osft-consolidate`).
///
/// `weights` holds `tensor` (`[out, in]`); `data` holds `x` (`[n, in]`) and `y` (`[n, out]`).
/// Trains `W` with AdamW on `mse(x W^T, y)` through [`OsftDense`], so the frozen singular
/// directions of the original `W` stay intact, and writes every tensor of `weights` (with the
/// consolidated one replaced) to `output`.
pub fn consolidate_linear_file(
    weights: &std::path::Path,
    tensor: &str,
    data: &std::path::Path,
    unfreeze_rank_ratio: f64,
    steps: usize,
    lr: f64,
    output: &std::path::Path,
) -> anyhow::Result<OsftConsolidateReport> {
    use candle_core::Device;
    use candle_nn::{AdamW, ParamsAdamW};
    anyhow::ensure!(
        unfreeze_rank_ratio > 0.0 && unfreeze_rank_ratio <= 1.0,
        "--unfreeze-rank-ratio must be in (0, 1] (got {unfreeze_rank_ratio})"
    );
    let dev = Device::Cpu;
    let mut all = candle_core::safetensors::load(weights, &dev)?;
    let w = all
        .get(tensor)
        .ok_or_else(|| anyhow::anyhow!("tensor `{tensor}` not found in {}", weights.display()))?
        .to_dtype(DType::F32)?;
    let d = candle_core::safetensors::load(data, &dev)?;
    let (x, y) = match (d.get("x"), d.get("y")) {
        (Some(x), Some(y)) => (x.to_dtype(DType::F32)?, y.to_dtype(DType::F32)?),
        _ => anyhow::bail!("{} must contain tensors `x` and `y`", data.display()),
    };
    let var = Var::from_tensor(&w)?;
    let loss_of =
        |v: &Var| -> Result<Tensor> { (x.matmul(&v.as_tensor().t()?)? - &y)?.sqr()?.mean_all() };
    let loss_before = loss_of(&var)?.to_scalar::<f32>()?;
    let opt = AdamW::new(
        vec![var.clone()],
        ParamsAdamW {
            lr,
            ..Default::default()
        },
    )?;
    let mut tr = OsftDense::new(opt, vec![var.clone()], unfreeze_rank_ratio)?;
    let frozen_rank = tr.targets[0].1.frozen_rank();
    for _ in 0..steps {
        let grads = loss_of(&var)?.backward()?;
        tr.step(grads)?;
    }
    let loss_after = loss_of(&var)?.to_scalar::<f32>()?;
    all.insert(tensor.to_string(), var.as_tensor().clone());
    candle_core::safetensors::save(&all, output)?;
    Ok(OsftConsolidateReport {
        frozen_rank,
        loss_before,
        loss_after,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use candle_core::Device;
    use candle_nn::{AdamW, ParamsAdamW};

    fn max_abs(t: &Tensor) -> f32 {
        t.abs()
            .unwrap()
            .max_all()
            .unwrap()
            .to_scalar::<f32>()
            .unwrap()
    }

    #[test]
    fn svd_reconstructs_and_is_orthonormal() {
        for (m, n) in [(6usize, 4usize), (4, 6)] {
            let w = Tensor::randn(0f32, 1.0, (m, n), &Device::Cpu).unwrap();
            let p = OsftProjector::new(&w, 1.0).unwrap(); // k = 0
            assert_eq!(p.frozen_rank(), 0);
            let data: Vec<f64> = w
                .flatten_all()
                .unwrap()
                .to_vec1::<f32>()
                .unwrap()
                .into_iter()
                .map(f64::from)
                .collect();
            let (u, s, v) = jacobi_svd(&data, m, n);
            let r = m.min(n);
            for i in 0..m {
                for j in 0..n {
                    let rec: f64 = (0..r).map(|k| u[i * r + k] * s[k] * v[j * r + k]).sum();
                    assert!((rec - data[i * n + j]).abs() < 1e-9);
                }
            }
            assert!(s.windows(2).all(|x| x[0] >= x[1]));
        }
    }

    /// Frozen singular directions do not move under AdamW (which is not
    /// gradient-linear) with weight decay.
    #[test]
    fn frozen_directions_do_not_move() {
        let dev = Device::Cpu;
        let w0 = Tensor::randn(0f32, 1.0, (8, 8), &dev).unwrap();
        let var = Var::from_tensor(&w0).unwrap();
        let opt = AdamW::new(
            vec![var.clone()],
            ParamsAdamW {
                lr: 0.05,
                weight_decay: 0.1,
                ..Default::default()
            },
        )
        .unwrap();
        let mut tr =
            OsftDense::new(opt, vec![var.clone()], OSFT_DEFAULT_UNFREEZE_RANK_RATIO).unwrap();
        assert_eq!(tr.targets[0].1.frozen_rank(), 6);
        let (u_k, v_k) = (tr.targets[0].1.u_k.clone(), tr.targets[0].1.v_k.clone());
        let target = Tensor::randn(0f32, 1.0, (8, 8), &dev).unwrap();
        for _ in 0..50 {
            let loss = (var.as_tensor() - &target)
                .unwrap()
                .sqr()
                .unwrap()
                .sum_all()
                .unwrap();
            tr.step(loss.backward().unwrap()).unwrap();
        }
        let w1 = var.as_tensor();
        let moved = max_abs(&(w1 - &w0).unwrap());
        assert!(moved > 1e-2, "complement must still train (moved {moved})");
        let core0 = u_k.t().unwrap().matmul(&w0).unwrap().matmul(&v_k).unwrap();
        let core1 = u_k.t().unwrap().matmul(w1).unwrap().matmul(&v_k).unwrap();
        assert!(max_abs(&(core1 - core0).unwrap()) < 1e-4);
        assert!(max_abs(&(w1.matmul(&v_k).unwrap() - w0.matmul(&v_k).unwrap()).unwrap()) < 1e-4);
        assert!(
            max_abs(
                &(u_k.t().unwrap().matmul(w1).unwrap() - u_k.t().unwrap().matmul(&w0).unwrap())
                    .unwrap()
            ) < 1e-4
        );
    }

    /// Toy sequential tasks: task A lives in the dominant subspace of W, then
    /// task B is trained. Plain AdamW forgets A; OSFT keeps it while B still learns.
    #[test]
    fn sequential_task_retention() {
        let dev = Device::Cpu;
        let d = 8usize;
        // W_A: strong directions on the first 6 input axes (task A), weak elsewhere.
        let diag: Vec<f32> = (0..d)
            .map(|i| if i < 6 { 5.0 - 0.5 * i as f32 } else { 0.1 })
            .collect();
        let w_a = Tensor::from_vec(
            (0..d * d)
                .map(|i| if i / d == i % d { diag[i / d] } else { 0.0 })
                .collect::<Vec<f32>>(),
            (d, d),
            &dev,
        )
        .unwrap();
        let x_a = Tensor::randn(0f32, 1.0, (32, d), &dev)
            .unwrap()
            .broadcast_mul(
                &Tensor::from_vec(
                    (0..d)
                        .map(|i| if i < 6 { 1f32 } else { 0.0 })
                        .collect::<Vec<_>>(),
                    d,
                    &dev,
                )
                .unwrap(),
            )
            .unwrap();
        let y_a = x_a.matmul(&w_a.t().unwrap()).unwrap();
        let x_b = Tensor::randn(0f32, 1.0, (32, d), &dev).unwrap();
        let w_b = Tensor::randn(0f32, 1.0, (d, d), &dev).unwrap();
        let y_b = x_b.matmul(&w_b.t().unwrap()).unwrap();
        let loss = |w: &Tensor, x: &Tensor, y: &Tensor| {
            (x.matmul(&w.t().unwrap()).unwrap() - y)
                .unwrap()
                .sqr()
                .unwrap()
                .mean_all()
                .unwrap()
        };
        let train_b = |osft: bool| -> (f32, f32) {
            let var = Var::from_tensor(&w_a).unwrap();
            let opt = AdamW::new(
                vec![var.clone()],
                ParamsAdamW {
                    lr: 0.05,
                    weight_decay: 0.0,
                    ..Default::default()
                },
            )
            .unwrap();
            let mut tr =
                OsftDense::new(opt, vec![var.clone()], if osft { 0.25 } else { 1.0 }).unwrap();
            for _ in 0..200 {
                let l = loss(var.as_tensor(), &x_b, &y_b);
                tr.step(l.backward().unwrap()).unwrap();
            }
            let la = loss(var.as_tensor(), &x_a, &y_a)
                .to_scalar::<f32>()
                .unwrap();
            let lb = loss(var.as_tensor(), &x_b, &y_b)
                .to_scalar::<f32>()
                .unwrap();
            (la, lb)
        };
        let lb0 = loss(&w_a, &x_b, &y_b).to_scalar::<f32>().unwrap();
        let (la_plain, _) = train_b(false);
        let (la_osft, lb_osft) = train_b(true);
        assert!(la_osft < 1e-6, "OSFT task-A loss {la_osft}");
        assert!(
            la_plain > 1.0,
            "plain fine-tuning should forget task A ({la_plain})"
        );
        assert!(
            lb_osft < lb0,
            "task B must still learn: {lb_osft} vs start {lb0}"
        );
    }

    #[test]
    fn consolidate_linear_file_reduces_loss_and_writes_output() {
        let dev = Device::Cpu;
        let dir = tempfile::tempdir().unwrap();
        let w = Tensor::randn(0f32, 1.0, (6, 6), &dev).unwrap();
        let x = Tensor::randn(0f32, 1.0, (16, 6), &dev).unwrap();
        let y = x
            .matmul(&Tensor::randn(0f32, 1.0, (6, 6), &dev).unwrap())
            .unwrap();
        let (wp, dp, op) = (
            dir.path().join("w.safetensors"),
            dir.path().join("d.safetensors"),
            dir.path().join("o.safetensors"),
        );
        let one = |k: &str, t: Tensor| std::collections::HashMap::from([(k.to_string(), t)]);
        candle_core::safetensors::save(&one("lin.weight", w), &wp).unwrap();
        candle_core::safetensors::save(
            &std::collections::HashMap::from([("x".to_string(), x), ("y".to_string(), y)]),
            &dp,
        )
        .unwrap();
        let rep = consolidate_linear_file(&wp, "lin.weight", &dp, 0.5, 100, 0.02, &op).unwrap();
        assert_eq!(rep.frozen_rank, 3);
        assert!(rep.loss_after < rep.loss_before, "{rep:?}");
        assert!(
            candle_core::safetensors::load(&op, &dev)
                .unwrap()
                .contains_key("lin.weight")
        );
        assert!(consolidate_linear_file(&wp, "nope", &dp, 0.5, 1, 0.1, &op).is_err());
    }
}
