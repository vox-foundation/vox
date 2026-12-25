---
title: "Roteamento de Modelos e Cascata de Provedores"
description: "Configure o catálogo dinâmico OpenRouter do Vox, as cotas BYOK e a cascata de provedores agnóstica a modelos na CLI, no MCP e no vox-orchestrator-d."
category: "How-To Guides"
training_eligible: true

schema_type: "HowTo"
---

<!-- markdownlint-disable MD025 -->

# Roteamento de Modelos e Cascata de Provedores

O Vox usa um **catálogo dinâmico do OpenRouter** como a principal fonte de modelos em nuvem, com **política de provedores** aplicada nas superfícies distribuídas por meio de auxiliares in-tree (por exemplo, `vox doctor` sob `--features codex`) e **MCP / `vox-orchestrator-d`** para roteamento multiagente completo. O crate **`vox-orchestrator`** é a SSOT de roteamento e distribui tanto a biblioteca usada pelo MCP quanto o binário do daemon **`vox-orchestrator-d`** (veja [`crates/vox-orchestrator/Cargo.toml`](../../../crates/vox-orchestrator/Cargo.toml)).

Estatísticas de uso e limites no estilo BYOK são persistidos no **Codex** (Turso via `vox-package` / `vox-db`) onde conectado; documentos legados podem mencionar `vox-arca` para o mesmo plano de armazenamento.

Para detalhes completos sobre a arquitetura de runtime e a implantação operacional, leia também:

- `crates/vox-cli/src/dei_daemon.rs` — SSOT estável de **ID de método** RPC usada pelo daemon do orquestrador (o nome do arquivo mantém o prefixo histórico `dei_`; o binário do daemon é `vox-orchestrator-d`)
- `crates/vox-actor-runtime/src/model_resolution.rs` — resolução de rota de chat compatível com OpenAI no runtime distribuído
- `crates/vox-orchestrator/src/runtime.rs` — metadados de frota de agentes, despacho e roteamento na biblioteca ativa

## Catálogo Dinâmico

A atualização e a normalização do catálogo para os caminhos CLI / MCP são de responsabilidade do **daemon `vox-orchestrator-d` + stack MCP**, junto com os auxiliares de inferência de `vox-actor-runtime` / `vox_config`. Conceitualmente, o pipeline é:

1. **Busca** modelos de `https://openrouter.ai/api/v1/models` (busca pública; chave de API opcional, mas recomendada para um comportamento consistente da política do provedor)
2. **Normaliza** cada entrada em metadados de capacidade (visão, custo, pontos fortes) no consumidor
3. **Caches** em `~/.vox/cache/`, quando aplicável
4. **Recorre** ao cache e depois a listas de permissão estáticas onde implementado

```text
API (if key) → Cache (if fresh) → Static fallback
```

## Cascata de Provedores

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

## Como funciona a seleção de modelos

### `vox chat` (CLI)

O binário mínimo **`vox`** não inclui a subárvore interativa histórica `vox chat`. Use **Mens / MCP / `vox-orchestrator-d`** para fluxos em formato de chat ou integre deliberadamente um novo módulo de chat atrás de uma feature explícita. Quando uma pilha de chat está habilitada, a cascata permanece conceitualmente:

1. Atualizar ou carregar catálogo / lista de modelos (daemon ou runtime)
2. Verifique se há uma chave do Google AI Studio → prefira rotas da família Gemini onde configurado
3. Verifique a chave do OpenRouter → respeite **`--free` / eficiente** vs roteamento pago na implementação ativa
4. Verificar se há Ollama → recorrer à inferência local (`vox_config::inference::local_ollama_populi_base_url`)
5. Sem chaves → guie o usuário para a configuração do nível gratuito

### URL base do Mens / Ollama

A inferência local usa uma única ordem de resolução: **`VOX_POPULI_LOCAL_OLLAMA_URL` → `POPULI_URL` → `OLLAMA_URL` →** padrão `http://localhost:11434`, exposta como **`vox_config::inference::local_ollama_populi_base_url()`** (SSOT em `crates/vox-config/src/inference.rs`). O cliente Mens (`vox_actor_runtime::mens::MensConfig::from_env`) usa a mesma precedência.

