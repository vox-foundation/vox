---
title: "Parcours : Entraînement de LLM natif en Rust"
description: "Comment utiliser la chaîne d'outils ML native de Vox pour affiner des poids ouverts directement à partir des données de votre application sans plonger dans des environnements Python."
category: "Getting Started"
sort_order: 4

schema_type: "HowTo"
---

# Parcours : entraînement natif de LLM en Rust

## La malédiction des environnements ML Python

Lorsque vous disposez de données applicatives spécifiques à un domaine hébergées dans un backend Rust ou structuré classique et que vous souhaitez les utiliser pour affiner un modèle, vous vous heurtez à un énorme décalage d'outillage.

Vous devez extraire les données directement depuis la production, les déverser dans des fichiers JSONL, les transférer, monter des environnements virtuels complexes (venv/Conda), gérer des dépendances CUDA PyTorch imbriquées et vous battre avec des environnements Python multithread dans des notebooks Jupyter. Votre logique applicative est de fait dissociée de la couche d'opérations ML.

## Le paradigme Vox : fine-tuning natif sans Python

La chaîne d'outils Vox résout cette tension en fournissant un affinage **QLoRA** natif à accélération matérielle via **MENS** : **`vox mens train`** délègue à **Candle + qlora-rs** dans **`vox-populi`** (poids HF via **Rust `hf-hub`**). **`vox-tensor`** fournit **`VoxTokenizer`**, le chargement JSONL et le chemin **Burn** depuis zéro — une voie distincte de HF QLoRA.

Vous pouvez extraire des paires de corpus, assembler **`train.jsonl`** et exécuter l'entraînement **sans boucle d'entraînement Python**. L'interface opérateur repose aujourd'hui sur la **CLI** et les commandes de corpus ; l'orchestration intégrée au langage reste une orientation produit.

Carte de référence du pipeline (sources → compilateur → goldens → corpus → Mens) : [SSOT du pipeline source Vox → Mens](../archive/research-2026-q1/vox-source-to-mens-pipeline-ssot.md). Contrat de jeu de données : [Contrat des données d'entraînement Mens](../reference/mens-training-data-contract.md).

## Extrait illustratif (et non la CLI livrée)

Le **pseudo-code de style Vox** suivant esquisse la manière dont l'entraînement pourrait être exprimé dans le code source ; la **voie prise en charge aujourd'hui** est **`vox mens train`** (voir [mens-training.md](../reference/mens-training.md)).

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

## Exécution du processus (opérateur)

Sur du matériel NVIDIA, compilez **`vox-cli`** avec **`mens-candle-cuda`** (voir [mens-training.md](../reference/mens-training.md) et les notes de compilation de l'espace de travail dans `AGENTS.md`). Ensuite :

```bash
vox mens corpus pairs …   # produce target/dogfood/train.jsonl (see expl-ml-pipeline)
vox mens train --device cuda --data-dir target/dogfood --output-dir mens/runs/latest
```

`--backend qlora` et `--tokenizer hf` sont les **valeurs par défaut** : les poids sont récupérés nativement ; **aucune pile d'entraînement PyTorch**.

## Maturité et limites

- **Maturité :** `stable` pour le chemin CLI **`vox mens train`** sur les préréglages pris en charge ; les noyaux GPU nécessitent l'alias de compilation CUDA documenté (voir `AGENTS.md`).
- **Identifiants de limitation :** [L-005](../../../contracts/journeys/limitations.v1.yaml) (la compilation `vox-cli` par défaut peut omettre les fonctionnalités GPU d'entraînement/de service jusqu'à sa recompilation avec l'ensemble de fonctionnalités CUDA de Mens).

## Analyses approfondies

- **[ADR 003 — Entraînement natif en Rust plutôt qu'en Python](../adr/003-native-training-over-python.md)** : pourquoi le projet a abandonné Python/Unsloth pour le pipeline, et comment **Candle QLoRA natif** a remplacé l'hypothèse « Python pour QLoRA ».
- **[ADR 006 — QLoRA Candle à graphe complet pour Mens avec qlora-rs](../adr/006-mens-full-graph-qlora-qlora-rs.md)** : intégration et périmètre de qlora-rs.
- **[Pipeline d'entraînement ML natif](../explanation/expl-ml-pipeline.md)** : Corpus → **`vox mens train`** → portes d'évaluation.
- **[SSOT d'entraînement natif Mens (Candle QLoRA)](../reference/mens-training.md)** : Contrat, vérification préalable, matrice de fusion/service et table de vérité CLI.
