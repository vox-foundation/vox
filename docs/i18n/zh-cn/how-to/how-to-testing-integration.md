---
title: "操作指南：测试集成"
description: "如何使用内置测试框架为 Vox 函数、工作流和 UI 组织测试。"
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---

# 操作指南：测试集成

Vox 中的测试侧重于使用 `@test` 装饰器的单元测试和有界集成测试（有关基本单元测试结构，请参阅[操作指南：单元测试](how-to-unit-test.md)）。请注意，旧版 `@mock` 和 `@fixture` 功能已被移除，或被列入 v0.3 的愿景范围。

## 组织测试

任何带有 `@test` 注解的函数都会在 `vox test` 调用期间执行。全局内置的 `assert` 用于评估条件。

```vox
fn calculate_total(subtotal: int, tax: int) to int {
    return subtotal + tax
}

@test
fn test_calculate_total() to Unit {
    let result = calculate_total(100, 10)
    assert(result is 110)
}
```

## 测试 `Result` 返回值

测试返回 `Result[T, E]` 的函数时，通常使用 `match` 来断言正确的执行分支。

```vox
table Task {
    title: str
    owner: str
}

@test
fn test_database_insert_validation() to Unit {
    let invalid_data = { title: "", owner: "alice" }
    
    // Assuming db.Task.insert has a length requirement on title
    match db.Task.insert(invalid_data) {
        Ok(_) => assert(false) // Should fail
        Error(_) => assert(true) // Expected
    }
}
```

## 测试异步工作流

从测试者的角度来看，工作流和活动会按顺序同步求值，因为执行上下文会一直阻塞，直到工作流结束或达到检查点限制。

```vox
workflow process_order(customer: str, amount: int) to Result[str] {
    if amount <= 0 {
        return Error("Invalid amount")
    }
    return Ok("tx_" + customer)
}

@test
fn test_order_workflow() to Unit {
    // Run the workflow natively
    let result = process_order("alice", 500)

    match result {
        Ok(tx) => assert(len(tx) > 0)
        Error(_) => assert(false)
    }
}
```

## 运行测试

Execute all tests in the workspace {

```bash
vox test
```

执行针对特定模块的测试：

```bash
vox test src/domain/tasks.vox
```

你可以通过 V0.3 编译器流水线输出的标准错误堆栈跟踪查看具体的失败信息。
