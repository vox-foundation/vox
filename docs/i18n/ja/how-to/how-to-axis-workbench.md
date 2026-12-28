---
title: "Vox Axis デスクトップワークベンチと Loquela コントロールの使い方"
description: "33のVox Axis GUIサーフェスをナビゲートし、VRBS ROMAコードベース・メトロポリスとAQVAEDUCTUSカスケードを探索し、LoquelaのポスチャーノブとApple SiliconのoMLXルーティングを制御し、ライブのPass-1/Pass-2 CV修復とBLAKE3ツアープロベナンスを検査します。"
category: "How-To Guides"
status: "current"
sort_order: 12
topic: "desktop-app"
domain: "gui"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
code_anchors:
  - "crates/vox-gui/ui/src/components/surfaces/Loquela/Loquela.tsx"
  - "crates/vox-gui/ui/src/components/surfaces/DocReader/DocReader.tsx"
  - "crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx"
---

# Vox Axis デスクトップワークベンチと Loquela コントロールの使い方

<!-- kb:summary -->
Vox Axis Desktop Workbench（`vox-gui`、`vox-foundation/vox-axis` で公開）は、マルチエージェントチャット（`Loquela`）、`VRBS ROMA` アイソメトリックワークスペース都市、`AQVAEDUCTUS` 4ゲート水理検証カスケード、非モーダル多形式 Doc Studio（`DocReader`）、ローカルの純粋な Rust 製 `MENS` および Apple Silicon `oMLX` モデルルーティング、そしてカタログ生成された 33 のサーフェス（うち 7 つは VUV v2 経由で `.vox` から直接コンパイル）全体にわたるライブの Stage-1 視覚的自己修復を統合する、ネイティブ Tauri 2 オペレーターコンソール兼空間コードベースシミュレーターです。
<!-- /kb:summary -->

<div class="vox-media-frame">
  <img src="/assets/axis/axis_hero_tour.webp" alt="Animated WebP tour of Vox Axis: VRBS ROMA Codebase Simulator, Imperium Blast-Radius Inspector, Multi-Dock Chat, AQVAEDUCTUS Verification Cascade, Deep Research & Socrates NLI, Non-Modal Multi-Format Doc Studio, and Classical Roman Polychrome Themes" width="960" height="600" loading="lazy" decoding="async" />
  <div class="vox-media-caption">
<strong>Vox Axis フラッグシップワークベンチツアー（<a href="https://github.com/vox-foundation/vox-axis"><code>vox-foundation/vox-axis</code></a>）</strong>：<em>段階的に巡る 5 つのスポット：[1] <code>VRBS ROMA</code> &amp; <code>Imperium</code> による影響範囲検査、[2] マルチドック <code>Loquela</code> チャット + <code>AQVAEDUCTUS</code>、[3] <code>.vox</code> でコンパイルされた 7 つの VUV v2 デッキ、[4] 3 層 HippoRAG メモリに併設された非モーダル Doc Dock、[5] WCAG 準拠が強制された 4 つのテーマ。</em>
  </div>
</div>

## アーキテクチャとワークベンチのレイアウト

```vox-diagram
graph {
    direction: right
    node omnibar: "Omnibar (Cmd/Ctrl+K)\nFederated Search & Slash Router"
    node dock: "DockWorkspaceShell\nMulti-Panel Split Docking"
    node loquela: "Loquela Chat & Posture Bar\n(Alt+1..4 Clutch & Risk Knobs)"
    node reader: "DocReader & Scientia\n(Pinned Architecture + RRF Search)"
    node rail: "ChatExecutionRail\n(Turn Receipts & CAS Task Ledger)"
    omnibar -> dock
    dock -> loquela
    dock -> reader
    dock -> rail
}
```

<div class="vox-media-frame">
  <img src="/assets/axis/axis_dual_mode_architecture.webp" alt="Vox Axis Dual-Mode Architecture: Offline Local Tauri 2 IPC and Apple Silicon oMLX vs SHA-256 Key-Pinned Remote TLS Daemon" width="1376" height="660" loading="lazy" decoding="async" />
  <div class="vox-media-caption">
