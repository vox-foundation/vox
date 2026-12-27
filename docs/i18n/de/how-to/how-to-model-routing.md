---
title: "Modell-Routing & Provider-Kaskade"
description: "Konfigurieren Sie den dynamischen OpenRouter-Katalog, die BYOK-Kontingente und die modellagnostische Provider-Kaskade von Vox über CLI, MCP und vox-orchestrator-d."
category: "How-To Guides"
training_eligible: true

schema_type: "HowTo"
---

<!-- markdownlint-disable MD025 -->

# Modell-Routing & Provider-Kaskade

Vox verwendet einen **dynamischen OpenRouter-Katalog** als primäre Cloud-Modellquelle, wobei die **Provider-Richtlinie** in ausgelieferten Oberflächen über In-Tree-Hilfsfunktionen (beispielsweise `vox doctor` unter `--features codex`) und **MCP / `vox-orchestrator-d`** für vollständiges Multi-Agenten-Routing durchgesetzt wird. Das Crate **`vox-orchestrator`** ist die Routing-SSOT und liefert sowohl die von MCP verwendete Bibliothek als auch die Daemon-Binärdatei **`vox-orchestrator-d`** aus (siehe [`crates/vox-orchestrator/Cargo.toml`](../../../crates/vox-orchestrator/Cargo.toml)).

Nutzungsstatistiken und Limits im BYOK-Stil werden, sofern angebunden, in **Codex** (Turso über `vox-package` / `vox-db`) persistiert; ältere Dokumentationen nennen möglicherweise `vox-arca` für dieselbe Speicherebene.

Für vollständige Details zur Laufzeitarchitektur und zum operativen Rollout lesen Sie auch:

- `crates/vox-cli/src/dei_daemon.rs` — stabile RPC-**Methoden-ID**-SSOT, die vom Orchestrator-Daemon verwendet wird (der Dateiname behält das historische Präfix `dei_` bei; die Daemon-Binärdatei ist `vox-orchestrator-d`)
- `crates/vox-actor-runtime/src/model_resolution.rs` — Auflösung OpenAI-kompatibler Chat-Routen in der ausgelieferten Laufzeit
- `crates/vox-orchestrator/src/runtime.rs` — Agentenflotte, Dispatch und Routing-Metadaten in der Live-Bibliothek

## Dynamischer Katalog

Die Katalogaktualisierung und -normalisierung für CLI-/MCP-Pfade werden vom **`vox-orchestrator-d`-Daemon + MCP-Stack** zusammen mit Inferenz-Helfern aus `vox-actor-runtime` / `vox_config` verantwortet. Konzeptionell sieht die Pipeline wie folgt aus:

1. **Ruft** Modelle von `https://openrouter.ai/api/v1/models` **ab** (öffentlicher Abruf; API-Schlüssel optional, aber für konsistentes Verhalten der Anbieterrichtlinien empfohlen)
2. **Normalisiert** jeden Eintrag zu Fähigkeitsmetadaten (Vision, Kosten, Stärken) im Consumer
3. **Caches** unter `~/.vox/cache/`, sofern zutreffend
4. **Fällt zurück** auf den Cache, dann auf statische Allowlists, sofern implementiert

```text
API (if key) → Cache (if fresh) → Static fallback
```

## Provider-Kaskade

```text
┌─────────────────────────────────────────────────┐
│              Model Selection (catalog-driven)     │
├─────────────────────────────────────────────────┤
│  Layer 1: Google AI Studio (direct)             │
│  └── google/gemini-* from catalog (auto-selected)│
│                                                  │
│  Layer 2: OpenRouter (requires free API key)     │
│  └── :free models from catalog (Devstral, Qwen…)  │
│                                                  │
│  Layer 3: OpenRouter Paid (premium)              │
│  └── SOTA models from catalog                   │
│                                                  │
│  Layer 0: Ollama (always available, zero-auth)   │
│  └── any locally pulled model                   │
└─────────────────────────────────────────────────┘
```

## So funktioniert die Modellauswahl

### `vox chat` (CLI)

