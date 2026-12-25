---
title: "操作指南：优雅地处理错误"
description: "学习 Vox 错误管理的最佳实践，以构建健壮的应用程序。"
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---
# 操作指南：优雅地处理错误

学习 Vox 中错误管理的最佳实践，以构建健壮、容错的应用程序。

## 1. `Result` 类型

对于可能失败的操作，Vox 使用函数式 `Result[T, E]` 类型，而不是标准异常。

```vox
fn find_user(id: str) to Result[str] {
    if id is "" {
        return Error("Invalid ID")
    }
    return Ok(id)
}
```

## 2. 使用 `?` 运算符

`?` 运算符提供了便捷的错误传播方式。如果表达式的求值结果为 `Error`，则所在函数会立即返回该错误。

```vox
fn process_order(id: str) to Result[bool] {
    let user = find_user(id)?
    // `check_balance` might also return a Result
    // let balance = check_balance(user)?
    return Ok(true)
}
```

## 3. 错误处理

Vox 允许你使用穷尽模式匹配直接处理 `Result` 类型。（UI 中的错误显示在 islands 教程中介绍。）

```vox
fn describe_user(id: str) to str {
    let result = find_user(id)

    return match result {
        Ok(user)   => "Found: " + user
        Error(msg) => "Failed: " + msg
    }
}
```

## 4. 使用 `Result[T, E]` 转换错误

你可以使用显式模式匹配或辅助包装器来转换结果。

```vox
fn get_user_name(id: str) to Result[str] {
    return match find_user(id) {
        Ok(user) => Ok(user)
        Error(e) => Error("User fetch failed: " + e)
    }
}
```

## 5. 使用 `@require` 的前置条件

为确保不变量安全（在构造值之前必须成立的断言），请在构造函数上使用 `@require` 装饰器。

```vox
type Adult {
    name: str
    age: int
}

@require(age >= 18)
fn create_adult(name: str, age: int) to Adult {
    return { name: name, age: age }
}
```

如果在实例化期间条件不满足，则会触发 panic（若在可失败的构造函数上下文中使用，则返回错误）。

---

## 最佳实践

1. **尽早向上传递 Result**：始终向上传递 `Result` 类型，而不是在生产环境的 Web 路由中尝试调用 `unwrap()` 或引发 panic。
2. **为错误添加上下文**：使用 `.map_err()` 为底层错误添加上下文（例如，“数据库错误” -> “保存用户失败”）。
3. **使用 `?` 控制流程**：`?` 运算符是在处理可能失败的情况时保持“正常路径”的首选方式。

---

## 摘要
- 对可能优雅失败的操作使用 `Result`。
- 使用 `?` 轻松将 `Error` 沿调用栈向上传播。
- 使用 `match` 块进行模式匹配，以安全地解包并检查各个分支。

## 相关
- [语言语法](../reference/ref-syntax.md) — `match` 和 `?` 的语法。
- [持久化工作流](../tutorials/tut-workflow-durability.md) — 长时间运行任务中的自动错误恢复。
