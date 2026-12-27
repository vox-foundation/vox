---
title: "操作指南：测试你的逻辑"
description: "使用 Vox 编写自动化测试用例。"
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---
# 操作指南：测试你的逻辑

了解如何使用内置测试运行器为你的 Vox 应用程序编写和运行自动化测试。

## 1. 编写单元测试

使用 `@test` 装饰器将函数标记为测试用例。这些函数可以通过 `vox test` 命令运行。

```vox
@test 
fn test_addition() to Unit {
    assert(1 + 1 is 2)
}
```

## 2. 手写初始化辅助函数（夹具）

相比于语言层面的魔法，Vox 鼓励使用简单、普通的函数来编写可在测试用例之间复用的初始化逻辑。

```vox
type TestFixture {
    seed_value: int
}

fn setup_mock_db() to TestFixture {
    return { seed_value: 1 }
}

@test
fn test_query() to Unit {
    let db_ctx = setup_mock_db()
    assert(db_ctx.seed_value is 1)
}
```

> [!WARNING]
> 历史装饰器 `@fixture` 和 `@mock` 被视为愿景性设计。请改用标准辅助函数进行状态设置。

## 3. 使用 `@forall` 编写属性

Vox 支持基于属性的测试。测试运行器会为你的函数生成随机输入，以查找断言失败的边界情况。

```vox
@forall
fn test_addition_commutative(a: int, b: int) to Unit {
    assert(a + b is b + a)
}
```

## 4. 使用 `@fuzz` 进行模糊测试

为了进行更深入的安全性和稳定性测试，`@fuzz` 装饰器使用项目原生的基于 LLVM 的模糊测试器来探索非法执行路径。

```vox
@fuzz
fn fuzz_parser(input: str) to Unit {
    let _result = std.json.parse(input) // Fuzzer tries to crash this
}
```

## 5. 运行测试与输出格式

使用 `vox test` 命令执行你的套件。

```bash
vox test src/
```

**输出示例**：
```text
[PASS] tests::test_addition (1.2ms)
[PASS] tests::test_addition_commutative (100 iterations)
[FAIL] tests::fuzz_parser
       > Reason: Panic at core.vox:120 (division by zero)
       > Input: "{"a": 0}"
```

## 摘要
- 使用 `@test` 进行标准单元测试。
- 使用 `@forall` 进行基于属性的数据验证。
- 使用 `@fuzz` 进行安全性和抗崩溃能力测试。
- 显式编写用作前置设置、夹具和模拟的标准函数。
- 运行 `vox test <path>` 以执行带有 `@test` 标记的块。

## 相关
- [CLI 参考](../reference/cli.md) — `vox test` 标志和配置。
- [持久化工作流](../tutorials/tut-workflow-durability.md) — 理解可测试的工作流。
