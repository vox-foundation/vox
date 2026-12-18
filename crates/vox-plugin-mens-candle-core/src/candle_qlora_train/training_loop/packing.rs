//! Epoch-Windowed Best-Fit Decreasing (`W-BFD`) sequence packing (`PACK-01`, `PACK-02`).
//!
//! Replaces sequential online Next-Fit (`NF`) bin packing with bounded-window
//! (`W = 64`) Best-Fit Decreasing followed by deterministic per-window bin shuffling.
//! This eliminates intra-bin slack on bimodal codegen + `<think>` token distributions
//! while preserving exact per-document boundaries (`doc_ids`, RoPE local position resets,
//! block-diagonal causal masking, and shifted target supervision masks) and preventing
//! long single-document `<think>` bins from clustering at the start of windows or epochs.

use std::collections::{HashSet, VecDeque};

use rand::Rng;
use rand::seq::SliceRandom;

use crate::candle_qlora_train::training_loop::forward::{
    PackedSampleRef, build_packed_mask_and_doc_ids,
};
use crate::candle_qlora_train::training_loop::types::BufferedEncoded;

/// Canonical stochastic window size (`W = 64`) for Epoch-Windowed Best-Fit Decreasing.
pub const W_BFD_WINDOW_SIZE: usize = 64;

/// Token-length accessor for items eligible for sequence-packing bin assignment.
pub trait PackedTokenLen {
    fn packed_token_len(&self) -> usize;
}

impl PackedTokenLen for BufferedEncoded {
    fn packed_token_len(&self) -> usize {
        self.enc.ids.len()
    }
}

impl PackedTokenLen for Vec<u32> {
    fn packed_token_len(&self) -> usize {
        self.len()
    }
}

/// Baseline sequential online Next-Fit (`NF`) bin packer.
///
/// Flushes the open bin as soon as appending the next item would exceed `pack_cap.max(2)`.
pub fn pack_next_fit<I, T>(items: I, pack_cap: usize) -> Vec<Vec<T>>
where
    I: IntoIterator<Item = T>,
    T: PackedTokenLen,
{
    let cap = pack_cap.max(2);
    let mut bins: Vec<Vec<T>> = Vec::new();
    let mut pending_bin: Vec<T> = Vec::new();
    let mut pending_tokens = 0usize;

    for item in items {
        let item_len = item.packed_token_len();
        if !pending_bin.is_empty() && pending_tokens.saturating_add(item_len) > cap {
            bins.push(std::mem::take(&mut pending_bin));
            pending_tokens = 0;
        }
        pending_tokens = pending_tokens.saturating_add(item_len);
        pending_bin.push(item);
    }
    if !pending_bin.is_empty() {
        bins.push(pending_bin);
    }
    bins
}

/// Pack a single window (up to `W = 64` items) using Best-Fit Decreasing (`BFD`)
/// and deterministically shuffle the resulting bins with `rng`.
///
/// 1. Sorts items by descending token length (tie-breaking by original arrival index).
/// 2. Places each item into the fullest open bin whose remaining capacity is `>= item_len`,
///    opening a new bin up to `pack_cap.max(2)` only when no existing bin fits.
/// 3. Restores original intra-bin arrival order so intra-bin positions stay unbiased.
/// 4. Shuffles the emitted bins with `rng` so single-item long `<think>` bins and
///    multi-item codegen bins are uniformly distributed across `grad_accum` windows.
pub fn pack_window_bfd<T, R>(window: Vec<T>, pack_cap: usize, rng: &mut R) -> Vec<Vec<T>>
where
    T: PackedTokenLen,
    R: Rng + ?Sized,
{
    if window.is_empty() {
        return Vec::new();
    }
    let cap = pack_cap.max(2);

    let mut indexed: Vec<(usize, usize, T)> = window
        .into_iter()
        .enumerate()
        .map(|(orig_idx, item)| {
            let len = item.packed_token_len();
            (orig_idx, len, item)
        })
        .collect();

    indexed.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut bins: Vec<Vec<(usize, T)>> = Vec::new();
    let mut bin_used: Vec<usize> = Vec::new();

    for (orig_idx, item_len, item) in indexed {
        let mut best_bin: Option<(usize, usize)> = None;
        for (b_idx, &used) in bin_used.iter().enumerate() {
            if !bins[b_idx].is_empty()
                && let Some(new_used) = used.checked_add(item_len)
                && new_used <= cap
            {
                let slack = cap - new_used;
                if best_bin.is_none_or(|(_, best_slack)| slack < best_slack) {
                    best_bin = Some((b_idx, slack));
                }
            }
        }

        if let Some((b_idx, _)) = best_bin {
            bin_used[b_idx] += item_len;
            bins[b_idx].push((orig_idx, item));
        } else {
            bin_used.push(item_len);
            bins.push(vec![(orig_idx, item)]);
        }
    }

    let mut out_bins: Vec<Vec<T>> = bins
        .into_iter()
        .map(|mut bin| {
            bin.sort_by_key(|(orig_idx, _)| *orig_idx);
            bin.into_iter().map(|(_, item)| item).collect()
        })
        .collect();

    if out_bins.len() > 1 {
        out_bins.shuffle(rng);
    }
    out_bins
}

