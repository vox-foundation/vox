---
title: "Enrutamiento de modelos y cascada de proveedores"
description: "Configura el catálogo dinámico de OpenRouter de Vox, las cuotas BYOK y la cascada de proveedores independiente del modelo en CLI, MCP y vox-orchestrator-d."
category: "How-To Guides"
training_eligible: true

schema_type: "HowTo"
---

<!-- markdownlint-disable MD025 -->

# Enrutamiento de modelos y cascada de proveedores

Vox utiliza un **catálogo dinámico de OpenRouter** como fuente principal de modelos en la nube, con una **política de proveedores** aplicada en las superficies distribuidas mediante auxiliares integrados en el árbol (por ejemplo, `vox doctor` bajo `--features codex`) y **MCP / `vox-orchestrator-d`** para el enrutamiento multiagente completo. El crate **`vox-orchestrator`** es la SSOT de enrutamiento y distribuye tanto la biblioteca utilizada por MCP como el binario del demonio **`vox-orchestrator-d`** (véase [`crates/vox-orchestrator/Cargo.toml`](../../../crates/vox-orchestrator/Cargo.toml)).

Las estadísticas de uso y los límites de tipo BYOK se persisten en **Codex** (Turso mediante `vox-package` / `vox-db`) donde estén conectados; la documentación heredada puede mencionar `vox-arca` para el mismo plano de almacenamiento.

Para obtener los detalles completos sobre la arquitectura del entorno de ejecución y el despliegue operativo, lea también:

- `crates/vox-cli/src/dei_daemon.rs` — SSOT estable de **id de método** RPC usada por el demonio del orquestador (el nombre de archivo conserva el prefijo histórico `dei_`; el binario del demonio es `vox-orchestrator-d`)
- `crates/vox-actor-runtime/src/model_resolution.rs` — resolución de rutas de chat compatibles con OpenAI en el entorno de ejecución distribuido
- `crates/vox-orchestrator/src/runtime.rs` — flota de agentes, despacho y metadatos de enrutamiento en la biblioteca en vivo

## Catálogo dinámico

La actualización y normalización del catálogo para las rutas CLI / MCP están a cargo del **daemon `vox-orchestrator-d` + pila MCP** junto con los auxiliares de inferencia de `vox-actor-runtime` / `vox_config`. Conceptualmente, el pipeline es:

1. **Obtiene** modelos desde `https://openrouter.ai/api/v1/models` (obtención pública; clave de API opcional, pero recomendada para un comportamiento coherente de la política del proveedor)
2. **Normaliza** cada entrada a metadatos de capacidad (visión, costo, fortalezas) en el consumidor
3. **Cachés** bajo `~/.vox/cache/` cuando corresponda
4. **Recurre** a la caché y luego a listas de permitidos estáticas donde estén implementadas

```text
API (if key) → Cache (if fresh) → Static fallback
```

## Cascada de proveedores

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

## Cómo funciona la selección de modelos

### `vox chat` (CLI)

El binario mínimo **`vox`** no incluye el subárbol interactivo histórico `vox chat`. Use **Mens / MCP / `vox-orchestrator-d`** para flujos de tipo chat, o conecte deliberadamente un nuevo módulo de chat detrás de una característica explícita. Cuando se habilita una pila de chat, la cascada sigue siendo conceptualmente:

1. Actualizar o cargar catálogo / lista de modelos (daemon o entorno de ejecución)
2. Comprobar si hay una clave de Google AI Studio → preferir rutas de la familia Gemini donde estén configuradas
3. Comprueba si hay una clave de OpenRouter → respeta **`--free` / eficiente** frente al enrutamiento de pago en la implementación activa
4. Comprobar Ollama → recurrir a la inferencia local (`vox_config::inference::local_ollama_populi_base_url`)
5. Sin claves → guiar al usuario a la configuración del nivel gratuito

### URL base de Mens / Ollama

La inferencia local utiliza un único orden de resolución: **`VOX_POPULI_LOCAL_OLLAMA_URL` → `POPULI_URL` → `OLLAMA_URL` →** valor predeterminado `http://localhost:11434`, expuesto como **`vox_config::inference::local_ollama_populi_base_url()`** (SSOT en `crates/vox-config/src/inference.rs`). El cliente de Mens (`vox_actor_runtime::mens::MensConfig::from_env`) utiliza la misma precedencia.

