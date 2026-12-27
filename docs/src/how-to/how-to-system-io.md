---
title: "How-To: System I/O and Capabilities"
description: "How to safely interact with filesystems and network endpoints."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
code_anchors:
  - "crates/vox-compiler/src/lib.rs"
  - "examples/golden/type_system.vox"
---

# How-To: System I/O

Vox code natively compiles into isolated WASI execution bounded containers or strict actor channels. System IO (disk reading/writing, network fetching) runs under the `std.fs` and `std.http` global contexts.

> [!IMPORTANT]
> Aspirational `@task` sandboxes or untrusted LLM code generated at runtime may have explicit prohibitions against invoking arbitrary `std.fs` or `std.http` targets. See [Explanation: Capabilities](../explanation/expl-capabilities.md).

## Reading and Writing Files

The `std.fs` package treats operations as inherently failable (returning `Result`).

```vox
import std.fs

fn process_log() to Result[Unit] {
    let contents = fs.read("/var/logs/app.log")?
    
    if len(contents) > 1000 {
        fs.write("/var/logs/app-archive.log", contents)?
        fs.write("/var/logs/app.log", "")?
    }
    
    return Ok(Unit)
}
```

## External Network Requests

Vox uses `std.http` to generate outbound JSON API requests, translating directly to `reqwest` instances under the hood.

```vox
fn query_weather(city: str) to Result[str] {
    let endpoint = "https://api.weather.com/v1/" + city
    let response = std.http.get_text(endpoint)?
    return Ok(response)
}
```

If you are posting complex ADT models, serialize them safely across the JSON integration boundary.

```vox
fn publish_event(topic: str, payload: str) to Result[Unit] {
    let body = "{\"topic\":\"" + topic + "\",\"message\":\"" + payload + "\"}"
    let res = std.http.post_json("https://webhook.site/abc", body)?
    assert(res is "200 OK")
    return Ok(Unit)
}
```

## Handling Errors Gracefully

Always surface the `Result` type rather than attempting to `unwrap()` or panic inside production web routes, to allow the framework to map the error to a correct HTTP 500 equivalent.

## Live Reference (Auto-Synced)

<!-- openwiki:auto:start id="crate-overview:vox-bounded-fs" -->
- **Crate:** `vox-bounded-fs` · **Layer:** `L1` · **Kind:** `library` · **Manifest:** [`crates/vox-bounded-fs/Cargo.toml`](../../../crates/vox-bounded-fs/Cargo.toml) · **API:** [`vox-bounded-fs`](../api/vox-bounded-fs.generated.md)
- **Description:** Sandboxed, bounded filesystem operations from the Vox project.

| Kind | Symbol | Source Anchor |
|---|---|---|
| `fn` | `max_file_bytes_hint` | [`crates/vox-bounded-fs/src/lib.rs#L16-L18`](../../../crates/vox-bounded-fs/src/lib.rs#L16-L18) |
| `fn` | `read_utf8_path_capped` | [`crates/vox-bounded-fs/src/lib.rs#L21-L35`](../../../crates/vox-bounded-fs/src/lib.rs#L21-L35) |
| `fn` | `normalize_text` | [`crates/vox-bounded-fs/src/lib.rs#L42-L63`](../../../crates/vox-bounded-fs/src/lib.rs#L42-L63) |
| `fn` | `read_utf8_path_capped_or_empty` | [`crates/vox-bounded-fs/src/lib.rs#L67-L69`](../../../crates/vox-bounded-fs/src/lib.rs#L67-L69) |
| `fn` | `read_utf8_path_capped_opt` | [`crates/vox-bounded-fs/src/lib.rs#L73-L75`](../../../crates/vox-bounded-fs/src/lib.rs#L73-L75) |
| `fn` | `read_utf8_path_capped_async` | [`crates/vox-bounded-fs/src/lib.rs#L79-L84`](../../../crates/vox-bounded-fs/src/lib.rs#L79-L84) |
<!-- openwiki:auto:end -->
