---
title: "ハウツー: データベース層"
description: "Voxの統合データベースレイヤーを使用して、CRUD操作、型安全なクエリ、インデックス作成を行う方法。"
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---

# ハウツー: データベースレイヤーを使用する

Vox は Codex と呼ばれる統合ストレージパラダイムを採用しており、これは型安全な SQLite データベーススキーマと Rust 構造体にコンパイルされます。生のマイグレーションを記述する必要はありません。マイグレーションはファイル構造から決定論的に導出されます。

## テーブルの定義

`table` キーワードで宣言された type 構造体は、すべて永続的なデータベースエンティティになります。

```vox
table Note {
    title: str
    content: str
}
```

### パフォーマンスのためのインデックス作成

大規模なデータセットでの検索を高速化するには、`index` キーワードを使用します。Voxは最適なストレージエンジン（B-TreeまたはHash）を決定し、SQLを自動的に生成します。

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
> 頻繁にフィルタリングや結合を行う予定がある場合は、外部キー（`Id[T]` など）に必ずインデックスを作成してください。

## 基本的な CRUD アクセサ

組み込みの `db` モジュールは、コード生成を使用してすべての `table` 型に対して静的型付けされたアクセサを注入します。

- **作成**:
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
- **読み取り**:
  ```vox
  query read_task(task_id: int) to Result[str] {
      let found = db.Task.find(task_id)?
      return match found {
          Some(t) => Ok(t.title)
          None    => Ok("Not found")
      }
  }
  ```
- **更新**:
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
- **削除**:
  ```vox
  mutation remove_task(task_id: int) to Result[Unit] {
      db.Task.delete(task_id)?
      return Ok(Unit)
  }
  ```

## 高度なフィルタリング

インジェクション攻撃を回避するため、生の文字列補間の代わりにVoxの厳密なリテラルクエリを使用してください。

// 単純な完全一致パラメータを取得
```vox
query tasks_for_alice() to Result[int] {
    let alice_tasks = db.Task.filter({ owner: "alice" })?
    return Ok(len(alice_tasks))
}
```

// 高度な述語-目的語クエリ
```vox
query urgent_open_tasks() to Result[int] {
    let urgent_tasks = db.Task.where({ priority: 10, done: false })?
    return Ok(len(urgent_tasks))
}
```

### クエリチェーン

チェーンすることで、制限や複数フィールドによる並べ替えを適用したり、特定のフィールド射影を選択したりできます。

```vox
query top_priority_feed() to Result[int] {
    let feed = db.Task.where({ done: false }).order_by("priority", "desc").limit(10)?
    return Ok(len(feed))
}
```

## `query` と `mutation` による読み取り/書き込みの保護

セキュリティ上、`db.*` 呼び出しを UI アイランドやエージェントに直接公開することは原則として避けるべきです。代わりに、データベース操作を `query`（読み取り専用）および `mutation`（書き込み可能）関数でラップしてください。

コンパイラは、`query` 関数に `.insert`、`.update`、または `.delete` 操作が含まれていないことを検証します。

### `mutation` によるトランザクション整合性

`mutation` で宣言されたすべての関数は、自動的にデータベーストランザクションでラップされます。関数が `Error` を返すかパニックした場合、トランザクションはロールバックされます。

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

内部的には、`Codex::transaction` を使用して、ローカルの SQLite または分散 Turso メッシュ全体で ACID 準拠を保証します。


## 行のカウントと集計

生の SQL に落とす代わりに（インジェクションやスキーマドリフトを防ぐため、HIR バリデータはこれを拒否します）、`.count()` や `.all()` のような型付きコレクションヘルパーを使用してください：

```vox
query total_task_count() to Result[int] {
    let total = db.Task.count()?
    return Ok(total)
}
```

## Codex に関する注記

`vox-run` の実行時、バックエンドのデータソースは Local Codex Store（ディスク上の組み込み SQLite エンジン）です。エンタープライズ向けのオーケストレーションや Populi GPU メッシュでは、`.vox` スキーマ定義を一切変更することなく、データベースが動的かつシームレスに Turso クラウド同期クラスターへ昇格します！

---

**関連トピック**:
- [リファレンス: データベースサーフェス](../reference/ref-db-surface.md)
- [チュートリアル: 初めてのアプリ](../tutorials/tut-first-app.md)
