---
title: "Vox Axis 데스크톱 워크벤치 및 Loquela 컨트롤 사용하기"
description: "33개의 Vox Axis GUI 서피스를 탐색하고, VRBS ROMA 코드베이스 메트로폴리스와 AQVAEDUCTUS 캐스케이드를 살펴보며, Loquela 포스처 노브와 Apple Silicon oMLX 라우팅을 제어하고, 실시간 Pass-1/Pass-2 CV 복구와 BLAKE3 투어 출처를 검사하세요."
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

# Vox Axis 데스크톱 워크벤치 및 Loquela 컨트롤 사용하기

<!-- kb:summary -->
Vox Axis 데스크톱 워크벤치(`vox-gui`, `vox-foundation/vox-axis`에 게시됨)는 멀티 에이전트 채팅(`Loquela`), `VRBS ROMA` 아이소메트릭 워크스페이스 메트로폴리스, `AQVAEDUCTUS` 4게이트 수력 검증 캐스케이드, 비모달 다중 형식 Doc Studio(`DocReader`), 로컬 순수 Rust `MENS` 및 Apple Silicon `oMLX` 모델 라우팅, 그리고 카탈로그로 생성된 33개 표면(그중 7개는 VUV v2를 통해 `.vox`에서 직접 컴파일됨) 전반의 실시간 Stage-1 시각적 자가 복구를 통합하는 네이티브 Tauri 2 운영자 콘솔이자 공간형 코드베이스 시뮬레이터입니다.
<!-- /kb:summary -->

<div class="vox-media-frame">
  <img src="/assets/axis/axis_hero_tour.webp" alt="Animated WebP tour of Vox Axis: VRBS ROMA Codebase Simulator, Imperium Blast-Radius Inspector, Multi-Dock Chat, AQVAEDUCTUS Verification Cascade, Deep Research & Socrates NLI, Non-Modal Multi-Format Doc Studio, and Classical Roman Polychrome Themes" width="960" height="600" loading="lazy" decoding="async" />
  <div class="vox-media-caption">
<strong>Vox Axis 플래그십 워크벤치 투어 (<a href="https://github.com/vox-foundation/vox-axis"><code>vox-foundation/vox-axis</code></a>)</strong>: <em>차례대로 살펴보는 5개 구간: [1] <code>VRBS ROMA</code> &amp; <code>Imperium</code> 영향 범위 검사, [2] 멀티 도크 <code>Loquela</code> 채팅 + <code>AQVAEDUCTUS</code>, [3] <code>.vox</code>로 컴파일된 7개의 VUV v2 덱, [4] 3계층 HippoRAG 메모리 옆의 비모달 Doc Dock, 그리고 [5] 강제 적용된 4가지 WCAG 테마.</em>
  </div>
</div>

## 아키텍처 및 워크벤치 레이아웃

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
<strong>듀얼 모드 전송 (<code>transport.ts</code>)</strong>: <em>로컬 모드에서 <code>VoxDb v100</code> SQLite, OS 키링 <code>Clavis</code> 시크릿, 루프백 Apple Silicon <code>oMLX (:8000/v1)</code> / Rust Candle QLoRA와 함께 인프로세스 Tauri 2 IPC를 통해 오프라인으로 실행되거나, 원격 모드에서 TOFU SPKI SHA-256 고정 TLS를 통해 연결됩니다.</em>
  </div>
</div>

## 1. 워크벤치 실행하기

Cargo를 통해 워크스페이스 루트에서 데스크톱 셸을 실행하세요:

```bash
cargo run -p vox-cli --features gui -- gui
```