### Proveedores de inferencia de Hugging Face (router)

Para un chat compatible con OpenAI a través del enrutador **Inference Providers** de HF, usa:

- **URL:** `https://router.huggingface.co/v1/chat/completions` (constante `vox_actor_runtime::inference_env::HF_ROUTER_CHAT_COMPLETIONS_URL`)
- **Token:** `HF_TOKEN` o `HUGGING_FACE_HUB_TOKEN` mediante **`vox_config::inference::huggingface_hub_token()`**
- **Descriptor:** `vox_actor_runtime::inference_env::resolve_huggingface_router("org/model")` devuelve el id del modelo, la URL y un token portador opcional.
- **Endpoint dedicado:** `vox_actor_runtime::inference_env::resolve_huggingface_dedicated("https://….hf.space/v1/chat/completions", "model-id")` para Inference Endpoints fijados (las mismas variables de entorno de token).
- **Atajo de entorno (resolvedor de políticas):** `HF_DEDICATED_CHAT_URL` + `HF_DEDICATED_CHAT_MODEL` (véase `vox_config::inference::hf_dedicated_chat_completions_url` / `hf_dedicated_chat_model`) son leídas por [`vox_actor_runtime::model_resolution::RouteResolutionInput::default`] y tienen prioridad sobre el enrutador compartido cuando hay un token de HF presente.

Las fijaciones manuales de modelo y las anulaciones de tarea siguen prevaleciendo sobre el enrutamiento automático (véase la precedencia a continuación).

### Catálogo de Hugging Face Hub (text-generation)

`vox_actor_runtime::inference_env::fetch_hf_hub_text_generation_models(limit)` llama al listado **`/api/models`** del Hub (`pipeline_tag=text-generation`, ordenado por descargas) y normaliza las filas con `parse_hf_hub_models_array`. Usa esto para adaptadores y herramientas que necesiten una lista de permitidos actualizada sin codificar de forma fija los ID de modelo en la lógica de negocio.

### Resolutor SSOT del entorno de ejecución (chat compatible con OpenAI)

`vox_actor_runtime::model_resolution::resolve_chat_provider_route` aplica una precedencia fija: **manual** → **Mens (preferencia de GPU)** → **HF dedicado** (token + entorno dedicado) → **enrutador HF** (token + `HF_CHAT_MODEL`) → **OpenRouter** (clave) → **cualquier Mens** → **arranque de OpenRouter** (`OPENROUTER_AUTO`). Mapea el resultado con `chat_route_to_llm_config` antes de `vox_actor_runtime::llm::llm_chat`.

### Semántica unificada de backend de cuatro carriles (orquestador / MCP / chat del entorno de ejecución)

El trabajo respaldado por el registro (`vox-orchestrator` `ModelSpec` + `route_backend_for_model`) y el enrutamiento de chat HTTP comparten **cuatro** carriles de backend normalizados para telemetría y paneles:

| Carril | Orquestador (`ModelRouteBackend`) | Chat del entorno de ejecución (`ChatRouteBackend`) | Telemetría `(family, choice)` |
| --- | --- | --- | --- |
| Google directo | `GeminiDirect` | `GeminiDirect` cuando la `base_url` manual contiene `generativelanguage.googleapis.com`; `ProviderType::GoogleDirect` del registro se asigna aquí en MCP | `("google", "direct")` |
| OpenRouter | `OpenRouter` | `OpenRouter` para `ChatProviderRouteKind::OpenRouter` e id de modelo manual sin base (id de OpenRouter) | `("openrouter", "openrouter")` |
| Ollama local / Mens | `Ollama` | `Ollama` para `PopuliLocal` | `("mens", "populi_local")` |
| Cascada / otro | `CascadeFallback` (y Groq/Mistral/… según las reglas de `route_backend_for_model`) | `CascadeFallback` para enrutador/dedicado de HF, URL manuales BYOK compatibles con OpenAI (no Google) y otras vías HTTP no nativas | `("custom", "cascade")` |

**SSOT para cadenas de telemetría:** `vox_actor_runtime::model_resolution::backend_telemetry_labels`. MCP `mcp_provider_telemetry_labels` delega en ella para que las etiquetas no se desvíen.