/// Partition an epoch-shuffled item stream into windows of `window_size.max(1)`
/// (canonically [`W_BFD_WINDOW_SIZE`] = 64) and pack each window via [`pack_window_bfd`].
pub fn pack_epoch_w_bfd<I, T, R>(
    items: I,
    pack_cap: usize,
    window_size: usize,
    rng: &mut R,
) -> Vec<Vec<T>>
where
    I: IntoIterator<Item = T>,
    T: PackedTokenLen,
    R: Rng + ?Sized,
{
    let win = window_size.max(1);
    let mut iter = items.into_iter();
    let mut all_bins: Vec<Vec<T>> = Vec::new();

    loop {
        let mut window = Vec::with_capacity(win);
        for _ in 0..win {
            let Some(item) = iter.next() else {
                break;
            };
            window.push(item);
        }
        if window.is_empty() {
            break;
        }
        all_bins.extend(pack_window_bfd(window, pack_cap, rng));
    }
    all_bins
}

/// Streaming `W-BFD` buffer for the online QLoRA epoch loop.
///
/// Accumulates up to `window_size` (`64`) encoded items, packs and shuffles them via
/// [`pack_window_bfd`], and queues ready bins in FIFO order so `grad_accum` windows can
/// pop exact `steps_until_opt` micro-step slices for `token_norm_window_scale`.
pub struct WindowBfdPacker<T> {
    pack_cap: usize,
    window_size: usize,
    window_buf: Vec<T>,
    pub ready_bins: VecDeque<Vec<T>>,
}

impl<T: PackedTokenLen> WindowBfdPacker<T> {
    /// Construct a streaming `W-BFD` packer (`window_size == 0` defaults to [`W_BFD_WINDOW_SIZE`]).
    pub fn new(pack_cap: usize, window_size: usize) -> Self {
        let win = if window_size == 0 {
            W_BFD_WINDOW_SIZE
        } else {
            window_size
        };
        Self {
            pack_cap: pack_cap.max(2),
            window_size: win,
            window_buf: Vec::with_capacity(win),
            ready_bins: VecDeque::new(),
        }
    }

    /// Push one encoded item; when `flush_partial` is true or the `W`-window fills,
    /// packs and shuffles the buffered window into `ready_bins`.
    pub fn push_or_flush<R: Rng + ?Sized>(&mut self, item: Option<T>, rng: &mut R) {
        if let Some(it) = item {
            self.window_buf.push(it);
            if self.window_buf.len() < self.window_size {
                return;
            }
        }
        if !self.window_buf.is_empty() {
            let window =
                std::mem::replace(&mut self.window_buf, Vec::with_capacity(self.window_size));
            for bin in pack_window_bfd(window, self.pack_cap, rng) {
                self.ready_bins.push_back(bin);
            }
        }
    }

    /// Drain up to `max_bins` ready packed bins into `out`, returning remaining ready bin count.
    pub fn drain_ready_bins(&mut self, out: &mut Vec<Vec<T>>, max_bins: usize) -> usize {
        let n = max_bins.min(self.ready_bins.len());
        out.reserve(n);
        out.extend(self.ready_bins.drain(..n));
        self.ready_bins.len()
    }
}

