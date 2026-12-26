---
title: "モデルルーティングとプロバイダーカスケード"
description: "CLI、MCP、vox-orchestrator-d にわたって、Vox の動的 OpenRouter カタログ、BYOK クォータ、およびモデル非依存のプロバイダーカスケードを設定します。"
category: "How-To Guides"
training_eligible: true

schema_type: "HowTo"
---

<!-- markdownlint-disable MD025 -->

# モデルルーティングとプロバイダーカスケード

Voxは、主要なクラウドモデルソースとして **動的OpenRouterカタログ** を使用し、出荷されるサーフェスにおいてツリー内ヘルパー（例：`--features codex` 下の `vox doctor`）を通じて **プロバイダーポリシー** を強制するとともに、完全なマルチエージェントルーティングには **MCP / `vox-orchestrator-d`** を使用します。**`vox-orchestrator`** クレートはルーティングのSSOTであり、MCPで使用されるライブラリと **`vox-orchestrator-d`** デーモンバイナリの両方を提供します（[`crates/vox-orchestrator/Cargo.toml`](../../../crates/vox-orchestrator/Cargo.toml) を参照）。

使用統計と BYOK 形式の制限は、接続されている箇所では **Codex**（`vox-package` / `vox-db` 経由の Turso）に永続化されます。従来のドキュメントでは、同じストレージプレーンを `vox-arca` と表記している場合があります。

完全なランタイムアーキテクチャおよび運用ロールアウトの詳細については、以下も参照してください：

- `crates/vox-cli/src/dei_daemon.rs` — オーケストレーターデーモンで使用される安定した RPC **メソッド ID** の SSOT（ファイル名は歴史的な `dei_` プレフィックスを保持。デーモンバイナリは `vox-orchestrator-d`）
- `crates/vox-actor-runtime/src/model_resolution.rs` — 出荷版ランタイムにおける OpenAI 互換チャットルート解決
- `crates/vox-orchestrator/src/runtime.rs` — ライブライブラリ内のエージェントフリート、ディスパッチ、およびルーティングメタデータ

## 動的カタログ

CLI / MCP パスのカタログ更新と正規化は、**`vox-orchestrator-d` デーモン + MCP スタック**および `vox-actor-runtime` / `vox_config` の推論ヘルパーが担っています。概念的には、パイプラインは次のとおりです:

1. `https://openrouter.ai/api/v1/models` からモデルを**取得**（パブリックフェッチ。APIキーは任意ですが、プロバイダーポリシーの一貫した動作のため推奨されます）
2. コンシューマー側で各エントリを機能メタデータ（ビジョン、コスト、強み）に**正規化**します
3. **キャッシュ**（`~/.vox/cache/` 配下、該当する場合）
4. キャッシュ、次に静的許可リスト（実装されている場合）に**フォールバックします**

```text
API (if key) → Cache (if fresh) → Static fallback
```

## プロバイダーカスケード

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

## モデル選択の仕組み

### `vox chat` (CLI)

最小構成の **`vox`** バイナリには、従来の対話型 `vox chat` サブツリーは同梱されていません。チャット形式のフローには **Mens / MCP / `vox-orchestrator-d`** を使用するか、明示的な feature の背後に新しいチャットモジュールを意図的に組み込んでください。チャットスタックが有効な場合、カスケードは概念的に次のようになります：

1. カタログ / モデル一覧を更新または読み込む（デーモンまたはランタイム）
2. Google AI Studio キーを確認 → 設定されている場合は Gemini 系のルートを優先
3. OpenRouter キーを確認する → アクティブな実装で **`--free` / 効率的** と有料ルーティングを尊重する
4. Ollama を確認 → ローカル推論にフォールバック（`vox_config::inference::local_ollama_populi_base_url`）
5. キーがない場合 → ユーザーを無料枠のセットアップへ案内する

### Mens / Ollama ベース URL

ローカル推論では単一の解決順序を使用します: **`VOX_POPULI_LOCAL_OLLAMA_URL` → `POPULI_URL` → `OLLAMA_URL` →** デフォルト `http://localhost:11434`。これは **`vox_config::inference::local_ollama_populi_base_url()`**（`crates/vox-config/src/inference.rs` 内の SSOT）として公開されています。Mens クライアント（`vox_actor_runtime::mens::MensConfig::from_env`）も同じ優先順位を使用します。