**Divergencia residual (por diseño):**

- **Precedencia frente a carril:** La resolución de chat en el entorno de ejecución sigue prefiriendo HF dedicado/router cuando hay un token de HF presente (véase la precedencia anterior); esas rutas se etiquetan como **cascade** a efectos de familia de backend, no como variantes separadas del enum de HF.
- **Gemini sin URL de Generative Language:** Un modelo Gemini fijado que se entrega únicamente a través de OpenRouter (URL/ID de modelo con formato de OpenRouter) se etiqueta como **openrouter**, no como **google/direct**, hasta que la pila de chat utilice una URL de endpoint directo de Google.
- **Matiz de `route_backend_for_model` en el orquestador:** Los `ProviderType` de terceros que no son de OpenRouter se asignan a `OpenRouter` o a `CascadeFallback` según heurísticas del id del modelo (p. ej., `org/model` → carril de OpenRouter); el chat del entorno de ejecución no tiene equivalente hasta que se construya un `ChatProviderRouteKind` concreto para esa llamada.

Funciones auxiliares: `route_backend_for_chat_route`, `route_telemetry_labels` (derivadas del backend). Los registros estructurados de los enrutadores pueden seguir usando diferentes destinos de `tracing`; filtra `RUST_LOG` por el binario que ejecutes.

### Sonda de capacidades de Mens (GPU / estado)

`vox_actor_runtime::inference_env::probe_populi_capabilities(base_url)` (y `PopuliClient::probe_capabilities`) llaman a **`/api/tags`** y **`/api/version`** compatibles con Ollama. `gpu_capable` es `Some(true)` solo cuando el JSON de versión (coincidencia de cadena) sugiere CUDA, ROCm o Metal; de lo contrario, `None` si se desconoce.

### Registro multiagente (demonio orquestador)

El comportamiento completo del **registro de modelos multiagente** (categorías de tareas, bandas de complejidad, economía frente a rendimiento, selecciones de etapa de investigación) reside en el plano **`vox-orchestrator-d`** / MCP. El crate **`vox-orchestrator`** incluido en el repositorio gestiona la afinidad, los metadatos de enrutamiento, la consulta del registro y la disposición de sesiones para MCP y el bus de demostración `vox live`.

### Inferencia de tareas (precedencia)

Para las tareas vinculadas al orquestador, considera la precedencia como **anulación de tarea → configuración por agente → perfil de modo / entorno / `Vox.toml` → anulación de modelo MCP**, coincidiendo con la semántica documentada para `vox_submit_task` / `vox_set_model_override` de MCP.

### Anulación de chat / en línea / fantasma de MCP

Las herramientas `vox_set_active_model` y `vox_get_active_model` fijan el modelo utilizado por `vox_chat_message`, `vox_inline_edit` y `vox_ghost_text` a un id de **registro** (debe existir en `vox_list_models`). Pasa un `model_id` **vacío** a `vox_set_active_model` para borrar la anulación y restaurar la resolución automática `best_for_config` (la misma ruta que el chat cuando no hay ninguna anulación establecida).

### Telemetría de rutas

Los registros estructurados para la telemetría de rutas se emiten desde la implementación del **daemon / MCP**; usa los filtros `RUST_LOG` documentados para el binario que ejecutes (`vox-orchestrator-mcp`, `vox-orchestrator-d`, etc.).

```text
# Pseudocode shape (concrete types live in the orchestrator daemon and MCP)
registry.resolve_for_task(task_category, complexity, cost_preference, inference_config)
```

## Cadena de escalado

Si un modelo falla (límite de tasa, error), las superficies de tipo chat **escalan** usando listas de respaldo dirigidas por catálogo en la capa de enrutamiento del orquestador. La cadena está **dirigida por catálogo**, no es una lista corta codificada de forma rígida en `vox-cli`:

| Proveedor | Fuente |
| --- | --- |
| Google | modelos `google/gemini-*` del catálogo, ordenados por capacidad |
| OpenRouter | Modelos gratuitos de generación de código del catálogo |
| Ollama | Modelo local (p. ej., llama3.2) |

## Actualización del catálogo

Forzar la actualización del catálogo de OpenRouter (p. ej., después de añadir nuevos modelos):

```bash
vox status --refresh-catalog   # Refresh before showing provider status
```