/// Build concatenated `(ids, doc_ids, mask_vec, unweighted_mask_sum, weighted_mask_sum)`
/// for a packed bin of [`BufferedEncoded`] items, delegating directly to
/// [`build_packed_mask_and_doc_ids`] so cross-document target masks (`0.0`) and
/// per-document `doc_ids` remain byte-identical regardless of bin construction policy.
pub fn build_packed_bin_from_buffered(
    bin: &[BufferedEncoded],
    qlora_ce_last_k: usize,
) -> (Vec<u32>, Vec<u32>, Vec<f32>, f32, f32) {
    let refs: Vec<PackedSampleRef<'_>> = bin
        .iter()
        .map(|s| PackedSampleRef {
            ids: &s.enc.ids,
            prefix_len: s.enc.prefix_len,
            trunc_offset: s.enc.trunc_offset,
            sample_weight: s.enc.sample_weight,
            token_weights: s.enc.token_weights.as_deref(),
        })
        .collect();
    build_packed_mask_and_doc_ids(&refs, qlora_ce_last_k)
}

/// Per-token local RoPE positions (`0..doc_len_i`) within a packed sequence of
/// contiguous `doc_ids`, resetting to `0` at every document boundary.
pub fn packed_local_rope_positions(doc_ids: &[u32]) -> Vec<u32> {
    let mut positions = Vec::with_capacity(doc_ids.len());
    let mut prev_doc: Option<u32> = None;
    let mut local = 0u32;
    for &doc_id in doc_ids {
        if prev_doc == Some(doc_id) {
            local = local.saturating_add(1);
        } else {
            local = 0;
            prev_doc = Some(doc_id);
        }
        positions.push(local);
    }
    positions
}

