---
title: "Ecossistema e Ferramentas"
description: "Visão geral do fluxo de trabalho da CLI vox com compilador, empacotador, gerenciador de pacotes, executor de testes e ferramentas LSP."
category: "How-To Guides"
training_eligible: true

schema_type: "HowTo"
---
# Ecossistema e Ferramentas

> **Nota:** Esta página descreve a experiência do desenvolvedor **pretendida**. O binário **`crates/vox-cli`** implementa um **subconjunto** de comandos hoje (`build`, `check`, `test`, `run`, `bundle`; `fmt` / `install` falham até serem conectados; `lsp`). Flags atuais oficiais: **[`ref-cli.md`](../reference/cli.md)**.

O Vox vem com uma toolchain de desenvolvimento completa: compilador, bundler, executor de testes, formatador, gerenciador de pacotes e servidor de linguagem — convergindo na CLI **`vox`** como o ponto de entrada principal.

---

## Comandos da CLI

### `vox build`

Compile um arquivo `.vox` para Rust e TypeScript:

```bash
# Basic build
vox build app.vox -o dist
```

O modo watch e outras flags podem chegar depois; use `vox build --help` e [`ref-cli.md`](../reference/cli.md) para ver o que o binário expõe **agora**.

**Layout típico de saída (CLI mínima)** — os nomes de arquivo variam conforme o programa; o Rust fica em `target/generated/`:
```text
dist/
├── backend/      # Generated Rust (Axum server)
│   ├── src/
│   │   └── main.rs
│   └── Cargo.toml
└── frontend/     # Generated TypeScript (React)
    ├── src/
    │   └── App.tsx
    └── package.json
```

### `vox bundle`

Distribua um único binário vinculado estaticamente contendo frontend + backend + SQLite:

```bash
# Release build targeting Linux
vox bundle app.vox --release --target x86_64-unknown-linux-musl

# Debug build (default)
vox bundle app.vox
```

### `vox test`

Executar funções decoradas com `@test`:

```bash
vox test tests.vox
```

Isso compila as funções de teste para blocos `#[test]` em Rust e as executa com `cargo test`.

### `vox fmt`

**Binário mínimo hoje:** `vox fmt` **encerra com um erro** até que `vox-fmt` corresponda à AST atual. O trabalho de formatação fica no crate `vox-fmt`.

```bash
vox fmt app.vox
```

Consulte [`ref-cli.md`](../reference/cli.md).

### `vox lsp`

Inicie o servidor do Language Server Protocol:

```bash
vox lsp
```

Consulte [Servidor de Linguagem](#language-server-lsp) abaixo para mais detalhes.

### Gerenciamento de pacotes (`vox add` / `vox sync` / `vox pm`)

**`vox install` foi removido** (sem subcomando de CLI). Use **`vox add`**, **`vox lock`**, **`vox sync`** e **`vox pm`** conforme [`reference/cli.md`](../reference/cli.md); consulte o mapeamento completo em [`pm-migration-2026.md`](../reference/pm-migration-2026.md).

### `vox vendor`

Árvores offline: use **`vox pm vendor`**. Preencha `.vox_modules/dl/` com **`vox sync`** primeiro.

---

## Servidor de Linguagem (LSP)

A crate `vox-lsp` fornece suporte a IDEs por meio do [Language Server Protocol](https://microsoft.github.io/language-server-protocol/).

### Recursos atuais

| Recurso | Status |
|---------|--------|
| Diagnósticos de erro de sintaxe | ✅ Implementado |
| Diagnósticos de erro de tipo | ✅ Implementado |
| Ir para Definição | 🔜 Planejado |
| Autocompletar | 🔜 Planejado |
| Informações ao passar o mouse | 🔜 Planejado |

### Configuração

1. Compile o servidor LSP:
   ```bash
   cargo build --release -p vox-lsp
   ```

2. Configure seu editor:

**VS Code** (com a extensão `vox-vscode` ou configuração manual):
   ```json
   "vox.lsp.serverPath": "/path/to/target/release/vox-lsp"
   ```

O servidor LSP integra o pipeline completo do compilador — quando você salva um arquivo, ele executa novamente o lexer, o parser e o verificador de tipos para fornecer diagnósticos em tempo real.

---

## Gerenciador de Pacotes (`vox-package`)

O gerenciador de pacotes Vox usa um **Armazenamento Endereçável por Conteúdo (CAS)** baseado em libSQL/Turso.

### Como funciona

```text
store(data) → SHA3-256 hash
get(hash)   → data
```

Todos os artefatos são armazenados pelo seu hash de conteúdo:
- **Determinístico** — o mesmo conteúdo sempre produz o mesmo hash
- **Desduplicação** — artefatos idênticos compartilham uma única cópia armazenada
- **Integridade** — o conteúdo pode ser verificado em relação ao seu hash a qualquer momento

### Backends de banco de dados

| Modo | Caso de Uso |
|------|----------|
| Remoto (Turso) | Produção — banco de dados hospedado na nuvem |
| SQLite local | Desenvolvimento — armazenamento em arquivo local |
| Em memória | Testes — banco de dados efêmero |
| Réplica Incorporada | Híbrido — cache local com sincronização na nuvem |

### Busca Semântica de Código

O gerenciador de pacotes inclui um normalizador de **indexação de de Bruijn** que remove nomes de identificadores dos nós da AST e substitui variáveis ligadas por índices posicionais. Isso permite detectar código semanticamente idêntico, independentemente de diferenças de nomenclatura.

```text
bind_name(namespace, name, hash)    # Map a name to content
lookup_name(namespace, name) → hash # Resolve a name to content
search_code_snippets(query, limit)  # Vector-similarity search
```

### Memória do Agente

O armazenamento também gerencia a memória do agente para recursos baseados em IA:

```text
recall_async(agent, type, limit, min_importance)  # Query with relevance filtering
```

---

## Instalação

Página canônica: [Instalando o Vox](../reference/installation.md).

### A partir do código-fonte (funciona hoje)

Pré-requisitos: Rust **1.98.1** (`rust-toolchain.toml`), Node.js >= 18, compilador C (gcc/clang/MSVC).

```bash
cargo install --locked --path crates/vox-cli
```

### Planejado: voxup

O comando de uma linha no estilo rustup **não está publicado**. Não redirecione `https://voxlang.org/voxup` via pipe para um shell até que [Instalando o Vox](../reference/installation.md) marque esse canal como funcional. A partir de um checkout, os scripts **não aceitam argumentos**:

```bash
sh scripts/install.sh        # Linux / macOS
.\scripts\install.ps1        # Windows (PowerShell)
```

> **Nota:** Node.js e npm são necessários em runtime para `vox bundle` e `vox run` (scaffolding de frontend). Copie `.env.example` para `.env` para configurar chaves de API opcionais.

---

## Desenvolvimento

### Compilação

```bash
cargo build --workspace
```

### Testes

```bash
cargo test --workspace
```

### Linting

```bash
cargo fmt --all -- --check    # Format check
cargo clippy --workspace      # Lint check
```

---

## Próximos passos

- [Guia da Linguagem](../reference/ref-syntax.md) — Referência completa de sintaxe e recursos
- [Arquitetura do Compilador](../explanation/expl-architecture.md) — Funcionamento interno do pipeline
- [Atores e fluxos de trabalho](../explanation/expl-actors-workflows.md) — Concorrência e execução durável
- [Exemplos](examples-corpus.md) — Programas de exemplo anotados

