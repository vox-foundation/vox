---
title: "Reise: Natives Rust-LLM-Training"
description: "So nutzen Sie die native ML-Toolchain von Vox, um offene Gewichte direkt mit Ihren Anwendungsdaten feinabzustimmen, ohne in Python-Umgebungen eintauchen zu müssen."
category: "Getting Started"
sort_order: 4

schema_type: "HowTo"
---

# Reise: Natives Rust-LLM-Training

## Der Fluch von Python-ML-Umgebungen

Wenn Ihre domänenspezifischen Anwendungsdaten in einem Rust- oder typischen strukturierten Backend liegen und Sie diese für das Fine-Tuning eines Modells verwenden möchten, stoßen Sie auf eine massive Diskrepanz bei den Werkzeugen.

Sie müssen die Daten direkt aus der Produktion abrufen, in JSONL-Dateien exportieren, diese übertragen, komplexe virtuelle Umgebungen (venv/Conda) aufsetzen, verschachtelte CUDA-PyTorch-Abhängigkeiten verwalten und sich mit Python-Multithreading-Umgebungen in Jupyter-Notebooks herumschlagen. Ihre Anwendungslogik trennt sich damit faktisch von der ML-Operations-Schicht.

## Das Vox-Paradigma: Natives Zero-Python-Fine-Tuning

Die Vox-Toolchain löst dieses Spannungsfeld, indem sie natives, hardwarebeschleunigtes **QLoRA**-Fine-Tuning über **MENS** bereitstellt: **`vox mens train`** delegiert an **Candle + qlora-rs** in **`vox-populi`** (HF-Gewichte über **Rust `hf-hub`**). **`vox-tensor`** stellt **`VoxTokenizer`**, das Laden von JSONL und den **Burn**-Scratch-Pfad bereit — eine andere Schiene als HF-QLoRA.

Sie können Korpuspaare extrahieren, **`train.jsonl`** zusammenstellen und das Training **ohne Python-Trainingsschleife** ausführen. Die Bedienoberfläche besteht heute aus der **CLI** und den Korpusbefehlen; eine sprachinterne Orchestrierung bleibt eine Produktrichtung.

Maßgebliche Pipeline-Übersicht (Quellen → Compiler → Goldens → Korpus → Mens): [Vox-Quelle → Mens-Pipeline-SSOT](../archive/research-2026-q1/vox-source-to-mens-pipeline-ssot.md). Datensatzvertrag: [Mens-Trainingsdatenvertrag](../reference/mens-training-data-contract.md).

## Illustratives Snippet (nicht die ausgelieferte CLI)

Der folgende **Vox-ähnliche Pseudocode** skizziert, wie Training im Quellcode ausgedrückt werden könnte; der **heute unterstützte Weg** ist **`vox mens train`** (siehe [mens-training.md](../reference/mens-training.md)).

```vox
// We store high-quality agent queries and responses in a Codex table.
table AgentTelemetry {
    prompt_text: str
    optimal_response: str
}

type QloraConfig {
    r: int
    lora_alpha: int
    batch_size: int
    epochs: int
}

query telemetry_sample_count() to int {
    return len(db.AgentTelemetry.all())
}

mutation record_telemetry_pair(prompt_text: str, optimal_response: str) to Result[str] {
    db.AgentTelemetry.insert({
        prompt_text: prompt_text,
        optimal_response: optimal_response
    })?
    return Ok("recorded")
}

fn build_qlora_Run(base_model: str, cfg: QloraConfig) to Result[str] {
    if cfg.r <= 0 {
        return Error("LoRA rank must be positive")
    }
    return Ok("Configured QLoRA run for " + base_model)
}
```

## Prozess ausführen (Operator)

Erstellen Sie auf NVIDIA-Hardware **`vox-cli`** mit **`mens-candle-cuda`** (siehe [mens-training.md](../reference/mens-training.md) und die Build-Hinweise für den Workspace in `AGENTS.md`). Anschließend:

```bash
vox mens corpus pairs …   # produce target/dogfood/train.jsonl (see expl-ml-pipeline)
vox mens train --device cuda --data-dir target/dogfood --output-dir mens/runs/latest
```

`--backend qlora` und `--tokenizer hf` sind **Standardwerte**: Gewichte werden nativ abgerufen; **kein PyTorch**-Trainings-Stack.

## Reifegrad und Einschränkungen

- **Reifegrad:** `stable` für den CLI-Pfad **`vox mens train`** bei unterstützten Presets; GPU-Kernel erfordern den dokumentierten CUDA-Build-Alias (siehe `AGENTS.md`).
- **Einschränkungs-IDs:** [L-005](../../../contracts/journeys/limitations.v1.yaml) (der Standard-Build von `vox-cli` lässt GPU-Train-/Serve-Funktionen möglicherweise aus, bis er mit dem Mens-CUDA-Feature-Set neu gebaut wird).

## Vertiefungen

- **[ADR 003 — Natives Rust-Training statt Python](../adr/003-native-training-over-python.md)**: Warum das Projekt Python/Unsloth für die Pipeline aufgegeben hat und wie **natives Candle-QLoRA** die Annahme „Python für QLoRA“ abgelöst hat.
- **[ADR 006 — Mens Full-Graph Candle QLoRA mit qlora-rs](../adr/006-mens-full-graph-qlora-qlora-rs.md)**: Integration und Umfang von qlora-rs.
- **[Native ML-Trainingspipeline](../explanation/expl-ml-pipeline.md)**: Korpus → **`vox mens train`** → Eval-Gates.
- **[SSOT für natives Mens-Training (Candle QLoRA)](../reference/mens-training.md)**: Vertrag, Preflight, Merge-/Serve-Matrix und CLI-Wahrheitstabelle.
