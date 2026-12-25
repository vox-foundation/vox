//! Compile a caller-supplied JSON Schema into a Lark grammar (llguidance input).
//!
//! Supports `type`, `enum`/`const`, `properties`/`required`, `items`, `minItems`/`maxItems`,
//! `anyOf`/`oneOf` and local `$ref` (including recursive ones). Unsupported structural
//! keywords (`allOf`, `not`, remote `$ref`) are rejected so callers never get a looser grammar
//! than they asked for.
// ponytail: `pattern`/`format`/numeric bounds are not enforced; properties are emitted in
// schema order (no permutation); an optional first property is treated as required.

use std::collections::HashMap;

use serde_json::{Map, Value};

struct Ctx<'a> {
    root: &'a Value,
    refs: HashMap<String, String>,
    rules: Vec<String>,
}

const PREAMBLE: &str = r#"%ignore /[ \t\r\n]+/
string: /"([^"\\]|\\.)*"/
number: /-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?/
integer: /-?(0|[1-9][0-9]*)/
boolean: "true" | "false"
null: "null"
any_value: string | number | boolean | null | any_obj | any_arr
any_obj: "{" [string ":" any_value ("," string ":" any_value)*] "}"
any_arr: "[" [any_value ("," any_value)*] "]"
"#;

/// Compile `schema` into a self-contained Lark grammar whose `start` accepts exactly its documents.
pub fn compile_json_schema_to_lark(schema: &Value) -> Result<String, String> {
    let mut cx = Ctx {
        root: schema,
        refs: HashMap::new(),
        rules: Vec::new(),
    };
    let top = cx.node(schema)?;
    let mut out = format!("// Compiled from caller JSON Schema\nstart: {top}\n");
    for r in &cx.rules {
        out.push_str(r);
        out.push('\n');
    }
    out.push_str(PREAMBLE);
    Ok(out)
}

/// Lark string literal matching exactly the text `s`.
fn lit(s: &str) -> String {
    serde_json::to_string(s).expect("string serializes")
}

impl Ctx<'_> {
    fn node(&mut self, n: &Value) -> Result<String, String> {
        let Some(m) = n.as_object() else {
            return if n.as_bool() == Some(false) {
                Err("schema `false` accepts nothing".into())
            } else {
                Ok("any_value".into())
            };
        };
        for k in ["allOf", "not", "if", "patternProperties"] {
            if m.contains_key(k) {
                return Err(format!("unsupported schema keyword `{k}`"));
            }
        }
        if let Some(r) = m.get("$ref").and_then(Value::as_str) {
            if let Some(name) = self.refs.get(r) {
                return Ok(name.clone());
            }
            let ptr = r
                .strip_prefix('#')
                .ok_or_else(|| format!("remote $ref `{r}`"))?;
            let target = if ptr.is_empty() {
                Some(self.root)
            } else {
                self.root.pointer(ptr)
            }
            .ok_or_else(|| format!("unresolved $ref `{r}`"))?;
            let name = format!("ref_{}", self.refs.len());
            self.refs.insert(r.to_string(), name.clone());
            let body = self.node(target)?;
            self.rules.push(format!("{name}: {body}"));
            return Ok(name);
        }
        if let Some(c) = m.get("const") {
            return Ok(lit(&c.to_string()));
        }
        if let Some(e) = m.get("enum").and_then(Value::as_array) {
            if e.is_empty() {
                return Err("empty enum".into());
            }
            let alts: Vec<String> = e.iter().map(|v| lit(&v.to_string())).collect();
            return Ok(format!("({})", alts.join(" | ")));
        }
        for k in ["anyOf", "oneOf"] {
            if let Some(alts) = m.get(k).and_then(Value::as_array) {
                let parts = alts
                    .iter()
                    .map(|a| self.node(a))
                    .collect::<Result<Vec<_>, _>>()?;
                return Ok(format!("({})", parts.join(" | ")));
            }
        }
        match m.get("type") {
            Some(Value::Array(ts)) => {
                let parts = ts
                    .iter()
                    .map(|t| self.typed(t.as_str().unwrap_or_default(), m))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(format!("({})", parts.join(" | ")))
            }
            Some(Value::String(t)) => self.typed(t, m),
            _ if m.contains_key("properties") => self.typed("object", m),
            _ if m.contains_key("items") => self.typed("array", m),
            _ => Ok("any_value".into()),
        }
    }

    fn typed(&mut self, t: &str, m: &Map<String, Value>) -> Result<String, String> {
        match t {
            "string" | "number" | "integer" | "boolean" | "null" => Ok(t.into()),
            "object" => self.object(m),
            "array" => self.array(m),
            other => Err(format!("unsupported type `{other}`")),
        }
    }

    fn object(&mut self, m: &Map<String, Value>) -> Result<String, String> {
        let Some(props) = m.get("properties").and_then(Value::as_object) else {
            return Ok("any_obj".into());
        };
        let required: Vec<&str> = m
            .get("required")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let mut body = String::new();
        for (k, v) in props {
            let pair = format!("{} \":\" {}", lit(&lit(k)), self.node(v)?);
            if body.is_empty() {
                body = pair;
            } else if required.contains(&k.as_str()) {
                body = format!("{body} \",\" {pair}");
            } else {
                body = format!("{body} [\",\" {pair}]");
            }
        }
        Ok(format!("(\"{{\" {body} \"}}\")"))
    }

    fn array(&mut self, m: &Map<String, Value>) -> Result<String, String> {
        let it = match m.get("items") {
            Some(i) => self.node(i)?,
            None => "any_value".into(),
        };
        let min = m.get("minItems").and_then(Value::as_u64).unwrap_or(0);
        let max = m.get("maxItems").and_then(Value::as_u64);
        if max == Some(0) {
            return Ok("(\"[\" \"]\")".into());
        }
        if max.is_some_and(|x| x < min) {
            return Err("maxItems < minItems".into());
        }
        let first = min.max(1);
        let rest = match max {
            Some(x) => format!("(\",\" {it}) ~ {}..{}", first - 1, x - 1),
            None => format!("(\",\" {it}) ~ {} (\",\" {it})*", first - 1),
        };
        let seq = format!("{it} {rest}");
        Ok(if min == 0 {
            format!("(\"[\" [{seq}] \"]\")")
        } else {
            format!("(\"[\" {seq} \"]\")")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn compiles_object_array_bounds_and_recursive_ref() {
        let g = compile_json_schema_to_lark(&json!({
            "$ref": "#/$defs/N",
            "$defs": { "N": { "type": "object",
                "properties": { "kind": {"const": "n"},
                                "tags": {"type":"array","items":{"type":"string"},"minItems":1,"maxItems":3},
                                "child": {"$ref": "#/$defs/N"} },
                "required": ["kind", "tags"] } }
        }))
        .unwrap();
        assert!(g.contains("start: ref_0"), "{g}");
        assert!(g.contains("~ 0..2"), "{g}");
        assert!(g.contains("[\",\" \"\\\"child\\\"\" \":\" ref_0]"), "{g}");
    }

    #[test]
    fn rejects_unsupported_keyword() {
        assert!(compile_json_schema_to_lark(&json!({"allOf": []})).is_err());
    }
}
