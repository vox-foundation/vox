# Curated Tier 2 Python sidecar for `polars`
# vox-module: polars

fn scan_parquet_summary(path: str) -> dict[str, float]
fn filter_top_k(path: str, score_col: str, k: int) -> list[dict[str, str]]
