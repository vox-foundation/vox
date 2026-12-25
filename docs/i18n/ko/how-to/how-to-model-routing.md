---
title: "모델 라우팅 및 프로바이더 캐스케이드"
description: "CLI, MCP, vox-orchestrator-d 전반에서 Vox의 동적 OpenRouter 카탈로그, BYOK 할당량 및 모델 비종속적 공급자 캐스케이드를 구성합니다."
category: "How-To Guides"
training_eligible: true

schema_type: "HowTo"
---

<!-- markdownlint-disable MD025 -->

# 모델 라우팅 및 프로바이더 캐스케이드

Vox는 기본 클라우드 모델 소스로 **동적 OpenRouter 카탈로그**를 사용하며, 배포된 인터페이스에서 인-트리 헬퍼(예: `--features codex` 환경의 `vox doctor`)와 전체 멀티 에이전트 라우팅을 위한 **MCP / `vox-orchestrator-d`**를 통해 **프로바이더 정책**을 적용합니다. **`vox-orchestrator`** 크레이트는 라우팅 SSOT이며, MCP에서 사용하는 라이브러리와 **`vox-orchestrator-d`** 데몬 바이너리를 모두 제공합니다([`crates/vox-orchestrator/Cargo.toml`](../../../crates/vox-orchestrator/Cargo.toml) 참조).

사용량 통계 및 BYOK 스타일 한도는 연동된 곳에서 **Codex**(`vox-package` / `vox-db`를 통한 Turso)에 영구 저장됩니다; 레거시 문서에서는 동일한 스토리지 플레인을 `vox-arca`로 표기할 수 있습니다.

전체 런타임 아키텍처와 운영 롤아웃에 대한 자세한 내용은 다음도 참고하세요:

- `crates/vox-cli/src/dei_daemon.rs` — 오케스트레이터 데몬에서 사용하는 안정적인 RPC **메서드 ID** SSOT (파일 이름은 과거의 `dei_` 접두사를 유지하며, 데몬 바이너리는 `vox-orchestrator-d`)
- `crates/vox-actor-runtime/src/model_resolution.rs` — 배포된 런타임의 OpenAI 호환 채팅 라우트 해석
- `crates/vox-orchestrator/src/runtime.rs` — 라이브 라이브러리의 에이전트 플릿, 디스패치 및 라우팅 메타데이터

## 동적 카탈로그

CLI / MCP 경로의 카탈로그 갱신 및 정규화는 **`vox-orchestrator-d` 데몬 + MCP 스택**이 `vox-actor-runtime` / `vox_config` 추론 헬퍼와 함께 담당합니다. 개념적으로 파이프라인은 다음과 같습니다:

1. `https://openrouter.ai/api/v1/models`에서 모델을 **가져옵니다** (공개 가져오기; 일관된 공급자 정책 동작을 위해 API 키는 선택 사항이지만 권장됨)
2. 소비자에서 각 항목을 기능 메타데이터(비전, 비용, 강점)로 **정규화합니다**
3. 해당하는 경우 `~/.vox/cache/` 아래의 **캐시**
4. 캐시, 그다음 구현된 경우 정적 허용 목록으로 **폴백합니다**

```text
API (if key) → Cache (if fresh) → Static fallback
```

## 프로바이더 캐스케이드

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

## 모델 선택 방식

### `vox chat` (CLI)

최소 **`vox`** 바이너리에는 기존의 대화형 `vox chat` 서브트리가 포함되지 않습니다. 채팅 형태의 흐름에는 **Mens / MCP / `vox-orchestrator-d`**를 사용하거나, 명시적 피처 뒤에 새 채팅 모듈을 의도적으로 연결하십시오. 채팅 스택이 활성화되면 캐스케이드는 개념적으로 다음과 같이 유지됩니다:

1. 카탈로그 / 모델 목록 새로 고침 또는 로드 (데몬 또는 런타임)
2. Google AI Studio 키 확인 → 구성된 경우 Gemini 계열 경로 우선 사용
3. OpenRouter 키 확인 → 활성 구현에서 **`--free` / 효율적** vs 유료 라우팅 준수
4. Ollama 확인 → 로컬 추론으로 폴백 (`vox_config::inference::local_ollama_populi_base_url`)
5. 키 없음 → 사용자를 무료 티어 설정으로 안내

### Mens / Ollama 기본 URL

로컬 추론은 단일 해석 순서를 사용합니다: **`VOX_POPULI_LOCAL_OLLAMA_URL` → `POPULI_URL` → `OLLAMA_URL` →** 기본값 `http://localhost:11434`이며, **`vox_config::inference::local_ollama_populi_base_url()`**로 노출됩니다(`crates/vox-config/src/inference.rs`의 SSOT). Mens 클라이언트(`vox_actor_runtime::mens::MensConfig::from_env`)도 동일한 우선순위를 사용합니다.