/// Verify that `doc_ids` form strictly contiguous non-interleaved runs (`0..0, 1..1, ...`),
/// matching the block-diagonal causal-mask invariant required by `PackedAttnContext`.
pub fn is_contiguous_doc_runs(doc_ids: &[u32]) -> bool {
    let mut seen = HashSet::new();
    let mut prev: Option<u32> = None;
    for &d in doc_ids {
        if prev != Some(d) {
            if !seen.insert(d) {
                return false;
            }
            prev = Some(d);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candle_qlora_train::training_loop::forward::{
        ForwardCeGraph, HeadCeMode, build_token_mask_vec, forward_masked_ce,
        forward_packed_masked_ce, supervised_mask_sum_preview,
    };
    use crate::candle_qlora_train::training_loop::types::{EncodedTrainStep, MaskedCeForward};
    use crate::config::LoraTrainingConfig;
    use candle_core::{Device, Tensor, Var};
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    fn synth_buffered_item(
        idx: usize,
        len: usize,
        prefix_len: usize,
        trunc_offset: usize,
        sample_weight: f64,
        with_token_weights: bool,
        ce_last_k: usize,
    ) -> BufferedEncoded {
        let ids: Vec<u32> = (0..len)
            .map(|t| (((idx * 131 + t * 17 + 5) % 240) + 1) as u32)
            .collect();
        let token_weights = with_token_weights.then(|| {
            (0..len.saturating_sub(1))
                .map(|t| 0.5 + ((idx + t) % 4) as f32 * 0.25)
                .collect::<Vec<f32>>()
        });
        let mask_sum = supervised_mask_sum_preview(
            ids.len(),
            prefix_len,
            trunc_offset,
            token_weights.as_deref(),
            ce_last_k,
        );
        BufferedEncoded {
            pair_loop_idx: idx,
            pair_real_idx: idx,
            enc: EncodedTrainStep {
                raw_token_len: len + trunc_offset,
                ids,
                prefix_len,
                trunc_offset,
                sample_weight,
                token_weights,
                rejected: None,
                skipped_syntax_spans: 0,
            },
            mask_sum,
        }
    }

    #[derive(Debug, PartialEq)]
    struct ExtractedDocSupervision {
        ids: Vec<u32>,
        local_rope_pos: Vec<u32>,
        mask_bits: Vec<u32>,
    }

    fn extract_docs_from_bins(
        bins: &[Vec<BufferedEncoded>],
        seq_len: usize,
        ce_last_k: usize,
    ) -> (Vec<(usize, ExtractedDocSupervision)>, f64, f64) {
        let mut extracted = Vec::new();
        let mut total_unweighted = 0.0f64;
        let mut total_weighted = 0.0f64;

        for bin in bins {
            assert!(!bin.is_empty(), "packed bin must never be empty");
            let sum_tokens: usize = bin.iter().map(PackedTokenLen::packed_token_len).sum();
            assert!(
                sum_tokens <= seq_len,
                "bin token total {sum_tokens} exceeded seq_len {seq_len}"
            );

            let (full_ids, full_doc_ids, full_mask, unweighted_sum, weighted_sum) =
                build_packed_bin_from_buffered(bin, ce_last_k);
            assert_eq!(full_ids.len(), sum_tokens);
            assert_eq!(full_doc_ids.len(), sum_tokens);
            assert_eq!(full_mask.len(), sum_tokens.saturating_sub(1));
            assert!(
                is_contiguous_doc_runs(&full_doc_ids),
                "doc_ids must form strictly contiguous runs"
            );

            let rope_pos = packed_local_rope_positions(&full_doc_ids);
            total_unweighted += unweighted_sum as f64;
            total_weighted += weighted_sum as f64;

            let mut cursor = 0usize;
            for (local_doc_idx, item) in bin.iter().enumerate() {
                let d_len = item.enc.ids.len();
                if cursor > 0 {
                    // Cross-document transition mask strictly zeroed!
                    assert_eq!(
                        full_mask[cursor - 1],
                        0.0,
                        "cross-doc boundary at token {} must have 0.0 supervision mask",
                        cursor - 1
                    );
                }
                let doc_slice_ids = full_ids[cursor..cursor + d_len].to_vec();
                let doc_slice_doc_ids = &full_doc_ids[cursor..cursor + d_len];
                assert!(
                    doc_slice_doc_ids.iter().all(|&d| d == local_doc_idx as u32),
                    "expected contiguous doc_id={local_doc_idx}"
                );
                let doc_rope = rope_pos[cursor..cursor + d_len].to_vec();
                assert_eq!(
                    doc_rope,
                    (0..d_len as u32).collect::<Vec<u32>>(),
                    "RoPE positions must reset to 0..len at every packed doc boundary"
                );
                let doc_mask_bits: Vec<u32> = full_mask[cursor..cursor + d_len - 1]
                    .iter()
                    .map(|w| w.to_bits())
                    .collect();

                extracted.push((
                    item.pair_real_idx,
                    ExtractedDocSupervision {
                        ids: doc_slice_ids,
                        local_rope_pos: doc_rope,
                        mask_bits: doc_mask_bits,
                    },
                ));
                cursor += d_len;
            }
            assert_eq!(cursor, sum_tokens);
        }

        extracted.sort_by_key(|(real_idx, _)| *real_idx);
        (extracted, total_unweighted, total_weighted)
    }

    #[test]
    fn w_bfd_preserves_every_token_label_mask_and_doc_boundary_vs_next_fit() {
        for ce_last_k in [0usize, 96usize] {
            let seq_len = 2048usize;
            let mut rng_gen = StdRng::seed_from_u64(2026_0566 + ce_last_k as u64);
            let items: Vec<BufferedEncoded> = (0..200)
                .map(|i| {
                    let len = 32 + (rng_gen.r#gen::<usize>() % 1400);
                    let prefix_len = 8 + (rng_gen.r#gen::<usize>() % (len / 2).max(1));
                    let trunc_offset = if i % 7 == 0 { 5 } else { 0 };
                    let sample_weight = 0.5 + (i % 6) as f64 * 0.5;
                    synth_buffered_item(
                        i,
                        len,
                        prefix_len,
                        trunc_offset,
                        sample_weight,
                        i % 3 == 0,
                        ce_last_k,
                    )
                })
                .collect();

            let nf_bins = pack_next_fit(items.clone(), seq_len);
            let mut rng_pack = StdRng::seed_from_u64(96);
            let w_bfd_bins =
                pack_epoch_w_bfd(items.clone(), seq_len, W_BFD_WINDOW_SIZE, &mut rng_pack);

            let (nf_docs, nf_unw, nf_w) = extract_docs_from_bins(&nf_bins, seq_len, ce_last_k);
            let (bfd_docs, bfd_unw, bfd_w) =
                extract_docs_from_bins(&w_bfd_bins, seq_len, ce_last_k);

            assert_eq!(
                bfd_docs.len(),
                items.len(),
                "zero dropped or duplicated items"
            );
            assert_eq!(
                bfd_docs, nf_docs,
                "exact token, RoPE, and mask parity vs Next-Fit"
            );
            assert!((bfd_unw - nf_unw).abs() < 1e-3);
            assert!((bfd_w - nf_w).abs() < 1e-3);

            // Also verify bit-for-bit match against standalone unpacked `build_token_mask_vec`.
            for (item, (real_idx, doc_sup)) in items.iter().zip(bfd_docs.iter()) {
                assert_eq!(*real_idx, item.pair_real_idx);
                assert_eq!(doc_sup.ids, item.enc.ids);
                let mut standalone_mask = build_token_mask_vec(
                    item.enc.ids.len(),
                    item.enc.prefix_len,
                    item.enc.trunc_offset,
                    item.enc.token_weights.as_deref(),
                    ce_last_k,
                );
                let w = item.enc.sample_weight as f32;
                if (w - 1.0).abs() > f32::EPSILON {
                    for m in &mut standalone_mask {
                        *m *= w;
                    }
                }
                let standalone_bits: Vec<u32> =
                    standalone_mask.into_iter().map(f32::to_bits).collect();
                assert_eq!(doc_sup.mask_bits, standalone_bits);
            }
        }
    }

    #[test]
    fn w_bfd_packed_forward_matches_block_diagonal_per_document_loss_and_grads() {
        struct BlockDiagToyModel {
            embed: Tensor,
            q_proj: Var,
            k_proj: Var,
            v_proj: Var,
            lm_head: Var,
        }

        impl BlockDiagToyModel {
            fn hidden_with_doc_isolation(
                &self,
                input_ids: &Tensor,
                doc_ids: Option<&[u32]>,
            ) -> anyhow::Result<Tensor> {
                let (b, s) = input_ids.dims2()?;
                assert_eq!(b, 1);
                let d = self.embed.dim(1)?;
                let dev = input_ids.device();
                let x = self
                    .embed
                    .index_select(&input_ids.flatten_all()?, 0)?
                    .reshape((s, d))?;

                let local_pos: Vec<f32> = match doc_ids {
                    Some(d_ids) => packed_local_rope_positions(d_ids)
                        .into_iter()
                        .map(|p| p as f32 * 0.05)
                        .collect(),
                    None => (0..s).map(|p| p as f32 * 0.05).collect(),
                };
                let pos_col = Tensor::from_vec(local_pos, (s, 1), dev)?;
                let x_pos = x.broadcast_add(&pos_col)?;

                let q = x_pos.matmul(self.q_proj.as_tensor())?;
                let k = x_pos.matmul(self.k_proj.as_tensor())?;
                let v = x_pos.matmul(self.v_proj.as_tensor())?;
                let scale = 1.0f64 / (d as f64).sqrt();
                let scores = (q.matmul(&k.t()?)? * scale)?;

                let mut mask_vals = vec![-1e9f32; s * s];
                for r in 0..s {
                    for c in 0..=r {
                        let same_doc = match doc_ids {
                            Some(d_ids) => d_ids[r] == d_ids[c],
                            None => true,
                        };
                        if same_doc {
                            mask_vals[r * s + c] = 0.0;
                        }
                    }
                }
                let mask = Tensor::from_vec(mask_vals, (s, s), dev)?;
                let probs = candle_nn::ops::softmax(&(scores + mask)?, 1)?;
                let attn_out = probs.matmul(&v)?;
                Ok((x + attn_out)?.unsqueeze(0)?)
            }
        }

        impl ForwardCeGraph for BlockDiagToyModel {
            type Segment = ();

            fn forward_hidden_eager(&self, input_ids: &Tensor) -> anyhow::Result<Tensor> {
                self.hidden_with_doc_isolation(input_ids, None)
            }

            fn forward_packed_hidden_eager(
                &self,
                input_ids: &Tensor,
                doc_ids: &[u32],
            ) -> anyhow::Result<Tensor> {
                self.hidden_with_doc_isolation(input_ids, Some(doc_ids))
            }

            fn forward_checkpointed_hidden_segments(
                &self,
                _input_ids: &Tensor,
                _n_segments: usize,
            ) -> anyhow::Result<(Tensor, Vec<Self::Segment>)> {
                anyhow::bail!("unused in eager block-diagonal parity test")
            }

            fn forward_checkpointed_packed_hidden_segments(
                &self,
                _input_ids: &Tensor,
                _doc_ids: &[u32],
                _n_segments: usize,
            ) -> anyhow::Result<(Tensor, Vec<Self::Segment>)> {
                anyhow::bail!("unused in eager block-diagonal parity test")
            }

            fn head_forward_rows(&self, hidden_2d: &Tensor) -> anyhow::Result<Tensor> {
                Ok(hidden_2d.matmul(self.lm_head.as_tensor())?)
            }
        }

        let dev = Device::Cpu;
        let d = 8usize;
        let vocab = 32usize;
        let mk_vec = |n: usize, mul: usize, off: usize| -> Vec<f32> {
            (0..n)
                .map(|i| (((i * mul + off) % 43) as f32 - 21.0) * 0.03)
                .collect()
        };
        let model = BlockDiagToyModel {
            embed: Tensor::from_vec(mk_vec(vocab * d, 11, 3), (vocab, d), &dev).unwrap(),
            q_proj: Var::from_tensor(
                &Tensor::from_vec(mk_vec(d * d, 13, 5), (d, d), &dev).unwrap(),
            )
            .unwrap(),
            k_proj: Var::from_tensor(
                &Tensor::from_vec(mk_vec(d * d, 17, 7), (d, d), &dev).unwrap(),
            )
            .unwrap(),
            v_proj: Var::from_tensor(
                &Tensor::from_vec(mk_vec(d * d, 19, 9), (d, d), &dev).unwrap(),
            )
            .unwrap(),
            lm_head: Var::from_tensor(
                &Tensor::from_vec(mk_vec(d * vocab, 23, 1), (d, vocab), &dev).unwrap(),
            )
            .unwrap(),
        };
        let cfg = LoraTrainingConfig {
            qlora_ce_last_k: 0,
            ..Default::default()
        };

        // Pack 4 short items into bins of cap=30 via W-BFD; all 4 fit into a single multi-doc bin (9+7+8+6=30).
        let raw_items: Vec<BufferedEncoded> = [
            (0usize, 9usize, 3usize, 1.0f64),
            (1, 7, 2, 2.0),
            (2, 8, 3, 0.75),
            (3, 6, 2, 1.5),
        ]
        .into_iter()
        .map(|(i, len, pref, w)| {
            let mut it = synth_buffered_item(i, len, pref, 0, w, false, 0);
            for tok in &mut it.enc.ids {
                *tok %= vocab as u32;
            }
            it
        })
        .collect();

        let mut rng = StdRng::seed_from_u64(42);
        let bins = pack_window_bfd(raw_items.clone(), 30, &mut rng);
        assert_eq!(bins.len(), 1, "all 4 items fit exactly in 30-token bin");
        let bin = &bins[0];

        let refs: Vec<PackedSampleRef<'_>> = bin
            .iter()
            .map(|s| PackedSampleRef {
                ids: &s.enc.ids,
                prefix_len: s.enc.prefix_len,
                trunc_offset: s.enc.trunc_offset,
                sample_weight: s.enc.sample_weight,
                token_weights: None,
            })
            .collect();
        let (_ids, _doc_ids, _mask, packed_unweighted_sum, _packed_weighted_sum) =
            build_packed_mask_and_doc_ids(&refs, 0);

        let packed_res =
            forward_packed_masked_ce(&model, &refs, 1.0, &cfg, HeadCeMode::EagerTape, &dev)
                .unwrap();
        let packed_grads = match packed_res {
            MaskedCeForward::Finite { loss: Some(l), .. } => l.backward().unwrap(),
            _ => panic!("expected Finite packed forward"),
        };

        // Sum standalone per-document losses weighted identically (`w_i * doc_unweighted / packed_unweighted_sum`).
        let mut standalone_total: Option<Tensor> = None;
        for s in bin {
            let doc_scale =
                s.enc.sample_weight * (s.mask_sum as f64) / (packed_unweighted_sum as f64);
            let res = forward_masked_ce(
                &model,
                &s.enc.ids,
                s.enc.prefix_len,
                s.enc.trunc_offset,
                doc_scale,
                None,
                &cfg,
                HeadCeMode::EagerTape,
                &dev,
            )
            .unwrap();
            let loss_i = match res {
                MaskedCeForward::Finite { loss: Some(l), .. } => l,
                _ => panic!("expected Finite standalone forward"),
            };
            standalone_total = Some(match standalone_total {
                Some(acc) => (acc + loss_i).unwrap(),
                None => loss_i,
            });
        }
        let standalone_grads = standalone_total.unwrap().backward().unwrap();

        for (name, var) in [
            ("q_proj", &model.q_proj),
            ("k_proj", &model.k_proj),
            ("v_proj", &model.v_proj),
            ("lm_head", &model.lm_head),
        ] {
            let gp = packed_grads
                .get(var.as_tensor())
                .unwrap()
                .flatten_all()
                .unwrap()
                .to_vec1::<f32>()
                .unwrap();
            let gs = standalone_grads
                .get(var.as_tensor())
                .unwrap()
                .flatten_all()
                .unwrap()
                .to_vec1::<f32>()
                .unwrap();
            let max_diff = gp
                .iter()
                .zip(gs.iter())
                .map(|(a, b)| (a - b).abs())
                .fold(0.0f32, f32::max);
            assert!(
                max_diff < 1e-5,
                "packed W-BFD vs standalone grad mismatch on {name}: max_diff={max_diff}"
            );
        }
    }

    #[test]
    fn w_bfd_strictly_reduces_bins_vs_next_fit_on_bimodal_2048_and_mixed_1024() {
        // 1. Bimodal `seq_len = 2048`: ~75% ~680-token direct codegen + ~25% ~1,150-token <think> rows.
        for seed in 1..=5u64 {
            let mut rng = StdRng::seed_from_u64(1000 + seed);
            let mut lengths: Vec<Vec<u32>> = (0..512)
                .map(|i| {
                    let jitter = (rng.r#gen::<usize>() % 121) as isize - 60;
                    let len = if i % 4 == 0 {
                        (1150isize + jitter) as usize // ~1,090..1,210 (<think>)
                    } else {
                        (680isize + jitter / 2) as usize // ~650..710 (vox_codegen)
                    };
                    vec![1u32; len]
                })
                .collect();
            lengths.shuffle(&mut rng);

            let total_toks: usize = lengths.iter().map(Vec::len).sum();
            let nf_bins = pack_next_fit(lengths.clone(), 2048);
            let bfd_bins = pack_epoch_w_bfd(lengths, 2048, W_BFD_WINDOW_SIZE, &mut rng);

            assert!(
                bfd_bins.len() < nf_bins.len(),
                "seed {seed} @ 2048: expected W-BFD bins ({}) < Next-Fit bins ({})",
                bfd_bins.len(),
                nf_bins.len()
            );
            let reduction_ratio = 1.0 - (bfd_bins.len() as f64 / nf_bins.len() as f64);
            let bfd_fill = total_toks as f64 / (bfd_bins.len() * 2048) as f64;
            assert!(
                reduction_ratio >= 0.10 && bfd_fill >= 0.90,
                "seed {seed} @ 2048: expected >= 10% bin reduction & >= 90% fill, got {:.1}% reduction & {:.1}% fill (bfd={}, nf={})",
                reduction_ratio * 100.0,
                bfd_fill * 100.0,
                bfd_bins.len(),
                nf_bins.len()
            );
        }

        // 2. Mixed `seq_len = 1024`: ~350..750 token distribution (27B rung budget).
        for seed in 1..=5u64 {
            let mut rng = StdRng::seed_from_u64(2000 + seed);
            let mut lengths: Vec<Vec<u32>> = (0..512)
                .map(|_| {
                    let len = 350 + (rng.r#gen::<usize>() % 401); // 350..=750
                    vec![1u32; len]
                })
                .collect();
            lengths.shuffle(&mut rng);

            let nf_bins = pack_next_fit(lengths.clone(), 1024);
            let bfd_bins = pack_epoch_w_bfd(lengths, 1024, W_BFD_WINDOW_SIZE, &mut rng);

            assert!(
                bfd_bins.len() < nf_bins.len(),
                "seed {seed} @ 1024: expected W-BFD bins ({}) < Next-Fit bins ({})",
                bfd_bins.len(),
                nf_bins.len()
            );
            let reduction_ratio = 1.0 - (bfd_bins.len() as f64 / nf_bins.len() as f64);
            assert!(
                reduction_ratio >= 0.15,
                "seed {seed} @ 1024: expected >= 15% bin reduction, got {:.1}% (bfd={}, nf={})",
                reduction_ratio * 100.0,
                bfd_bins.len(),
                nf_bins.len()
            );
        }
    }

    #[test]
    fn w_bfd_windowed_bin_shuffle_prevents_long_think_front_loading() {
        // 640 items (10 windows of W=64):
        // - 160 long <think> items of 1,450 tokens (cannot co-pack with 660-token codegen in 2048 -> single-doc bins)
        // - 480 codegen items of 660 tokens (pack 3 per bin -> 1,980 <= 2048)
        // Without bin shuffling, every window's first ~16 bins would be 100% single-doc long bins,
        // and global BFD would place all 160 single-doc long bins at indices 0..160 of the epoch!
        let mut rng = StdRng::seed_from_u64(566_096);
        let mut epoch_items: Vec<Vec<u32>> = (0..640)
            .map(|i| {
                if i < 160 {
                    vec![9u32; 1450]
                } else {
                    vec![1u32; 660]
                }
            })
            .collect();
        epoch_items.shuffle(&mut rng);

        let bins = pack_epoch_w_bfd(epoch_items, 2048, W_BFD_WINDOW_SIZE, &mut rng);
        let total_bins = bins.len();

        let single_long_positions: Vec<usize> = bins
            .iter()
            .enumerate()
            .filter_map(|(idx, b)| (b.len() == 1 && b[0].len() == 1450).then_some(idx))
            .collect();
        assert_eq!(
            single_long_positions.len(),
            160,
            "all 160 1,450-token <think> items should occupy single-doc bins"
        );

        let mean_norm_pos: f64 = single_long_positions
            .iter()
            .map(|&p| p as f64 / (total_bins - 1) as f64)
            .sum::<f64>()
            / single_long_positions.len() as f64;
        assert!(
            (0.42..=0.58).contains(&mean_norm_pos),
            "single-doc long bins must be uniformly distributed across epoch (mean_norm_pos={mean_norm_pos:.3})"
        );

        let mut quartiles = [0usize; 4];
        for &pos in &single_long_positions {
            let q = (pos * 4) / total_bins;
            quartiles[q.min(3)] += 1;
        }
        for (q_idx, &count) in quartiles.iter().enumerate() {
            assert!(
                (24..=56).contains(&count),
                "quartile {q_idx} has {count}/160 single-doc long bins (expected ~40, uniform spread)"
            );
        }

        // Also check the very first grad_accum=16 bins of the epoch: must NOT be all single-doc long bins.
        let first_16_long = bins[..16]
            .iter()
            .filter(|b| b.len() == 1 && b[0].len() == 1450)
            .count();
        assert!(
            first_16_long < 14,
            "expected mixed start-of-epoch bins, got {first_16_long}/16 single-doc long bins"
        );
    }

    #[test]
    fn streaming_window_bfd_packer_matches_batch_and_handles_edge_cases() {
        let seq_len = 1024usize;
        let items: Vec<BufferedEncoded> = (0..157)
            .map(|i| {
                let len = match i {
                    0 => 1024, // exact capacity
                    1 => 1200, // oversized fallback safety (must stay singleton, never dropped)
                    _ => 180 + ((i * 73) % 620),
                };
                synth_buffered_item(i, len, 16, 0, 1.0, false, 0)
            })
            .collect();

        let mut rng_batch = StdRng::seed_from_u64(777);
        let batch_bins =
            pack_epoch_w_bfd(items.clone(), seq_len, W_BFD_WINDOW_SIZE, &mut rng_batch);

        let mut rng_stream = StdRng::seed_from_u64(777);
        let mut packer = WindowBfdPacker::new(seq_len, W_BFD_WINDOW_SIZE);
        let mut streamed_bins: Vec<Vec<BufferedEncoded>> = Vec::new();
        for item in items {
            packer.push_or_flush(Some(item), &mut rng_stream);
            if packer.ready_bins.len() >= 8 {
                packer.drain_ready_bins(&mut streamed_bins, 8);
            }
        }
        packer.push_or_flush(None, &mut rng_stream);
        let rem = packer.drain_ready_bins(&mut streamed_bins, usize::MAX);
        assert_eq!(rem, 0);
        assert!(packer.window_buf.is_empty());

        let batch_ids: Vec<Vec<usize>> = batch_bins
            .iter()
            .map(|b| b.iter().map(|x| x.pair_real_idx).collect())
            .collect();
        let stream_ids: Vec<Vec<usize>> = streamed_bins
            .iter()
            .map(|b| b.iter().map(|x| x.pair_real_idx).collect())
            .collect();
        assert_eq!(stream_ids, batch_ids);

        // Empty input produces zero bins cleanly.
        let empty: Vec<Vec<u32>> = Vec::new();
        assert!(pack_window_bfd(empty, 1024, &mut rng_stream).is_empty());
    }
}