**`Cmd+K`** (macOS) 또는 **`Ctrl+K`** (Windows/Linux)를 눌러 범용 기능 팔레트(`1,444`개 카탈로그 작업, `424`개 런타임 MCP 도구)를 열고, 5개 도메인으로 구성된 **등록된 33개 서피스** 전체로 바로 이동하세요:
1. **운영 (12개 뷰):** `dashboard`, `chat`, `tasks`, `sub-agents`, `flow`, `mesh`, `runs`, `needs-you`, `approvals` (`.vox`), `policies` (`.vox`), `mercatus`, `gsd` (`.vox`)
2. **개발(8개 뷰):** `console` (`0.0061 ms` p50 5개 셸 `OSC 633` PTY + `!nu` JSON 파이프라인), `catalog` (`.vox`), `skills` (`.vox`), `harness` (`AQVAEDUCTUS`), `harness-health` (`.vox`), `repository`, `browser`, `coderabbit`
3. **지식 및 소크라테스 게이트(6개 뷰):** `vox-search`, `memory`, `activity`, `research`, `scientia`, `publications`
4. **컴퓨트 / MENS (4개 뷰):** `mens`, `models` (`.vox`), `populi`, `oratio`
5. **시스템 및 `VRBS ROMA` (3개 뷰):** `settings`, `explorer`, `gamify` (`VRBS ROMA` 시뮬레이터)

