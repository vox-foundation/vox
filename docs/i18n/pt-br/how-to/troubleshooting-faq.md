---
title: "FAQ de solução de problemas"
description: "Solução de problemas operacionais para CLI do Vox, MCP, LSP, painel e ambiente de contribuição."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---

# FAQ de solução de problemas — Integração Vox ↔ agentes de IA

Esta página é para correções operacionais.

Se você quiser respostas sobre o produto ou a arquitetura, use o [FAQ do Vox](../explanation/faq.md) principal.

## Problemas comuns e correções

---

### Tempo limite de conexão do `vox-orchestrator-mcp`
**Causa**: O binário `vox-orchestrator-mcp` está ausente ou não está no caminho esperado. O Agente de IA lê o caminho do binário em `vox-agent.json`.

**Correção**:
```bash
# Build the binary
cargo build -p vox-mcp

# Check it exists
ls target/debug/vox-mcp*

# Re-run doctor
vox doctor
```

Se você estiver usando um build de release, certifique-se de que `vox-agent.json` aponte para `target/release/vox-mcp`.

---

### `vox-lsp` não inicia ou o LSP trava
**Causa**: O binário LSP não foi compilado ou entra em pânico na inicialização com um projeto inválido.

**Correção**:
```bash
# Build the LSP binary
cargo build -p vox-lsp

# Run it manually to see errors
target/debug/vox-lsp --stdio 2>&1 | head -20
```

Verifique `target/debug/vox-lsp.stderr.log`, se existir.

---

### Conflito de porta em `vox gui`
**Causa**: A porta `8080` (padrão) já está em uso.

**Correção**:
```bash
# Check what's using the port
netstat -ano | findstr :8080

# Kill the process by PID (Windows)
taskkill /PID <PID> /F

# Or launch on a different port
VOX_GUI_PORT=8090 vox gui
```

---

### Autocompletar do shell não está funcionando
**Correção**: Gere e carregue o autocompletar para o seu shell:

```bash
# Bash
vox completions bash > ~/.local/share/bash-completion/completions/vox

# Zsh
vox completions zsh > ~/.zfunc/_vox

# PowerShell
vox completions powershell >> $PROFILE
```

---

### Falha em `vox_map_agent_session`
**Causa**: O ID da sessão já está mapeado, ou o agente não existe.

**Correção**: Verifique os mapeamentos atuais de sessão para agente no runtime do orquestrador ou reinicie o servidor MCP: `vox mcp`.

---

### Erros de compilação do workspace após atualização
**Causa**: Uma struct AST ou HIR do Vox ganhou um novo campo obrigatório (por exemplo, `filter_fields`).

**Correção**: Execute `cargo check --workspace` e leia os erros específicos `E0063` de campo ausente. Essas são alterações estruturais no sistema de tipos do Vox e exigem adicionar o novo campo no local de construção.

---

### Agente com escopo nos arquivos errados
**Causa**: A linha `scope:` em `.vox/agents/<agent>.md` não corresponde ao caminho do arquivo editado.

**Correção**: Atualize `.vox/agents/<agent>.md` para atualizar o campo `scope:` do agente.

---

### A GUI não exibe agentes
**Causa**: O orquestrador não tem agentes ativos. Os agentes só são criados quando tarefas são enviadas.

**Correção**: Envie uma tarefa por meio de uma sessão de IA para iniciar um agente e, em seguida, recarregue a GUI.
---

## Diagnósticos do Compilador e Códigos de Erro

O compilador Vox fornece códigos de diagnóstico estruturados para ajudar você (e agentes de IA) a corrigir o código rapidamente.

### `E0001`: Incompatibilidade na contagem de argumentos
**Mensagem**: `Argument count mismatch: expected X arguments, found Y`
**Causa**: Você chamou uma função com o número errado de parâmetros.
**Correção**: Ajuste para corresponder à assinatura da função. Se quiser argumentos opcionais, use `Option[T]`.

### `E0002`: Incompatibilidade no tamanho da tupla
**Mensagem**: `Tuple size mismatch: expected X, found Y`
**Causa**: Tentativa de desestruturar ou atribuir uma tupla de comprimentos diferentes.

### `E0003`: Incompatibilidade de aridade da função
**Mensagem**: `Function arity mismatch: expected X, found Y`
**Causa**: Ocorre durante a passagem de função de ordem superior em que a assinatura do callback não corresponde à contagem de parâmetros esperada.

### `E0063`: Campos de registro ausentes
**Mensagem**: `Missing record fields: [field_name]`
**Causa**: Você instanciou uma struct ou tabela sem fornecer todos os campos obrigatórios que não são Option.
**Correção**: Forneça os campos ausentes ou atualize a definição de tipo para usar `Option[T]`.

### `E0101`: Atribuição imutável
**Mensagem**: `Cannot assign to immutable variable X`
**Causa**: Tentativa de modificar uma variável não declarada com `mut`.
**Correção**: Altere `let x = ...` para `let mut x = ...`.

### `E0404`: Falha na busca de módulo
**Mensagem**: `Failed to resolve module X`
**Causa**: O arquivo ou crate importado está ausente no caminho de busca.
**Correção**: Verifique seus caminhos de `import` e certifique-se de que a dependência esteja no seu projeto ou listada em `vox.lock`.

---

## Operações Adicionais
- [FAQ do Vox](../explanation/faq.md) — Perguntas e respostas arquiteturais e conceituais.
- [`vox doctor`](../reference/cli.md#vox-doctor) — Automatiza a verificação do ambiente.
- [Central do Contribuidor](../contributors/contributor-hub.md) — Se você encontrou um bug no compilador.


