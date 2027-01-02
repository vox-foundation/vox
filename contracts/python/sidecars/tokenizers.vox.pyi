# Curated Tier 2 Python sidecar for `tokenizers`
# vox-module: tokenizers

fn encode_ids(tokenizer_path: str, text: str) -> list[int]
fn decode_ids(tokenizer_path: str, ids: list[int]) -> str
fn count_tokens(tokenizer_path: str, text: str) -> int