### Hugging Face Inference Providers (roteador)

Para chat compatível com OpenAI no roteador **Inference Providers** da HF, use:

- **URL:** `https://router.huggingface.co/v1/chat/completions` (constante `vox_actor_runtime::inference_env::HF_ROUTER_CHAT_COMPLETIONS_URL`)
- **Token:** `HF_TOKEN` ou `HUGGING_FACE_HUB_TOKEN` via **`vox_config::inference::huggingface_hub_token()`**
- **Descritor:** `vox_actor_runtime::inference_env::resolve_huggingface_router("org/model")` retorna o ID do modelo, a URL e um token bearer opcional.
- **Endpoint dedicado:** `vox_actor_runtime::inference_env::resolve_huggingface_dedicated("https://….hf.space/v1/chat/completions", "model-id")` para Inference Endpoints fixados (mesmas variáveis de ambiente de token).
- **Atalho de ambiente (resolvedor de políticas):** `HF_DEDICATED_CHAT_URL` + `HF_DEDICATED_CHAT_MODEL` (consulte `vox_config::inference::hf_dedicated_chat_completions_url` / `hf_dedicated_chat_model`) são lidos por [`vox_actor_runtime::model_resolution::RouteResolutionInput::default`] e têm precedência sobre o roteador compartilhado quando um token HF está presente.

Fixações manuais de modelo e substituições de tarefa ainda prevalecem sobre o roteamento automático (veja a precedência abaixo).

### Catálogo do Hugging Face Hub (text-generation)

`vox_actor_runtime::inference_env::fetch_hf_hub_text_generation_models(limit)` chama a listagem **`/api/models`** do Hub (`pipeline_tag=text-generation`, ordenada por downloads) e normaliza as linhas com `parse_hf_hub_models_array`. Use isso para adaptadores e ferramentas que precisam de uma lista de permissão atualizada sem codificar IDs de modelo diretamente na lógica de negócios.

### Resolvedor SSOT de runtime (chat compatível com OpenAI)

`vox_actor_runtime::model_resolution::resolve_chat_provider_route` aplica precedência fixa: **manual** → **Mens (preferência por GPU)** → **HF dedicado** (token + variável de ambiente dedicada) → **roteador HF** (token + `HF_CHAT_MODEL`) → **OpenRouter** (chave) → **qualquer Mens** → **bootstrap do OpenRouter** (`OPENROUTER_AUTO`). Mapeie o resultado com `chat_route_to_llm_config` antes de `vox_actor_runtime::llm::llm_chat`.

### Semântica unificada de backend de quatro vias (orquestrador / MCP / chat de runtime)

O trabalho baseado em registro (`vox-orchestrator` `ModelSpec` + `route_backend_for_model`) e o roteamento de chat HTTP compartilham **quatro** faixas de backend normalizadas para telemetria e painéis:

| Faixa | Orquestrador (`ModelRouteBackend`) | Chat de runtime (`ChatRouteBackend`) | Telemetria `(family, choice)` |
| --- | --- | --- | --- |
| Google direto | `GeminiDirect` | `GeminiDirect` quando `base_url` manual contém `generativelanguage.googleapis.com`; o registro `ProviderType::GoogleDirect` mapeia para cá no MCP | `("google", "direct")` |
| OpenRouter | `OpenRouter` | `OpenRouter` para `ChatProviderRouteKind::OpenRouter` e ID de modelo manual sem base (ID do OpenRouter) | `("openrouter", "openrouter")` |
| Ollama local / Mens | `Ollama` | `Ollama` para `PopuliLocal` | `("mens", "populi_local")` |
| Cascata / outro | `CascadeFallback` (e Groq/Mistral/… conforme as regras de `route_backend_for_model`) | `CascadeFallback` para roteador/dedicado HF, URLs manuais BYOK compatíveis com OpenAI (não Google) e outras vias HTTP não nativas | `("custom", "cascade")` |

**SSOT para strings de telemetria:** `vox_actor_runtime::model_resolution::backend_telemetry_labels`. O MCP `mcp_provider_telemetry_labels` delega a ela para que os rótulos não divirjam.

