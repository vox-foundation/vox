---
title: "Recorrido: entrenamiento nativo de LLM en Rust"
description: "Cómo usar la cadena de herramientas de ML nativa de Vox para ajustar finamente pesos abiertos directamente desde los datos de tu aplicación sin adentrarte en entornos de Python."
category: "Getting Started"
sort_order: 4

schema_type: "HowTo"
---

# Recorrido: Entrenamiento nativo de LLM en Rust

## La maldición de los entornos de ML en Python

Cuando tienes datos de aplicación específicos del dominio alojados en un backend en Rust o en uno estructurado típico y quieres usarlos para ajustar finamente un modelo, te encuentras con una enorme desconexión en las herramientas.

Tienes que extraer los datos directamente de producción, volcarlos en archivos JSONL, transferirlos, levantar entornos virtuales complejos (venv/Conda), gestionar dependencias anidadas de PyTorch con CUDA y luchar con entornos multihilo de Python en notebooks de Jupyter. En la práctica, la lógica de tu aplicación se divorcia de la capa de operaciones de ML.

## El paradigma de Vox: ajuste fino nativo sin Python

La cadena de herramientas de Vox resuelve esta tensión al proporcionar ajuste fino **QLoRA** nativo acelerado por hardware mediante **MENS**: **`vox mens train`** despacha **Candle + qlora-rs** en **`vox-populi`** (pesos de HF a través de **Rust `hf-hub`**). **`vox-tensor`** suministra **`VoxTokenizer`**, carga de JSONL y la ruta desde cero de **Burn** — un carril distinto al de HF QLoRA.

Puedes extraer pares de corpus, ensamblar **`train.jsonl`** y ejecutar el entrenamiento **sin un bucle de entrenamiento en Python**. Actualmente, la superficie del operador son la **CLI** y los comandos de corpus; la orquestación en el propio lenguaje sigue siendo una dirección del producto.

Mapa autoritativo del pipeline (fuentes → compilador → goldens → corpus → Mens): [SSOT del pipeline: fuente de Vox → Mens](../archive/research-2026-q1/vox-source-to-mens-pipeline-ssot.md). Contrato del conjunto de datos: [Contrato de datos de entrenamiento de Mens](../reference/mens-training-data-contract.md).

## Fragmento ilustrativo (no es la CLI distribuida)

El siguiente **pseudocódigo al estilo de Vox** esboza cómo podría expresarse el entrenamiento en el código fuente; la **ruta compatible actualmente** es **`vox mens train`** (véase [mens-training.md](../reference/mens-training.md)).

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

## Ejecución del proceso (operador)

En hardware NVIDIA, compila **`vox-cli`** con **`mens-candle-cuda`** (consulta [mens-training.md](../reference/mens-training.md) y las notas de compilación del espacio de trabajo en `AGENTS.md`). Luego:

```bash
vox mens corpus pairs …   # produce target/dogfood/train.jsonl (see expl-ml-pipeline)
vox mens train --device cuda --data-dir target/dogfood --output-dir mens/runs/latest
```

`--backend qlora` y `--tokenizer hf` son **valores predeterminados**: los pesos se obtienen de forma nativa; **sin PyTorch** como pila de entrenamiento.

## Madurez y limitaciones

- **Madurez:** `stable` para la ruta de la CLI **`vox mens train`** en los preajustes admitidos; los kernels de GPU requieren el alias de compilación CUDA documentado (véase `AGENTS.md`).
- **ID de limitaciones:** [L-005](../../../contracts/journeys/limitations.v1.yaml) (la compilación predeterminada de `vox-cli` puede omitir las funciones de entrenamiento/servicio en GPU hasta que se recompile con el conjunto de funciones CUDA de Mens).

## Análisis en profundidad

- **[ADR 003 — Entrenamiento nativo en Rust frente a Python](../adr/003-native-training-over-python.md)**: Por qué el proyecto abandonó Python/Unsloth para el pipeline y cómo **QLoRA nativo en Candle** reemplazó la suposición de “Python para QLoRA”.
- **[ADR 006 — Candle QLoRA de grafo completo de Mens con qlora-rs](../adr/006-mens-full-graph-qlora-qlora-rs.md)**: integración y alcance de qlora-rs.
- **[Pipeline nativo de entrenamiento de ML](../explanation/expl-ml-pipeline.md)**: Corpus → **`vox mens train`** → compuertas de evaluación.
- **[SSOT de entrenamiento nativo de Mens (Candle QLoRA)](../reference/mens-training.md)**: Contrato, verificación previa, matriz de fusión/servicio y tabla de verdad de la CLI.
