---
title: "Como fazer: Implantar em produção"
description: "Implantação declarativa usando a palavra-chave environment e o comando vox deploy para conteinerização compatível com OCI."
category: "How-To Guides"
status: "current"
training_eligible: true
 
schema_type: "HowTo"
keywords: ["deploy Vox app", "Vox production deployment", "Docker Vox", "self-host Vox"]
---
# Como fazer: implantar em produção

Aprenda a empacotar e implantar sua aplicação Vox usando ambientes declarativos, o comando `vox deploy` e o Fly.io para implantações sem configuração. Para a sintaxe completa do comando e as configurações de destino, consulte a [referência da CLI do `vox deploy`](../reference/cli-vox-deploy.md).

## O Caminho Dourado: Do Zero à Produção

A experiência emblemática do produto Vox é ir de um diretório vazio a uma aplicação implantada em menos de 10 minutos.

```bash
# 1. Generate the TanStack Start and Rust scaffolding
vox new web my-app

# 2. Change into the directory
cd my-app

# 3. Deploy instantly (requires flyctl installed and authenticated)
vox deploy --target fly
```

Este caminho dourado garante o ciclo de iteração mais rápido para um desenvolvedor solo criando aplicações web.

## Ambientes Declarativos

Você pode definir seu ambiente de implantação diretamente nos seus arquivos `.vox` usando blocos `environment`. Isso permite especificar uma imagem base, pacotes do sistema, variáveis de ambiente, portas expostas e muito mais.

```vox
{{#include ../../../examples/golden/ref_orchestrator.vox:orchestrator_config}}
```

> [!NOTE]
> O comando **`npx tsx server.ts`** é uma **via Node legada / opt-in**. A geração de código TypeScript emite **`server.ts`** somente quando **`VOX_EMIT_EXPRESS_SERVER=1`** é definido em tempo de build; o caminho padrão do produto é o binário **Axum gerado** mais **`vox-client.ts`** para endpoints HTTP. Consulte [vox-fullstack-artifacts.md](../reference/vox-fullstack-artifacts.md).

### Provedor Bare Metal (systemd)

Para aplicações que são executadas diretamente em servidores Linux sem Docker, defina `base` como `"bare-metal"` e o Vox gerará um arquivo `.service` do systemd em vez de um Dockerfile:

```vox
type BareMetalConfig {
    workdir: str
    port: int
}

fn bare_metal_server_config() to BareMetalConfig {
    return { workdir: "/opt/my-app", port: 8080 }
}
```

Executar `vox build` emitirá um arquivo `server.service` pronto para implantação com `systemctl enable` e `systemctl start`.

O Vox usará automaticamente esses blocos para gerar Dockerfiles personalizados compatíveis com OCI ou arquivos de serviço systemd.

## 1. Autenticação no Registro

Antes de enviar imagens para um registro privado, autentique-se com `vox login`:

```bash
# Log in to the default VoxPM registry
vox login <your-api-token>

# Log in to a private OCI registry (e.g. GitHub Container Registry)
vox login <token-or-password> --registry ghcr.io --username myuser

# Log in to Docker Hub
vox login <password> --registry registry.hub.docker.com --username myuser
```

As credenciais são armazenadas em `~/.vox/auth.json`. Quando você executa `vox deploy`, a CLI se autenticará automaticamente no registro configurado antes de enviar.

> [!TIP]
> Para pipelines de CI/CD, passe o token via stdin:
> ```bash
> echo "$REGISTRY_TOKEN" | vox login token --registry ghcr.io --username $REGISTRY_USER
> ```

## 2. Implantando com `vox deploy`

A maneira mais simples de implantar sua aplicação é usando o comando `vox deploy`. Isso cuida da construção da sua imagem de contêiner, da autenticação no registro e do envio.

```toml
# Vox.toml
[deploy]
target = "fly"

[deploy.fly]
app_name = "my-app"
org = "personal"
region = "ams"
```

Em seguida, execute:
```bash
vox deploy --target fly
```

`vox deploy --target fly` automaticamente:
1. Detecta sua instalação e autenticação locais do `flyctl`.
2. Empacota a aplicação usando o compilador e a cadeia de ferramentas locais do Vox.
3. Implanta automaticamente no Fly.io usando o nome configurado da sua aplicação.

Alternativamente, para implantações tradicionais baseadas em contêineres:
```toml
# Vox.toml
[deploy]
target = "container"
image_name = "my-registry.io/my-vox-app"
registry   = "my-registry.io"
runtime    = "podman"  # optional: docker or podman (auto-detected if omitted)
```

Em seguida, execute:
```bash
vox deploy --target container
```

`vox deploy --target container` automaticamente:
1. Detecta seu runtime de contêiner (preferência por Podman, fallback para Docker)
2. Constrói a imagem OCI
3. Autentica-se no seu registro usando as credenciais de `vox login`
4. Aplica tags e envia a imagem

## 3. Empacotamento manual

Se você preferir construir por conta própria, o Vox pode criar uma imagem de contêiner OCI:

```bash
vox container build --tag my-vox-app
docker run -p 8080:8080 my-vox-app
```

## 4. Armazenamento Persistente

Como o Vox usa SQLite para a camada de dados e o diário de durabilidade, certifique-se de montar um volume persistente se estiver implantando como um contêiner.

```yaml
# fly.toml example
[mounts]
  source = "vox_data"
  destination = "/data"
```

---

**Referência relacionada**:
- [Artefatos Fullstack](../reference/ref-syntax.md) — contêineres Rust-first vs Express `server.ts`.
- [Referência da CLI](../reference/cli.md) — Todas as opções de `vox container` e `vox deploy`.
- [Explicação do runtime](../explanation/expl-actors-workflows.md) — Entendendo o ambiente de runtime.