### Hugging Face 추론 공급자 (라우터)

HF **Inference Providers** 라우터를 대상으로 OpenAI 호환 채팅을 하려면 다음을 사용하세요:

- **URL:** `https://router.huggingface.co/v1/chat/completions` (상수 `vox_actor_runtime::inference_env::HF_ROUTER_CHAT_COMPLETIONS_URL`)
- **토큰:** `HF_TOKEN` 또는 `HUGGING_FACE_HUB_TOKEN` (**`vox_config::inference::huggingface_hub_token()`** 경유)
- **디스크립터:** `vox_actor_runtime::inference_env::resolve_huggingface_router("org/model")`은 모델 ID, URL 및 선택적 베어러 토큰을 반환합니다.
- **전용 엔드포인트:** 고정된 Inference Endpoints용 `vox_actor_runtime::inference_env::resolve_huggingface_dedicated("https://….hf.space/v1/chat/completions", "model-id")` (동일한 토큰 환경 변수 사용).
- **환경 변수 단축 설정(정책 리졸버):** `HF_DEDICATED_CHAT_URL` + `HF_DEDICATED_CHAT_MODEL` (`vox_config::inference::hf_dedicated_chat_completions_url` / `hf_dedicated_chat_model` 참조)는 [`vox_actor_runtime::model_resolution::RouteResolutionInput::default`]에서 읽히며, HF 토큰이 있을 때 공유 라우터보다 우선 적용됩니다.

수동 모델 고정 및 작업 재정의는 여전히 자동 라우팅보다 우선합니다(아래 우선순위 참조).

### Hugging Face Hub 카탈로그 (text-generation)

`vox_actor_runtime::inference_env::fetch_hf_hub_text_generation_models(limit)`은 Hub **`/api/models`** 목록(`pipeline_tag=text-generation`, 다운로드 수 기준 정렬)을 호출하고 `parse_hf_hub_models_array`로 행을 정규화합니다. 비즈니스 로직에 모델 ID를 하드코딩하지 않고 최신 허용 목록이 필요한 어댑터 및 도구에 이를 사용하세요.

### 런타임 SSOT 리졸버 (OpenAI 호환 채팅)

`vox_actor_runtime::model_resolution::resolve_chat_provider_route`는 고정된 우선순위를 적용합니다: **수동** → **Mens (GPU 우선)** → **HF 전용** (토큰 + 전용 환경 변수) → **HF 라우터** (토큰 + `HF_CHAT_MODEL`) → **OpenRouter** (키) → **임의의 Mens** → **OpenRouter 부트스트랩** (`OPENROUTER_AUTO`). `vox_actor_runtime::llm::llm_chat`을 호출하기 전에 `chat_route_to_llm_config`로 결과를 매핑하세요.

### 통합 4레인 백엔드 시맨틱 (오케스트레이터 / MCP / 런타임 채팅)

레지스트리 기반 작업(`vox-orchestrator` `ModelSpec` + `route_backend_for_model`)과 HTTP 채팅 라우팅은 텔레메트리 및 대시보드를 위해 정규화된 백엔드 레인 **4개**를 공유합니다:

| 레인 | 오케스트레이터 (`ModelRouteBackend`) | 런타임 채팅 (`ChatRouteBackend`) | 텔레메트리 `(family, choice)` |
| --- | --- | --- | --- |
| Google 직접 | `GeminiDirect` | 수동 `base_url`에 `generativelanguage.googleapis.com`이 포함된 경우 `GeminiDirect`; MCP에서 레지스트리 `ProviderType::GoogleDirect`가 여기에 매핑됨 | `("google", "direct")` |
| OpenRouter | `OpenRouter` | `ChatProviderRouteKind::OpenRouter` 및 base가 없는 수동 모델 ID(OpenRouter ID)에 대한 `OpenRouter` | `("openrouter", "openrouter")` |
| 로컬 Ollama / Mens | `Ollama` | `PopuliLocal`용 `Ollama` | `("mens", "populi_local")` |
| Cascade / 기타 | `CascadeFallback` (및 `route_backend_for_model` 규칙에 따른 Groq/Mistral/…) | HF 라우터/전용, BYOK OpenAI 호환 수동 URL(비Google) 및 기타 비네이티브 HTTP 레인용 `CascadeFallback` | `("custom", "cascade")` |

**텔레메트리 문자열의 SSOT:** `vox_actor_runtime::model_resolution::backend_telemetry_labels`. MCP `mcp_provider_telemetry_labels`는 레이블이 어긋나지 않도록 여기에 위임합니다.