총 33개 뷰의 화면별 전체 시각 카탈로그는 [**`vox-foundation/vox-axis` README**](https://github.com/vox-foundation/vox-axis)를 참조하세요.

## 2. `VRBS ROMA` 및 `AQVAEDUCTUS` 검증 캐스케이드 살펴보기

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/urbs-civilization-light-1280.webp" alt="VRBS ROMA 3D/2.5D Codebase Simulator" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">게임화 · VRBS ROMA</span>
<h3 class="vox-showcase-title">살아 있는 채색 로마 대도시 &amp; 포르마 우르비스 레이더</h3>
      <p class="vox-showcase-desc">
<code>134</code>개의 Rust 크레이트와 다중 언어 TypeScript, Python 및 Go 모듈 전반에서 Kahn 위상 계층(<code>L0</code>–<code>L5</code>)과 Tarjan SCC를 계산하며, 변경 빈도가 높은 구역을 트래버틴 마름돌과 테라코타 부조로 부풀려 표현합니다.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/urbs-imperium-inspector-light-1280.webp" alt="Imperium Prefecture Blast-Radius DAG Inspector" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">ImperiumInspector.tsx</span>
<h3 class="vox-showcase-title">Imperium 영향 반경 DAG 인스펙터</h3>
      <p class="vox-showcase-desc">
임의의 모뉴먼트를 선택하여 업스트림 제공자, 다운스트림 영향 반경, 파일별 <code>+LoC / -LoC</code> diff 슬랩을 확인하고, 원클릭으로 <code>CHECK</code>, <code>TEST</code>, <code>TEST IMPACTED</code>를 실행하세요.
      </p>
    </div>
  </div>
</div>

## 3. 실시간 Loquela 자세 제어 및 키 바인딩

**Loquela** 컨트롤 바(`crates/vox-gui/ui/src/components/surfaces/Loquela/Loquela.tsx`)는 에이전트 하네스가 매 턴마다 모델을 라우팅하고, 프롬프트 접두사를 캐시하며, 컨텍스트를 압축하고, UI 변경 사항을 검증하는 방식을 제어합니다:

| 단축키 | 제어 | 에이전트 턴에 미치는 영향 |
|---|---|---|
| `Alt+1` .. `Alt+4` | **인지 클러치** | `Free` (로컬 `MENS`/`oMLX`), `Efficient`, `Balanced`, `Genius` 멀티턴 복구 캐스케이드 간에 전환합니다. |
| `Alt+R` | **위험 태세** | `Conservative`, `Balanced`, `Autonomous` 도구 승인 경계를 순환합니다(모든 모드에서 `BLAKE3/HMAC` 영수증이 기록됨). |
| `Alt+C` | **압축 및 KV 캐시** | 3개 중단점 임시 KV 프롬프트 캐싱과 함께 `cl100k_base` BPE 토큰 예산(`2,400` / `4,000` / `8,000` 토큰, 20% 목표 앵커 보존)을 조정합니다. |
| `Alt+/` | **키바인드 HUD 오버레이** | 실시간 단축키 참조 오버레이(`loquela-keybind-hud-panel`)를 토글합니다. |
| **Loquela → CV 플라이휠** | `cv_mode` & `cv_max_passes` (`0..=5`) | 쓰기 후 자동 시각 검증(`off \| auto \| dom \| vlm \| deep_audit`)을 제어합니다. `free`는 유료 비전 토큰을 전혀 소모하지 않으며, 더 높은 클러치는 뷰포트, 듀얼 테마 및 `TaskCategory::Visus` 라우트로 에스컬레이션합니다. |

## 4. 고전 로마 폴리크롬 & 강제 적용되는 4가지 WCAG 테마 프로필

**`Settings → Theme Contract`** (`settings`)를 열어 4개의 Style-Dictionary 테마 프로필을 실시간으로 전환하세요(`vox-code-audit` 감지기 `vox/ui/theme-contract-drift`로 점검하며 자체 호스팅 `Cinzel`, `EB Garamond`, `Inter`, `JetBrains Mono` 글꼴 토큰 사용):

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/theme-light-1280.webp" alt="Imperial Carrara White and Gold Default Theme" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">라이트 · arcane &amp; glacier</span>
<h3 class="vox-showcase-title">임페리얼 카라라 라이트 &amp; 글레이셔 프로필</h3>
      <p class="vox-showcase-desc">
따뜻한 카라라 대리석 베이스(<code>#FAF6EE</code> 캔버스, <code>#1C140C</code> 각인 잉크, <code>#7D5F20</code> AA 앤티크 황동 텍스트, <code>#1B6B3A</code> 공작석 상태 인장)로 <code>&gt;= 4.5:1</code> WCAG AA 대비를 충족합니다.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/theme-dark-1280.webp" alt="Obsidian Basalt and Slate Dark Theme" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge">다크 · 슬레이트 &amp; 고대비</span>
<h3 class="vox-showcase-title">옵시디언 바살트 다크 &amp; WCAG AAA 프로필</h3>
      <p class="vox-showcase-desc">
광택 낸 황동(<code>#E2BE5B</code>)으로 포인트를 준 흑요석 현무암 표면(<code>#0C0E10</code> / <code>#15191C</code> / <code>#1F262B</code>)과 테이블형 고정폭(tabular monospace) 텔레메트리 웰.
      </p>
    </div>
  </div>
</div>

## 5. 워크벤치에 프로젝트 도구 노출하기

`.vox`에 선언된 모든 `tool`은 검사된 언어 내 함수와 워크벤치 기능 카탈로그에서 검색 가능한 `BLAKE3/HMAC` 영수증 기반 MCP 도구 모두로 컴파일됩니다:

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

## 6. 연합 HippoRAG 지식 베이스, 비모달 Doc Studio 및 심층 리서치

Vox Axis는 모달 포커스 트랩 없이 3샤드 HippoRAG 검색, 패시브 탐색 자동 동기화 및 다중 형식 문서 편집을 결합합니다:

- **비모달 다중 형식 문서 독 (`DocViewerDrawer` + `DocReader`):** `aria-modal="false"`로 오른쪽에 열려 인접한 캔버스와 계속 상호작용할 수 있습니다. Markdown, MDX, AsciiDoc, JSON/JSONL, YAML/TOML, CSV/TSV 및 줄 번호가 매겨진 소스 코드(`.vox`, `.rs`, `.ts`, `.tsx`, `.sql`)에서 **`Read | Split | Edit`** 모드와 **`Split | Wide | Full`** 너비를 전환할 수 있으며, AST 자가 치유 OpenWiki 펜스를 위한 Tier-2 `kb_heal_proposals` 검토 기능도 포함합니다.
- **3계층 연합 메모리(`MemoryView`):** Tantivy 0.22 BM25, 밀집 벡터, 7개 언어 `vox graph` 엣지, **HippoRAG Personalized PageRank + Leiden 커뮤니티**를 융합하여 4개의 fail-closed 신뢰 계층(`Untrusted < Advisory < Trusted < SystemVerified`)에 걸쳐 **`Repo-Local`**, **`Global Library` (`~/.vox/library/`)**, **`Vox Baseline`** 샤드를 쿼리합니다.
- **심층 리서치 및 7단계 `Scientia` (`ResearchView`, `PublicationsView`):** `OpenAlex`/`arXiv`/`SearXNG`를 쿼리하기 전에 로컬 KB 샤드를 사전 점검하고, 3계층 Socrates NLI + Anti-Ouroboros 오염 추적으로 주장의 점수를 산정하며, **`+1 Wave`** 스티어링을 지원하고, `arXiv.org` `.tar.gz` 번들을 위한 이중 검토자 `ApprovalToken`을 `SHA3-256` 콘텐츠 다이제스트에 바인딩합니다.

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/doc-reader-light-1280.webp" alt="Non-modal DocViewerDrawer docked on the right beside MemoryView with Read Split Edit modes" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">Doc Dock · 분할 / 넓게 / 전체</span>
<h3 class="vox-showcase-title">비모달 다중 형식 문서 스튜디오</h3>
      <p class="vox-showcase-desc">
<code>Memory</code> 또는 <code>Research</code>가 실시간으로 유지되는 동안 <code>Split | Wide | Full</code> 너비로 Markdown, MDX, AsciiDoc, JSON, YAML, TOML, CSV 및 코드를 편집하세요.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/memory-light-1280.webp" alt="MemoryView showing 3-layer Federated KB controls, Top-K Depth rotary dial, and provenance tags" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">메모리 · HippoRAG KB</span>
<h3 class="vox-showcase-title">3계층 검색 &amp; 인앱 <code>Open</code></h3>
      <p class="vox-showcase-desc">

      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/research-light-1280.webp" alt="ResearchView with above-the-fold Synthesis Report, Domain Mode selector, and Edit in Doc Dock button" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">연구 · 다중 웨이브 제어</span>
<h3 class="vox-showcase-title">심층 연구 &amp; 소크라테스 격리</h3>
      <p class="vox-showcase-desc">
통계적 아키타입 + 실시간 KB 사전 점검을 실행하고, <code>General | CodeGen | Scholarly | Shopping</code> 모드를 전환하며, <code>+1 Wave</code> 정제를 제어하세요.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/discovery-light-1280.webp" alt="Discovery chronicle view with passive Live auto-sync and direct jumps to Research, Memory, and Publications" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge">활동 · 디스커버리 플라이휠</span>
<h3 class="vox-showcase-title">패시브 연대기 &amp; 표면 점프</h3>
      <p class="vox-showcase-desc">
패시브 <code>Live auto-sync</code>를 통해 후보 합성, 주장 및 게시 이벤트를 추적하며, 원클릭 화면 간 탐색을 지원합니다.
      </p>
    </div>
  </div>
</div>

단계별 튜토리얼 및 검증 가이드:
- **[심층 연구, 지식 사전 점검 및 Scientia 출판](../tutorials/tut-deep-research-and-scientia.mdx)**
- **[지식베이스, 자가 치유 OpenWiki 및 Doc Studio 관리](../tutorials/tut-knowledgebase-and-openwiki.mdx)**
- **[다중 계정 Clavis & 텔레메트리 라이브 검증](axis-accounts-and-telemetry-live-verification.md)**

## 7. 실시간 `#view=harness-health` Pass-1 → Pass-2 Stage-1 CV 복구

채팅 턴에서 UI 파일(`.vox`, `.tsx`, `.svelte`, `.jsx`)을 수정할 때마다 `agent_loop.rs`는 **Loquela**에 구성된 3단계 CV Flywheel을 실행합니다([`chat-auto-cv-flywheel-routing-ssot-2026.md`](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)):

1. **0단계 (VUV v2 컴파일 게이트):** LLM 토큰 `0`개로 `.vox` 뷰에 대해 경고 없는 `vox check` 및 35개 항목의 WebIR 검증을 실행합니다.
2. **1단계 (`$0` 라이브 GUI DOM / Axe / RGBA 복구 다이제스트):** 헤드리스 Chromium에서 라이브 `crates/vox-gui/ui` 라우트를 렌더링하고 레이아웃, WCAG 대비, 오버플로, 겹침 및 공백 낭비(`audits.ts` + `computeRgbaFrameCvMetrics`)를 평가합니다. `#view=harness-health`(`HarnessHealthView.vox`)에서 1차 패스는 줄 바꿈된 툴바(잘린 컨트롤 `4`개), WCAG AA 대비 위반 `1`건 및 `whitespaceWasteRatio = 0.354`(`> 0.300`)를 감지하고, 비전 비용 `$0`으로 **`221`토큰(예산 `<= 250`) JSON `cv_digest`**(`cv_digest.rs`)를 내보내어 2차 패스가 `0.936` 루브릭 점수(공백 낭비 `0.000`, 잘린 컨트롤 `0`개, AA 위반 `0`건)로 수렴하도록 합니다.
3. **2단계 (`BLAKE3` 캐시 기반 `Visus` VLM 및 `<ChatCvFlywheelReceipt>`):** `cv_mode`에서 VLM 검사를 활성화하면 `BLAKE3` 캐시 기반 `TaskCategory::Visus`(`oMLX` 로컬 VLM 또는 클라우드 에스컬레이션)를 통해 라우팅하고, 찌그러지지 않는 `clip-path: inset(...)` 전/후 와이프 루페(`+1 CV Pass`, `Promote Baseline`)가 포함된 인라인 **`<ChatCvFlywheelReceipt>`**를 마운트합니다.

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/cv-flywheel-before-light-1280.webp" alt="Live #view=harness-health Pass 1 Before Stage-1 CV Repair: 4 clipped controls, 1 AA contrast violation, and 0.354 whitespace waste" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge">패스 1 · 라이브 #view=harness-health 결함</span>
<h3 class="vox-showcase-title">감지된 툴바 줄바꿈, 잘림 &amp; 대비 누수</h3>
      <p class="vox-showcase-desc">
비전 비용 <code>$0</code>으로 <code>221</code>토큰 Stage-1 JSON 다이제스트에 잘린 컨트롤 <code>4</code>개, WCAG AA 대비 위반 <code>1</code>건, <code>whitespaceWasteRatio=0.354</code>(루브릭 점수 <code>0.832</code>)를 표시하는 실시간 Vox Axis 캡처.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/cv-flywheel-after-light-1280.webp" alt="Live #view=harness-health Pass 2 After Stage-1 CV Repair: converged 0.936 rubric score with 0 clipped controls and 0 AA violations" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">패스 2 · 수렴된 라이브 GUI (위반 0건)</span>
<h3 class="vox-showcase-title">수렴된 <code>HarnessHealthView.vox</code> 프레임</h3>
      <p class="vox-showcase-desc">
동일한 셸 내부의 픽셀 정합 실시간 복구(루브릭 점수 <code>0.936</code>, 여백 낭비 <code>0.000</code>, 클리핑 <code>0</code>건, AA 위반 <code>0</code>건); <a href="/#in-chat-visual-self-repair">메인 페이지 와이프 루페</a>에서 라이트 &amp; 다크 프레임을 스크럽해 보세요.
      </p>
    </div>
  </div>
</div>

## 8. 순수 Rust `MENS` 스튜디오, 13-스포크 방화벽 & Apple Silicon `oMLX` 서빙

**`mens`** (`MensTrainingView`) 및 **`models`** (`ModelsView.vox`) 화면은 Python 학습 래퍼 없이 로컬 어댑터 학습 및 저지연 루프백 추론을 감독합니다([`how-to-train-mens-macos-metal.md`](how-to-train-mens-macos-metal.md)):

- **13-스포크 학습 방화벽(`spoke-scope-policy.v1.yaml`):** `vox ci spoke-policy-guard`는 `spoke:vox-lang`, `harness`, `spoke:vox-arch`, `oratio`(및 실험적인 `ui-interop`)에 대한 QLoRA 학습을 허용하고 8개의 결정론적 이미터(`css`, `tailwind`, `sql`, `openapi`, `dockerfile`, `tauri-json`, `mermaid`, `visus-vlm`)를 차단하며, **64-순열 Tabulation MinHash** AST 중복 제거, **`W-BFD`** 패킹 시퀀스, **16개 스위트 `HeldoutFirewall`** 오염 제거(유출 `0`건)로 뒷받침됩니다.
- **Apple Silicon `oMLX` Export & Prefix-KV Speedup:** `export_candle_qlora_to_mlx` transposes Candle QLoRA factors (`Qwen3.5/3.8 0.8B–27B`) into byte-deterministic `mlx-lm` / `oMLX` `adapters.safetensors`, paired with `preflight_omlx_metal_residency` unified-memory mutual exclusion. Loopback `oMLX (:8000/v1)` reuses hybrid Gated-DeltaNet + full-attention prefix KV caches for a **`1.56×` p50 latency speedup (`-35.89%`)** with `100%` greedy parity (`12/12`), while `vox mens serve` enforces a passing `3×32` `collateral_damage_report.json` (`<= 5%` reasoning drop).

```bash
vox ci spoke-policy-guard
vox mens status
vox model list
```

## 9. `.vox` VUV v2 셀프 호스팅 및 `BLAKE3` 라이브 GUI 자동 투어 파이프라인

Vox Axis는 `crates/vox-gui/vox_src/` 내부의 7개 워크벤치 덱(`ApprovalsView.vox`, `CommandCatalogForm.vox`, `GsdStudioView.vox`, `HarnessHealthView.vox`, `ModelsView.vox`, `PoliciesView.vox`, `SkillsPluginsView.vox`) 전반에서 VUV v2를 직접 도그푸딩하며, [`voxlang-dynamic-gui-autotour-cv-pipeline-2026.md`](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md)를 통해 `voxlang.org`를 시각적으로 동기화된 상태로 유지합니다:

```bash
VOX_SECRETS_BACKEND=env_only cargo run -p vox-cli -- ci gui-vuv-sync --check
```

1. **`vox ci gui-vuv-sync --check`**는 경고 없는 타입 검사, 35개 항목의 WebIR 유효성 검사, `crates/vox-gui/ui/src/generated/vuv/*VuvDeck.tsx`와의 바이트 단위 일치 및 라이브 JSX 호스트 연결을 검증합니다.
2. **`BLAKE3` 투어 및 CV 매니페스트 (`tour-manifest.v1.json` & `cv-before-after.v1.json`):** `frontpage-tour-capture.spec.ts`는 모든 투어 슬라이드와 `#view=harness-health` Pass-1/Pass-2 쌍을 `2880×1800` 물리 픽셀로 렌더링하고(`VOX_TOUR_DSF=2`, `--disable-partial-raster` 및 캔버스 `Image.decode()` 대기 적용), Sharp로 `1280w` 및 `2560w` 라이트/다크 `.webp` 에셋과 `axis_hero_tour.webp`(`<= 480 KiB`)를 인코딩하며, `.github/workflows/docs-deploy.yml`에서 검사하는 에셋별 `BLAKE3` 다이제스트를 기록합니다.
