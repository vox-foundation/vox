---
title: "Jornada: Fluxos de Trabalho Confiáveis em Segundo Plano"
description: "Como escapar de filas de tarefas externas frágeis usando a Execução Durável nativa do Vox para confiabilidade de microsserviços."
category: "Getting Started"
sort_order: 2

schema_type: "HowTo"
---

# Jornada: Fluxos de trabalho confiáveis em segundo plano

## A Realidade Frágil das Filas de Tarefas

Quando um usuário envia um pedido, seu sistema pode precisar cobrar um cartão de crédito, reservar estoque e enviar um e-mail. O que acontece quando o servidor cai no meio do caminho entre reservar o estoque e enviar o e-mail?

Desenvolvedores de microsserviços normalmente recorrem a infraestrutura complexa como Celery, Sidekiq, Temporal, AWS Step Functions ou Kafka. Você escreve lógica de compensação intrincada, loops manuais de nova tentativa e separa pequenos trechos de código em diferentes serviços apenas para garantir a confiabilidade das tarefas. Isso fragmenta sua lógica de negócio.

## O Paradigma Vox: Execução Durável Nativa

O Vox oferece **Execução Durável** pronta para uso usando declarações `fn` simples — o runtime interpretado gerencia o journaling automaticamente.

Você escreve uma única função que parece código linear e síncrono. Nos bastidores, o Vox registra o resultado de cada `activity` em um diário persistente ou no VoxDB. Se o seu servidor for encerrado no meio de um fluxo de trabalho, ao reiniciar, o Vox reproduz rapidamente o estado do fluxo de trabalho, pula nativamente as etapas já concluídas (sem executá-las novamente) e retoma a execução na linha exata de código em que parou.

## Trecho Principal: Sobrevivendo a uma Queda do Servidor

```vox
activity charge_payment(amount: int, token: str) to Result[str] {
    if amount <= 0 {
        return Error("Invalid payment amount")
    }
    return Ok("tx_" + token)
}

activity send_email(user: str, message: str) to Result[str] {
    return Ok("sent to " + user + ": " + message)
}

workflow process_order(customer: str, amount: int, card_tok: str) to Result[str] {
    // 1. Charge via retryable activity.
    let payment = charge_payment(amount, card_tok) with { retries: 3, timeout: "30s", initial_backoff: "500ms" }

    // 2. Send email once payment succeeds.
    return match payment {
        Ok(payment_id) => send_email(customer, "Receipt for " + payment_id)
        Error(err) => Error(err)
    }
}
```

## Executando o Processo

1. Salve o snippet no seu projeto.
2. O runtime do orquestrador requer um armazenamento de estado local para persistir estados de fluxo de trabalho. Executando:

   ```bash
   vox run server.vox
   ```

Iniciará automaticamente a camada de journal mapeada para o seu armazenamento local.

## Maturidade e limitações

- **Maturidade:** `spec_plus_runtime` — o journal durável v1 é orientado a contrato; a UX do operador e cada caminho de palavra-chave da linguagem devem ser verificados em relação ao ADR mais recente e às notas de versão do compilador.
- **IDs de limitação:** [L-028](../../../contracts/journeys/limitations.v1.yaml) (a conclusão e a política de esqueleto abrangem múltiplos comandos de CI, não uma única opção).

## Aprofundamentos

Para saber mais sobre as restrições teóricas e o layout arquitetural dos fluxos de trabalho duráveis do Vox:

- **[Tutorial: Durabilidade de fluxo de trabalho](../tutorials/tut-workflow-durability.md)**: Um guia passo a passo do mecanismo de recuperação.
- **[Explicação: Execução Durável](../explanation/expl-durable-execution.md)**: Análise aprofundada de como o Vox rastreia a segurança de replay e garante a idempotência de efeitos colaterais.
- **[Contrato de Diário de Fluxo de Trabalho Durável v1](../adr/019-durable-workflow-journal-contract-v1.md)**: O ADR que determina o formato de armazenamento e as restrições impostas às máquinas de estado compiladas.
