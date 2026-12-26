---
title: "ハウツー: 本番環境へのデプロイ"
description: "environment キーワードと vox deploy コマンドを使用した、OCI 互換コンテナ化のための宣言的デプロイメント。"
category: "How-To Guides"
status: "current"
training_eligible: true
 
schema_type: "HowTo"
keywords: ["deploy Vox app", "Vox production deployment", "Docker Vox", "self-host Vox"]
---
# ハウツー: 本番環境へのデプロイ

宣言的環境、`vox deploy` コマンド、およびゼロコンフィギュレーションデプロイを実現する Fly.io を使用して、Vox アプリケーションをパッケージ化およびデプロイする方法を学びます。完全なコマンド構文とターゲット設定については、[`vox deploy` CLI リファレンス](../reference/cli-vox-deploy.md) を参照してください。

## ゴールデンパス：ゼロから本番環境へ

Voxの目玉となる製品体験は、空のディレクトリから10分未満でアプリケーションをデプロイできることです。

```bash
# 1. Generate the TanStack Start and Rust scaffolding
vox new web my-app

# 2. Change into the directory
cd my-app

# 3. Deploy instantly (requires flyctl installed and authenticated)
vox deploy --target fly
```

このゴールデンパスは、Webアプリケーションを構築する個人開発者にとって最速のイテレーションサイクルを保証します。

## 宣言的環境

`environment` ブロックを使用して、`.vox` ファイル内でデプロイ環境を直接定義できます。これにより、ベースイメージ、システムパッケージ、環境変数、公開ポートなどを指定できます。

```vox
{{#include ../../../examples/golden/ref_orchestrator.vox:orchestrator_config}}
```

> [!NOTE]
> **`npx tsx server.ts`** コマンドは**レガシー / オプトインの Node レーン**です。TypeScript コード生成は、ビルド時に **`VOX_EMIT_EXPRESS_SERVER=1`** が設定されている場合にのみ **`server.ts`** を出力します。デフォルトのプロダクトパスは、**生成された Axum** バイナリと HTTP エンドポイント用の **`vox-client.ts`** です。[vox-fullstack-artifacts.md](../reference/vox-fullstack-artifacts.md) を参照してください。

### ベアメタル (systemd) プロバイダー

Docker を使わずに Linux サーバー上で直接実行するアプリケーションの場合は、`base` を `"bare-metal"` に設定すると、Vox は Dockerfile の代わりに systemd の `.service` ファイルを生成します：

```vox
type BareMetalConfig {
    workdir: str
    port: int
}

fn bare_metal_server_config() to BareMetalConfig {
    return { workdir: "/opt/my-app", port: 8080 }
}
```

`vox build` を実行すると、`systemctl enable` および `systemctl start` でデプロイ可能な `server.service` ファイルが出力されます。

Vox はこれらのブロックを自動的に使用して、カスタマイズされた OCI 互換の Dockerfile または systemd サービスファイルを生成します。

## 1. レジストリ認証

プライベートレジストリにイメージをプッシュする前に、`vox login` で認証してください：

```bash
# Log in to the default VoxPM registry
vox login <your-api-token>

# Log in to a private OCI registry (e.g. GitHub Container Registry)
vox login <token-or-password> --registry ghcr.io --username myuser

# Log in to Docker Hub
vox login <password> --registry registry.hub.docker.com --username myuser
```

認証情報は `~/.vox/auth.json` に保存されます。`vox deploy` を実行すると、CLIはプッシュ前に設定済みのレジストリで自動的に認証を行います。

> [!TIP]
> CI/CD パイプラインでは、stdin 経由でトークンを渡します:
> ```bash
> echo "$REGISTRY_TOKEN" | vox login token --registry ghcr.io --username $REGISTRY_USER
> ```

## 2. `vox deploy` によるデプロイ

アプリケーションをデプロイする最も簡単な方法は、`vox deploy` コマンドを使用することです。これにより、コンテナイメージのビルド、レジストリへの認証、およびプッシュが処理されます。

```toml
# Vox.toml
[deploy]
target = "fly"

[deploy.fly]
app_name = "my-app"
org = "personal"
region = "ams"
```

次に以下を実行します:
```bash
vox deploy --target fly
```

`vox deploy --target fly` は自動的に以下を行います:
1. ローカルの `flyctl` のインストールと認証を検出します。
2. ローカルの Vox コンパイラとツールチェーンを使用してアプリケーションをパッケージ化します。
3. 設定したアプリケーション名を使用して Fly.io に自動的にデプロイします。

あるいは、従来のコンテナベースのデプロイでは:
```toml
# Vox.toml
[deploy]
target = "container"
image_name = "my-registry.io/my-vox-app"
registry   = "my-registry.io"
runtime    = "podman"  # optional: docker or podman (auto-detected if omitted)
```

次に以下を実行します:
```bash
vox deploy --target container
```

`vox deploy --target container` は自動的に以下を行います:
1. コンテナランタイムを検出します（Podman 優先、Docker フォールバック）
2. OCI イメージをビルドします
3. `vox login` の認証情報を使用してレジストリに対して認証を行います
4. イメージにタグを付けてプッシュします

## 3. 手動パッケージング

自分でビルドしたい場合は、Vox で OCI コンテナイメージをビルドできます：

```bash
vox container build --tag my-vox-app
docker run -p 8080:8080 my-vox-app
```

## 4. 永続ストレージ

Voxはデータ層と耐久性ジャーナルにSQLiteを使用しているため、コンテナとしてデプロイする場合は、必ず永続ボリュームをマウントしてください。

```yaml
# fly.toml example
[mounts]
  source = "vox_data"
  destination = "/data"
```

---

**関連リファレンス**:
- [フルスタックアーティファクト](../reference/ref-syntax.md) — Rust ファーストのコンテナ vs Express `server.ts`。
- [CLI リファレンス](../reference/cli.md) — `vox container` および `vox deploy` のすべてのオプション。
- [ランタイムの解説](../explanation/expl-actors-workflows.md) — ランタイム環境の理解。

