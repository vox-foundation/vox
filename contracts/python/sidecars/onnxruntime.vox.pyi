# Curated Tier 2 Python sidecar for `onnxruntime`
# vox-module: onnxruntime

fn run_session(model_path: str, input_name: str, inputs: list[float], shape: list[int]) -> list[float]
fn list_providers() -> list[str]