Das minimale **`vox`**-Binary liefert den historischen interaktiven `vox chat`-Unterbaum nicht mit. Verwenden Sie **Mens / MCP / `vox-orchestrator-d`** für chatartige Abläufe oder binden Sie ein neues Chat-Modul bewusst hinter einem expliziten Feature ein. Wenn ein Chat-Stack aktiviert ist, bleibt die Kaskade konzeptionell wie folgt:

1. Katalog / Modellliste aktualisieren oder laden (Daemon oder Laufzeit)
2. Auf Google AI Studio-Schlüssel prüfen → Routen der Gemini-Familie bevorzugen, sofern konfiguriert
3. Auf OpenRouter-Schlüssel prüfen → **`--free` / effizientes** vs. kostenpflichtiges Routing in der aktiven Implementierung berücksichtigen
4. Auf Ollama prüfen → auf lokale Inferenz zurückfallen (`vox_config::inference::local_ollama_populi_base_url`)
5. Keine Schlüssel → Benutzer zur Free-Tier-Einrichtung führen

### Basis-URL für Mens / Ollama

Die lokale Inferenz verwendet eine einzige Auflösungsreihenfolge: **`VOX_POPULI_LOCAL_OLLAMA_URL` → `POPULI_URL` → `OLLAMA_URL` →** Standardwert `http://localhost:11434`, bereitgestellt als **`vox_config::inference::local_ollama_populi_base_url()`** (SSOT in `crates/vox-config/src/inference.rs`). Der Mens-Client (`vox_actor_runtime::mens::MensConfig::from_env`) verwendet dieselbe Priorität.

### Hugging Face Inference Providers (Router)

Für OpenAI-kompatiblen Chat über den **Inference Providers**-Router von HF verwenden Sie:

- **URL:** `https://router.huggingface.co/v1/chat/completions` (Konstante `vox_actor_runtime::inference_env::HF_ROUTER_CHAT_COMPLETIONS_URL`)
- **Token:** `HF_TOKEN` oder `HUGGING_FACE_HUB_TOKEN` über **`vox_config::inference::huggingface_hub_token()`**
- **Deskriptor:** `vox_actor_runtime::inference_env::resolve_huggingface_router("org/model")` gibt Modell-ID, URL und optionales Bearer-Token zurück.
- **Dedizierter Endpunkt:** `vox_actor_runtime::inference_env::resolve_huggingface_dedicated("https://….hf.space/v1/chat/completions", "model-id")` für festgelegte Inference Endpoints (dieselben Token-Umgebungsvariablen).
- **Env-Shortcut (Policy-Resolver):** `HF_DEDICATED_CHAT_URL` + `HF_DEDICATED_CHAT_MODEL` (siehe `vox_config::inference::hf_dedicated_chat_completions_url` / `hf_dedicated_chat_model`) werden von [`vox_actor_runtime::model_resolution::RouteResolutionInput::default`] gelesen und haben Vorrang vor dem gemeinsamen Router, wenn ein HF-Token vorhanden ist.

Manuelle Modell-Pins und Task-Overrides haben weiterhin Vorrang vor dem automatischen Routing (siehe Rangfolge unten).

### Hugging-Face-Hub-Katalog (text-generation)

`vox_actor_runtime::inference_env::fetch_hf_hub_text_generation_models(limit)` ruft die Hub-Auflistung **`/api/models`** (`pipeline_tag=text-generation`, nach Downloads sortiert) auf und normalisiert Zeilen mit `parse_hf_hub_models_array`. Verwenden Sie dies für Adapter und Werkzeuge, die eine aktuelle Allowlist benötigen, ohne Modell-IDs in der Geschäftslogik hartzucodieren.

### Laufzeit-SSOT-Resolver (OpenAI-kompatibler Chat)

`vox_actor_runtime::model_resolution::resolve_chat_provider_route` wendet eine feste Prioritätsreihenfolge an: **manuell** → **Mens (GPU bevorzugt)** → **HF dediziert** (Token + dedizierte Umgebung) → **HF-Router** (Token + `HF_CHAT_MODEL`) → **OpenRouter** (Schlüssel) → **beliebiges Mens** → **OpenRouter-Bootstrap** (`OPENROUTER_AUTO`). Bilden Sie das Ergebnis vor `vox_actor_runtime::llm::llm_chat` mit `chat_route_to_llm_config` ab.

