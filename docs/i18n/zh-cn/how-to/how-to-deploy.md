---
title: "操作指南：部署到生产环境"
description: "使用 environment 关键字和 vox deploy 命令进行声明式部署，以实现兼容 OCI 的容器化。"
category: "How-To Guides"
status: "current"
training_eligible: true
 
schema_type: "HowTo"
keywords: ["deploy Vox app", "Vox production deployment", "Docker Vox", "self-host Vox"]
---
# 操作指南：部署到生产环境

了解如何使用声明式环境、`vox deploy` 命令和 Fly.io 来打包并部署你的 Vox 应用，实现零配置部署。有关完整的命令语法和目标配置，请参阅 [`vox deploy` CLI 参考](../reference/cli-vox-deploy.md)。

## 黄金路径：从零到生产环境

Vox 的标志性产品体验是在不到 10 分钟内从空目录完成应用部署。

```bash
# 1. Generate the TanStack Start and Rust scaffolding
vox new web my-app

# 2. Change into the directory
cd my-app

# 3. Deploy instantly (requires flyctl installed and authenticated)
vox deploy --target fly
```

这条黄金路径保证独立开发者在构建 Web 应用时拥有最快的迭代周期。

## 声明式环境

您可以使用 `environment` 块直接在 `.vox` 文件中定义部署环境。这使您可以指定基础镜像、系统软件包、环境变量、暴露的端口等。

```vox
{{#include ../../../examples/golden/ref_orchestrator.vox:orchestrator_config}}
```

> [!NOTE]
> **`npx tsx server.ts`** 命令属于**旧版 / 可选启用的 Node 通道**。TypeScript 代码生成仅在构建时设置了 **`VOX_EMIT_EXPRESS_SERVER=1`** 的情况下才会输出 **`server.ts`**；默认产品路径是**生成的 Axum** 二进制文件加上用于 HTTP 端点的 **`vox-client.ts`**。请参阅 [vox-fullstack-artifacts.md](../reference/vox-fullstack-artifacts.md)。

### 裸机 (systemd) 提供程序

对于不使用 Docker、直接在 Linux 服务器上运行的应用程序，将 `base` 设置为 `"bare-metal"`，Vox 将生成 systemd `.service` 文件而非 Dockerfile：

```vox
type BareMetalConfig {
    workdir: str
    port: int
}

fn bare_metal_server_config() to BareMetalConfig {
    return { workdir: "/opt/my-app", port: 8080 }
}
```

运行 `vox build` 将生成一个 `server.service` 文件，可直接通过 `systemctl enable` 和 `systemctl start` 进行部署。

Vox 将自动使用这些块来生成自定义的 OCI 兼容 Dockerfile 或 systemd 服务文件。

## 1. 注册表认证

在将镜像推送到私有注册表之前，请使用 `vox login` 进行身份验证：

```bash
# Log in to the default VoxPM registry
vox login <your-api-token>

# Log in to a private OCI registry (e.g. GitHub Container Registry)
vox login <token-or-password> --registry ghcr.io --username myuser

# Log in to Docker Hub
vox login <password> --registry registry.hub.docker.com --username myuser
```

凭据存储在 `~/.vox/auth.json` 中。运行 `vox deploy` 时，CLI 会在推送前自动向已配置的注册表进行身份验证。

> [!TIP]
> 对于 CI/CD 流水线，请通过 stdin 传入令牌：
> ```bash
> echo "$REGISTRY_TOKEN" | vox login token --registry ghcr.io --username $REGISTRY_USER
> ```

## 2. 使用 `vox deploy` 部署

部署应用程序最简单的方法是使用 `vox deploy` 命令。它会负责构建容器镜像、向镜像仓库进行身份验证并推送。

```toml
# Vox.toml
[deploy]
target = "fly"

[deploy.fly]
app_name = "my-app"
org = "personal"
region = "ams"
```

然后运行：
```bash
vox deploy --target fly
```

`vox deploy --target fly` 会自动：
1. 检测本地的 `flyctl` 安装和身份验证状态。
2. 使用本地 Vox 编译器和工具链打包应用程序。
3. 使用您配置的应用名称自动部署到 Fly.io。

或者，对于传统的基于容器的部署：
```toml
# Vox.toml
[deploy]
target = "container"
image_name = "my-registry.io/my-vox-app"
registry   = "my-registry.io"
runtime    = "podman"  # optional: docker or podman (auto-detected if omitted)
```

然后运行：
```bash
vox deploy --target container
```

`vox deploy --target container` 会自动：
1. 检测你的容器运行时（优先使用 Podman，回退至 Docker）
2. 构建 OCI 镜像
3. 使用来自 `vox login` 的凭据向你的注册表进行身份验证
4. 标记并推送镜像

## 3. 手动打包

如果你更倾向于自行构建，Vox 可以构建 OCI 容器镜像：

```bash
vox container build --tag my-vox-app
docker run -p 8080:8080 my-vox-app
```

## 4. 持久化存储

由于 Vox 使用 SQLite 作为数据层和持久性日志，如果作为容器部署，请确保挂载持久卷。

```yaml
# fly.toml example
[mounts]
  source = "vox_data"
  destination = "/data"
```

---

**相关参考**：
- [全栈产物](../reference/ref-syntax.md) — Rust 优先容器 vs Express `server.ts`。
- [CLI 参考](../reference/cli.md) — 所有 `vox container` 和 `vox deploy` 选项。
- [运行时说明](../explanation/expl-actors-workflows.md) — 了解运行时环境。