### Hugging Face Inference Providers (ルーター)

HF **Inference Providers** ルーターに対する OpenAI 互換チャットでは、次を使用します:

- **URL:** `https://router.huggingface.co/v1/chat/completions`（定数 `vox_actor_runtime::inference_env::HF_ROUTER_CHAT_COMPLETIONS_URL`）
- **トークン:** `HF_TOKEN` または `HUGGING_FACE_HUB_TOKEN`（**`vox_config::inference::huggingface_hub_token()`** 経由）
- **記述子:** `vox_actor_runtime::inference_env::resolve_huggingface_router("org/model")` は、モデル ID、URL、およびオプションの Bearer トークンを返します。
- **専用エンドポイント:** 固定された Inference Endpoints 向けの `vox_actor_runtime::inference_env::resolve_huggingface_dedicated("https://….hf.space/v1/chat/completions", "model-id")`（同じトークン環境変数）。
- **環境変数ショートカット（ポリシーリゾルバー）:** `HF_DEDICATED_CHAT_URL` + `HF_DEDICATED_CHAT_MODEL`（`vox_config::inference::hf_dedicated_chat_completions_url` / `hf_dedicated_chat_model` を参照）は [`vox_actor_runtime::model_resolution::RouteResolutionInput::default`] によって読み込まれ、HF トークンが存在する場合は共有ルーターよりも優先されます。

手動によるモデルのピン留めとタスクのオーバーライドは、引き続き自動ルーティングよりも優先されます（下記の優先順位を参照してください）。

### Hugging Face Hub カタログ (text-generation)

`vox_actor_runtime::inference_env::fetch_hf_hub_text_generation_models(limit)` は、Hub の **`/api/models`** 一覧（`pipeline_tag=text-generation`、ダウンロード数順）を呼び出し、`parse_hf_hub_models_array` で行を正規化します。ビジネスロジックにモデル ID をハードコードせずに最新の許可リストを必要とするアダプターやツールで使用してください。

### ランタイム SSOT リゾルバ (OpenAI 互換チャット)

`vox_actor_runtime::model_resolution::resolve_chat_provider_route` は固定の優先順位を適用します: **手動** → **Mens (GPU 優先)** → **HF 専用** (トークン + 専用環境変数) → **HF ルーター** (トークン + `HF_CHAT_MODEL`) → **OpenRouter** (キー) → **任意の Mens** → **OpenRouter ブートストラップ** (`OPENROUTER_AUTO`)。`vox_actor_runtime::llm::llm_chat` の前に、`chat_route_to_llm_config` で結果をマッピングしてください。

### 統一された 4 レーンのバックエンドセマンティクス（オーケストレーター / MCP / ランタイムチャット）

レジストリに基づく作業（`vox-orchestrator` `ModelSpec` + `route_backend_for_model`）と HTTP チャットルーティングは、テレメトリおよびダッシュボード向けに正規化された**4つ**のバックエンドレーンを共有します：

| レーン | オーケストレーター (`ModelRouteBackend`) | ランタイムチャット (`ChatRouteBackend`) | テレメトリ `(family, choice)` |
| --- | --- | --- | --- |
| Google 直接 | `GeminiDirect` | 手動の `base_url` に `generativelanguage.googleapis.com` が含まれる場合は `GeminiDirect`。MCP ではレジストリの `ProviderType::GoogleDirect` がここにマッピングされます | `("google", "direct")` |
| OpenRouter | `OpenRouter` | `ChatProviderRouteKind::OpenRouter` およびベースなしの手動モデル ID（OpenRouter ID）向けの `OpenRouter` | `("openrouter", "openrouter")` |
| ローカル Ollama / Mens | `Ollama` | `PopuliLocal` 用の `Ollama` | `("mens", "populi_local")` |
| Cascade / その他 | `CascadeFallback`（および `route_backend_for_model` ルールに従う Groq/Mistral/…） | HF ルーター/専用、BYOK OpenAI 互換の手動 URL（Google 以外）、およびその他の非ネイティブ HTTP レーン向けの `CascadeFallback` | `("custom", "cascade")` |

**テレメトリ文字列の SSOT:** `vox_actor_runtime::model_resolution::backend_telemetry_labels`。MCP の `mcp_provider_telemetry_labels` はこれに委譲するため、ラベルが乖離することはありません。

