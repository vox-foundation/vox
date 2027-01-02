# Curated Tier 2 Python sidecar for `safetensors.torch`
# vox-module: safetensors.torch

fn load_file(path: str, device: str) -> dict[str, list[float]]
fn save_file(tensors: dict[str, list[float]], path: str) -> bool