### Einheitliche vierspurige Backend-Semantik (Orchestrator / MCP / Laufzeit-Chat)

Registry-gestützte Arbeit (`vox-orchestrator` `ModelSpec` + `route_backend_for_model`) und HTTP-Chat-Routing teilen sich **vier** normalisierte Backend-Lanes für Telemetrie und Dashboards:

| Lane | Orchestrator (`ModelRouteBackend`) | Laufzeit-Chat (`ChatRouteBackend`) | Telemetrie `(family, choice)` |
| --- | --- | --- | --- |
| Google direkt | `GeminiDirect` | `GeminiDirect`, wenn die manuelle `base_url` `generativelanguage.googleapis.com` enthält; `ProviderType::GoogleDirect` aus der Registry wird in MCP hierauf abgebildet | `("google", "direct")` |
| OpenRouter | `OpenRouter` | `OpenRouter` für `ChatProviderRouteKind::OpenRouter` und manuelle Modell-ID ohne Basis (OpenRouter-ID) | `("openrouter", "openrouter")` |
| Lokales Ollama / Mens | `Ollama` | `Ollama` für `PopuliLocal` | `("mens", "populi_local")` |
| Cascade / Sonstige | `CascadeFallback` (und Groq/Mistral/… gemäß `route_backend_for_model`-Regeln) | `CascadeFallback` für HF-Router/dediziert, manuelle OpenAI-kompatible BYOK-URLs (nicht Google) und andere nicht-native HTTP-Pfade | `("custom", "cascade")` |

**SSOT für Telemetrie-Strings:** `vox_actor_runtime::model_resolution::backend_telemetry_labels`. MCP `mcp_provider_telemetry_labels` delegiert daran, damit Labels nicht auseinanderdriften können.

**Restdivergenz (beabsichtigt):**

- **Priorität vs. Lane:** Die Chat-Auflösung zur Laufzeit bevorzugt weiterhin HF Dedicated/Router, wenn ein HF-Token vorhanden ist (siehe Priorität oben); diese Routen werden im Hinblick auf die Backend-Familie als **cascade** gekennzeichnet, nicht als separate HF-Enum-Varianten.
- **Gemini ohne Generative-Language-URL:** Ein gepinntes Gemini-Modell, das nur über OpenRouter bereitgestellt wird (URL/Modell-ID im OpenRouter-Format), wird als **openrouter**, nicht als **google/direct**, gekennzeichnet, bis der Chat-Stack eine direkte Google-Endpunkt-URL verwendet.
- **Besonderheit bei `route_backend_for_model` im Orchestrator:** Drittanbieter-`ProviderType`s außerhalb von OpenRouter werden basierend auf Modell-ID-Heuristiken auf `OpenRouter` vs. `CascadeFallback` abgebildet (z. B. `org/model` → OpenRouter-Pfad); der Laufzeit-Chat hat keine Entsprechung, bis für diesen Aufruf ein konkretes `ChatProviderRouteKind` erstellt wird.

Hilfsfunktionen: `route_backend_for_chat_route`, `route_telemetry_labels` (vom Backend abgeleitet). Strukturierte Logs von Routern verwenden möglicherweise weiterhin unterschiedliche `tracing`-Targets; filtern Sie `RUST_LOG` nach der ausgeführten Binärdatei.

### Mens-Fähigkeitsprüfung (GPU / Zustand)

`vox_actor_runtime::inference_env::probe_populi_capabilities(base_url)` (und `PopuliClient::probe_capabilities`) rufen die Ollama-kompatiblen Endpunkte **`/api/tags`** und **`/api/version`** auf. `gpu_capable` ist nur dann `Some(true)`, wenn das Versions-JSON (per String-Abgleich) auf CUDA, ROCm oder Metal hindeutet; andernfalls `None`, falls unbekannt.

### Multi-Agenten-Registry (Orchestrator-Daemon)