**残存する乖離（設計上の仕様）:**

- **優先順位 vs レーン:** HFトークンが存在する場合、ランタイムのチャット解決は引き続きHF dedicated/routerを優先します（上記の優先順位を参照）。これらのルートはバックエンドファミリーの分類上、個別のHF列挙型バリアントではなく**cascade**としてラベル付けされます。
- **Generative Language URL がない Gemini:** OpenRouter 経由でのみ提供される固定された Gemini モデル（OpenRouter 形式の URL/モデル ID）は、チャットスタックが Google の直接エンドポイント URL を使用するまで、**google/direct** ではなく **openrouter** とラベル付けされます。
- **オーケストレーターの `route_backend_for_model` の細かな違い:** OpenRouter 以外のサードパーティ製 `ProviderType` は、モデル ID のヒューリスティック（例: `org/model` → OpenRouter レーン）に基づいて `OpenRouter` または `CascadeFallback` にマッピングされます。一方、ランタイムチャットには、その呼び出し用の具体的な `ChatProviderRouteKind` が構築されるまで同等の仕組みがありません。

ヘルパー: `route_backend_for_chat_route`、`route_telemetry_labels`（バックエンドから導出）。ルーターからの構造化ログは引き続き異なる `tracing` ターゲットを使用する場合があります。実行するバイナリに応じて `RUST_LOG` をフィルタリングしてください。

### Mens 機能プローブ (GPU / ヘルス)

`vox_actor_runtime::inference_env::probe_populi_capabilities(base_url)`（および `PopuliClient::probe_capabilities`）は、Ollama 互換の **`/api/tags`** と **`/api/version`** を呼び出します。`gpu_capable` は、バージョン JSON（文字列一致）が CUDA、ROCm、または Metal を示唆する場合のみ `Some(true)` となり、それ以外で不明な場合は `None` となります。

### マルチエージェントレジストリ（オーケストレーターデーモン）

**マルチエージェントモデルレジストリ** の完全な動作（タスクカテゴリ、複雑度バンド、エコノミー対パフォーマンス、リサーチ段階の選定）は、**`vox-orchestrator-d`** / MCP プレーンにあります。インツリーの **`vox-orchestrator`** クレートは、MCP および `vox live` デモバス向けのアフィニティ、ルーティングメタデータ、レジストリルックアップ、セッションレイアウトを担います。

### タスク推論（優先順位）

オーケストレーターに接続されたタスクでは、MCP の `vox_submit_task` / `vox_set_model_override` に記載されているセマンティクスに合わせて、優先順位を **タスクオーバーライド → エージェント別設定 → モードプロファイル / 環境変数 / `Vox.toml` → MCP モデルオーバーライド** として扱います。

### MCP チャット / インライン / ゴーストのオーバーライド

ツール `vox_set_active_model` と `vox_get_active_model` は、`vox_chat_message`、`vox_inline_edit`、`vox_ghost_text` で使用されるモデルを **レジストリ** ID に固定します（`vox_list_models` に存在する必要があります）。オーバーライドを解除して `best_for_config` の自動解決（オーバーライドが設定されていない場合のチャットと同じパス）に戻すには、`vox_set_active_model` に **空** の `model_id` を渡してください。

### ルートテレメトリ

ルートテレメトリの構造化ログは **デーモン / MCP** 実装から出力されます。実行するバイナリ（`vox-orchestrator-mcp`、`vox-orchestrator-d` など）向けにドキュメント化されている `RUST_LOG` フィルターを使用してください。

```text
# Pseudocode shape (concrete types live in the orchestrator daemon and MCP)
registry.resolve_for_task(task_category, complexity, cost_preference, inference_config)
```

## エスカレーションチェーン

モデルが失敗した場合（レート制限、エラー）、チャット形式のサーフェスはオーケストレーターのルーティング層にあるカタログ駆動のフォールバックリストを使用して**エスカレート**します。このチェーンは `vox-cli` にハードコードされた短いリストではなく、**カタログ駆動**です：

| プロバイダー | ソース |
| --- | --- |
| Google | カタログ内の `google/gemini-*` モデル（能力順） |
| OpenRouter | カタログの無料コード生成モデル |
| Ollama | ローカルモデル（例: llama3.2） |

## カタログの更新

OpenRouterカタログを強制更新します（例: 新しいモデルが追加された後）:

