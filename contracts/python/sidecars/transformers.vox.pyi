# Curated Tier 2 Python sidecar for `transformers`
# vox-module: transformers

fn embed_texts(model: str, texts: list[str]) -> list[list[float]]
fn generate_text(model: str, prompt: str, max_new_tokens: int) -> str
fn classify_text(model: str, text: str) -> dict[str, float]
