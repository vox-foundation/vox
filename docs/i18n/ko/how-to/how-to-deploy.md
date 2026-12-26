---
title: "방법: 프로덕션에 배포하기"
description: "OCI 호환 컨테이너화를 위해 environment 키워드와 vox deploy 명령을 사용하는 선언적 배포."
category: "How-To Guides"
status: "current"
training_eligible: true
 
schema_type: "HowTo"
keywords: ["deploy Vox app", "Vox production deployment", "Docker Vox", "self-host Vox"]
---
# 방법: 프로덕션에 배포하기

선언적 환경, `vox deploy` 명령, 그리고 별도 구성 없는 배포를 위한 Fly.io를 사용하여 Vox 애플리케이션을 패키징하고 배포하는 방법을 알아보세요. 전체 명령 구문 및 대상 구성은 [`vox deploy` CLI 레퍼런스](../reference/cli-vox-deploy.md)를 참조하세요.

## 골든 패스: 처음부터 프로덕션까지

Vox의 대표적인 제품 경험은 빈 디렉터리에서 시작해 10분 이내에 애플리케이션을 배포하는 것입니다.

```bash
# 1. Generate the TanStack Start and Rust scaffolding
vox new web my-app

# 2. Change into the directory
cd my-app

# 3. Deploy instantly (requires flyctl installed and authenticated)
vox deploy --target fly
```

이 골든 패스는 웹 애플리케이션을 구축하는 1인 개발자에게 가장 빠른 반복 주기를 보장합니다.

## 선언적 환경

`environment` 블록을 사용하여 `.vox` 파일에서 배포 환경을 직접 정의할 수 있습니다. 이를 통해 기본 이미지, 시스템 패키지, 환경 변수, 노출 포트 등을 지정할 수 있습니다.

```vox
{{#include ../../../examples/golden/ref_orchestrator.vox:orchestrator_config}}
```

> [!NOTE]
> **`npx tsx server.ts`** 명령은 **레거시 / 옵트인 Node 레인**입니다. TypeScript 코드 생성은 빌드 시 **`VOX_EMIT_EXPRESS_SERVER=1`**이 설정된 경우에만 **`server.ts`**를 생성하며, 기본 제품 경로는 **생성된 Axum** 바이너리와 HTTP 엔드포인트용 **`vox-client.ts`**입니다. [vox-fullstack-artifacts.md](../reference/vox-fullstack-artifacts.md)를 참조하세요.

### 베어 메탈 (systemd) 프로바이더

Docker 없이 Linux 서버에서 직접 실행되는 애플리케이션의 경우, `base`를 `"bare-metal"`로 설정하면 Vox가 Dockerfile 대신 systemd `.service` 파일을 생성합니다:

```vox
type BareMetalConfig {
    workdir: str
    port: int
}

fn bare_metal_server_config() to BareMetalConfig {
    return { workdir: "/opt/my-app", port: 8080 }
}
```

`vox build`를 실행하면 `systemctl enable` 및 `systemctl start`로 배포할 수 있는 `server.service` 파일이 생성됩니다.

Vox는 이러한 블록을 자동으로 사용하여 맞춤형 OCI 호환 Dockerfile 또는 systemd 서비스 파일을 생성합니다.

## 1. 레지스트리 인증

프라이빗 레지스트리에 이미지를 푸시하기 전에 `vox login`으로 인증하세요:

```bash
# Log in to the default VoxPM registry
vox login <your-api-token>

# Log in to a private OCI registry (e.g. GitHub Container Registry)
vox login <token-or-password> --registry ghcr.io --username myuser

# Log in to Docker Hub
vox login <password> --registry registry.hub.docker.com --username myuser
```

자격 증명은 `~/.vox/auth.json`에 저장됩니다. `vox deploy`를 실행하면 CLI가 푸시하기 전에 구성된 레지스트리에 자동으로 인증합니다.

> [!TIP]
> CI/CD 파이프라인에서는 stdin을 통해 토큰을 전달하세요:
> ```bash
> echo "$REGISTRY_TOKEN" | vox login token --registry ghcr.io --username $REGISTRY_USER
> ```

## 2. `vox deploy`로 배포하기

애플리케이션을 배포하는 가장 간단한 방법은 `vox deploy` 명령을 사용하는 것입니다. 이 명령은 컨테이너 이미지 빌드, 레지스트리 인증 및 푸시를 처리합니다.

```toml
# Vox.toml
[deploy]
target = "fly"

[deploy.fly]
app_name = "my-app"
org = "personal"
region = "ams"
```

그런 다음 실행하세요:
```bash
vox deploy --target fly
```

`vox deploy --target fly`는 자동으로 다음을 수행합니다:
1. 로컬 `flyctl` 설치 및 인증 상태를 감지합니다.
2. 로컬 Vox 컴파일러와 도구 체인을 사용하여 애플리케이션을 패키징합니다.
3. 구성된 애플리케이션 이름을 사용하여 Fly.io에 자동으로 배포합니다.

또는 전통적인 컨테이너 기반 배포의 경우:
```toml
# Vox.toml
[deploy]
target = "container"
image_name = "my-registry.io/my-vox-app"
registry   = "my-registry.io"
runtime    = "podman"  # optional: docker or podman (auto-detected if omitted)
```

그런 다음 실행합니다:
```bash
vox deploy --target container
```

`vox deploy --target container`는 자동으로 다음을 수행합니다:
1. 컨테이너 런타임을 감지합니다(Podman 우선, Docker 폴백)
2. OCI 이미지를 빌드합니다
3. `vox login`의 자격 증명을 사용하여 레지스트리에 인증
4. 이미지에 태그를 지정하고 푸시합니다

## 3. 수동 패키징

직접 빌드하는 것을 선호한다면, Vox로 OCI 컨테이너 이미지를 빌드할 수 있습니다:

```bash
vox container build --tag my-vox-app
docker run -p 8080:8080 my-vox-app
```

## 4. 영구 저장소

Vox는 데이터 계층 및 내구성 저널에 SQLite를 사용하므로 컨테이너로 배포하는 경우 반드시 영구 볼륨을 마운트하세요.

```yaml
# fly.toml example
[mounts]
  source = "vox_data"
  destination = "/data"
```

---

**관련 참조**:
- [풀스택 아티팩트](../reference/ref-syntax.md) — Rust 우선 컨테이너 대 Express `server.ts`.
- [CLI 참조](../reference/cli.md) — 모든 `vox container` 및 `vox deploy` 옵션.
- [런타임 설명](../explanation/expl-actors-workflows.md) — 런타임 환경 이해하기.