<strong>デュアルモードトランスポート (<code>transport.ts</code>)</strong>: <em>インプロセス Tauri 2 IPC 経由で <code>VoxDb v100</code> SQLite、OS キーリングの <code>Clavis</code> シークレット、ループバックの Apple Silicon <code>oMLX (:8000/v1)</code> / Rust Candle QLoRA を使用してローカルモードでオフライン実行するか、TOFU SPKI SHA-256 ピン留め TLS 経由でリモートモードに接続します。</em>
  </div>
</div>

## 1. ワークベンチの起動

ワークスペースルートから Cargo 経由でデスクトップシェルを実行します:

```bash
cargo run -p vox-cli --features gui -- gui
```

**`Cmd+K`** (macOS) または **`Ctrl+K`** (Windows/Linux) を押すと、Universal Capability Palette（`1,444` 件のカタログ操作、`424` 個のランタイム MCP
1. **運用 (12ビュー):** `dashboard`, `chat`, `tasks`, `sub-agents`, `flow`, `mesh`, `runs`, `needs-you`, `approvals` (`.vox`), `policies` (`.vox`), `mercatus`, `gsd` (`.vox`)
2. **開発 (8ビュー):** `console` (`0.0061 ms` p50 5シェル `OSC 633` PTY + `!nu` JSONパイプライン)、`catalog` (`.vox`)、`skills` (`.vox`)、`harness` (`AQVAEDUCTUS`)、`harness-health` (`.vox`)、`repository`、`browser`、`coderabbit`
3. **ナレッジ & Socrates Gate（6ビュー）:** `vox-search`, `memory`, `activity`, `research`, `scientia`, `publications`
4. **コンピュート / MENS（4つのビュー）:** `mens`、`models`（`.vox`）、`populi`、`oratio`
5. **システムと `VRBS ROMA`（3ビュー）:** `settings`、`explorer`、`gamify`（`VRBS ROMA` シミュレーター）

