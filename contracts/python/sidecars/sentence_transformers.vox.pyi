# Curated Tier 2 Python sidecar for `sentence_transformers`
# vox-module: sentence_transformers

fn encode_sentences(model: str, sentences: list[str]) -> list[list[float]]
fn cosine_similarity(a: list[float], b: list[float]) -> float