**잔여 차이 (의도된 설계):**

- **우선순위 대 레인:** 런타임 채팅 해석은 HF 토큰이 있을 때 여전히 HF 전용/라우터를 우선합니다(위 우선순위 참조); 이러한 경로는 별도의 HF 열거형 변형이 아니라 백엔드 패밀리 목적으로 **cascade**로 레이블이 지정됩니다.
- **Generative Language URL이 없는 Gemini:** OpenRouter를 통해서만 제공되는 고정된 Gemini 모델(OpenRouter 형식의 URL/모델 ID)은 채팅 스택이 Google 직접 엔드포인트 URL을 사용하기 전까지 **google/direct**가 아닌 **openrouter**로 레이블이 지정됩니다.
- **오케스트레이터 `route_backend_for_model`의 미묘한 차이:** OpenRouter가 아닌 서드파티 `ProviderType`은 모델 ID 휴리스틱(예: `org/model` → OpenRouter 레인)에 따라 `OpenRouter` 또는 `CascadeFallback`으로 매핑되며, 런타임 채팅에는 해당 호출에 대해 구체적인 `ChatProviderRouteKind`가 구성될 때까지 이에 상응하는 동작이 없습니다.

헬퍼: `route_backend_for_chat_route`, `route_telemetry_labels` (백엔드에서 파생됨). 라우터의 구조화된 로그는 여전히 다른 `tracing` 대상을 사용할 수 있으므로 실행하는 바이너리를 기준으로 `RUST_LOG`를 필터링하세요.

### Mens 기능 프로브 (GPU / 상태)

`vox_actor_runtime::inference_env::probe_populi_capabilities(base_url)`(및 `PopuliClient::probe_capabilities`)는 Ollama 호환 **`/api/tags`** 및 **`/api/version`**을 호출합니다. `gpu_capable`은 버전 JSON(문자열 매칭)이 CUDA, ROCm 또는 Metal을 시사하는 경우에만 `Some(true)`이며, 그렇지 않고 알 수 없는 경우 `None`입니다.

### 멀티 에이전트 레지스트리 (오케스트레이터 데몬)

전체 **멀티 에이전트 모델 레지스트리** 동작(작업 범주, 복잡도 구간, 경제성 대 성능, 연구 단계 선택)은 **`vox-orchestrator-d`** / MCP 플레인에 위치합니다. 인트리 **`vox-orchestrator`** 크레이트는 MCP와 `vox live` 데모 버스를 위한 어피니티, 라우팅 메타데이터, 레지스트리 조회 및 세션 레이아웃을 처리합니다.

### 작업 추론 (우선순위)

오케스트레이터에 연결된 작업의 경우, MCP `vox_submit_task` / `vox_set_model_override`에 문서화된 의미에 맞춰 우선순위를 **작업 재정의 → 에이전트별 설정 → 모드 프로필 / 환경 변수 / `Vox.toml` → MCP 모델 재정의**로 처리하세요.

### MCP 채팅 / 인라인 / 고스트 재정의

`vox_set_active_model` 및 `vox_get_active_model` 도구는 `vox_chat_message`, `vox_inline_edit`, `vox_ghost_text`에서 사용하는 모델을 **레지스트리** ID(`vox_list_models`에 존재해야 함)로 고정합니다. `vox_set_active_model`에 **빈** `model_id`를 전달하면 재정의를 해제하고 자동 `best_for_config` 결정을 복원합니다(재정의가 설정되지 않았을 때 채팅과 동일한 경로).

### 라우트 텔레메트리

라우트 텔레메트리용 구조화된 로그는 **데몬 / MCP** 구현에서 출력됩니다. 실행하는 바이너리(`vox-orchestrator-mcp`, `vox-orchestrator-d` 등)에 대해 문서화된 `RUST_LOG` 필터를 사용하세요.

```text
# Pseudocode shape (concrete types live in the orchestrator daemon and MCP)
registry.resolve_for_task(task_category, complexity, cost_preference, inference_config)
```

## 에스컬레이션 체인

모델이 실패하면(속도 제한, 오류), 채팅 형태의 인터페이스는 오케스트레이터 라우팅 계층의 카탈로그 기반 폴백 목록을 사용하여 **에스컬레이션**합니다. 이 체인은 `vox-cli`에 하드코딩된 짧은 목록이 아니라 **카탈로그 기반**입니다:

| 제공자 | 소스 |
| --- | --- |
| Google | 카탈로그의 `google/gemini-*` 모델, 역량순 정렬 |
| OpenRouter | 카탈로그의 무료 코드 생성 모델 |
| Ollama | 로컬 모델 (예: llama3.2) |