全33ビューの画面ごとの完全なビジュアルカタログについては、[**`vox-foundation/vox-axis` README**](https://github.com/vox-foundation/vox-axis)を参照してください。

## 2. `VRBS ROMA` と `AQVAEDUCTUS` 検証カスケードを探る

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/urbs-civilization-light-1280.webp" alt="VRBS ROMA 3D/2.5D Codebase Simulator" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">ゲーム化 · VRBS ROMA</span>
<h3 class="vox-showcase-title">生きた多彩色ローマ大都市 &amp; Forma Urbisレーダー</h3>
      <p class="vox-showcase-desc">
<code>134</code> 個の Rust クレートおよび多言語の TypeScript、Python、Go モジュール全体にわたって Kahn トポロジカルレイヤー（<code>L0</code>–<code>L5</code>）と Tarjan SCC を算出し、変更頻度の高い地区をトラバーチン切石積みとテラコッタのレリーフで隆起させます。
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/urbs-imperium-inspector-light-1280.webp" alt="Imperium Prefecture Blast-Radius DAG Inspector" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">ImperiumInspector.tsx</span>
<h3 class="vox-showcase-title">Imperium 影響範囲 DAG インスペクター</h3>
      <p class="vox-showcase-desc">
任意のモニュメントを選択すると、上流プロバイダ、下流の影響範囲、ファイルごとの <code>+LoC / -LoC</code> 差分スラブの確認、および1クリックでの <code>CHECK</code>、<code>TEST</code>、<code>TEST IMPACTED</code> のディスパッチが行えます。
      </p>
    </div>
  </div>
</div>

## 3. リアルタイム Loquela 姿勢コントロールとキーバインド

**Loquela** コントロールバー（`crates/vox-gui/ui/src/components/surfaces/Loquela/Loquela.tsx`）は、エージェントハーネスが各ターンでモデルのルーティング、プロンプトプレフィックスのキャッシュ、コンテキストの圧縮、およびUIの変更の検証をどのように行うかを制御します：

| ショートカット | 操作 | エージェントターンへの影響 |
|---|---|---|
| `Alt+1` .. `Alt+4` | **コグニティブクラッチ** | `Free`（ローカル `MENS`/`oMLX`）、`Efficient`、`Balanced`、`Genius` のマルチターン修復カスケードを切り替えます。 |
| `Alt+R` | **リスク姿勢** | ツール承認境界を `Conservative`、`Balanced`、`Autonomous` の順に循環切り替えします（すべてのモードで `BLAKE3/HMAC` レシートが記録されます）。 |
| `Alt+C` | **コンパクション & KV キャッシュ** | 3 ブレークポイントのエフェメラル KV プロンプトキャッシングと併せて、`cl100k_base` BPE トークン予算（ゴールアンカーを 20% 保持した `2,400` / `4,000` / `8,000` トークン）を調整します。 |
| `Alt+/` | **キーバインド HUD オーバーレイ** | ライブのショートカットリファレンスオーバーレイ（`loquela-keybind-hud-panel`）の表示を切り替えます。 |
| **Loquela → CV フライホイール** | `cv_mode` & `cv_max_passes` (`0..=5`) | 書き込み後の自動視覚検証（`off \| auto \| dom \| vlm \| deep_audit`）を制御します。`free` では有料のビジョントークンを消費せず、上位のクラッチではビューポート、デュアルテーマ、および `TaskCategory::Visus` ルートへと段階的に引き上げます。 |

## 4. 古典ローマの多彩色と強制適用される4つのWCAGテーマプロファイル

**`Settings → Theme Contract`**（`settings`）を開いて、4つの Style-Dictionary テーマプロファイル（`vox-code-audit` 検出器 `vox/ui/theme-contract-drift` で監視され、セルフホストの `Cinzel`、`EB Garamond`、`Inter`、`JetBrains Mono` フォントトークンを使用）をライブで切り替えられます：

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/theme-light-1280.webp" alt="Imperial Carrara White and Gold Default Theme" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">ライト · アーケイン &amp; グレイシャー</span>
<h3 class="vox-showcase-title">Imperial Carrara Light &amp; Glacier プロファイル</h3>
      <p class="vox-showcase-desc">
温かみのあるカララ大理石ベース（<code>#FAF6EE</code> キャンバス、<code>#1C140C</code> 刻印インク、<code>#7D5F20</code> AA アンティーク真鍮テキスト、<code>#1B6B3A</code> マラカイトのステータスシール）で、<code>&gt;= 4.5:1</code> の WCAG AA コントラストを満たします。
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/theme-dark-1280.webp" alt="Obsidian Basalt and Slate Dark Theme" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge">ダーク · スレート &amp; ハイコントラスト</span>
<h3 class="vox-showcase-title">Obsidian Basalt Dark &amp; WCAG AAA プロファイル</h3>
      <p class="vox-showcase-desc">

      </p>
    </div>
  </div>
</div>

## 5. プロジェクトツールをワークベンチに公開する

`.vox` で宣言されたすべての `tool` は、チェック済みの言語内関数と、ワークベンチのケイパビリティカタログで検出可能な `BLAKE3/HMAC` レシート付きの MCP ツールの両方にコンパイルされます：

```vox
table DeploymentTarget {
    env_name: str
    healthy:  bool
}

query healthy_targets() to int {
    return len(db.DeploymentTarget.all())
}

tool "Check deployment target health from the Axis Workbench" check_target(env_name: str) to Result[str] {
    return Ok("Target verified: " + env_name + " (" + str(healthy_targets()) + " active)")
}
```

## 6. フェデレーテッド HippoRAG ナレッジベース、ノンモーダル Doc Studio、およびディープリサーチ

Vox Axis は、3シャード構成の HippoRAG 検索、パッシブディスカバリー自動同期、およびモーダルフォーカストラップのないマルチフォーマットのドキュメント編集を組み合わせています：

- **非モーダル・マルチフォーマット・ドキュメントドック（`DocViewerDrawer` + `DocReader`）:** 右側に `aria-modal="false"` で開くため、隣接するキャンバスを引き続き操作できます。Markdown、MDX、AsciiDoc、JSON/JSONL、YAML/TOML、CSV/TSV、および行番号付きソースコード（`.vox`、`.rs`、`.ts`、`.tsx`、`.sql`）で **`Read | Split | Edit`** モードと **`Split | Wide | Full`** 幅を切り替えられ、AST 自己修復 OpenWiki フェンス向けの Tier-2 `kb_heal_proposals` レビューにも対応しています。
- **3層フェデレーテッドメモリ (`MemoryView`):** 4つのフェイルクローズド信頼ティア (`Untrusted < Advisory < Trusted < SystemVerified`) にわたり、Tantivy 0.22 BM25、密ベクトル、7言語の `vox graph` エッジ、および **HippoRAG Personalized PageRank + Leiden コミュニティ** を融合して、**`Repo-Local`**、**`Global Library` (`~/.vox/library/`)**、**`Vox Baseline`** の各シャードをクエリします。
- **ディープリサーチと7段階の `Scientia`（`ResearchView`、`PublicationsView`）:** `OpenAlex`/`arXiv`/`SearXNG` へのクエリ前にローカルKBシャードを事前チェックし、3層Socrates NLI + Anti-Ouroborosテイント追跡による主張のスコアリングと **`+1 Wave`** ステアリングをサポートするとともに、`arXiv.org` `.tar.gz` バンドル向けにデュアルレビュアーの `ApprovalToken` を `SHA3-256` コンテンツダイジェストへバインドします。

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/doc-reader-light-1280.webp" alt="Non-modal DocViewerDrawer docked on the right beside MemoryView with Read Split Edit modes" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">Doc Dock · 分割 / ワイド / フル</span>
<h3 class="vox-showcase-title">非モーダル・マルチフォーマット・ドキュメントスタジオ</h3>
      <p class="vox-showcase-desc">
<code>Memory</code> または <code>Research</code> をライブ表示したまま、Markdown、MDX、AsciiDoc、JSON、YAML、TOML、CSV、およびコードを <code>Split | Wide | Full</code> の幅で編集できます。
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/memory-light-1280.webp" alt="MemoryView showing 3-layer Federated KB controls, Top-K Depth rotary dial, and provenance tags" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">メモリ · HippoRAG KB</span>
<h3 class="vox-showcase-title">3層検索 &amp; アプリ内<code>Open</code></h3>
      <p class="vox-showcase-desc">
4つのフェイルクローズド信頼ティアにわたってリポジトリローカル、グローバルライブラリ、ベースラインカノンをフィルタリングし、1クリックの<code>Open</code>でDoc Dockへ引き継ぎます。
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/research-light-1280.webp" alt="ResearchView with above-the-fold Synthesis Report, Domain Mode selector, and Edit in Doc Dock button" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">研究 · マルチウェーブ・ステア</span>
<h3 class="vox-showcase-title">ディープリサーチ &amp; ソクラテス隔離</h3>
      <p class="vox-showcase-desc">
統計的アーキタイプ + ライブ KB プリフライトを実行し、<code>General | CodeGen | Scholarly | Shopping</code> モードを切り替え、<code>+1 Wave</code> の精緻化を制御します。
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/discovery-light-1280.webp" alt="Discovery chronicle view with passive Live auto-sync and direct jumps to Research, Memory, and Publications" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge">アクティビティ · ディスカバリー・フライホイール</span>
<h3 class="vox-showcase-title">パッシブクロニクル &amp; サーフェスジャンプ</h3>
      <p class="vox-showcase-desc">
パッシブな <code>Live auto-sync</code> により統合候補、主張、公開イベントを追跡し、1クリックでサーフェス間を移動できます。
      </p>
    </div>
  </div>
</div>

ステップバイステップのチュートリアルと検証ガイド：
- **[ディープリサーチ、ナレッジプリフライト、Scientia 公開](../tutorials/tut-deep-research-and-scientia.mdx)**
- **[ナレッジベースの管理、自己修復型 OpenWiki、Doc Studio](../tutorials/tut-knowledgebase-and-openwiki.mdx)**
- **[マルチアカウント Clavis とテレメトリのライブ検証](axis-accounts-and-telemetry-live-verification.md)**

## 7. ライブ `#view=harness-health` の Pass-1 → Pass-2 Stage-1 CV 修復

チャットターンが UI ファイル（`.vox`、`.tsx`、`.svelte`、`.jsx`）を変更するたびに、`agent_loop.rs` は **Loquela** で設定された3段階の CV Flywheel を実行します（[`chat-auto-cv-flywheel-routing-ssot-2026.md`](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)）：

1. **ステージ0 (VUV v2 コンパイルゲート):** `.vox` ビューに対して警告ゼロの `vox check` と35項目のWebIR検証をLLMトークン `0` で実行します。
2. **ステージ 1（`$0` ライブ GUI DOM / Axe / RGBA 修復ダイジェスト）：** ヘッドレス Chromium でライブの `crates/vox-gui/ui` ルートをレンダリングし、レイアウト、WCAG コントラスト、オーバーフロー、重なり、および余白の無駄を評価します（`audits.ts` + `computeRgbaFrameCvMetrics`）。`#view=harness-health`（`HarnessHealthView.vox`）では、パス 1 が折り返されたツールバー（`4` 件のクリップされたコントロール）、`1` 件の WCAG AA コントラスト違反、および `whitespaceWasteRatio = 0.354`（`> 0.300`）を検出し、ビジョンコスト `$0` で **`221` トークン（`<= 250` の予算内）の JSON `cv_digest`**（`cv_digest.rs`）を出力します。これにより、パス 2 はルーブリックスコア `0.936`（余白の無駄 `0.000`、クリップされたコントロール `0` 件、AA 違反 `0` 件）に収束します。
3. **Stage 2（`BLAKE3` キャッシュ済み `Visus` VLM & `<ChatCvFlywheelReceipt>`）:** `cv_mode` で VLM 検査が有効になっている場合、`BLAKE3` キャッシュ済みの `TaskCategory::Visus`（`oMLX` ローカル VLM またはクラウドエスカレーション）経由でルーティングされ、潰れのない `clip-path: inset(...)` による Before/After ワイプルーペ（`+1 CV Pass`、`Promote Baseline`）を備えたインラインの **`<ChatCvFlywheelReceipt>`** をマウントします。

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/cv-flywheel-before-light-1280.webp" alt="Live #view=harness-health Pass 1 Before Stage-1 CV Repair: 4 clipped controls, 1 AA contrast violation, and 0.354 whitespace waste" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge">パス 1 · ライブ #view=harness-health の不具合</span>
<h3 class="vox-showcase-title">検出されたツールバーの折り返し・見切れ・コントラスト漏れ</h3>
      <p class="vox-showcase-desc">
ビジョンコスト <code>$0</code>、<code>221</code> トークンの Stage-1 JSON ダイジェストで、見切れたコントロール <code>4</code> 件、WCAG AA コントラスト違反 <code>1</code> 件、および <code>whitespaceWasteRatio=0.354</code>（ルーブリックスコア <code>0.832</code>）を検出するライブ Vox Axis キャプチャ。
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/cv-flywheel-after-light-1280.webp" alt="Live #view=harness-health Pass 2 After Stage-1 CV Repair: converged 0.936 rubric score with 0 clipped controls and 0 AA violations" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">パス 2 · 収束済みライブ GUI (違反 0 件)</span>
<h3 class="vox-showcase-title">収束済み <code>HarnessHealthView.vox</code> フレーム</h3>
      <p class="vox-showcase-desc">
同一シェル内でのピクセル位置合わせ済みライブ修復（ルーブリックスコア <code>0.936</code>、余白の無駄 <code>0.000</code>、クリップ <code>0</code> 件、AA 違反 <code>0</code> 件）。<a href="/#in-chat-visual-self-repair">フロントページのワイプルーペ</a>でライト &amp; ダークフレームをスクラブできます。
      </p>
    </div>
  </div>
</div>

## 8. ピュア Rust 製 `MENS` Studio、13 スポークファイアウォール、および Apple Silicon `oMLX` サービング

**`mens`** (`MensTrainingView`) および **`models`** (`ModelsView.vox`) サーフェスは、Python のトレーニングラッパーなしでローカルアダプターのトレーニングと低レイテンシのループバック推論を監督します ([`how-to-train-mens-macos-metal.md`](how-to-train-mens-macos-metal.md)):

- **13スポーク学習ファイアウォール（`spoke-scope-policy.v1.yaml`）:** `vox ci spoke-policy-guard` は、`spoke:vox-lang`、`harness`、`spoke:vox-arch`、および `oratio`（さらに実験的な `ui-interop`）での QLoRA 学習を許可し、8つの決定論的エミッター（`css`、`tailwind`、`sql`、`openapi`、`dockerfile`、`tauri-json`、`mermaid`、`visus-vlm`）をブロックします。これは、**64順列 Tabulation MinHash** による AST 重複排除、**`W-BFD`** パックシーケンス、および **16スイート `HeldoutFirewall`** による汚染除去（リーク `0` 件）によって支えられています。
- **Apple Silicon `oMLX` Export & Prefix-KV Speedup:** `export_candle_qlora_to_mlx` transposes Candle QLoRA factors (`Qwen3.5/3.8 0.8B–27B`) into byte-deterministic `mlx-lm` / `oMLX` `adapters.safetensors`, paired with `preflight_omlx_metal_residency` unified-memory mutual exclusion. Loopback `oMLX (:8000/v1)` reuses hybrid Gated-DeltaNet + full-attention prefix KV caches for a **`1.56×` p50 latency speedup (`-35.89%`)** with `100%` greedy parity (`12/12`), while `vox mens serve` enforces a passing `3×32` `collateral_damage_report.json` (`<= 5%` reasoning drop).

```bash
vox ci spoke-policy-guard
vox mens status
vox model list
```

## 9. `.vox` VUV v2 セルフホスティング & `BLAKE3` ライブGUIオートツアーパイプライン

Vox Axis は、`crates/vox-gui/vox_src/` 内の 7 つのワークベンチデッキ（`ApprovalsView.vox`、`CommandCatalogForm.vox`、`GsdStudioView.vox`、`HarnessHealthView.vox`、`ModelsView.vox`、`PoliciesView.vox`、`SkillsPluginsView.vox`）で VUV v2 を直接ドッグフーディングしており、[`voxlang-dynamic-gui-autotour-cv-pipeline-2026.md`](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md) を通じて `voxlang.org` を視覚的に同期させています：

```bash
VOX_SECRETS_BACKEND=env_only cargo run -p vox-cli -- ci gui-vuv-sync --check
```

1. **`vox ci gui-vuv-sync --check`** は、警告ゼロの型チェック、35項目の WebIR 検証、`crates/vox-gui/ui/src/generated/vuv/*VuvDeck.tsx` とのバイト単位の一致、およびライブ JSX ホスト配線を検証します。
2. **`BLAKE3` ツアー＆CV マニフェスト（`tour-manifest.v1.json` および `cv-before-after.v1.json`）:** `frontpage-tour-capture.spec.ts` はすべてのツアースライドと `#view=harness-health` の Pass-1/Pass-2 ペアを `2880×1800` 物理ピクセルでレンダリングし（`VOX_TOUR_DSF=2`、`--disable-partial-raster` およびキャンバスの `Image.decode()` 待機を使用）、`1280w` および `2560w` のライト＆ダーク `.webp` アセットと `axis_hero_tour.webp`（`<= 480 KiB`）を Sharp エンコードして、`.github/workflows/docs-deploy.yml` でチェックされるアセットごとの `BLAKE3` ダイジェストを付与します。