El registro del lado del orquestador también realiza fusiones periódicas de actualización usando:

- `VOX_OPENROUTER_CATALOG_MIN_REFRESH_INTERVAL_SECS`
- `VOX_OPENROUTER_CATALOG_REFRESH_JITTER_MS`

con un marcador de actualización en el directorio de configuración de Vox para evitar un exceso de operaciones de obtención repetitivas.

## Gestión de claves

Las claves se gestionan mediante el sistema unificado `vox auth`:

```bash
vox auth login --registry google YOUR_KEY      # Google AI Studio
vox auth login --registry openrouter YOUR_KEY  # OpenRouter

# Keys stored in ~/.vox/auth.json
# Also reads from env vars: GEMINI_API_KEY, OPENROUTER_API_KEY
```

## Seguimiento de costos

Al usar modelos de pago, Vox registra los costos en **Codex**. Puedes consultar tu uso actual y los costos estimados del día:

Los resúmenes de cuota que dependían del crate DeI excluido (presente en el árbol de código) **no** se incluyen en el binario predeterminado `vox`; inspecciona directamente los paneles del proveedor o las tablas de Codex hasta que se conecte una API de cuota respaldada por un demonio.

Los datos de costos aún pueden persistirse como filas de uso específicas del proveedor en Codex (esquema Arca en Turso) donde existan integraciones.

## Controles de contexto del repositorio (despliegue)

Añade estas claves bajo `[dei]` en `Vox.toml` para el comportamiento de chat/índice/A2A consciente del repositorio.
(Heredado: `[orchestrator]` también se admite por compatibilidad con versiones anteriores.)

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

Variables de entorno equivalentes (se prefiere `vox_orchestrator_*`; `VOX_DEUS_*` y `VOX_ORCHESTRATOR_*` son heredadas):

- `vox_orchestrator_CONTEXT_WINDOW_SOFT_RATIO`
- `vox_orchestrator_CONTEXT_WINDOW_HARD_RATIO`
- `vox_orchestrator_REPO_INDEX_MAX_FILES`
- `vox_orchestrator_REPO_INDEX_MAX_FILE_BYTES`
- `vox_orchestrator_PROVIDER_TOOL_CALLS_ENABLED`
- `vox_orchestrator_PROVIDER_TOOL_CALLS_MAX_PER_TURN`
- `vox_orchestrator_PROVIDER_TOOL_CALLS_READ_ONLY_MODE`
- `vox_orchestrator_A2A_CONTEXT_PACKET_ENABLED`

Herramientas MCP operativas para la verificación de despliegue:

- `vox_repo_index_status` / `vox_repo_index_refresh`
- `vox_context_sources`
- `vox_context_budget_snapshot` / `vox_compaction_history`

## Migración y compatibilidad del entorno

| Aspecto | Orientación |
| --- | --- |
| **`model:` del agente** | Opcional en `.vox/agents/*.md`. Usa un ID de catálogo (`openrouter/...`, `google/gemini-...`). El envío de tareas MCP actualiza la inferencia desde el archivo cada vez, por lo que no necesitas relanzar los agentes después de realizar ediciones. |
| **Eficiente / solo gratuito** | `vox_orchestrator_MODE_PROFILE=efficient` o MCP `mode_profile: efficient` mantiene el enrutamiento `free_only`; los valores predeterminados de OpenRouter permanecen en free/auto cuando el rastreador de uso se ejecuta con `free_only`. |
| **URL local de Ollama** | `vox_config::inference::local_ollama_populi_base_url()` — `VOX_POPULI_LOCAL_OLLAMA_URL` → `POPULI_URL` → `OLLAMA_URL` → `http://localhost:11434`. |
| **Clave de OpenRouter** | `vox_config::inference::openrouter_api_key()` (variable de entorno `OPENROUTER_API_KEY`). |
| **Token de Hugging Face** | `vox_config::inference::huggingface_hub_token()` (`HF_TOKEN` / `HUGGING_FACE_HUB_TOKEN`). |
| **Modelos de la etapa de investigación** | Los valores predeterminados provienen de `ModelRegistry::best_for_config` por etapa (`research::model_select::resolve_research_models`). Solo existen cadenas de respaldo de último recurso si el registro no devuelve ningún candidato. |