**Divergência residual (por design):**

- **Precedência vs faixa:** A resolução de chat em runtime ainda prefere HF dedicado/roteador quando um token HF está presente (veja a precedência acima); essas rotas são rotuladas como **cascade** para fins de família de backend, não como variantes separadas de enum HF.
- **Gemini sem URL de Generative Language:** Um modelo Gemini fixado entregue apenas via OpenRouter (URL/id de modelo no formato OpenRouter) é rotulado como **openrouter**, e não **google/direct**, até que a stack de chat use uma URL de endpoint direto do Google.
- **Nuance de `route_backend_for_model` no orquestrador:** tipos `ProviderType` de terceiros que não são OpenRouter são mapeados para `OpenRouter` vs. `CascadeFallback` com base em heurísticas de ID do modelo (ex.: `org/model` → faixa OpenRouter); o chat em runtime não tem equivalente até que um `ChatProviderRouteKind` concreto seja construído para essa chamada.

Auxiliares: `route_backend_for_chat_route`, `route_telemetry_labels` (derivados do backend). Logs estruturados de roteadores ainda podem usar diferentes alvos de `tracing`; filtre `RUST_LOG` pelo binário que você executa.

### Sonda de capacidades do Mens (GPU / integridade)

`vox_actor_runtime::inference_env::probe_populi_capabilities(base_url)` (e `PopuliClient::probe_capabilities`) chamam **`/api/tags`** e **`/api/version`** compatíveis com Ollama. `gpu_capable` é `Some(true)` apenas quando o JSON de versão (correspondência de string) sugere CUDA, ROCm ou Metal; caso contrário, `None` se desconhecido.

### Registro multiagente (daemon orquestrador)

O comportamento completo do **registro de modelos multiagente** (categorias de tarefas, faixas de complexidade, economia vs desempenho, seleções de estágio de pesquisa) reside no plano **`vox-orchestrator-d`** / MCP. A crate in-tree **`vox-orchestrator`** lida com afinidade, metadados de roteamento, consulta ao registro e layout de sessão para o MCP e o barramento de demonstração `vox live`.

### Inferência de tarefa (precedência)

Para tarefas anexadas ao orquestrador, considere a precedência como **sobrescrita de tarefa → configuração por agente → perfil de modo / env / `Vox.toml` → sobrescrita de modelo MCP**, correspondendo à semântica documentada para `vox_submit_task` / `vox_set_model_override` do MCP.

### Substituição de chat MCP / inline / fantasma

As ferramentas `vox_set_active_model` e `vox_get_active_model` fixam o modelo usado por `vox_chat_message`, `vox_inline_edit` e `vox_ghost_text` em um ID de **registro** (deve existir em `vox_list_models`). Passe um `model_id` **vazio** para `vox_set_active_model` para limpar a substituição e restaurar a resolução automática de `best_for_config` (mesmo caminho do chat quando nenhuma substituição está definida).

### Telemetria de rotas

Logs estruturados para telemetria de rota são emitidos a partir da implementação do **daemon / MCP**; use os filtros `RUST_LOG` documentados para o binário que você executa (`vox-orchestrator-mcp`, `vox-orchestrator-d`, etc.).

```text
# Pseudocode shape (concrete types live in the orchestrator daemon and MCP)
registry.resolve_for_task(task_category, complexity, cost_preference, inference_config)
```

## Cadeia de Escalonamento

Se um modelo falhar (limite de taxa, erro), superfícies em formato de chat **escalam** usando listas de fallback orientadas por catálogo na camada de roteamento do orquestrador. A cadeia é **orientada por catálogo**, não uma lista curta fixa no código em `vox-cli`:

| Provedor | Fonte |
| --- | --- |
| Google | modelos `google/gemini-*` do catálogo, ordenados por capacidade |
| OpenRouter | Modelos gratuitos de geração de código do catálogo |
| Ollama | Modelo local (ex.: llama3.2) |

## Atualização do Catálogo

Forçar a atualização do catálogo do OpenRouter (ex.: após a adição de novos modelos):

```bash
vox status --refresh-catalog   # Refresh before showing provider status
```