```bash
vox status --refresh-catalog   # Refresh before showing provider status
```

オーケストレーター側のレジストリは、以下を使用して定期的なリフレッシュマージも実行します:

- `VOX_OPENROUTER_CATALOG_MIN_REFRESH_INTERVAL_SECS`
- `VOX_OPENROUTER_CATALOG_REFRESH_JITTER_MS`

過度なフェッチの繰り返しを避けるため、Vox の設定ディレクトリにリフレッシュマーカーを配置します。

## 鍵管理

キーは統合された `vox auth` システムで管理されます：

```bash
vox auth login --registry google YOUR_KEY      # Google AI Studio
vox auth login --registry openrouter YOUR_KEY  # OpenRouter

# Keys stored in ~/.vox/auth.json
# Also reads from env vars: GEMINI_API_KEY, OPENROUTER_API_KEY
```

## コスト追跡

有料モデルを使用する場合、Vox は **Codex** でコストを追跡します。現在の使用量と当日の推定コストを確認できます:

除外されたインツリーの DeI クレートに依存していたクォータ集計は、デフォルトの `vox` バイナリには**同梱されていません**。デーモンをバックエンドとするクォータ API が接続されるまでは、プロバイダーのダッシュボードまたは Codex テーブルを直接確認してください。

統合が存在する場合、コストデータは引き続き Codex（Turso 上の Arca スキーマ）にプロバイダー固有の使用量行として永続化される場合があります。

## リポジトリコンテキスト制御（ロールアウト）

リポジトリを認識するチャット/インデックス/A2A 動作のために、`Vox.toml` の `[dei]` 配下にこれらのキーを追加してください。
（レガシー: 後方互換性のため、`[orchestrator]` もサポートされています。）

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

同等の環境変数（`vox_orchestrator_*` を推奨。`VOX_DEUS_*` および `VOX_ORCHESTRATOR_*` はレガシー）:

- `vox_orchestrator_CONTEXT_WINDOW_SOFT_RATIO`
- `vox_orchestrator_CONTEXT_WINDOW_HARD_RATIO`
- `vox_orchestrator_REPO_INDEX_MAX_FILES`
- `vox_orchestrator_REPO_INDEX_MAX_FILE_BYTES`
- `vox_orchestrator_PROVIDER_TOOL_CALLS_ENABLED`
- `vox_orchestrator_PROVIDER_TOOL_CALLS_MAX_PER_TURN`
- `vox_orchestrator_PROVIDER_TOOL_CALLS_READ_ONLY_MODE`
- `vox_orchestrator_A2A_CONTEXT_PACKET_ENABLED`

ロールアウト検証用の運用 MCP ツール：

- `vox_repo_index_status` / `vox_repo_index_refresh`
- `vox_context_sources`
- `vox_context_budget_snapshot` / `vox_compaction_history`

## 移行と環境互換性

| 考慮事項 | ガイダンス |
| --- | --- |
| **エージェント `model:`** | `.vox/agents/*.md` では省略可能です。カタログ ID（`openrouter/...`、`google/gemini-...`）を使用してください。MCP タスク送信のたびにファイルから推論設定を更新するため、編集後にエージェントを再スポーンする必要はありません。 |
| **効率重視 / 無料のみ** | `vox_orchestrator_MODE_PROFILE=efficient` または MCP の `mode_profile: efficient` は `free_only` ルーティングを維持します。使用量トラッカーが `free_only` で実行されている場合、OpenRouter のデフォルトは free/auto のままになります。 |
| **ローカル Ollama URL** | `vox_config::inference::local_ollama_populi_base_url()` — `VOX_POPULI_LOCAL_OLLAMA_URL` → `POPULI_URL` → `OLLAMA_URL` → `http://localhost:11434`。 |
| **OpenRouter キー** | `vox_config::inference::openrouter_api_key()`（環境変数 `OPENROUTER_API_KEY`）。 |
| **Hugging Face トークン** | `vox_config::inference::huggingface_hub_token()` (`HF_TOKEN` / `HUGGING_FACE_HUB_TOKEN`)。 |
| **調査ステージのモデル** | デフォルトはステージごとに `ModelRegistry::best_for_config` から取得されます（`research::model_select::resolve_research_models`）。最終手段の文字列フォールバックは、レジストリが候補を返さない場合にのみ存在します。 |