Das vollständige Verhalten der **Multi-Agenten-Modell-Registry** (Aufgabenkategorien, Komplexitätsstufen, Wirtschaftlichkeit vs. Leistung, Auswahl für Recherchephasen) befindet sich auf der **`vox-orchestrator-d`**-/MCP-Ebene. Die In-Tree-Crate **`vox-orchestrator`** übernimmt Affinität, Routing-Metadaten, Registry-Abfrage und Sitzungslayout für MCP sowie den Demo-Bus `vox live`.

### Task-Inferenz (Vorrang)

Bei an den Orchestrator angebundenen Aufgaben gilt die Rangfolge **Aufgaben-Überschreibung → Konfiguration pro Agent → Modusprofil / Umgebung / `Vox.toml` → MCP-Modellüberschreibung**, entsprechend der für MCP `vox_submit_task` / `vox_set_model_override` dokumentierten Semantik.

### MCP-Chat- / Inline- / Ghost-Überschreibung

Die Werkzeuge `vox_set_active_model` und `vox_get_active_model` fixieren das von `vox_chat_message`, `vox_inline_edit` und `vox_ghost_text` verwendete Modell auf eine **Registry**-ID (muss in `vox_list_models` vorhanden sein). Übergeben Sie eine **leere** `model_id` an `vox_set_active_model`, um die Überschreibung aufzuheben und die automatische `best_for_config`-Auflösung wiederherzustellen (derselbe Pfad wie beim Chat, wenn keine Überschreibung festgelegt ist).

### Routentelemetrie

Strukturierte Logs für Routentelemetrie werden von der **Daemon / MCP**-Implementierung ausgegeben; verwenden Sie die `RUST_LOG`-Filter, die für die von Ihnen ausgeführte Binärdatei dokumentiert sind (`vox-orchestrator-mcp`, `vox-orchestrator-d` usw.).

```text
# Pseudocode shape (concrete types live in the orchestrator daemon and MCP)
registry.resolve_for_task(task_category, complexity, cost_preference, inference_config)
```

## Eskalationskette

Wenn ein Modell fehlschlägt (Ratenlimit, Fehler), **eskalieren** Chat-artige Oberflächen mithilfe kataloggesteuerter Fallback-Listen in der Routing-Schicht des Orchestrators. Die Kette ist **kataloggesteuert**, keine hartcodierte kurze Liste in `vox-cli`:

| Anbieter | Quelle |
| --- | --- |
| Google | `google/gemini-*`-Modelle aus dem Katalog, sortiert nach Leistungsfähigkeit |
| OpenRouter | Kostenlose Codegen-Modelle aus dem Katalog |
| Ollama | Lokales Modell (z. B. llama3.2) |

## Katalogaktualisierung

OpenRouter-Katalog zwangsweise aktualisieren (z. B. nachdem neue Modelle hinzugefügt wurden):

```bash
vox status --refresh-catalog   # Refresh before showing provider status
```

Die Orchestrator-seitige Registry führt außerdem periodische Refresh-Merges mithilfe von Folgendem durch:

- `VOX_OPENROUTER_CATALOG_MIN_REFRESH_INTERVAL_SECS`
- `VOX_OPENROUTER_CATALOG_REFRESH_JITTER_MS`

mit einer Aktualisierungsmarkierung im Vox-Konfigurationsverzeichnis, um übermäßiges erneutes Abrufen zu vermeiden.

## Schlüsselverwaltung

Schlüssel werden über das einheitliche `vox auth`-System verwaltet:

```bash
vox auth login --registry google YOUR_KEY      # Google AI Studio
vox auth login --registry openrouter YOUR_KEY  # OpenRouter

# Keys stored in ~/.vox/auth.json
# Also reads from env vars: GEMINI_API_KEY, OPENROUTER_API_KEY
```

## Kostenverfolgung

Wenn Sie kostenpflichtige Modelle verwenden, erfasst Vox die Kosten in **Codex**. Sie können Ihre aktuelle Nutzung und die geschätzten Kosten für den Tag prüfen:

