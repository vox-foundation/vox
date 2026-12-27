---
title: "操作指南：数据库层"
description: "如何使用 Vox 的集成数据库层执行 CRUD 操作、类型安全查询和索引。"
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---

# 操作指南：使用数据库层

Vox 采用名为 Codex 的统一存储范式，该范式可编译为类型安全的 SQLite 数据库模式和 Rust 结构体。你永远不需要编写原始迁移；它们会根据你的文件结构确定性地派生。

## 定义表

任何使用 `table` 关键字声明的类型结构体都会成为持久化数据库实体。

```vox
table Note {
    title: str
    content: str
}
```

### 建立索引以提升性能

为了加快大型数据集上的查找速度，请使用 `index` 关键字。Vox 会确定最佳存储引擎（B-Tree 或 Hash）并自动生成 SQL。

```vox
table Team {
    name: str
}

table User {
    email: str
    team_id: Id[Team]
}

// Index: speeds up email lookups
index User.unique_email on (email)

// Composite index: speeds up filtered team lookups
index User.by_team on (team_id, email)
```

> [!TIP]
> 如果计划频繁对外键（如 `Id[T]`）进行筛选或连接，请始终为其建立索引。

## 基本 CRUD 访问器

内置的 `db` 模块使用代码生成，为你所有的 `table` 类型注入静态类型访问器。

- **创建**：
  ```vox
  table Task {
      title: str
      done: bool
      priority: int
      owner: str
  }

  mutation create_task() to Result[int] {
      let new_id = db.Task.insert({
          title: "Clean desk",
          done: false,
          priority: 1,
          owner: "alice"
      })?
      return Ok(new_id)
  }
  ```
- **读取**：
  ```vox
  query read_task(task_id: int) to Result[str] {
      let found = db.Task.find(task_id)?
      return match found {
          Some(t) => Ok(t.title)
          None    => Ok("Not found")
      }
  }
  ```
- **更新**：
  ```vox
  mutation mark_task_done(task_id: int) to Result[Unit] {
      db.Task.update(task_id, {
          title: "Clean desk",
          done: true,
          priority: 1,
          owner: "alice"
      })?
      return Ok(Unit)
  }
  ```
- **删除**：
  ```vox
  mutation remove_task(task_id: int) to Result[Unit] {
      db.Task.delete(task_id)?
      return Ok(Unit)
  }
  ```

## 高级过滤

使用 Vox 的精确字面量查询替代原始字符串插值，以避免注入攻击。

// 获取简单的精确匹配参数
```vox
query tasks_for_alice() to Result[int] {
    let alice_tasks = db.Task.filter({ owner: "alice" })?
    return Ok(len(alice_tasks))
}
```

// 高级谓词-对象查询
```vox
query urgent_open_tasks() to Result[int] {
    let urgent_tasks = db.Task.where({ priority: 10, done: false })?
    return Ok(len(urgent_tasks))
}
```

### 查询链

你可以通过链式调用来应用限制、进行多字段排序，以及选择特定的字段投影。

```vox
query top_priority_feed() to Result[int] {
    let feed = db.Task.where({ done: false }).order_by("priority", "desc").limit(10)?
    return Ok(len(feed))
}
```

## 使用 `query` 和 `mutation` 保护读写

出于安全考虑，应尽量避免将 `db.*` 调用直接暴露给 UI 孤岛或智能体。相反，请将数据库交互封装在 `query`（只读）和 `mutation`（允许写入）函数中。

编译器会验证 `query` 函数不包含 `.insert`、`.update` 或 `.delete` 操作。

### 使用 `mutation` 实现事务完整性

每个使用 `mutation` 声明的函数都会自动包裹在数据库事务中。如果该函数返回 `Error` 或发生 panic，事务将被回滚。

```vox
table Account {
    balance: int
}

mutation transfer_funds(from_id: int, to_id: int, amount: int) to Result[Unit] {
    db.Account.update(from_id, { balance: 100 - amount })?
    db.Account.update(to_id, { balance: 100 + amount })?
    return Ok(Unit)
}
```

在底层，它使用 `Codex::transaction` 来确保跨本地 SQLite 或分布式 Turso 网格的 ACID 合规性。


## 计数与聚合行

与其退回到原始 SQL（HIR 验证器会拒绝它以防止注入和模式漂移），不如使用类型化集合辅助方法，例如 `.count()` 或 `.all()`：

```vox
query total_task_count() to Result[int] {
    let total = db.Task.count()?
    return Ok(total)
}
```

## 关于 Codex 的说明

运行 `vox-run` 时，底层数据源是 Local Codex Store（磁盘上的嵌入式 SQLite 引擎）。对于企业级编排和 Populi GPU 网格，该数据库会动态无缝地升级至 Turso 云同步集群，而无需对你的 `.vox` 模式定义做任何更改！

---

**相关主题**：
- [参考：数据库接口](../reference/ref-db-surface.md)
- [教程：你的第一个应用](../tutorials/tut-first-app.md)
