---
phase: 784
slug: two-lane-python-ai
workstream: sovereign-browser-turso-v140
milestone: v14.0
status: passed
---

# Phase 784 Context — First-Class 2-Lane Python AI Engine

## Goal

Author curated zero-`any` AI `.vox.pyi` sidecars under `contracts/python/sidecars/`, add `std.tensor.load_safetensors` & `load_onnx` while keeping `pickle`/`torch.load` permanently denied, enforce `E-WEBGPU-F64-UNSUPPORTED`, add deterministic `PlotPlan::to_svg()`, and pass all 15 canonical Python AI/data workflows.

## Requirements Covered

- `P784-01`: Author curated zero-`any` AI `.vox.pyi` sidecars (`safetensors.torch`, `onnxruntime`, `tokenizers`, `transformers`, `sentence_transformers`, `numpy`, `polars`).
- `P784-02`: Add `std.tensor.load_safetensors` & `std.tensor.load_onnx` alongside `.pt2`, blocking `pickle`/`torch.load` via `vox/python/denied-tier`.
- `P784-03`: Add `.astype_f32()`, `E-WEBGPU-F64-UNSUPPORTED` compile-time guard, and `PlotPlan::to_svg()` deterministic SVG renderer.
- `P784-04`: Ship `crates/vox-compiler/tests/python_ai_two_lane_test.rs` passing all 15 canonical Python AI/data workflows.