Kontingent-Rollups, die vom ausgeschlossenen In-Tree-DeI-Crate abhingen, werden im standardmäßigen `vox`-Binary **nicht** ausgeliefert; prüfen Sie direkt die Anbieter-Dashboards oder Codex-Tabellen, bis eine Daemon-gestützte Kontingent-API angebunden ist.

Kostendaten können weiterhin als anbieterspezifische Nutzungszeilen in Codex (Arca-Schema auf Turso) persistiert werden, sofern Integrationen vorhanden sind.

## Steuerelemente für den Repository-Kontext (Rollout)

Fügen Sie diese Schlüssel unter `[dei]` in `Vox.toml` für Repo-bewusstes Chat-/Index-/A2A-Verhalten hinzu.
(Legacy: `[orchestrator]` wird aus Gründen der Abwärtskompatibilität ebenfalls unterstützt.)

```toml
[dei]
context_window_soft_ratio = 0.80
context_window_hard_ratio = 0.95
repo_index_max_files = 12000
repo_index_max_file_bytes = 262144
provider_tool_calls_enabled = true
provider_tool_calls_max_per_turn = 5
provider_tool_calls_read_only_mode = false
repo_index_incremental = false   # set true for monorepos (vox repo enables it)
context_window_chars_per_token = 4
a2a_context_packet_enabled = true
```

Äquivalente Umgebungsvariablen (bevorzugt `vox_orchestrator_*`; `VOX_DEUS_*` und `VOX_ORCHESTRATOR_*` sind veraltet):

- `vox_orchestrator_CONTEXT_WINDOW_SOFT_RATIO`
- `vox_orchestrator_CONTEXT_WINDOW_HARD_RATIO`
- `vox_orchestrator_REPO_INDEX_MAX_FILES`
- `vox_orchestrator_REPO_INDEX_MAX_FILE_BYTES`
- `vox_orchestrator_PROVIDER_TOOL_CALLS_ENABLED`
- `vox_orchestrator_PROVIDER_TOOL_CALLS_MAX_PER_TURN`
- `vox_orchestrator_PROVIDER_TOOL_CALLS_READ_ONLY_MODE`
- `vox_orchestrator_A2A_CONTEXT_PACKET_ENABLED`

Operative MCP-Werkzeuge zur Rollout-Verifizierung:

- `vox_repo_index_status` / `vox_repo_index_refresh`
- `vox_context_sources`
- `vox_context_budget_snapshot` / `vox_compaction_history`

## Migration und Umgebungskompatibilität

| Aspekt | Leitlinie |
| --- | --- |
| **Agent `model:`** | Optional in `.vox/agents/*.md`. Verwenden Sie eine Katalog-ID (`openrouter/...`, `google/gemini-...`). Die MCP-Aufgabenübermittlung aktualisiert die Inferenz jedes Mal aus der Datei, sodass Sie Agents nach Änderungen nicht neu starten müssen. |
| **Effizient / nur kostenlos** | `vox_orchestrator_MODE_PROFILE=efficient` oder MCP `mode_profile: efficient` behält das `free_only`-Routing bei; OpenRouter-Standardeinstellungen bleiben auf free/auto, wenn der Nutzungs-Tracker mit `free_only` läuft. |
| **Lokale Ollama-URL** | `vox_config::inference::local_ollama_populi_base_url()` — `VOX_POPULI_LOCAL_OLLAMA_URL` → `POPULI_URL` → `OLLAMA_URL` → `http://localhost:11434`. |
| **OpenRouter-Schlüssel** | `vox_config::inference::openrouter_api_key()` (Umgebungsvariable `OPENROUTER_API_KEY`). |
| **Hugging-Face-Token** | `vox_config::inference::huggingface_hub_token()` (`HF_TOKEN` / `HUGGING_FACE_HUB_TOKEN`). |
| **Modelle für Recherchephasen** | Standardwerte stammen pro Phase aus `ModelRegistry::best_for_config` (`research::model_select::resolve_research_models`). String-Fallbacks als letzter Ausweg gibt es nur, wenn die Registry keinen Kandidaten zurückgibt. |