O registro do lado do orquestrador também realiza mesclagens periódicas de atualização usando:

- `VOX_OPENROUTER_CATALOG_MIN_REFRESH_INTERVAL_SECS`
- `VOX_OPENROUTER_CATALOG_REFRESH_JITTER_MS`

com um marcador de atualização no diretório de configuração do Vox para evitar excesso de buscas repetitivas.

## Gerenciamento de chaves

As chaves são gerenciadas pelo sistema unificado `vox auth`:

```bash
vox auth login --registry google YOUR_KEY      # Google AI Studio
vox auth login --registry openrouter YOUR_KEY  # OpenRouter

# Keys stored in ~/.vox/auth.json
# Also reads from env vars: GEMINI_API_KEY, OPENROUTER_API_KEY
```

## Rastreamento de custos

Ao usar modelos pagos, o Vox rastreia os custos no **Codex**. Você pode verificar seu uso atual e os custos estimados para o dia:

As consolidações de cota que dependiam da crate DeI in-tree excluída **não** são distribuídas no binário `vox` padrão; inspecione diretamente os painéis do provedor ou as tabelas do Codex até que uma API de cota respaldada por daemon seja conectada.

Os dados de custo ainda podem ser persistidos como linhas de uso específicas do provedor no Codex (esquema Arca no Turso) onde houver integrações.

## Controles de Contexto do Repositório (Rollout)

Adicione estas chaves sob `[dei]` em `Vox.toml` para comportamento de chat/índice/A2A ciente do repositório.
(Legado: `[orchestrator]` também é suportado para compatibilidade com versões anteriores.)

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

Variáveis de ambiente equivalentes (prefira `vox_orchestrator_*`; `VOX_DEUS_*` e `VOX_ORCHESTRATOR_*` são legadas):

- `vox_orchestrator_CONTEXT_WINDOW_SOFT_RATIO`
- `vox_orchestrator_CONTEXT_WINDOW_HARD_RATIO`
- `vox_orchestrator_REPO_INDEX_MAX_FILES`
- `vox_orchestrator_REPO_INDEX_MAX_FILE_BYTES`
- `vox_orchestrator_PROVIDER_TOOL_CALLS_ENABLED`
- `vox_orchestrator_PROVIDER_TOOL_CALLS_MAX_PER_TURN`
- `vox_orchestrator_PROVIDER_TOOL_CALLS_READ_ONLY_MODE`
- `vox_orchestrator_A2A_CONTEXT_PACKET_ENABLED`

Ferramentas MCP operacionais para verificação de rollout:

- `vox_repo_index_status` / `vox_repo_index_refresh`
- `vox_context_sources`
- `vox_context_budget_snapshot` / `vox_compaction_history`

## Migração e compatibilidade de ambiente

| Aspecto | Orientação |
| --- | --- |
| **`model:` do agente** | Opcional em `.vox/agents/*.md`. Use um ID de catálogo (`openrouter/...`, `google/gemini-...`). O envio de tarefas MCP atualiza a inferência a partir do arquivo todas as vezes, para que você não precise recriar os agentes após edições. |
| **Eficiente / somente gratuito** | `vox_orchestrator_MODE_PROFILE=efficient` ou `mode_profile: efficient` no MCP mantém o roteamento `free_only`; os padrões do OpenRouter permanecem em gratuito/automático quando o rastreador de uso é executado com `free_only`. |
| **URL local do Ollama** | `vox_config::inference::local_ollama_populi_base_url()` — `VOX_POPULI_LOCAL_OLLAMA_URL` → `POPULI_URL` → `OLLAMA_URL` → `http://localhost:11434`. |
| **Chave OpenRouter** | `vox_config::inference::openrouter_api_key()` (variável de ambiente `OPENROUTER_API_KEY`). |
| **Token do Hugging Face** | `vox_config::inference::huggingface_hub_token()` (`HF_TOKEN` / `HUGGING_FACE_HUB_TOKEN`). |
| **Modelos de estágio de pesquisa** | Os padrões vêm de `ModelRegistry::best_for_config` por estágio (`research::model_select::resolve_research_models`). Fallbacks de string de último recurso existem apenas se o registro não retornar nenhum candidato. |