## 카탈로그 새로고침

OpenRouter 카탈로그 강제 새로고침(예: 새 모델이 추가된 후):

```bash
vox status --refresh-catalog   # Refresh before showing provider status
```

오케스트레이터 측 레지스트리는 다음을 사용하여 주기적인 갱신 병합도 수행합니다:

- `VOX_OPENROUTER_CATALOG_MIN_REFRESH_INTERVAL_SECS`
- `VOX_OPENROUTER_CATALOG_REFRESH_JITTER_MS`

과도한 fetch 반복을 방지하기 위해 Vox 설정 디렉터리에 갱신 마커를 사용하여

## 키 관리

키는 통합 `vox auth` 시스템을 통해 관리됩니다:

```bash
vox auth login --registry google YOUR_KEY      # Google AI Studio
vox auth login --registry openrouter YOUR_KEY  # OpenRouter

# Keys stored in ~/.vox/auth.json
# Also reads from env vars: GEMINI_API_KEY, OPENROUTER_API_KEY
```

## 비용 추적

유료 모델을 사용할 때 Vox는 **Codex**에서 비용을 추적합니다. 당일 현재 사용량과 예상 비용을 확인할 수 있습니다:

제외된 인트리 DeI 크레이트에 의존하던 할당량 집계는 기본 `vox` 바이너리에 **포함되지 않습니다**. 데몬 기반 할당량 API가 연결될 때까지 공급자 대시보드나 Codex 테이블을 직접 확인하세요.

통합이 존재하는 경우 비용 데이터는 Codex(Turso의 Arca 스키마)에 공급자별 사용량 행으로 여전히 영구 저장될 수 있습니다.

## 리포지토리 컨텍스트 제어 (롤아웃)

저장소 인식 채팅/인덱스/A2A 동작을 위해 `Vox.toml`의 `[dei]` 아래에 이 키들을 추가하세요.
(레거시: 하위 호환성을 위해 `[orchestrator]`도 지원됩니다.)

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

동등한 환경 변수 (`vox_orchestrator_*` 권장; `VOX_DEUS_*` 및 `VOX_ORCHESTRATOR_*`는 레거시):

- `vox_orchestrator_CONTEXT_WINDOW_SOFT_RATIO`
- `vox_orchestrator_CONTEXT_WINDOW_HARD_RATIO`
- `vox_orchestrator_REPO_INDEX_MAX_FILES`
- `vox_orchestrator_REPO_INDEX_MAX_FILE_BYTES`
- `vox_orchestrator_PROVIDER_TOOL_CALLS_ENABLED`
- `vox_orchestrator_PROVIDER_TOOL_CALLS_MAX_PER_TURN`
- `vox_orchestrator_PROVIDER_TOOL_CALLS_READ_ONLY_MODE`
- `vox_orchestrator_A2A_CONTEXT_PACKET_ENABLED`

롤아웃 검증을 위한 운영 MCP 도구:

- `vox_repo_index_status` / `vox_repo_index_refresh`
- `vox_context_sources`
- `vox_context_budget_snapshot` / `vox_compaction_history`

## 마이그레이션 및 환경 호환성

| 고려 사항 | 지침 |
| --- | --- |
| **에이전트 `model:`** | `.vox/agents/*.md`에서 선택 사항입니다. 카탈로그 ID(`openrouter/...`, `google/gemini-...`)를 사용하세요. MCP 작업 제출 시 매번 파일에서 추론을 새로 고치므로 편집 후 에이전트를 다시 생성할 필요가 없습니다. |
| **효율 / 무료 전용** | `vox_orchestrator_MODE_PROFILE=efficient` 또는 MCP `mode_profile: efficient`는 `free_only` 라우팅을 유지합니다. 사용량 추적기가 `free_only`로 실행될 때 OpenRouter 기본값은 free/auto로 유지됩니다. |
| **로컬 Ollama URL** | `vox_config::inference::local_ollama_populi_base_url()` — `VOX_POPULI_LOCAL_OLLAMA_URL` → `POPULI_URL` → `OLLAMA_URL` → `http://localhost:11434`. |
| **OpenRouter 키** | `vox_config::inference::openrouter_api_key()` (환경 변수 `OPENROUTER_API_KEY`). |
| **Hugging Face 토큰** | `vox_config::inference::huggingface_hub_token()` (`HF_TOKEN` / `HUGGING_FACE_HUB_TOKEN`). |
| **연구 단계 모델** | 기본값은 단계별로 `ModelRegistry::best_for_config`(`research::model_select::resolve_research_models`)에서 가져옵니다. 최후 수단의 문자열 폴백은 레지스트리가 후보를 반환하지 않는 경우에만 존재합니다. |


