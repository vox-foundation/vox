use super::shell_stdlib::{
    interp_csv_parse, interp_csv_parse_records, interp_csv_render, interp_fs_list_dir_detailed,
    interp_fs_stat, interp_io_open, interp_io_save, interp_io_serialize,
    interp_process_run_capture_json, interp_process_run_capture_lines, interp_toml_parse,
    interp_toml_render, interp_yaml_parse, interp_yaml_render,
};
use super::value::VoxValue;
use secrecy::ExposeSecret;
use std::rc::Rc;
use std::sync::Mutex;
#[cfg(test)]
use std::sync::atomic::{AtomicU32, Ordering};
use vox_config::timeouts::HTTP_REQUEST; // HTTP_REQUEST = 30s

static ENV_MUTEX: Mutex<()> = Mutex::new(());

/// Drain and run queued `process.register_exit_command` entries.
/// The queue lives on [`crate::eval::Interpreter::exit_commands`]; the
/// process-global OnceLock is gone so a denied register cannot enqueue.
/// Task 6 installs the signal handler from `run_interp` only.
pub(crate) fn flush_exit_command_list(cmds: &mut Vec<(String, Vec<String>)>) {
    for (cmd, args) in cmds.drain(..) {
        let mut c = std::process::Command::new(&cmd);
        c.args(args);
        let _ = c.status();
    }
}

/// `["KEY=value", ...]` from a `process.run_ex` / `run_capture_ex` env argument, matching
/// `vox_actor_runtime::builtins::vox_process_run_capture_ex` in compiled scripts.
fn apply_env_pairs(cmd: &mut std::process::Command, env: Option<VoxValue>) {
    let Some(VoxValue::List(pairs)) = env else {
        return;
    };
    for pair in pairs.iter() {
        if let VoxValue::Str(pair) = pair
            && let Some((k, v)) = pair.split_once('=')
            && !k.is_empty()
        {
            cmd.env(k, v);
        }
    }
}

fn voxvalue_as_table_str(v: &VoxValue) -> Option<Vec<Vec<String>>> {
    let VoxValue::List(rows) = v else {
        return None;
    };
    let mut out = Vec::new();
    for row in rows.iter() {
        let VoxValue::List(cells) = row else {
            return None;
        };
        let mut line = Vec::new();
        for c in cells.iter() {
            let VoxValue::Str(s) = c else {
                return None;
            };
            line.push(s.to_string());
        }
        out.push(line);
    }
    Some(out)
}

/// Dispatch a method call on a runtime value. Returns `None` if the method is
/// not known — callers should surface a user-visible `MethodNotFound` error.
/// Build a Tagged "Match" value from regex captures: field `i` is capture group
/// `i` (group 0 = full match) as a Str, or Null if that group did not participate.
/// `Match.group(i)` reads these back. Used by the interp Regex value type.
fn build_match_value(caps: &regex::Captures) -> VoxValue {
    let groups: Vec<VoxValue> = (0..caps.len())
        .map(|i| match caps.get(i) {
            Some(m) => VoxValue::Str(m.as_str().to_string().into()),
            None => VoxValue::Null,
        })
        .collect();
    VoxValue::Tagged {
        name: "Match".to_string(),
        fields: groups,
    }
}

/// Path-taking `fs` methods and whether they write. Aliases are listed
/// separately so an unknown spelling cannot slip past the default-deny.
const FS_PATH_METHODS: &[(&str, bool)] = &[
    ("read", false),
    ("read_file", false),
    ("read_to_string", false),
    ("read_bytes", false),
    ("canonicalize", false),
    ("write", true),
    ("write_file", true),
    ("write_to_file", true),
    ("exists", false),
    ("is_file", false),
    ("is_dir", false),
    ("stat", false),
    ("list_dir", false),
    ("list_dir_detailed", false),
    ("walk", false),
    ("list_recursive", false),
    ("remove", true),
    ("remove_dir_all", true),
    ("mkdir", true),
];

fn fs_unscoped(caps: &crate::eval::caps::CapabilitySet) -> bool {
    caps.allows_namespace("fs")
        && caps.allows_path(std::path::Path::new("/"), true)
        && caps.allows_path(std::path::Path::new("/"), false)
}

fn resolve_through_existing_ancestor(p: &std::path::Path) -> Option<std::path::PathBuf> {
    let mut current = if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir().ok()?.join(p)
    };
    let mut suffix = Vec::new();
    while !current.exists() {
        suffix.push(current.file_name()?.to_os_string());
        if !current.pop() {
            return None;
        }
    }
    let mut resolved = std::fs::canonicalize(current).ok()?;
    for component in suffix.into_iter().rev() {
        resolved.push(component);
    }
    Some(resolved)
}

fn fs_resolve_allowed(
    caps: &crate::eval::caps::CapabilitySet,
    raw: &str,
    write: bool,
) -> Option<std::path::PathBuf> {
    if raw.is_empty() {
        return None;
    }
    let p = std::path::Path::new(raw);
    if p.components()
        .any(|component| component == std::path::Component::ParentDir)
    {
        return None;
    }
    // A write needs a named target: writing `.` or `/` must not degrade to the
    // parent directory. A read of `.` is the CWD and is scoped like any path below.
    if write && p.file_name().is_none() {
        return None;
    }
    if fs_unscoped(caps) {
        return Some(if p.is_absolute() {
            p.to_path_buf()
        } else {
            std::env::current_dir().ok()?.join(p)
        });
    }
    let canon = match std::fs::canonicalize(p) {
        Ok(cp) => cp,
        Err(_) => resolve_through_existing_ancestor(p)?,
    };
    caps.allows_path(&canon, write).then_some(canon)
}

fn missing_path_components(path: &std::path::Path) -> usize {
    let mut missing = 0;
    let mut current = Some(path);
    while let Some(component) = current {
        if component.exists() {
            break;
        }
        missing += 1;
        current = component.parent();
    }
    missing
}

fn glob_dir_prefix(pat: &str) -> Option<&str> {
    let cut = pat.find(['*', '?', '[']).unwrap_or(pat.len());
    let prefix = &pat[..cut];
    let dir = prefix
        .rsplit_once(['/', '\\'])
        .map(|(d, _)| d)
        .unwrap_or(".");
    if dir.split(['/', '\\']).any(|c| c == "..") {
        return None;
    }
    Some(dir)
}

fn rewrite_path_arg(
    caps: &crate::eval::caps::CapabilitySet,
    args: Vec<VoxValue>,
    method: &str,
    write: bool,
) -> Option<Vec<VoxValue>> {
    match args.first() {
        Some(VoxValue::Str(raw)) => {
            let resolved = fs_resolve_allowed(caps, raw, write)?;
            let mut out = args;
            out[0] = VoxValue::Str(resolved.to_string_lossy().into_owned().into());
            Some(out)
        }
        _ if method == "list_dir" => {
            let resolved = fs_resolve_allowed(caps, ".", write)?;
            Some(vec![VoxValue::Str(
                resolved.to_string_lossy().into_owned().into(),
            )])
        }
        _ => Some(args),
    }
}

pub fn call_builtin_method(
    obj: &VoxValue,
    method: &str,
    args: Vec<VoxValue>,
    caps: &crate::eval::caps::CapabilitySet,
    mut fs_quota: Option<&mut crate::eval::FsQuota>,
) -> Option<VoxValue> {
    // ── Json leaf coercion on scalar receivers ─────────────────────────
    // Json values flow through Vox as plain scalars (a JSON string is
    // VoxValue::Str, a JSON number is Int/Float, etc.). The strict-Option
    // leaf accessors (`as_str`, `as_int`, ...) need to work uniformly on
    // any scalar so chains like `data.get("k").and_then(fn(j) { j.as_str() })`
    // resolve cleanly regardless of the actual JSON shape. Per RFC
    // json-ergonomics-rfc-2026-05-23 §4.3: None on wrong-type or null.
    match method {
        "as_str" => {
            return Some(VoxValue::Option(match obj {
                VoxValue::Str(s) => Some(Box::new(VoxValue::Str(s.clone()))),
                _ => None,
            }));
        }
        "as_int" => {
            return Some(VoxValue::Option(match obj {
                VoxValue::Int(i) => Some(Box::new(VoxValue::Int(*i))),
                VoxValue::Float(f) => Some(Box::new(VoxValue::Int(*f as i64))),
                _ => None,
            }));
        }
        "as_float" => {
            return Some(VoxValue::Option(match obj {
                VoxValue::Float(f) => Some(Box::new(VoxValue::Float(*f))),
                VoxValue::Int(i) => Some(Box::new(VoxValue::Float(*i as f64))),
                _ => None,
            }));
        }
        "as_bool" => {
            return Some(VoxValue::Option(match obj {
                VoxValue::Bool(b) => Some(Box::new(VoxValue::Bool(*b))),
                _ => None,
            }));
        }
        _ => {} // fall through to per-type dispatch below
    }

    // Compiled-regex value type: `std.regex.compile` returns a Tagged "Regex"; this
    // dispatches its matches/find/find_all and Match.group in the interpreter,
    // matching the typeck Regex/Match value-type contract (presence parity alone
    // could not catch this — a golden does `re.matches(s)`). Non-Regex/Match tagged
    // values fall through (args untouched).
    if let VoxValue::Tagged { name, fields } = obj {
        match (name.as_str(), method) {
            ("Regex", "matches") => {
                let pattern = match fields.first() {
                    Some(VoxValue::Str(p)) => p,
                    _ => return Some(VoxValue::Bool(false)),
                };
                let haystack = match args.first() {
                    Some(VoxValue::Str(s)) => s,
                    _ => return Some(VoxValue::Bool(false)),
                };
                return Some(VoxValue::Bool(
                    regex::Regex::new(pattern)
                        .map(|re| re.is_match(haystack))
                        .unwrap_or(false),
                ));
            }
            ("Regex", "find") => {
                let pattern = match fields.first() {
                    Some(VoxValue::Str(p)) => p,
                    _ => return Some(VoxValue::Option(None)),
                };
                let haystack = match args.first() {
                    Some(VoxValue::Str(s)) => s,
                    _ => return Some(VoxValue::Option(None)),
                };
                let re = match regex::Regex::new(pattern) {
                    Ok(re) => re,
                    Err(_) => return Some(VoxValue::Option(None)),
                };
                return Some(VoxValue::Option(
                    re.captures(haystack)
                        .map(|c| Box::new(build_match_value(&c))),
                ));
            }
            ("Regex", "find_all") => {
                let pattern = match fields.first() {
                    Some(VoxValue::Str(p)) => p,
                    _ => return Some(VoxValue::list(vec![])),
                };
                let haystack = match args.first() {
                    Some(VoxValue::Str(s)) => s,
                    _ => return Some(VoxValue::list(vec![])),
                };
                let re = match regex::Regex::new(pattern) {
                    Ok(re) => re,
                    Err(_) => return Some(VoxValue::list(vec![])),
                };
                return Some(VoxValue::list(
                    re.captures_iter(haystack)
                        .map(|c| build_match_value(&c))
                        .collect(),
                ));
            }
            ("Match", "group") => {
                let idx = match args.first() {
                    Some(VoxValue::Int(i)) => *i,
                    _ => return Some(VoxValue::Option(None)),
                };
                if idx < 0 {
                    return Some(VoxValue::Option(None));
                }
                return Some(match fields.get(idx as usize) {
                    Some(VoxValue::Str(s)) => {
                        VoxValue::Option(Some(Box::new(VoxValue::Str(s.clone()))))
                    }
                    _ => VoxValue::Option(None),
                });
            }
            _ => {}
        }
    }

    match obj {
        // ── compiled Regex (std.regex.compile) ────────────────────────
        VoxValue::Regex(re) => match method {
            "matches" | "is_match" => match args.first() {
                Some(VoxValue::Str(s)) => Some(VoxValue::Bool(re.is_match(s))),
                _ => Some(VoxValue::Bool(false)),
            },
            "find" => match args.first() {
                Some(VoxValue::Str(s)) => Some(VoxValue::Option(re.captures(s).map(|caps| {
                    let groups: Vec<core::option::Option<String>> = caps
                        .iter()
                        .map(|g| g.map(|m| m.as_str().to_string()))
                        .collect();
                    Box::new(VoxValue::Match(groups))
                }))),
                _ => Some(VoxValue::Option(None)),
            },
            "find_all" => match args.first() {
                Some(VoxValue::Str(s)) => {
                    let all: Vec<VoxValue> = re
                        .captures_iter(s)
                        .map(|caps| {
                            let groups: Vec<core::option::Option<String>> = caps
                                .iter()
                                .map(|g| g.map(|m| m.as_str().to_string()))
                                .collect();
                            VoxValue::Match(groups)
                        })
                        .collect();
                    Some(VoxValue::list(all))
                }
                _ => Some(VoxValue::list(vec![])),
            },
            _ => None,
        },
        // ── Regex Match (capture groups; group 0 = whole match) ───────
        VoxValue::Match(groups) => match method {
            "group" => {
                let idx = match args.first() {
                    Some(VoxValue::Int(i)) => *i as usize,
                    _ => return Some(VoxValue::Option(None)),
                };
                Some(VoxValue::Option(
                    groups
                        .get(idx)
                        .and_then(|g| g.clone())
                        .map(|s| Box::new(VoxValue::Str(s.into()))),
                ))
            }
            "groups" => Some(VoxValue::list(
                groups
                    .iter()
                    .map(|g| VoxValue::Str(g.clone().unwrap_or_default().into()))
                    .collect(),
            )),
            _ => None,
        },
        // ── List ──────────────────────────────────────────────────────
        VoxValue::List(v) => match method {
            "len" => Some(VoxValue::Int(v.len() as i64)),
            "is_empty" => Some(VoxValue::Bool(v.is_empty())),
            "push" => {
                let mut owned = v.to_vec();
                if let Some(val) = args.into_iter().next() {
                    owned.push(val);
                }
                Some(VoxValue::list(owned))
            }
            "pop" => {
                let mut owned = v.to_vec();
                let popped = owned.pop().unwrap_or(VoxValue::Null);
                Some(popped)
            }
            "get" => {
                let idx = args.into_iter().next()?;
                if let VoxValue::Int(i) = idx {
                    let val = v.get(i as usize).cloned().map(Box::new);
                    Some(VoxValue::Option(val))
                } else {
                    Some(VoxValue::Option(None))
                }
            }
            "first" => Some(VoxValue::Option(v.first().cloned().map(Box::new))),
            "last" => Some(VoxValue::Option(v.last().cloned().map(Box::new))),
            "contains" => {
                let target = args.into_iter().next().unwrap_or(VoxValue::Null);
                Some(VoxValue::Bool(v.contains(&target)))
            }
            // index(val) → int: first index of val, or -1 if absent.
            "index" | "find_index" => {
                let target = args.into_iter().next().unwrap_or(VoxValue::Null);
                let idx = v
                    .iter()
                    .position(|x| x == &target)
                    .map(|i| i as i64)
                    .unwrap_or(-1);
                Some(VoxValue::Int(idx))
            }
            // count(val) → int: number of occurrences.
            "count" => {
                let target = args.into_iter().next().unwrap_or(VoxValue::Null);
                let n = v.iter().filter(|x| *x == &target).count() as i64;
                Some(VoxValue::Int(n))
            }
            // extend(other) → List[T]: append all elements of other.
            "extend" => {
                let mut owned = v.to_vec();
                if let Some(VoxValue::List(other)) = args.into_iter().next() {
                    owned.extend(other.iter().cloned());
                }
                Some(VoxValue::list(owned))
            }
            // remove(val) → List[T]: new list with first occurrence of val removed.
            "remove" => {
                let target = args.into_iter().next().unwrap_or(VoxValue::Null);
                let mut owned = v.to_vec();
                if let Some(pos) = owned.iter().position(|x| x == &target) {
                    owned.remove(pos);
                }
                Some(VoxValue::list(owned))
            }
            // remove_at(i) → List[T]: new list without element at index i.
            "remove_at" => {
                let mut owned = v.to_vec();
                if let Some(VoxValue::Int(i)) = args.into_iter().next()
                    && i >= 0
                    && (i as usize) < owned.len()
                {
                    owned.remove(i as usize);
                }
                Some(VoxValue::list(owned))
            }
            // zip(other) → List[List[T]]: pairs of [a, b] elements.
            "zip" => {
                let other = match args.into_iter().next() {
                    Some(VoxValue::List(o)) => o,
                    _ => return Some(VoxValue::list(Vec::new())),
                };
                let pairs: Vec<VoxValue> = v
                    .iter()
                    .cloned()
                    .zip(other.iter().cloned())
                    .map(|(a, b)| VoxValue::list(vec![a, b]))
                    .collect();
                Some(VoxValue::list(pairs))
            }
            // enumerate() → List[List[T]]: [[0, a], [1, b], ...].
            "enumerate" => {
                let pairs: Vec<VoxValue> = v
                    .iter()
                    .cloned()
                    .enumerate()
                    .map(|(i, x)| VoxValue::list(vec![VoxValue::Int(i as i64), x]))
                    .collect();
                Some(VoxValue::list(pairs))
            }
            // slice(start, end?) → List[T]: sub-list from start to end (exclusive).
            "slice_list" => {
                let mut it = args.into_iter();
                let start = match it.next() {
                    Some(VoxValue::Int(i)) => i.max(0) as usize,
                    _ => 0,
                };
                let end = match it.next() {
                    Some(VoxValue::Int(i)) => i.min(v.len() as i64) as usize,
                    _ => v.len(),
                };
                let slice = v.get(start..end.min(v.len())).unwrap_or(&[]).to_vec();
                Some(VoxValue::list(slice))
            }
            "join" => {
                let sep = match args.into_iter().next() {
                    Some(VoxValue::Str(s)) => s,
                    _ => String::new().into(),
                };
                let strings: Vec<String> = v.iter().map(vox_value_display).collect();
                Some(VoxValue::Str(strings.join(&sep).into()))
            }
            "reverse" => {
                let mut owned = v.to_vec();
                owned.reverse();
                Some(VoxValue::list(owned))
            }
            "reversed" => {
                let mut owned = v.to_vec();
                owned.reverse();
                Some(VoxValue::list(owned))
            }
            "sorted" => {
                let mut owned = v.to_vec();
                owned.sort_by(vox_value_cmp);
                Some(VoxValue::list(owned))
            }
            "sum" => {
                let mut int_sum: i64 = 0;
                let mut float_sum: f64 = 0.0;
                let mut is_float = false;
                for item in v.iter() {
                    match item {
                        VoxValue::Int(n) => {
                            int_sum += n;
                            float_sum += *n as f64;
                        }
                        VoxValue::Float(f) => {
                            is_float = true;
                            float_sum += f;
                        }
                        _ => {}
                    }
                }
                if is_float {
                    Some(VoxValue::Float(float_sum))
                } else {
                    Some(VoxValue::Int(int_sum))
                }
            }
            "max" if args.is_empty() => {
                let result = v.iter().max_by(|a, b| vox_value_cmp(a, b)).cloned();
                Some(VoxValue::Option(result.map(Box::new)))
            }
            "min" if args.is_empty() => {
                let result = v.iter().min_by(|a, b| vox_value_cmp(a, b)).cloned();
                Some(VoxValue::Option(result.map(Box::new)))
            }
            "flatten" => {
                let mut flat = Vec::new();
                for item in v.iter() {
                    if let VoxValue::List(inner) = item {
                        flat.extend(inner.iter().cloned());
                    } else {
                        flat.push(item.clone());
                    }
                }
                Some(VoxValue::list(flat))
            }
            // Json-shaped arrays (`std.json.parse`, `std.csv.parse`, …) use these names in typecheck + native `VoxJson`.
            // Strict-Option API per json-ergonomics-rfc-2026-05-23.
            "length" => Some(VoxValue::Option(Some(Box::new(VoxValue::Int(
                v.len() as i64
            ))))),
            "at" => {
                let idx = match args.first().cloned() {
                    Some(VoxValue::Int(i)) => i,
                    _ => return Some(VoxValue::Option(None)),
                };
                if idx < 0 {
                    return Some(VoxValue::Option(None));
                }
                let i = idx as usize;
                match v.get(i) {
                    Some(el) => Some(VoxValue::Option(Some(Box::new(el.clone())))),
                    None => Some(VoxValue::Option(None)),
                }
            }
            "pointer" => {
                let path = match args.first() {
                    Some(VoxValue::Str(s)) => s.clone(),
                    _ => return Some(VoxValue::Option(None)),
                };
                let serde_val = vox_to_json(VoxValue::List(v.clone()));
                match serde_val.pointer(&path) {
                    Some(found) => {
                        Some(VoxValue::Option(Some(Box::new(json_to_vox(found.clone())))))
                    }
                    None => Some(VoxValue::Option(None)),
                }
            }
            "as_array" => Some(VoxValue::Option(Some(Box::new(VoxValue::List(v.clone()))))),
            "as_object" | "as_str" | "as_int" | "as_float" | "as_bool" => {
                Some(VoxValue::Option(None))
            }
            "is_null" => Some(VoxValue::Bool(false)),
            "has" => Some(VoxValue::Bool(false)),
            // Note: list's `get(int)` (line ~152) handles the int-indexed
            // case; the json-API `get(str)` doesn't apply on a list receiver.
            "keys" => Some(VoxValue::Option(None)),
            "to_string" => {
                let j = vox_to_json(VoxValue::List(v.clone()));
                Some(VoxValue::Str(
                    serde_json::to_string(&j).unwrap_or_default().into(),
                ))
            }
            _ => None,
        },

        // ── Null (JSON null literal) ──────────────────────────────────
        // Json-RFC strict-Option API: a null receiver answers `is_null`
        // affirmatively, has no fields, and produces None for any
        // navigation/coercion. Total methods only.
        VoxValue::Null => match method {
            "is_null" => Some(VoxValue::Bool(true)),
            "has" => Some(VoxValue::Bool(false)),
            "get" | "at" | "pointer" | "as_object" | "as_array" | "length" | "keys" => {
                Some(VoxValue::Option(None))
            }
            "to_string" => Some(VoxValue::Str("null".to_string().into())),
            _ => None,
        },

        // ── Str ───────────────────────────────────────────────────────
        VoxValue::Str(s) => match method {
            "len" => Some(VoxValue::Int(s.len() as i64)),
            "is_empty" => Some(VoxValue::Bool(s.is_empty())),
            "to_upper" | "to_uppercase" => Some(VoxValue::Str(s.to_uppercase().into())),
            "to_lower" | "to_lowercase" => Some(VoxValue::Str(s.to_lowercase().into())),
            "trim" => Some(VoxValue::Str(s.trim().to_string().into())),
            "trim_start" => Some(VoxValue::Str(s.trim_start().to_string().into())),
            "trim_end" => Some(VoxValue::Str(s.trim_end().to_string().into())),
            "contains" => {
                let needle = match args.into_iter().next() {
                    Some(VoxValue::Str(n)) => n,
                    _ => return Some(VoxValue::Bool(false)),
                };
                Some(VoxValue::Bool(s.contains(&*needle)))
            }
            "starts_with" => {
                let prefix = match args.into_iter().next() {
                    Some(VoxValue::Str(p)) => p,
                    _ => return Some(VoxValue::Bool(false)),
                };
                Some(VoxValue::Bool(s.starts_with(&*prefix)))
            }
            "ends_with" => {
                let suffix = match args.into_iter().next() {
                    Some(VoxValue::Str(sf)) => sf,
                    _ => return Some(VoxValue::Bool(false)),
                };
                Some(VoxValue::Bool(s.ends_with(&*suffix)))
            }
            "split" => {
                let delim = match args.into_iter().next() {
                    Some(VoxValue::Str(d)) => d,
                    _ => " ".to_string().into(),
                };
                let parts: Vec<VoxValue> = s
                    .split(&*delim)
                    .map(|p| VoxValue::Str(p.to_string().into()))
                    .collect();
                Some(VoxValue::list(parts))
            }
            "replace" => {
                let mut it = args.into_iter();
                let from = match it.next() {
                    Some(VoxValue::Str(f)) => f,
                    _ => return Some(VoxValue::Str(s.clone())),
                };
                let to = match it.next() {
                    Some(VoxValue::Str(t)) => t,
                    _ => String::new().into(),
                };
                Some(VoxValue::Str(s.replace(&*from, &to).into()))
            }
            "repeat" => {
                let n = match args.into_iter().next() {
                    Some(VoxValue::Int(n)) => n as usize,
                    _ => 1,
                };
                Some(VoxValue::Str(s.repeat(n).into()))
            }
            "chars_count" => Some(VoxValue::Int(s.chars().count() as i64)),
            // count(sub) → int: number of non-overlapping occurrences.
            "count" => {
                let sub = match args.into_iter().next() {
                    Some(VoxValue::Str(p)) => p,
                    _ => return Some(VoxValue::Int(0)),
                };
                if sub.is_empty() {
                    // Python semantics: "" matches between every char + at ends
                    return Some(VoxValue::Int(s.chars().count() as i64 + 1));
                }
                let mut count = 0i64;
                let mut start = 0;
                while let Some(pos) = s[start..].find(&*sub) {
                    count += 1;
                    start += pos + sub.len();
                }
                Some(VoxValue::Int(count))
            }
            // is_alpha() — all chars are alphabetic
            "is_alpha" => Some(VoxValue::Bool(
                !s.is_empty() && s.chars().all(|c| c.is_alphabetic()),
            )),
            // is_digit() — all chars are ASCII digits
            "is_digit" => Some(VoxValue::Bool(
                !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()),
            )),
            // is_alnum() — all chars are alphanumeric
            "is_alnum" => Some(VoxValue::Bool(
                !s.is_empty() && s.chars().all(|c| c.is_alphanumeric()),
            )),
            // is_upper() — all cased chars are uppercase
            "is_upper" => Some(VoxValue::Bool(
                !s.is_empty()
                    && s.chars().any(|c| c.is_alphabetic())
                    && s.chars().all(|c| !c.is_alphabetic() || c.is_uppercase()),
            )),
            // is_lower() — all cased chars are lowercase
            "is_lower" => Some(VoxValue::Bool(
                !s.is_empty()
                    && s.chars().any(|c| c.is_alphabetic())
                    && s.chars().all(|c| !c.is_alphabetic() || c.is_lowercase()),
            )),
            "ord" => {
                // Return the Unicode code point of the first character.
                Some(VoxValue::Int(
                    s.chars().next().map(|c| c as i64).unwrap_or(0),
                ))
            }
            "chars" => {
                let list: Vec<VoxValue> = s
                    .chars()
                    .map(|c| VoxValue::Str(c.to_string().into()))
                    .collect();
                Some(VoxValue::list(list))
            }
            "to_str" | "to_string" => Some(VoxValue::Str(s.clone())),
            "slice" => {
                let mut it = args.into_iter();
                let start = match it.next() {
                    Some(VoxValue::Int(n)) => n.max(0) as usize,
                    _ => 0,
                };
                let end = match it.next() {
                    Some(VoxValue::Int(n)) => n.max(0) as usize,
                    _ => s.chars().count(),
                };
                let end = end.min(s.chars().count());
                let start = start.min(end);
                let out: String = s.chars().skip(start).take(end - start).collect();
                Some(VoxValue::Str(out.into()))
            }
            "char_at" => {
                let idx = match args.into_iter().next() {
                    Some(VoxValue::Int(n)) if n >= 0 => n as usize,
                    _ => return Some(VoxValue::Option(None)),
                };
                match s.chars().nth(idx) {
                    Some(c) => Some(VoxValue::Option(Some(Box::new(VoxValue::Str(
                        c.to_string().into(),
                    ))))),
                    None => Some(VoxValue::Option(None)),
                }
            }
            "index_of" => {
                let needle = match args.into_iter().next() {
                    Some(VoxValue::Str(n)) => n,
                    _ => return Some(VoxValue::Option(None)),
                };
                match s.find(&*needle) {
                    Some(byte_pos) => {
                        // Convert byte position to char index for Vox semantics.
                        let char_idx = s[..byte_pos].chars().count() as i64;
                        Some(VoxValue::Option(Some(Box::new(VoxValue::Int(char_idx)))))
                    }
                    None => Some(VoxValue::Option(None)),
                }
            }
            "to_int" => Some(VoxValue::Option(
                s.trim()
                    .parse::<i64>()
                    .ok()
                    .map(|n| Box::new(VoxValue::Int(n))),
            )),
            "to_float" => Some(VoxValue::Option(
                s.trim()
                    .parse::<f64>()
                    .ok()
                    .map(|f| Box::new(VoxValue::Float(f))),
            )),
            _ => None,
        },

        // ── Int ───────────────────────────────────────────────────────
        VoxValue::Int(n) => match method {
            "to_str" | "to_string" => Some(VoxValue::Str(n.to_string().into())),
            "abs" => Some(VoxValue::Int(n.unsigned_abs() as i64)),
            "min" => {
                let other = match args.into_iter().next() {
                    Some(VoxValue::Int(m)) => m,
                    _ => *n,
                };
                Some(VoxValue::Int(*n.min(&other)))
            }
            "max" => {
                let other = match args.into_iter().next() {
                    Some(VoxValue::Int(m)) => m,
                    _ => *n,
                };
                Some(VoxValue::Int(*n.max(&other)))
            }
            _ => None,
        },

        // ── Float ─────────────────────────────────────────────────────
        VoxValue::Float(f) => match method {
            "to_str" | "to_string" => Some(VoxValue::Str(f.to_string().into())),
            "abs" => Some(VoxValue::Float(f.abs())),
            "floor" => Some(VoxValue::Float(f.floor())),
            "ceil" => Some(VoxValue::Float(f.ceil())),
            "round" => Some(VoxValue::Float(f.round())),
            "sqrt" => Some(VoxValue::Float(f.sqrt())),
            _ => None,
        },

        // ── Bool ──────────────────────────────────────────────────────
        VoxValue::Bool(b) => match method {
            "to_str" | "to_string" => Some(VoxValue::Str(b.to_string().into())),
            _ => None,
        },
        // ── Option ───────────────────────────────────────────────────
        VoxValue::Option(opt) => match method {
            "is_some" => Some(VoxValue::Bool(opt.is_some())),
            "is_none" => Some(VoxValue::Bool(opt.is_none())),
            // `unwrap()` panics on None. The _Panic sentinel is caught
            // upstream in `eval/expr.rs` and converted to an EvalError.
            // Prior behavior (returning Null on None) was a silent-wrong-
            // output footgun; see audit doc §10.4.
            "unwrap" => Some(match opt.as_ref() {
                Some(v) => (**v).clone(),
                None => VoxValue::_Panic("called `Option.unwrap()` on a None value".to_string()),
            }),
            // `unwrap_or(default)` — never panics; this is the "safe" form.
            "unwrap_or" => {
                let default = args.into_iter().next().unwrap_or(VoxValue::Null);
                Some(opt.as_ref().map(|v| (**v).clone()).unwrap_or(default))
            }
            // `unwrap_or_default` — interp uses Null as the universal default
            // since we don't track per-type Default impls. Safe form.
            "unwrap_or_default" => Some(
                opt.as_ref()
                    .map(|v| (**v).clone())
                    .unwrap_or(VoxValue::Null),
            ),
            // `expect(msg)` — like `unwrap` but uses the supplied message
            // in the panic. The whole point of `expect` is to give the
            // programmer a chance to explain WHY they're unwrapping.
            "expect" => Some(match opt.as_ref() {
                Some(v) => (**v).clone(),
                None => {
                    let msg = match args.into_iter().next() {
                        Some(VoxValue::Str(s)) => s,
                        _ => "expected Some, found None".to_string().into(),
                    };
                    VoxValue::_Panic(format!("Option.expect: {msg}"))
                }
            }),
            _ => None,
        },
        // ── Result ───────────────────────────────────────────────────
        VoxValue::Result(res) => match method {
            "is_ok" => Some(VoxValue::Bool(res.is_ok())),
            "is_err" => Some(VoxValue::Bool(res.is_err())),
            // `ok()` — returns Some(value) for Ok, None for Err.
            "ok" => Some(VoxValue::Option(
                res.as_ref().ok().map(|v| Box::new((**v).clone())),
            )),
            // `err()` — returns Some(err_msg) for Err, None for Ok.
            "err" => Some(VoxValue::Option(
                res.as_ref().err().map(|e| Box::new((**e).clone())),
            )),
            // `unwrap()` panics on Err with the Err message. The _Panic
            // sentinel is caught upstream and converted to an EvalError.
            "unwrap" => Some(match res.as_ref() {
                Ok(v) => (**v).clone(),
                Err(e) => VoxValue::_Panic(format!(
                    "called `Result.unwrap()` on an Err value: {}",
                    vox_value_display(e)
                )),
            }),
            // `unwrap_err()` panics on Ok — the inverse of unwrap. Prior
            // impl returned empty Str on Ok, masking the misuse silently.
            "unwrap_err" => Some(match res.as_ref() {
                Err(e) => (**e).clone(),
                Ok(_) => {
                    VoxValue::_Panic("called `Result.unwrap_err()` on an Ok value".to_string())
                }
            }),
            "unwrap_or" => {
                let default = args.into_iter().next().unwrap_or(VoxValue::Null);
                Some(res.as_ref().ok().map(|v| (**v).clone()).unwrap_or(default))
            }
            "unwrap_or_default" => Some(
                res.as_ref()
                    .ok()
                    .map(|v| (**v).clone())
                    .unwrap_or(VoxValue::Null),
            ),
            // `expect(msg)` panics on Err with the supplied context.
            "expect" => Some(match res.as_ref() {
                Ok(v) => (**v).clone(),
                Err(e) => {
                    let ctx = match args.into_iter().next() {
                        Some(VoxValue::Str(s)) => s,
                        _ => "expected Ok, found Err".to_string().into(),
                    };
                    VoxValue::_Panic(format!("Result.expect: {ctx} ({})", vox_value_display(e)))
                }
            }),
            _ => None,
        },

        // ── Object (including Namespaces) ───────────────────────────
        VoxValue::Object(fields) => {
            let ns = fields
                .iter()
                .find(|(k, _)| k == "__namespace__")
                .and_then(|(_, v)| {
                    if let VoxValue::Str(s) = v {
                        Some(s.as_ref())
                    } else {
                        None
                    }
                });

            if ns.is_none() {
                match method {
                    // ── dict / map methods ─────────────────────────────────
                    "get" | "get_or" => {
                        let mut it = args.into_iter();
                        let key = match it.next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Option(None)),
                        };
                        let found = fields
                            .iter()
                            .find(|(k, _)| k.as_str() == key.as_ref())
                            .map(|(_, v)| v.clone());
                        if method == "get" {
                            // Returns Option[T]
                            return Some(VoxValue::Option(found.map(Box::new)));
                        } else {
                            // get_or(key, default) → T
                            let default = it.next().unwrap_or(VoxValue::Null);
                            return Some(found.unwrap_or(default));
                        }
                    }
                    "contains_key" | "has_key" | "has" => {
                        let key = match args.into_iter().next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Bool(false)),
                        };
                        return Some(VoxValue::Bool(
                            fields.iter().any(|(k, _)| k.as_str() == key.as_ref()),
                        ));
                    }
                    "len" => {
                        return Some(VoxValue::Int(
                            fields.iter().filter(|(k, _)| k != "__namespace__").count() as i64,
                        ));
                    }
                    "is_empty" => {
                        return Some(VoxValue::Bool(
                            fields.iter().all(|(k, _)| k == "__namespace__"),
                        ));
                    }
                    "keys" => {
                        let keys: Vec<VoxValue> = fields
                            .iter()
                            .filter(|(k, _)| k != "__namespace__")
                            .map(|(k, _)| VoxValue::Str(k.clone().into()))
                            .collect();
                        return Some(VoxValue::list(keys));
                    }
                    "values" => {
                        let vals: Vec<VoxValue> = fields
                            .iter()
                            .filter(|(k, _)| k != "__namespace__")
                            .map(|(_, v)| v.clone())
                            .collect();
                        return Some(VoxValue::list(vals));
                    }
                    "items" | "entries" => {
                        // Returns list of [key, value] 2-element lists (tuples
                        // would be ideal but list is simpler to destructure
                        // in for-loops with the current interpreter).
                        let items: Vec<VoxValue> = fields
                            .iter()
                            .filter(|(k, _)| k != "__namespace__")
                            .map(|(k, v)| {
                                VoxValue::list(vec![VoxValue::Str(k.clone().into()), v.clone()])
                            })
                            .collect();
                        return Some(VoxValue::list(items));
                    }
                    "insert" | "set" => {
                        // Returns new Object with key set (for statement-level
                        // auto-reassignment to work, the caller's variable is
                        // updated by the same kind-match heuristic used for List).
                        let mut it = args.into_iter();
                        let key = match it.next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::object(fields.to_vec())),
                        };
                        let val = it.next().unwrap_or(VoxValue::Null);
                        let mut owned = fields.to_vec();
                        if let Some(entry) =
                            owned.iter_mut().find(|(k, _)| k.as_str() == key.as_ref())
                        {
                            entry.1 = val;
                        } else {
                            owned.push((key.to_string(), val));
                        }
                        return Some(VoxValue::object(owned));
                    }
                    "remove" | "delete" => {
                        let key = match args.into_iter().next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::object(fields.to_vec())),
                        };
                        let owned: Vec<_> = fields
                            .iter()
                            .filter(|(k, _)| k.as_str() != key.as_ref())
                            .cloned()
                            .collect();
                        return Some(VoxValue::object(owned));
                    }
                    "update" => {
                        // Merge another Object (right wins on duplicate keys).
                        let other = match args.into_iter().next() {
                            Some(VoxValue::Object(o)) => o,
                            _ => return Some(VoxValue::object(fields.to_vec())),
                        };
                        let mut owned = fields.to_vec();
                        for (k, v) in other.iter().cloned() {
                            if let Some(entry) = owned.iter_mut().find(|(ek, _)| ek == &k) {
                                entry.1 = v;
                            } else {
                                owned.push((k, v));
                            }
                        }
                        return Some(VoxValue::object(owned));
                    }
                    _ => {}
                }
            }

            if ns == Some("array") {
                return match method {
                    "from_list" => Some(array_from_list(args)),
                    _ => None,
                };
            }

            if ns == Some("plot") {
                let Some(VoxValue::FramePlan(frame)) = args.into_iter().next() else {
                    return Some(VoxValue::_Panic(format!("plot.{method} requires a Frame")));
                };
                return match method {
                    "line" => Some(VoxValue::PlotPlan(crate::eval::plot_plan::PlotPlan::line(
                        frame,
                    ))),
                    "scatter" => Some(VoxValue::PlotPlan(
                        crate::eval::plot_plan::PlotPlan::scatter(frame),
                    )),
                    "bar" => Some(VoxValue::PlotPlan(crate::eval::plot_plan::PlotPlan::bar(
                        frame,
                    ))),
                    "hist" => Some(VoxValue::PlotPlan(crate::eval::plot_plan::PlotPlan::hist(
                        frame,
                    ))),
                    _ => None,
                };
            }

            if ns == Some("frame") {
                return match method {
                    "scan_csv" => {
                        let Some(VoxValue::Str(path)) = args.first() else {
                            return Some(VoxValue::_Panic(
                                "scan_csv requires a path string".into(),
                            ));
                        };
                        let Some(resolved) = fs_resolve_allowed(caps, path, false) else {
                            return Some(VoxValue::_Denied("fs.scan_csv".into()));
                        };
                        Some(VoxValue::FramePlan(
                            crate::eval::frame_plan::FramePlan::scan_csv(
                                &resolved.to_string_lossy(),
                            ),
                        ))
                    }
                    "col" => {
                        let Some(VoxValue::Str(name)) = args.first() else {
                            return Some(VoxValue::_Panic("col requires a name".into()));
                        };
                        Some(VoxValue::FrameExpr(
                            crate::eval::frame_plan::FrameExpr::col(name),
                        ))
                    }
                    _ => None,
                };
            }

            if let Some(ns_str) = ns {
                if !caps.allows_namespace(ns_str) {
                    return Some(VoxValue::_Denied(format!("{ns_str}.{method}")));
                }
                if ns_str == "env" && method == "set" && !caps.allows_env_write() {
                    return Some(VoxValue::_Denied(format!("env.{method}")));
                }
            }

            match ns {
                Some("fs") => {
                    let args = match method {
                        "cwd" => args,
                        "copy" => {
                            let src = match args.first() {
                                Some(VoxValue::Str(s)) => s.clone(),
                                _ => return Some(VoxValue::Null),
                            };
                            let dst = match args.get(1) {
                                Some(VoxValue::Str(s)) => s.clone(),
                                _ => return Some(VoxValue::Null),
                            };
                            let Some(src_p) = fs_resolve_allowed(caps, &src, false) else {
                                return Some(VoxValue::_Denied("fs.copy".into()));
                            };
                            let Some(dst_p) = fs_resolve_allowed(caps, &dst, true) else {
                                return Some(VoxValue::_Denied("fs.copy".into()));
                            };
                            vec![
                                VoxValue::Str(src_p.to_string_lossy().into_owned().into()),
                                VoxValue::Str(dst_p.to_string_lossy().into_owned().into()),
                            ]
                        }
                        "glob" => {
                            let Some(VoxValue::Str(pat)) = args.first() else {
                                return None;
                            };
                            let Some(dir) = glob_dir_prefix(pat) else {
                                return Some(VoxValue::_Denied("fs.glob".into()));
                            };
                            if fs_resolve_allowed(caps, dir, false).is_none() {
                                return Some(VoxValue::_Denied("fs.glob".into()));
                            }
                            args
                        }
                        m => {
                            if let Some((_, write)) =
                                FS_PATH_METHODS.iter().copied().find(|(n, _)| *n == m)
                            {
                                match rewrite_path_arg(caps, args, m, write) {
                                    Some(a) => a,
                                    None => {
                                        return Some(VoxValue::_Denied(format!("fs.{method}")));
                                    }
                                }
                            } else {
                                return Some(VoxValue::_Denied(format!("fs.{method}")));
                            }
                        }
                    };
                    match method {
                        // `read_to_string` is the Rust-style alias; `read` and
                        // `read_file` are the canonical Vox names. All three
                        // share the same impl per audit doc §10.4.
                        "read" | "read_file" | "read_to_string" => {
                            let path = match args.into_iter().next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Null),
                            };
                            // Universal-newlines read: strip BOM, CRLF/CR -> LF
                            // (same rule as native `vox_fs_read`). read_bytes is the
                            // byte-exact escape hatch.
                            let res = match std::fs::read_to_string(&*path) {
                                Ok(s) => Ok(Box::new(VoxValue::Str(
                                    vox_bounded_fs::normalize_text(s).into(),
                                ))),
                                Err(e) => Err(e.to_string()),
                            };
                            Some(VoxValue::Result(res.map_err(crate::eval::value::err_str)))
                        }
                        // Interp parity: typecheck + native codegen expose these fs ops,
                        // so the interpreter must too (else "Method not found" at --interp).
                        "read_bytes" => {
                            let path = match args.into_iter().next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Null),
                            };
                            // Byte-exact escape hatch: preserve BOM/CR; error on
                            // non-UTF-8 (Vox has no Bytes value). Matches native
                            // `vox_fs_read_bytes`; do NOT use from_utf8_lossy.
                            let res = match std::fs::read(&*path) {
                                Ok(bytes) => match String::from_utf8(bytes) {
                                    Ok(s) => Ok(Box::new(VoxValue::Str(s.into()))),
                                    Err(e) => {
                                        Err(format!("read_bytes: {path}: invalid UTF-8: {e}"))
                                    }
                                },
                                Err(e) => Err(e.to_string()),
                            };
                            Some(VoxValue::Result(res.map_err(crate::eval::value::err_str)))
                        }
                        "canonicalize" => {
                            let path = match args.into_iter().next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Null),
                            };
                            let res = match std::fs::canonicalize(&*path) {
                                Ok(p) => Ok(Box::new(VoxValue::Str(
                                    p.to_string_lossy().to_string().into(),
                                ))),
                                Err(e) => Err(e.to_string()),
                            };
                            Some(VoxValue::Result(res.map_err(crate::eval::value::err_str)))
                        }
                        // `write_to_file` is the Rust-style alias of write/write_file.
                        "write" | "write_file" | "write_to_file" => {
                            let mut it = args.into_iter();
                            let path = match it.next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Null),
                            };
                            let content = match it.next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Null),
                            };
                            // Count the full new payload on every write, including overwrites.
                            let bytes = content.len();
                            let files = usize::from(!std::path::Path::new(&*path).exists());
                            if fs_quota
                                .as_ref()
                                .is_some_and(|quota| !quota.permits(bytes, files))
                            {
                                return Some(VoxValue::_Denied("fs.quota".into()));
                            }
                            let res = match std::fs::write(&*path, &*content) {
                                Ok(_) => {
                                    if let Some(quota) = fs_quota.as_deref_mut() {
                                        quota.charge(bytes, files);
                                    }
                                    Ok(Box::new(VoxValue::Bool(true)))
                                }
                                Err(e) => Err(e.to_string()),
                            };
                            Some(VoxValue::Result(res.map_err(crate::eval::value::err_str)))
                        }
                        // `cwd` — current working directory. Mirrors
                        // `std::env::current_dir()`. Returns a Result because
                        // the OS can deny access to the cwd (unlikely but
                        // surfaceable).
                        "cwd" => {
                            let res = match std::env::current_dir() {
                                Ok(p) => Ok(Box::new(VoxValue::Str(
                                    p.to_string_lossy().to_string().into(),
                                ))),
                                Err(e) => Err(e.to_string()),
                            };
                            Some(VoxValue::Result(res.map_err(crate::eval::value::err_str)))
                        }
                        // `copy(src, dst)` — copies a file. Audit doc §10
                        // confirmed this as a needed primitive (no good substitute).
                        "copy" => {
                            let mut it = args.into_iter();
                            let src = match it.next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Null),
                            };
                            let dst = match it.next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Null),
                            };
                            let bytes = std::fs::metadata(&*src)
                                .map(|metadata| metadata.len() as usize)
                                .unwrap_or(0);
                            if fs_quota
                                .as_ref()
                                .is_some_and(|quota| !quota.permits(bytes, 1))
                            {
                                return Some(VoxValue::_Denied("fs.quota".into()));
                            }
                            let res = match std::fs::copy(&*src, &*dst) {
                                Ok(_) => {
                                    if let Some(quota) = fs_quota.as_deref_mut() {
                                        quota.charge(bytes, 1);
                                    }
                                    Ok(Box::new(VoxValue::Bool(true)))
                                }
                                Err(e) => Err(e.to_string()),
                            };
                            Some(VoxValue::Result(res.map_err(crate::eval::value::err_str)))
                        }
                        // `remove(path)` — deletes a file. For directories use
                        // `remove_dir_all` (already registered).
                        "remove" => {
                            let path = match args.into_iter().next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Null),
                            };
                            let res = match std::fs::remove_file(&*path) {
                                Ok(_) => Ok(Box::new(VoxValue::Bool(true))),
                                Err(e) => Err(e.to_string()),
                            };
                            Some(VoxValue::Result(res.map_err(crate::eval::value::err_str)))
                        }
                        // `walk(dir)` — recursive lister. Eval delegates to
                        // the glob impl via `**/*` since fs.walk and fs.glob are
                        // the same operation conceptually (audit doc §11).
                        // Kept as an alias rather than dropped because two
                        // scripts in `mens-corpus/` already use this name; the
                        // alias avoids unnecessary corpus churn.
                        "walk" | "list_recursive" => {
                            let root = match args.into_iter().next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Null),
                            };
                            let pattern = format!("{root}/**/*");
                            let mut entries: Vec<VoxValue> = Vec::new();
                            match glob::glob(&pattern) {
                                Ok(it) => {
                                    for entry in it.flatten() {
                                        if !entry.is_file() {
                                            continue;
                                        }
                                        let raw = entry.to_string_lossy().into_owned();
                                        if let Some(checked) = fs_resolve_allowed(caps, &raw, false)
                                        {
                                            entries.push(VoxValue::Str(
                                                checked.to_string_lossy().into_owned().into(),
                                            ));
                                        }
                                    }
                                    Some(VoxValue::Result(Ok(Box::new(VoxValue::list(entries)))))
                                }
                                Err(e) => Some(VoxValue::Result(Err(crate::eval::value::err_str(
                                    e.to_string(),
                                )))),
                            }
                        }
                        "exists" => {
                            let path = match args.into_iter().next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Bool(false)),
                            };
                            Some(VoxValue::Bool(std::path::Path::new(&*path).exists()))
                        }
                        "is_file" => {
                            let path = match args.into_iter().next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Bool(false)),
                            };
                            Some(VoxValue::Bool(std::path::Path::new(&*path).is_file()))
                        }
                        "is_dir" => {
                            let path = match args.into_iter().next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Bool(false)),
                            };
                            Some(VoxValue::Bool(std::path::Path::new(&*path).is_dir()))
                        }
                        "remove_dir_all" => {
                            let path = match args.into_iter().next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Null),
                            };
                            let res = match std::fs::remove_dir_all(&*path) {
                                Ok(()) => Ok(Box::new(VoxValue::Null)),
                                Err(e) => Err(e.to_string()),
                            };
                            Some(VoxValue::Result(res.map_err(crate::eval::value::err_str)))
                        }
                        // Sorted + error-propagating, matching the native twin
                        // (`vox_actor_runtime::builtins::vox_list_dir`) — see Task 2
                        // Step 7. Both tiers must return byte-identical (sorted)
                        // entries, and a mid-read error must surface as `Err`,
                        // not be silently swallowed.
                        "list_dir" => {
                            let path = match args.into_iter().next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => ".".to_string().into(),
                            };
                            let res: std::result::Result<Box<VoxValue>, String> = (|| {
                                let rd = std::fs::read_dir(&*path).map_err(|e| e.to_string())?;
                                let mut names: Vec<String> = Vec::new();
                                for ent in rd {
                                    let ent = ent.map_err(|e| e.to_string())?;
                                    names.push(ent.file_name().to_string_lossy().into_owned());
                                }
                                names.sort();
                                let list: Vec<VoxValue> =
                                    names.into_iter().map(|n| VoxValue::Str(n.into())).collect();
                                Ok(Box::new(VoxValue::list(list)))
                            })(
                            );
                            Some(VoxValue::Result(res.map_err(crate::eval::value::err_str)))
                        }
                        // Sorted + error-propagating, matching the native twin
                        // (`vox_actor_runtime::builtins::vox_fs_glob`, `mod.rs`) —
                        // see Task 2 Step 7. The old impl `filter_map`'d
                        // `GlobError`s away instead of returning `Err`.
                        "glob" => {
                            let pattern = match args.into_iter().next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Null),
                            };
                            let res: std::result::Result<Box<VoxValue>, String> = (|| {
                                let entries = glob::glob(&pattern).map_err(|e| e.to_string())?;
                                let mut matches: Vec<String> = Vec::new();
                                for entry in entries {
                                    let p = entry.map_err(|e| e.to_string())?;
                                    matches.push(p.to_string_lossy().into_owned());
                                }
                                let mut out: Vec<String> = matches
                                    .into_iter()
                                    .filter_map(|p| {
                                        fs_resolve_allowed(caps, &p, false)
                                            .map(|c| c.to_string_lossy().into_owned())
                                    })
                                    .collect();
                                out.sort();
                                let list: Vec<VoxValue> =
                                    out.into_iter().map(|p| VoxValue::Str(p.into())).collect();
                                Ok(Box::new(VoxValue::list(list)))
                            })(
                            );
                            Some(VoxValue::Result(res.map_err(crate::eval::value::err_str)))
                        }
                        "list_dir_detailed" => {
                            let path = match args.into_iter().next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Null),
                            };
                            let res = match interp_fs_list_dir_detailed(&path) {
                                Ok(rows) => {
                                    let list: Vec<VoxValue> = rows
                                        .into_iter()
                                        .map(|r| {
                                            VoxValue::object(vec![
                                                ("name".into(), VoxValue::Str(r.name.into())),
                                                ("path".into(), VoxValue::Str(r.path.into())),
                                                ("size".into(), VoxValue::Int(r.size)),
                                                (
                                                    "modified_ms".into(),
                                                    VoxValue::Int(r.modified_ms),
                                                ),
                                                ("is_dir".into(), VoxValue::Bool(r.is_dir)),
                                                ("is_file".into(), VoxValue::Bool(r.is_file)),
                                                ("is_symlink".into(), VoxValue::Bool(r.is_symlink)),
                                            ])
                                        })
                                        .collect();
                                    Ok(Box::new(VoxValue::list(list)))
                                }
                                Err(e) => Err(e),
                            };
                            Some(VoxValue::Result(res.map_err(crate::eval::value::err_str)))
                        }
                        "stat" => {
                            let path = match args.into_iter().next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Null),
                            };
                            let res = match interp_fs_stat(&path) {
                                Ok(r) => Ok(Box::new(VoxValue::object(vec![
                                    ("name".into(), VoxValue::Str(r.name.into())),
                                    ("path".into(), VoxValue::Str(r.path.into())),
                                    ("size".into(), VoxValue::Int(r.size)),
                                    ("modified_ms".into(), VoxValue::Int(r.modified_ms)),
                                    ("is_dir".into(), VoxValue::Bool(r.is_dir)),
                                    ("is_file".into(), VoxValue::Bool(r.is_file)),
                                    ("is_symlink".into(), VoxValue::Bool(r.is_symlink)),
                                ]))),
                                Err(e) => Err(e),
                            };
                            Some(VoxValue::Result(res.map_err(crate::eval::value::err_str)))
                        }
                        "mkdir" => {
                            let path = match args.into_iter().next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Null),
                            };
                            let files = missing_path_components(std::path::Path::new(&*path));
                            if fs_quota
                                .as_ref()
                                .is_some_and(|quota| !quota.permits(0, files))
                            {
                                return Some(VoxValue::_Denied("fs.quota".into()));
                            }
                            let res = match std::fs::create_dir_all(&*path) {
                                Ok(()) => {
                                    if let Some(quota) = fs_quota {
                                        quota.charge(0, files);
                                    }
                                    Ok(Box::new(VoxValue::Bool(true)))
                                }
                                Err(e) => Err(e.to_string()),
                            };
                            Some(VoxValue::Result(res.map_err(crate::eval::value::err_str)))
                        }
                        _ => None,
                    }
                }
                Some("time") => match method {
                    // `std.time.now_ms()` — current UNIX time in milliseconds.
                    // Interpreter parity with native codegen
                    // (vox_actor_runtime::builtins::vox_now_ms) and the typeck
                    // signature (`time.now_ms -> Int`) in builtin_registry.rs.
                    // `now` is an alias (merged from main's std.time arm).
                    "now_ms" | "now" => {
                        if let Some(ms) = caps.frozen_time_ms() {
                            return Some(VoxValue::Int(ms));
                        }
                        let ms = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis() as i64)
                            .unwrap_or(0);
                        Some(VoxValue::Int(ms))
                    }
                    _ => None,
                },
                Some("env") => match method {
                    "get" => {
                        let name = match args.into_iter().next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        let val = std::env::var(&*name)
                            .ok()
                            .map(|s| Box::new(VoxValue::Str(s.into())));
                        Some(VoxValue::Option(val))
                    }
                    // `env.args()` is intercepted earlier, in `expr.rs`'s method-call
                    // dispatch, where `&Interpreter` (hence `source_path`/`script_args`)
                    // is in scope — this function takes no `&Interpreter`. See Task 2
                    // Step 9. Not handled here so a stray direct call can't silently
                    // return the *vox process's own* OS argv instead of the script's.
                    "set" => {
                        let mut it = args.into_iter();
                        let key = match it.next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        let val = match it.next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        let _guard = ENV_MUTEX.lock().unwrap();
                        #[allow(unsafe_code)]
                        // SAFETY: Access to environment variables is synchronized via ENV_MUTEX
                        // to avoid data races in multi-threaded contexts as required by Rust 1.81+.
                        unsafe {
                            std::env::set_var(&*key, &*val);
                        }
                        Some(VoxValue::Null)
                    }
                    _ => None,
                },
                Some("path") => match method {
                    "join" => {
                        let mut it = args.into_iter();
                        let a = match it.next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        let b = match it.next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        let joined = std::path::Path::new(&*a).join(&*b);
                        Some(VoxValue::Str(joined.to_string_lossy().to_string().into()))
                    }
                    "extension" => {
                        let p = match args.into_iter().next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Str(String::new().into())),
                        };
                        let ext = std::path::Path::new(&*p)
                            .extension()
                            .and_then(|s| s.to_str())
                            .unwrap_or("")
                            .to_string();
                        Some(VoxValue::Str(ext.into()))
                    }
                    // parent/file_name/stem return Option[str] to match typeck +
                    // codegen (vox_path_*). Previously returned a bare Str, so
                    // `std.path.parent(p)` (typed Option[str]) crashed under --interp
                    // when callers did .unwrap()/match. (Wrong-shape parity fix.)
                    "parent" => {
                        let p = match args.into_iter().next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Option(None)),
                        };
                        Some(VoxValue::Option(std::path::Path::new(&*p).parent().map(
                            |s| Box::new(VoxValue::Str(s.to_string_lossy().to_string().into())),
                        )))
                    }
                    "file_name" => {
                        let p = match args.into_iter().next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Option(None)),
                        };
                        Some(VoxValue::Option(
                            std::path::Path::new(&*p)
                                .file_name()
                                .and_then(|s| s.to_str())
                                .map(|s| Box::new(VoxValue::Str(s.to_string().into()))),
                        ))
                    }
                    "stem" => {
                        let p = match args.into_iter().next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Option(None)),
                        };
                        Some(VoxValue::Option(
                            std::path::Path::new(&*p)
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .map(|s| Box::new(VoxValue::Str(s.to_string().into()))),
                        ))
                    }
                    "is_absolute" => {
                        let p = match args.into_iter().next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Bool(false)),
                        };
                        Some(VoxValue::Bool(std::path::Path::new(&*p).is_absolute()))
                    }
                    // Interp parity for registered path methods missing here:
                    // basename/dirname/join_many/resolve (typeck + native codegen
                    // already know them; the interpreter previously errored with
                    // "Method <name> not found"). Return types match builtin_registry.rs.
                    "basename" => {
                        let p = match args.into_iter().next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Str(String::new().into())),
                        };
                        let name = std::path::Path::new(&*p)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("")
                            .to_string();
                        Some(VoxValue::Str(name.into()))
                    }
                    "dirname" => {
                        let p = match args.into_iter().next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Str(String::new().into())),
                        };
                        let parent = std::path::Path::new(&*p)
                            .parent()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_default();
                        Some(VoxValue::Str(parent.into()))
                    }
                    "join_many" => {
                        let segments = match args.into_iter().next() {
                            Some(VoxValue::List(items)) => items,
                            _ => return Some(VoxValue::Str(String::new().into())),
                        };
                        let mut acc = std::path::PathBuf::new();
                        for seg in segments.iter().cloned() {
                            if let VoxValue::Str(s) = seg {
                                acc.push(&*s);
                            }
                        }
                        Some(VoxValue::Str(acc.to_string_lossy().to_string().into()))
                    }
                    "resolve" => {
                        let p = match args.into_iter().next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        let Some(resolved) = fs_resolve_allowed(caps, &p, false) else {
                            return Some(VoxValue::_Denied("fs.resolve".into()));
                        };
                        let res = match std::fs::canonicalize(&resolved) {
                            Ok(abs) => Ok(Box::new(VoxValue::Str(
                                abs.to_string_lossy().to_string().into(),
                            ))),
                            Err(e) => Err(e.to_string()),
                        };
                        Some(VoxValue::Result(res.map_err(crate::eval::value::err_str)))
                    }
                    _ => None,
                },
                Some("secrets") => match method {
                    "resolve" => {
                        let name = match args.into_iter().next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };

                        let id = match std::str::FromStr::from_str(&name) {
                            Ok(id) => id,
                            Err(_) => return Some(VoxValue::Null),
                        };

                        let resolved = vox_secrets::resolve_secret_with_context(id, "script");
                        if let Some(val) = resolved.value {
                            Some(VoxValue::Str(val.expose_secret().to_string().into()))
                        } else {
                            Some(VoxValue::Null)
                        }
                    }
                    _ => None,
                },
                // `crypto.hash_fast` / `crypto.hash_secure` / `crypto.uuid` —
                // all three are registered on the bare `crypto` typeck
                // surface (`builtin_registry.rs`) and emitted by native
                // codegen, so every arm here must dispatch or the interp
                // silently fails a script that `vox check` and native both
                // accept ("no silent interp-fail / native-ok").
                //
                // `hash_fast` routes through `vox_crypto::hash_fast_hex` —
                // SSOT with native codegen's `crypto.hash_fast` emit — so both
                // tiers produce byte-identical output
                // (`hash_fast_matches_vox_crypto`).
                //
                // `hash_secure` uses `vox_crypto::secure_hash` (BLAKE3) +
                // `hex_encode`, which is byte-identical to native's
                // `vox_actor_runtime::builtins::vox_hash_secure` (also plain
                // BLAKE3 lowercase hex) even though the two call different
                // functions — `vox-compiler` cannot take a new edge to
                // `vox-actor-runtime`, but it already depends on `vox-crypto`.
                //
                // `uuid` reproduces native's `vox_uuid` format
                // (`vox-{nanos_hex}-{counter_hex}`) with its own
                // process-local atomic counter. The two tiers will not emit
                // the same string (timestamps/counters differ by
                // construction) but both satisfy the `Fn() -> Str` contract
                // typeck/native codegen require.
                Some("crypto") => match method {
                    "hash_fast" => {
                        let input = match args.into_iter().next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Str(String::new().into())),
                        };
                        Some(VoxValue::Str(
                            vox_crypto::hash_fast_hex(input.as_bytes()).into(),
                        ))
                    }
                    "hash_secure" => {
                        let input = match args.into_iter().next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Str(String::new().into())),
                        };
                        Some(VoxValue::Str(
                            vox_crypto::hex_encode(&vox_crypto::secure_hash(input.as_bytes()))
                                .into(),
                        ))
                    }
                    "uuid" => {
                        static COUNTER: std::sync::atomic::AtomicU64 =
                            std::sync::atomic::AtomicU64::new(0);
                        let nanos = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_nanos() as u64;
                        let count = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        Some(VoxValue::Str(
                            format!("vox-{nanos:016x}-{count:016x}").into(),
                        ))
                    }
                    _ => None,
                },
                Some("process") => match method {
                    "spawn" | "run" => {
                        // `process.run(cmd, args)` — cwd-less variant. For a
                        // command run in a specific directory, use
                        // `process.run_ex(cmd, args, cwd)` (Result-returning).
                        // Keeping these as distinct methods rather than
                        // overloading `run` matches the K-complexity-low
                        // policy (one method, one arity).
                        let mut it = args.into_iter();
                        let cmd_name = match it.next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        let cmd_args = match it.next() {
                            Some(VoxValue::List(ls)) => ls
                                .iter()
                                .cloned()
                                .filter_map(|v| {
                                    if let VoxValue::Str(s) = v {
                                        Some(s)
                                    } else {
                                        None
                                    }
                                })
                                .collect::<Vec<_>>(),
                            _ => vec![],
                        };

                        let output = std::process::Command::new(&*cmd_name)
                            .args(cmd_args.iter().map(|s| s.as_ref()))
                            .output();

                        match output {
                            Ok(out) => {
                                let res = vec![
                                    (
                                        "stdout".to_string(),
                                        VoxValue::Str(
                                            String::from_utf8_lossy(&out.stdout).to_string().into(),
                                        ),
                                    ),
                                    (
                                        "stderr".to_string(),
                                        VoxValue::Str(
                                            String::from_utf8_lossy(&out.stderr).to_string().into(),
                                        ),
                                    ),
                                    (
                                        "code".to_string(),
                                        VoxValue::Int(out.status.code().unwrap_or(-1) as i64),
                                    ),
                                ];
                                // Wrap in Option(Some(...)) to match the
                                // typecheck signature `Option[Record]`.
                                // Prior to 2026-05-23 this returned the bare
                                // Object, causing scripts that followed the
                                // typeck contract (`proc.unwrap()`) to fail
                                // at eval with "Method unwrap not found"
                                // even though their `vox check` passed.
                                Some(VoxValue::Option(Some(Box::new(VoxValue::object(res)))))
                            }
                            Err(_) => Some(VoxValue::Option(None)),
                        }
                    }
                    "run_ex" => {
                        let mut it = args.into_iter();
                        let cmd_name = match it.next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        let cmd_args = match it.next() {
                            Some(VoxValue::List(ls)) => ls
                                .iter()
                                .cloned()
                                .filter_map(|v| {
                                    if let VoxValue::Str(s) = v {
                                        Some(s)
                                    } else {
                                        None
                                    }
                                })
                                .collect::<Vec<_>>(),
                            _ => vec![],
                        };
                        let cwd = match it.next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        // run_ex returns Result[int] (exit code) on BOTH the
                        // std.process and bare-process surfaces (unified 2026-06).
                        // Callers needing stdout/stderr use run_capture_ex, which
                        // returns the full {exit, stdout, stderr} record.
                        let mut cmd = std::process::Command::new(&*cmd_name);
                        cmd.args(cmd_args.iter().map(|s| s.as_ref()))
                            .current_dir(&*cwd);
                        apply_env_pairs(&mut cmd, it.next());
                        let res = match cmd.status() {
                            Ok(status) => {
                                Ok(Box::new(VoxValue::Int(status.code().unwrap_or(-1) as i64)))
                            }
                            Err(e) => Err(e.to_string()),
                        };
                        Some(VoxValue::Result(res.map_err(crate::eval::value::err_str)))
                    }
                    "spawn_background" => {
                        let mut it = args.into_iter();
                        let cmd_name = match it.next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        let cmd_args = match it.next() {
                            Some(VoxValue::List(ls)) => ls
                                .iter()
                                .cloned()
                                .filter_map(|v| {
                                    if let VoxValue::Str(s) = v {
                                        Some(s)
                                    } else {
                                        None
                                    }
                                })
                                .collect::<Vec<_>>(),
                            _ => vec![],
                        };

                        let handle = match tokio::runtime::Handle::try_current() {
                            Ok(h) => h,
                            Err(_) => {
                                return Some(VoxValue::Result(Err(crate::eval::value::err_str(
                                    "spawn_background must be run within a Tokio runtime"
                                        .to_string(),
                                ))));
                            }
                        };

                        match tokio::process::Command::new(&*cmd_name)
                            .args(cmd_args.iter().map(|s| s.as_ref()))
                            .spawn()
                        {
                            Ok(mut child) => {
                                let id = child.id().unwrap_or(0);
                                handle.spawn(async move {
                                    let _ = child.wait().await;
                                });
                                Some(VoxValue::Result(Ok(Box::new(VoxValue::Int(id as i64)))))
                            }
                            Err(e) => Some(VoxValue::Result(Err(crate::eval::value::err_str(
                                e.to_string(),
                            )))),
                        }
                    }
                    "exec" => {
                        let mut it = args.into_iter();
                        let cmd_name = match it.next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        let cmd_args = match it.next() {
                            Some(VoxValue::List(ls)) => ls
                                .iter()
                                .cloned()
                                .filter_map(|v| {
                                    if let VoxValue::Str(s) = v {
                                        Some(s)
                                    } else {
                                        None
                                    }
                                })
                                .collect::<Vec<_>>(),
                            _ => vec![],
                        };

                        #[cfg(unix)]
                        {
                            use std::os::unix::process::CommandExt;
                            let err = std::process::Command::new(&*cmd_name)
                                .args(cmd_args.iter().map(|s| s.as_ref()))
                                .exec();
                            Some(VoxValue::Result(Err(crate::eval::value::err_str(
                                err.to_string(),
                            ))))
                        }
                        #[cfg(not(unix))]
                        {
                            match std::process::Command::new(&*cmd_name)
                                .args(cmd_args.iter().map(|s| s.as_ref()))
                                .status()
                            {
                                Ok(st) => {
                                    // Queue lives on Interpreter; expr.rs
                                    // flushes before exec on Windows.
                                    std::process::exit(st.code().unwrap_or(1))
                                }
                                Err(e) => Some(VoxValue::Result(Err(crate::eval::value::err_str(
                                    e.to_string(),
                                )))),
                            }
                        }
                    }
                    "register_exit_command" => {
                        if !caps.allows_namespace("process") {
                            return Some(VoxValue::_Denied("process.register_exit_command".into()));
                        }
                        // Live path is intercepted in expr.rs onto
                        // Interpreter.exit_commands. Reaching this arm
                        // (direct call_builtin_method) must not enqueue
                        // onto a process global.
                        Some(VoxValue::Result(Ok(Box::new(VoxValue::Null))))
                    }
                    "exit" => {
                        let code = match args.into_iter().next() {
                            Some(VoxValue::Int(c)) => c as i32,
                            _ => 0,
                        };
                        // Live path is intercepted in expr.rs so the
                        // Interpreter queue is flushed before exit.
                        std::process::exit(code);
                    }
                    "run_capture_json" => {
                        let mut it = args.into_iter();
                        let cmd_name = match it.next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        let cmd_args = match it.next() {
                            Some(VoxValue::List(ls)) => ls
                                .iter()
                                .cloned()
                                .filter_map(|v| {
                                    if let VoxValue::Str(s) = v {
                                        Some(s)
                                    } else {
                                        None
                                    }
                                })
                                .collect::<Vec<_>>(),
                            _ => vec![],
                        };
                        let cmd_args_s: Vec<String> =
                            cmd_args.iter().map(|s| s.to_string()).collect();
                        let res = interp_process_run_capture_json(&cmd_name, &cmd_args_s);
                        Some(VoxValue::Result(match res {
                            Ok(v) => Ok(Box::new(json_to_vox(v))),
                            Err(e) => Err(crate::eval::value::err_str(e)),
                        }))
                    }
                    "run_capture_lines" => {
                        let mut it = args.into_iter();
                        let cmd_name = match it.next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        let cmd_args = match it.next() {
                            Some(VoxValue::List(ls)) => ls
                                .iter()
                                .cloned()
                                .filter_map(|v| {
                                    if let VoxValue::Str(s) = v {
                                        Some(s)
                                    } else {
                                        None
                                    }
                                })
                                .collect::<Vec<_>>(),
                            _ => vec![],
                        };
                        let cmd_args_s: Vec<String> =
                            cmd_args.iter().map(|s| s.to_string()).collect();
                        let res = interp_process_run_capture_lines(&cmd_name, &cmd_args_s);
                        Some(VoxValue::Result(match res {
                            Ok(lines) => Ok(Box::new(VoxValue::list(
                                lines.into_iter().map(|s| VoxValue::Str(s.into())).collect(),
                            ))),
                            Err(e) => Err(crate::eval::value::err_str(e)),
                        }))
                    }
                    // Interp parity: run_capture / run_capture_ex return the full
                    // Result[{exit, stdout, stderr}] record (typeck + codegen have
                    // these; the interpreter previously did not).
                    "run_capture" | "run_capture_ex" => {
                        let with_cwd = method == "run_capture_ex";
                        let mut it = args.into_iter();
                        let cmd_name = match it.next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        let cmd_args = match it.next() {
                            Some(VoxValue::List(ls)) => ls
                                .iter()
                                .cloned()
                                .filter_map(|v| {
                                    if let VoxValue::Str(s) = v {
                                        Some(s)
                                    } else {
                                        None
                                    }
                                })
                                .collect::<Vec<_>>(),
                            _ => vec![],
                        };
                        let mut cmd = std::process::Command::new(&*cmd_name);
                        cmd.args(cmd_args.iter().map(|s| s.as_ref()));
                        if with_cwd && let Some(VoxValue::Str(cwd)) = it.next() {
                            cmd.current_dir(&*cwd);
                        }
                        if with_cwd {
                            apply_env_pairs(&mut cmd, it.next());
                        }
                        let res = match cmd.output() {
                            Ok(out) => Ok(Box::new(VoxValue::object(vec![
                                (
                                    "exit".to_string(),
                                    VoxValue::Int(out.status.code().unwrap_or(-1) as i64),
                                ),
                                (
                                    "stdout".to_string(),
                                    VoxValue::Str(
                                        String::from_utf8_lossy(&out.stdout).to_string().into(),
                                    ),
                                ),
                                (
                                    "stderr".to_string(),
                                    VoxValue::Str(
                                        String::from_utf8_lossy(&out.stderr).to_string().into(),
                                    ),
                                ),
                            ]))),
                            Err(e) => Err(e.to_string()),
                        };
                        Some(VoxValue::Result(res.map_err(crate::eval::value::err_str)))
                    }
                    // `process.cwd` — returns a bare `str`, empty on error, to
                    // match native codegen's `vox_process_cwd()` (Task 2
                    // controller resolution: unlike `fs.cwd`, which stays
                    // `Result[str, str]`, `process.cwd` is infallible at the
                    // Vox surface). See `builtin_registry.rs`
                    // `("process", "cwd")` and `typeck::builtins`.
                    "cwd" => Some(VoxValue::Str(
                        std::env::current_dir()
                            .map(|p| p.to_string_lossy().to_string())
                            .unwrap_or_default()
                            .into(),
                    )),
                    // `process.which(cmd)` — locate a binary on PATH, returning
                    // its absolute path or None if not found. Cross-platform —
                    // uses the `which` crate which handles `.exe` extension on
                    // Windows and PATHEXT lookups correctly. Audit doc §10
                    // confirmed this as a needed primitive over the
                    // platform-specific `process.run("which", ...)` workaround.
                    "which" => {
                        let cmd = match args.into_iter().next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Option(None)),
                        };
                        match ::which::which(&*cmd) {
                            Ok(p) => Some(VoxValue::Option(Some(Box::new(VoxValue::Str(
                                p.to_string_lossy().to_string().into(),
                            ))))),
                            Err(_) => Some(VoxValue::Option(None)),
                        }
                    }
                    _ => None,
                },
                Some("agentos") => {
                    match method {
                        "mutation_kind_for_tool" => {
                            let name = match args.into_iter().next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Str("read_only".to_string().into())),
                            };
                            Some(VoxValue::Str(
                            vox_foundation::primitives::agentos_mutation::mutation_kind_for_tool(&name).to_string().into(),
                        ))
                        }
                        _ => None,
                    }
                }
                Some("csv") => match method {
                    "parse" => {
                        let s = match args.into_iter().next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        Some(VoxValue::Result(match interp_csv_parse(&s) {
                            Ok(v) => Ok(Box::new(json_to_vox(v))),
                            Err(e) => Err(crate::eval::value::err_str(e)),
                        }))
                    }
                    "parse_records" => {
                        let s = match args.into_iter().next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        Some(VoxValue::Result(match interp_csv_parse_records(&s) {
                            Ok(v) => Ok(Box::new(json_to_vox(v))),
                            Err(e) => Err(crate::eval::value::err_str(e)),
                        }))
                    }
                    "render" => {
                        let rows_v = match args.into_iter().next() {
                            Some(v) => v,
                            _ => return Some(VoxValue::Null),
                        };
                        let rows = match voxvalue_as_table_str(&rows_v) {
                            Some(r) => r,
                            None => {
                                return Some(VoxValue::Result(Err(crate::eval::value::err_str(
                                    "csv.render: expected list[list[str]]".into(),
                                ))));
                            }
                        };
                        Some(VoxValue::Result(match interp_csv_render(&rows) {
                            Ok(s) => Ok(Box::new(VoxValue::Str(s.into()))),
                            Err(e) => Err(crate::eval::value::err_str(e)),
                        }))
                    }
                    _ => None,
                },
                Some("toml") => match method {
                    "parse" => {
                        let s = match args.into_iter().next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        Some(VoxValue::Result(match interp_toml_parse(&s) {
                            Ok(v) => Ok(Box::new(json_to_vox(v))),
                            Err(e) => Err(crate::eval::value::err_str(e)),
                        }))
                    }
                    "render" => {
                        let v = match args.into_iter().next() {
                            Some(val) => val,
                            _ => return Some(VoxValue::Null),
                        };
                        let j = vox_to_json(v);
                        Some(VoxValue::Result(match interp_toml_render(&j) {
                            Ok(s) => Ok(Box::new(VoxValue::Str(s.into()))),
                            Err(e) => Err(crate::eval::value::err_str(e)),
                        }))
                    }
                    _ => None,
                },
                Some("yaml") => match method {
                    "parse" => {
                        let s = match args.into_iter().next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        Some(VoxValue::Result(match interp_yaml_parse(&s) {
                            Ok(v) => Ok(Box::new(json_to_vox(v))),
                            Err(e) => Err(crate::eval::value::err_str(e)),
                        }))
                    }
                    "render" => {
                        let v = match args.into_iter().next() {
                            Some(val) => val,
                            _ => return Some(VoxValue::Null),
                        };
                        let j = vox_to_json(v);
                        Some(VoxValue::Result(match interp_yaml_render(&j) {
                            Ok(s) => Ok(Box::new(VoxValue::Str(s.into()))),
                            Err(e) => Err(crate::eval::value::err_str(e)),
                        }))
                    }
                    _ => None,
                },
                Some("io") => match method {
                    "open" => {
                        let path = match args.into_iter().next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        let Some(resolved) = fs_resolve_allowed(caps, &path, false) else {
                            return Some(VoxValue::_Denied("io.open".into()));
                        };
                        Some(VoxValue::Result(
                            match interp_io_open(&resolved.to_string_lossy()) {
                                Ok(v) => Ok(Box::new(json_to_vox(v))),
                                Err(e) => Err(crate::eval::value::err_str(e)),
                            },
                        ))
                    }
                    "save" => {
                        let mut it = args.into_iter();
                        let path = match it.next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        let val = match it.next() {
                            Some(v) => v,
                            _ => return Some(VoxValue::Null),
                        };
                        let Some(resolved) = fs_resolve_allowed(caps, &path, true) else {
                            return Some(VoxValue::_Denied("io.save".into()));
                        };
                        let j = vox_to_json(val);
                        let serialized = match interp_io_serialize(&resolved.to_string_lossy(), &j)
                        {
                            Ok(data) => data,
                            Err(e) => {
                                return Some(VoxValue::Result(Err(crate::eval::value::err_str(e))));
                            }
                        };
                        let files = usize::from(!resolved.exists());
                        if fs_quota
                            .as_ref()
                            .is_some_and(|quota| !quota.permits(serialized.len(), files))
                        {
                            return Some(VoxValue::_Denied("fs.quota".into()));
                        }
                        Some(VoxValue::Result(
                            match interp_io_save(&resolved.to_string_lossy(), &j) {
                                Ok(()) => {
                                    if let Some(quota) = fs_quota {
                                        quota.charge(serialized.len(), files);
                                    }
                                    Ok(Box::new(VoxValue::Null))
                                }
                                Err(e) => Err(crate::eval::value::err_str(e)),
                            },
                        ))
                    }
                    _ => Some(VoxValue::_Denied(format!("io.{method}"))),
                },
                Some("json") => match method {
                    "parse" => {
                        // Strict-Option JSON RFC 2026-05-23: parse returns
                        // Result[Json] so callers can branch on parse failure
                        // and then use the chainable typed accessors on Ok.
                        let s = match args.into_iter().next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => {
                                return Some(VoxValue::Result(Err(crate::eval::value::err_str(
                                    "json.parse: expected string argument".into(),
                                ))));
                            }
                        };
                        match serde_json::from_str::<serde_json::Value>(&s) {
                            Ok(v) => Some(VoxValue::Result(Ok(Box::new(json_to_vox(v))))),
                            Err(e) => Some(VoxValue::Result(Err(crate::eval::value::err_str(
                                format!("json.parse: {e}"),
                            )))),
                        }
                    }
                    // `std.json.render` (nested `StdJsonNs` typeck signature:
                    // `Result[str, str]`) — kept fallible; unrelated to the
                    // `encode`/`stringify` change below.
                    "render" => {
                        let v = match args.into_iter().next() {
                            Some(v) => v,
                            _ => return Some(VoxValue::Null),
                        };
                        let j = vox_to_json(v);
                        let res = serde_json::to_string(&j).map_err(|e| e.to_string());
                        Some(VoxValue::Result(match res {
                            Ok(s) => Ok(Box::new(VoxValue::Str(s.into()))),
                            Err(e) => Err(crate::eval::value::err_str(e)),
                        }))
                    }
                    // `json.stringify` / `json.encode` — bare `str`, empty on
                    // serialize error (Task 2 controller resolution: matches
                    // native codegen's `vox_json_render(...).unwrap_or_default()`
                    // emit and `typeck::builtins`' `JsonModule.stringify`/
                    // `.encode` signatures, both `Str`, no `Result`).
                    "stringify" | "encode" => {
                        let v = match args.into_iter().next() {
                            Some(v) => v,
                            _ => return Some(VoxValue::Str("".into())),
                        };
                        let j = vox_to_json(v);
                        let s = serde_json::to_string(&j).unwrap_or_default();
                        Some(VoxValue::Str(s.into()))
                    }
                    // Interp parity with vox_json_read_str/read_f64/quote (native).
                    "read_str" => {
                        let mut it = args.into_iter();
                        let json_s = match it.next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        let key = match it.next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        let res = (|| -> Result<String, String> {
                            let v: serde_json::Value =
                                serde_json::from_str(&json_s).map_err(|e| e.to_string())?;
                            let obj = v
                                .as_object()
                                .ok_or_else(|| "JSON root must be an object".to_string())?;
                            let val = obj
                                .get(key.as_ref())
                                .ok_or_else(|| format!("missing key {key:?}"))?;
                            val.as_str()
                                .map(str::to_string)
                                .ok_or_else(|| format!("key {key:?} is not a string"))
                        })();
                        Some(VoxValue::Result(match res {
                            Ok(s) => Ok(Box::new(VoxValue::Str(s.into()))),
                            Err(e) => Err(crate::eval::value::err_str(e)),
                        }))
                    }
                    "read_f64" => {
                        let mut it = args.into_iter();
                        let json_s = match it.next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        let key = match it.next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        let res = (|| -> Result<f64, String> {
                            let v: serde_json::Value =
                                serde_json::from_str(&json_s).map_err(|e| e.to_string())?;
                            let obj = v
                                .as_object()
                                .ok_or_else(|| "JSON root must be an object".to_string())?;
                            let val = obj
                                .get(key.as_ref())
                                .ok_or_else(|| format!("missing key {key:?}"))?;
                            val.as_f64()
                                .or_else(|| val.as_i64().map(|i| i as f64))
                                .ok_or_else(|| format!("key {key:?} is not a number"))
                        })();
                        Some(VoxValue::Result(match res {
                            Ok(f) => Ok(Box::new(VoxValue::Float(f))),
                            Err(e) => Err(crate::eval::value::err_str(e)),
                        }))
                    }
                    "quote" => {
                        let s = match args.into_iter().next() {
                            Some(VoxValue::Str(s)) => s,
                            _ => return Some(VoxValue::Null),
                        };
                        Some(VoxValue::Str(
                            serde_json::to_string(&s)
                                .unwrap_or_else(|_| "\"\"".to_string())
                                .into(),
                        ))
                    }
                    _ => None,
                },
                Some("http") => match method {
                    // Real blocking HTTP in the interpreter (Vox is a web-app
                    // language). Mirrors the codegen path so std.http behaves the
                    // same under --mode interp and --mode script.
                    "get_text" => {
                        let url = match args.first() {
                            Some(VoxValue::Str(s)) => s.clone(),
                            _ => {
                                return Some(VoxValue::Result(Err(crate::eval::value::err_str(
                                    "std.http.get_text expects a url string".to_string(),
                                ))));
                            }
                        };
                        Some(VoxValue::Result(
                            http_blocking_get_text(&url)
                                .map(|s| Box::new(VoxValue::Str(s.into())))
                                .map_err(crate::eval::value::err_str),
                        ))
                    }
                    "post_json" => {
                        let mut it = args.iter();
                        let url = match it.next() {
                            Some(VoxValue::Str(s)) => s.clone(),
                            _ => {
                                return Some(VoxValue::Result(Err(crate::eval::value::err_str(
                                    "std.http.post_json expects (url, body) strings".to_string(),
                                ))));
                            }
                        };
                        let body = match it.next() {
                            Some(VoxValue::Str(s)) => s.clone(),
                            _ => {
                                return Some(VoxValue::Result(Err(crate::eval::value::err_str(
                                    "std.http.post_json expects a json body string".to_string(),
                                ))));
                            }
                        };
                        Some(VoxValue::Result(
                            http_blocking_post_json(&url, &body)
                                .map(|s| Box::new(VoxValue::Str(s.into())))
                                .map_err(crate::eval::value::err_str),
                        ))
                    }
                    _ => None,
                },
                Some("regex") => {
                    // regex.replace(haystack, pattern, replacement) -> str
                    // regex.is_match(haystack, pattern) -> bool
                    // regex.captures(haystack, pattern) -> Option[List[str]]
                    //
                    // Patterns that fail to compile yield: empty string (replace),
                    // false (is_match), or None (captures). Loud-error variants
                    // can be added later if needed — the current corpus uses
                    // patterns that are statically known to compile.
                    let mut it = args.into_iter();
                    match method {
                        "replace" => {
                            let haystack = match it.next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Str(String::new().into())),
                            };
                            let pattern = match it.next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Str(haystack)),
                            };
                            let replacement = match it.next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Str(haystack)),
                            };
                            match regex::Regex::new(&pattern) {
                                Ok(re) => Some(VoxValue::Str(
                                    re.replace_all(&haystack, replacement.as_ref())
                                        .to_string()
                                        .into(),
                                )),
                                Err(_) => Some(VoxValue::Str(haystack)),
                            }
                        }
                        "find" => {
                            // regex.find(haystack, pattern) → Option[str]
                            let haystack = match it.next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Option(None)),
                            };
                            let pattern = match it.next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Option(None)),
                            };
                            match regex::Regex::new(&pattern) {
                                Ok(re) => Some(VoxValue::Option(re.find(&haystack).map(|m| {
                                    Box::new(VoxValue::Str(m.as_str().to_string().into()))
                                }))),
                                Err(_) => Some(VoxValue::Option(None)),
                            }
                        }
                        "is_match" => {
                            let haystack = match it.next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Bool(false)),
                            };
                            let pattern = match it.next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Bool(false)),
                            };
                            Some(VoxValue::Bool(
                                regex::Regex::new(&pattern)
                                    .map(|re| re.is_match(&haystack))
                                    .unwrap_or(false),
                            ))
                        }
                        "captures" => {
                            let haystack = match it.next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Option(None)),
                            };
                            let pattern = match it.next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => return Some(VoxValue::Option(None)),
                            };
                            let re = match regex::Regex::new(&pattern) {
                                Ok(re) => re,
                                Err(_) => return Some(VoxValue::Option(None)),
                            };
                            match re.captures(&haystack) {
                                Some(caps) => {
                                    let groups: Vec<VoxValue> = caps
                                        .iter()
                                        .map(|m| {
                                            VoxValue::Str(
                                                m.map(|x| x.as_str().to_string())
                                                    .unwrap_or_default()
                                                    .into(),
                                            )
                                        })
                                        .collect();
                                    Some(VoxValue::Option(Some(Box::new(VoxValue::list(groups)))))
                                }
                                None => Some(VoxValue::Option(None)),
                            }
                        }
                        // `regex.compile(pattern) -> Result[Regex]` — pre-compile
                        // a pattern for repeated use in hot loops. We don't have
                        // a dedicated `Regex` runtime value yet; for the
                        // interp tier the compiled-regex use case is rare and
                        // the existing `regex.replace`/`is_match`/`captures`
                        // already compile on each call. So we return the
                        // pattern string back wrapped in Ok — callers that
                        // pass this to subsequent calls will recompile (no
                        // perf win), but the symbol resolves cleanly. A real
                        // compiled-Regex value type can land later if hot-loop
                        // regex shows up in profiles.
                        "compile" => {
                            let pattern = match it.next() {
                                Some(VoxValue::Str(s)) => s,
                                _ => {
                                    return Some(VoxValue::Result(Err(
                                        crate::eval::value::err_str(
                                            "regex.compile expected a string pattern".to_string(),
                                        ),
                                    )));
                                }
                            };
                            match regex::Regex::new(&pattern) {
                                // Return the compiled `VoxValue::Regex` value so
                                // re.matches/find/find_all dispatch in the interpreter,
                                // matching the typeck `Result[Regex]` contract.
                                Ok(re) => Some(VoxValue::Result(Ok(Box::new(VoxValue::Regex(re))))),
                                Err(e) => Some(VoxValue::Result(Err(crate::eval::value::err_str(
                                    e.to_string(),
                                )))),
                            }
                        }
                        _ => None,
                    }
                }
                Some("log") => {
                    let msg = args
                        .iter()
                        .map(vox_value_display)
                        .collect::<Vec<_>>()
                        .join(" ");
                    match method {
                        "debug" => tracing::debug!("{msg}"),
                        "info" => tracing::info!("{msg}"),
                        "warn" => tracing::warn!("{msg}"),
                        "error" => tracing::error!("{msg}"),
                        _ => {}
                    }
                    Some(VoxValue::Null)
                }
                _ => {
                    if ns.is_none() {
                        interp_json_object_methods(fields, method, args.as_slice())
                    } else {
                        None
                    }
                }
            }
        }

        VoxValue::ArrayPlan(plan) => match method {
            "astype" => {
                let dtype = match args.first() {
                    Some(VoxValue::Str(dtype)) => dtype.as_ref(),
                    _ => "f64",
                };
                Some(VoxValue::ArrayPlan(plan.astype(dtype)))
            }
            "astype_f32" => Some(VoxValue::ArrayPlan(plan.astype("f32"))),
            "mean" => Some(VoxValue::ArrayPlan(plan.mean())),
            "std" => {
                let Some(VoxValue::Int(correction)) = args.first() else {
                    return Some(VoxValue::_Panic("std requires correction".into()));
                };
                Some(VoxValue::ArrayPlan(plan.std(*correction)))
            }
            "sort" => {
                let Some(VoxValue::Str(nulls)) = args.first() else {
                    return Some(VoxValue::_Panic("sort requires nulls".into()));
                };
                Some(VoxValue::ArrayPlan(plan.sort(nulls)))
            }
            "reshape" => {
                let Some(VoxValue::List(items)) = args.first() else {
                    return Some(VoxValue::_Panic(
                        "reshape requires a list of dimensions".into(),
                    ));
                };
                let mut dims = Vec::with_capacity(items.len());
                for item in items.iter() {
                    let VoxValue::Int(d) = item else {
                        return Some(VoxValue::_Panic(
                            "reshape dimensions must be integers".into(),
                        ));
                    };
                    dims.push(*d);
                }
                Some(VoxValue::ArrayPlan(plan.reshape(dims)))
            }
            "softmax" => {
                let Some(VoxValue::Int(axis)) = args.first() else {
                    return Some(VoxValue::_Panic("softmax requires an integer axis".into()));
                };
                Some(VoxValue::ArrayPlan(plan.softmax(*axis)))
            }
            _ => None,
        },

        VoxValue::PlotPlan(plan) => match method {
            "x" => {
                let Some(VoxValue::Str(col)) = args.first() else {
                    return Some(VoxValue::_Panic("plot.x requires a column name".into()));
                };
                Some(VoxValue::PlotPlan(plan.x(col)))
            }
            "y" => {
                let Some(VoxValue::Str(col)) = args.first() else {
                    return Some(VoxValue::_Panic("plot.y requires a column name".into()));
                };
                Some(VoxValue::PlotPlan(plan.y(col)))
            }
            "title" => {
                let Some(VoxValue::Str(text)) = args.first() else {
                    return Some(VoxValue::_Panic("plot.title requires a string".into()));
                };
                Some(VoxValue::PlotPlan(plan.title(text)))
            }
            "legend" => {
                let Some(VoxValue::Bool(enabled)) = args.first() else {
                    return Some(VoxValue::_Panic("plot.legend requires a bool".into()));
                };
                Some(VoxValue::PlotPlan(plan.legend(*enabled)))
            }
            "to_svg" => Some(materialize_plot_to_svg(plan, caps)),
            _ => None,
        },

        VoxValue::TensorModel(model) => match method {
            "device" => Some(VoxValue::Str(model.device.clone().into())),
            "to_device" => {
                let Some(VoxValue::Str(dev)) = args.first() else {
                    return Some(VoxValue::_Panic(
                        "to_device requires a device string".into(),
                    ));
                };
                Some(VoxValue::TensorModel(model.to_device(dev.as_ref())))
            }
            _ => None,
        },

        VoxValue::FramePlan(plan) => match method {
            "filter" => {
                let Some(VoxValue::FrameExpr(expr)) = args.first() else {
                    return Some(VoxValue::_Panic("filter requires an Expr".into()));
                };
                Some(VoxValue::FramePlan(plan.filter(expr)))
            }
            "group_by" => {
                let Some(VoxValue::List(keys)) = args.first() else {
                    return Some(VoxValue::_Panic("group_by requires a list of keys".into()));
                };
                let mut names: Vec<String> = Vec::with_capacity(keys.len());
                for key in keys.iter() {
                    let VoxValue::Str(name) = key else {
                        return Some(VoxValue::_Panic("group_by keys must be strings".into()));
                    };
                    names.push(name.as_ref().to_string());
                }
                let key_refs: Vec<&str> = names.iter().map(String::as_str).collect();
                Some(VoxValue::FramePlan(plan.group_by(&key_refs)))
            }
            "agg" => {
                let Some(VoxValue::List(items)) = args.first() else {
                    return Some(VoxValue::_Panic("agg requires a list of Expr".into()));
                };
                let mut exprs = Vec::with_capacity(items.len());
                for item in items.iter() {
                    let VoxValue::FrameExpr(expr) = item else {
                        return Some(VoxValue::_Panic("agg items must be Expr".into()));
                    };
                    exprs.push(expr.clone());
                }
                Some(VoxValue::FramePlan(plan.agg(&exprs)))
            }
            "sort" => {
                // Column is positional; nulls is the named argument's value.
                // Do not use args.first() as the nulls string (array sort does).
                let Some(VoxValue::Str(column)) = args.first() else {
                    return Some(VoxValue::_Panic("sort requires a column".into()));
                };
                let Some(VoxValue::Str(nulls)) = args.get(1) else {
                    return Some(VoxValue::_Panic("sort requires nulls".into()));
                };
                if nulls.as_ref() != "first" && nulls.as_ref() != "last" {
                    return Some(VoxValue::_Panic(
                        "sort nulls must be \"first\" or \"last\"".into(),
                    ));
                }
                Some(VoxValue::FramePlan(plan.sort(column, nulls)))
            }
            _ => None,
        },

        VoxValue::FrameExpr(expr) => match method {
            "eq" => {
                let Some(VoxValue::Str(value)) = args.first() else {
                    return Some(VoxValue::_Panic("eq requires a string".into()));
                };
                Some(VoxValue::FrameExpr(expr.eq(value)))
            }
            "sum" => Some(VoxValue::FrameExpr(expr.sum())),
            "alias" => {
                let Some(VoxValue::Str(name)) = args.first() else {
                    return Some(VoxValue::_Panic("alias requires a name".into()));
                };
                Some(VoxValue::FrameExpr(expr.alias(name)))
            }
            _ => None,
        },

        // `num_rows` and `column` live on `Records`, not on `Ty::Record`.
        VoxValue::Records { columns } => match method {
            "num_rows" => {
                let rows = columns.first().map(|(_, cells)| cells.len()).unwrap_or(0);
                Some(VoxValue::Int(rows as i64))
            }
            "column" => {
                let Some(VoxValue::Str(name)) = args.first() else {
                    return Some(VoxValue::Result(Err(crate::eval::value::err_str(
                        "column requires a name".into(),
                    ))));
                };
                match columns.iter().find(|(field, _)| field == name.as_ref()) {
                    Some((_, cells)) => Some(VoxValue::list(cells.clone())),
                    None => Some(VoxValue::Result(Err(crate::eval::value::err_str(format!(
                        "missing column: {name}"
                    ))))),
                }
            }
            _ => None,
        },

        _ => None,
    }
}

/// The only host entry that calls the Python worker for `std.array`.
///
/// `mean` and `std` stay inside the plan JSON. The numeric payload is the
/// Arrow body, not JSON numbers.
#[cfg(test)]
static MATERIALIZE_CALLS: AtomicU32 = AtomicU32::new(0);

/// How many times [`materialize_to_list`] has been entered.
#[cfg(test)]
pub(crate) fn materialize_calls() -> u32 {
    MATERIALIZE_CALLS.load(Ordering::SeqCst)
}

/// Entries into [`materialize_collect`]. Separate from array MATERIALIZE_CALLS.
#[cfg(test)]
static COLLECT_MATERIALIZE_CALLS: AtomicU32 = AtomicU32::new(0);

/// How many times [`materialize_collect`] has been entered.
#[cfg(test)]
pub(crate) fn collect_materialize_calls() -> u32 {
    COLLECT_MATERIALIZE_CALLS.load(Ordering::SeqCst)
}

pub fn materialize_to_list(
    interp: &mut super::Interpreter,
    plan: &super::array_plan::ArrayPlan,
    caps: &crate::eval::caps::CapabilitySet,
) -> VoxValue {
    #[cfg(test)]
    MATERIALIZE_CALLS.fetch_add(1, Ordering::SeqCst);
    if !caps.allows_namespace("py") {
        return VoxValue::_Denied("py.to_list".into());
    }
    let max_body = fetch_cap_bytes(interp);
    #[cfg(test)]
    if let Some(bytes) = take_reply_body_for_test() {
        return host_list_from_body(&bytes, max_body);
    }
    let params = plan_params(plan);
    let body = match encode_host_column(plan) {
        Ok(bytes) => bytes,
        Err(err) => return VoxValue::Result(Err(crate::eval::value::err_str(err))),
    };
    match super::python::execute_plan(interp, params, body) {
        Ok(reply) => match reply.body.as_deref() {
            Some(bytes) => host_list_from_body(bytes, max_body),
            None => VoxValue::Result(Err(crate::eval::value::err_str(
                "py: execute_plan reply missing body".to_string(),
            ))),
        },
        Err(err) => VoxValue::Result(Err(crate::eval::value::err_str(err))),
    }
}

/// The only host entry that calls the Python worker for `std.frame`.
///
/// Decodes the Arrow reply body into [`VoxValue::Records`] via
/// [`vox_python_bridge::decode_frame_columns`].
pub fn materialize_collect(
    interp: &mut super::Interpreter,
    plan: &super::frame_plan::FramePlan,
    caps: &crate::eval::caps::CapabilitySet,
) -> VoxValue {
    #[cfg(test)]
    COLLECT_MATERIALIZE_CALLS.fetch_add(1, Ordering::SeqCst);
    if !caps.allows_namespace("py") {
        return VoxValue::_Denied("py.collect".into());
    }
    let max_body = fetch_cap_bytes(interp);
    let step = collect_step_name(plan);
    #[cfg(test)]
    if let Some(bytes) = take_reply_body_for_test() {
        // Honor the hook so a missing worker path is never spawned.
        return records_from_frame_body(&bytes, max_body, &step);
    }
    let params = frame_plan_params(plan);
    // CSV stays on disk. The worker opens the canonical path from the plan.
    let body = Vec::new();
    match super::python::execute_plan(interp, params, body) {
        Ok(reply) => match reply.body.as_deref() {
            Some(bytes) => records_from_frame_body(bytes, max_body, &step),
            None => VoxValue::Result(Err(crate::eval::value::err_str(
                "py: execute_plan reply missing body".to_string(),
            ))),
        },
        Err(err) => VoxValue::Result(Err(crate::eval::value::err_str(err))),
    }
}

/// Host entry for `Plot.save(path)`: evaluates the chart plan inside the worker and writes PNG.
pub fn materialize_plot_save(
    interp: &mut super::Interpreter,
    plan: &super::plot_plan::PlotPlan,
    out_path: &str,
    caps: &crate::eval::caps::CapabilitySet,
) -> VoxValue {
    if !caps.allows_namespace("py") {
        return VoxValue::_Denied("py.save".into());
    }
    let Some(resolved_out) = fs_resolve_allowed(caps, out_path, true) else {
        return VoxValue::_Denied("fs.save".into());
    };
    let mut frame_json = frame_plan_params(plan.frame());
    let Some(obj) = frame_json.as_object_mut() else {
        return VoxValue::Result(Err(crate::eval::value::err_str(
            "py: plot frame params invalid".to_string(),
        )));
    };
    obj.insert("family".into(), serde_json::json!("plot"));
    obj.insert("chart".into(), serde_json::json!(plan.chart_kind()));
    obj.insert(
        "out_path".into(),
        serde_json::json!(resolved_out.to_string_lossy().as_ref()),
    );
    if let Some(x) = plan.x_col() {
        obj.insert("x".into(), serde_json::json!(x));
    }
    if let Some(y) = plan.y_col() {
        obj.insert("y".into(), serde_json::json!(y));
    }
    if let Some(title) = plan.title_text() {
        obj.insert("title".into(), serde_json::json!(title));
    }
    if let Some(legend) = plan.legend_enabled() {
        obj.insert("legend".into(), serde_json::json!(legend));
    }
    match super::python::execute_plan(interp, frame_json, Vec::new()) {
        Ok(_) => VoxValue::Result(Ok(Box::new(VoxValue::Null))),
        Err(err) => VoxValue::Result(Err(crate::eval::value::err_str(err))),
    }
}

fn is_unsafe_pickle_model_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".pt")
        || lower.ends_with(".pth")
        || lower.ends_with(".pkl")
        || lower.ends_with(".pickle")
    {
        return true;
    }
    !lower.ends_with(".pt2")
}

/// Pure-Rust SVG rendering for `Plot.to_svg()` honoring sandbox filesystem capabilities.
pub(crate) fn materialize_plot_to_svg(
    plan: &super::plot_plan::PlotPlan,
    caps: &crate::eval::caps::CapabilitySet,
) -> VoxValue {
    let resolved_csv = if caps.allows_namespace("fs") {
        fs_resolve_allowed(caps, plan.frame().path(), false)
    } else {
        None
    };
    match plan.to_svg_with_path(resolved_csv.as_deref()) {
        Ok(svg) => VoxValue::Result(Ok(Box::new(VoxValue::Str(svg.into())))),
        Err(err) => VoxValue::Result(Err(crate::eval::value::err_str(err))),
    }
}

/// Host entry for `tensor.load_exported(path)`: denies pickle formats and validates `.pt2` in worker.
pub fn materialize_tensor_load(
    interp: &mut super::Interpreter,
    path: &str,
    caps: &crate::eval::caps::CapabilitySet,
) -> VoxValue {
    materialize_tensor_load_method(interp, "load_exported", path, caps)
}

/// Host entry for `tensor.{load_exported, load_safetensors, load_onnx}(path)`.
pub(crate) fn materialize_tensor_load_method(
    interp: &mut super::Interpreter,
    method: &str,
    path: &str,
    caps: &crate::eval::caps::CapabilitySet,
) -> VoxValue {
    use super::tensor_model::{ModelFormat, validate_model_path};
    use std::io::Read;

    if !caps.allows_namespace("py") {
        return VoxValue::_Denied(format!("py.{method}"));
    }
    let format = match validate_model_path(path) {
        Ok(fmt) => fmt,
        Err(msg) => {
            if method == "load_exported" && is_unsafe_pickle_model_path(path) {
                return VoxValue::Result(Err(crate::eval::value::err_str(
                    "py: torch.load and pickle archives are denied; use torch.export (.pt2)"
                        .to_string(),
                )));
            }
            return VoxValue::Result(Err(crate::eval::value::err_str(msg)));
        }
    };

    let expected_format = match method {
        "load_exported" => ModelFormat::Pt2,
        "load_safetensors" => ModelFormat::Safetensors,
        "load_onnx" => ModelFormat::Onnx,
        _ => {
            return VoxValue::Result(Err(crate::eval::value::err_str(format!(
                "py: unknown tensor loader `{method}`"
            ))));
        }
    };
    if format != expected_format {
        return VoxValue::Result(Err(crate::eval::value::err_str(format!(
            "py: tensor.{method} expects a {expected_format:?} archive, got `{path}`"
        ))));
    }

    let Some(resolved) = fs_resolve_allowed(caps, path, false) else {
        return VoxValue::_Denied(format!("fs.{method}"));
    };
    let resolved_str = resolved.to_string_lossy().into_owned();

    if matches!(format, ModelFormat::Safetensors | ModelFormat::Onnx) {
        let mut file = match std::fs::File::open(&resolved) {
            Ok(f) => f,
            Err(e) => {
                return VoxValue::Result(Err(crate::eval::value::err_str(format!(
                    "py: tensor model not found or unreadable (`{resolved_str}`): {e}"
                ))));
            }
        };
        let mut head = [0_u8; 8];
        let n = file.read(&mut head).unwrap_or(0);
        if n == 0 {
            return VoxValue::Result(Err(crate::eval::value::err_str(format!(
                "py: empty tensor model archive: `{resolved_str}`"
            ))));
        }
        if head[0] == 0x80 {
            return VoxValue::Result(Err(crate::eval::value::err_str(
                "py: torch.load and pickle archives are denied; pickle magic byte 0x80 rejected"
                    .to_string(),
            )));
        }
        let model = super::tensor_model::ExportedModel::new(resolved_str);
        return VoxValue::Result(Ok(Box::new(VoxValue::TensorModel(model))));
    }

    let params = serde_json::json!({
        "family": "tensor_load",
        "path": resolved_str,
    });
    match super::python::execute_plan(interp, params, Vec::new()) {
        Ok(reply) => {
            let device = reply
                .value
                .get("device")
                .and_then(|v| v.as_str())
                .unwrap_or("cpu")
                .to_string();
            let mut model = super::tensor_model::ExportedModel::new(resolved_str);
            model.device = device;
            VoxValue::Result(Ok(Box::new(VoxValue::TensorModel(model))))
        }
        Err(err) => VoxValue::Result(Err(crate::eval::value::err_str(err))),
    }
}

/// Host entry for `Model.run(inputs)`: executes `.pt2` model on CPU inside worker.
pub fn materialize_tensor_run(
    interp: &mut super::Interpreter,
    model: &super::tensor_model::ExportedModel,
    inputs: &[super::array_plan::ArrayPlan],
    caps: &crate::eval::caps::CapabilitySet,
) -> VoxValue {
    if !caps.allows_namespace("py") {
        return VoxValue::_Denied("py.run".into());
    }
    if inputs.is_empty() {
        return VoxValue::Result(Err(crate::eval::value::err_str(
            "py: Model.run requires at least one input array".to_string(),
        )));
    }
    let first = &inputs[0];
    let body = match encode_host_column(first) {
        Ok(bytes) => bytes,
        Err(err) => return VoxValue::Result(Err(crate::eval::value::err_str(err))),
    };
    let mut input_ops = Vec::with_capacity(inputs.len());
    for plan in inputs {
        input_ops.push(plan_params(plan).get("ops").cloned().unwrap_or_default());
    }
    let params = serde_json::json!({
        "family": "tensor_run",
        "model_path": model.path,
        "device": model.device,
        "inputs": input_ops,
    });
    let max_body = fetch_cap_bytes(interp);
    match super::python::execute_plan(interp, params, body) {
        Ok(reply) => match reply.body.as_deref() {
            Some(bytes) => match vox_python_bridge::decode_column(bytes, max_body) {
                Ok(vox_python_bridge::DecodedColumn::Floats(values)) => {
                    let shape = reply
                        .value
                        .get("shape")
                        .and_then(|v| v.as_array())
                        .map(|arr| arr.iter().filter_map(|x| x.as_i64()).collect::<Vec<_>>())
                        .filter(|dims| !dims.is_empty())
                        .unwrap_or_else(|| vec![values.len() as i64]);
                    VoxValue::Result(Ok(Box::new(VoxValue::ArrayPlan(
                        super::array_plan::ArrayPlan::from_list_with_shape(values, shape),
                    ))))
                }
                Ok(vox_python_bridge::DecodedColumn::Ints(values)) => {
                    let floats = values.into_iter().map(|n| n as f64).collect();
                    VoxValue::Result(Ok(Box::new(VoxValue::ArrayPlan(
                        super::array_plan::ArrayPlan::from_list(floats),
                    ))))
                }
                Err(err) => VoxValue::Result(Err(crate::eval::value::err_str(err))),
            },
            None => VoxValue::Result(Err(crate::eval::value::err_str(
                "py: execute_plan reply missing body".to_string(),
            ))),
        },
        Err(err) => VoxValue::Result(Err(crate::eval::value::err_str(err))),
    }
}

/// Host entry for Tier 2 `import py <alias> from "<module>"` method calls.
pub fn materialize_escape_call(
    interp: &mut super::Interpreter,
    module: &str,
    symbol: &str,
    args: Vec<VoxValue>,
    caps: &crate::eval::caps::CapabilitySet,
) -> VoxValue {
    if let Some(hint) = crate::python_escape_support::is_denied_python_target(module, Some(symbol))
    {
        return VoxValue::_Panic(format!(
            "py: denied Tier 2 Python call `{module}.{symbol}`: {hint}"
        ));
    }

    let sidecar =
        match crate::python_escape_support::load_sidecar(module, interp.source_path.as_deref()) {
            Ok(sc) => sc,
            Err(msg) => return VoxValue::_Panic(msg),
        };

    let bound_sig = sidecar
        .as_ref()
        .and_then(|sc| sc.fns.iter().find(|sig| sig.name == symbol))
        .cloned();
    let tier = match (&sidecar, &bound_sig) {
        (Some(sc), Some(_)) if sc.is_curated => "curated",
        (Some(_), Some(_)) => "sidecar",
        _ => "unverified",
    };

    if bound_sig.is_some() {
        if !caps.allows_namespace("py") && !caps.allows_namespace("py.unverified") {
            return VoxValue::_Denied("py.escape_call".into());
        }
    } else if !caps.allows_namespace("py.unverified") {
        return VoxValue::_Denied("py.unverified.escape_call".into());
    }

    let telemetry =
        crate::python_escape_support::format_escape_telemetry_event(module, symbol, tier);
    tracing::info!(
        module_hash = %telemetry["module_hash"].as_str().unwrap_or_default(),
        symbol_hash = %telemetry["symbol_hash"].as_str().unwrap_or_default(),
        tier = %tier,
        "python.escape_call"
    );
    interp.python_escape_telemetry.push(telemetry);

    let json_args: Vec<serde_json::Value> = args.into_iter().map(vox_to_json).collect();
    let params = serde_json::json!({
        "family": "escape_call",
        "module": module,
        "symbol": symbol,
        "args": json_args,
    });
    match super::python::execute_plan(interp, params, Vec::new()) {
        Ok(reply) => {
            if let Some(sig) = bound_sig {
                if matches!(&sig.ret, crate::typeck::ty::Ty::Named(n) if n == "PyObject") {
                    VoxValue::PyObject(reply.value)
                } else {
                    match crate::python_escape_support::json_to_vox_value(
                        &reply.value,
                        Some(&sig.ret.signature()),
                    ) {
                        Ok(val) => val,
                        Err(err) => VoxValue::_Panic(format!(
                            "py: escape_call `{module}.{symbol}` decode error: {err}"
                        )),
                    }
                }
            } else {
                VoxValue::PyObject(reply.value)
            }
        }
        Err(err) => VoxValue::_Panic(err),
    }
}

fn collect_step_name(plan: &super::frame_plan::FramePlan) -> String {
    plan.param_steps()
        .last()
        .map(|step| step.op.to_string())
        .unwrap_or_else(|| "collect".to_string())
}

fn records_from_frame_body(bytes: &[u8], max_body: u64, step: &str) -> VoxValue {
    tracing::debug!(
        body_len = bytes.len(),
        max_body,
        step,
        "execute_plan reply body sent to decode_frame_columns"
    );
    match vox_python_bridge::decode_frame_columns(bytes, max_body, step) {
        Ok(decoded) => match frame_cells_to_records(decoded) {
            Ok(records) => VoxValue::Result(Ok(Box::new(records))),
            Err(err) => VoxValue::Result(Err(crate::eval::value::err_str(err))),
        },
        Err(err) => VoxValue::Result(Err(crate::eval::value::err_str(err))),
    }
}

fn frame_cells_to_records(decoded: vox_python_bridge::DecodedFrame) -> Result<VoxValue, String> {
    let mut columns = Vec::with_capacity(decoded.columns.len());
    for (name, cells) in decoded.columns {
        let mut values = Vec::with_capacity(cells.len());
        for cell in cells {
            values.push(frame_cell_to_value(cell)?);
        }
        columns.push((name, values));
    }
    Ok(VoxValue::Records { columns })
}

fn frame_cell_to_value(cell: vox_python_bridge::FrameCell) -> Result<VoxValue, String> {
    use vox_python_bridge::{FrameCell, TemporalUnit};
    Ok(match cell {
        FrameCell::Bool(v) => VoxValue::Bool(v),
        FrameCell::Int(v) => VoxValue::Int(v),
        FrameCell::Float(v) => VoxValue::Float(v),
        FrameCell::Utf8(v) => VoxValue::Str(v.into()),
        FrameCell::Binary(v) => {
            VoxValue::list(v.into_iter().map(|b| VoxValue::Int(i64::from(b))).collect())
        }
        FrameCell::Decimal { coefficient, scale } => {
            let scale = u32::try_from(scale)
                .map_err(|_| format!("py: decimal scale {scale} is out of range"))?;
            VoxValue::Decimal(rust_decimal::Decimal::from_i128_with_scale(
                coefficient,
                scale,
            ))
        }
        FrameCell::Date32(days) => {
            let epoch = chrono::NaiveDate::from_ymd_opt(1970, 1, 1)
                .ok_or_else(|| "py: invalid date epoch".to_string())?;
            let date = epoch
                .checked_add_signed(chrono::Duration::days(i64::from(days)))
                .ok_or_else(|| format!("py: date32 {days} out of range"))?;
            VoxValue::Date(date)
        }
        FrameCell::Timestamp { value, unit } => {
            let dt = match unit {
                TemporalUnit::Second => chrono::DateTime::from_timestamp(value, 0),
                TemporalUnit::Millisecond => chrono::DateTime::from_timestamp_millis(value),
                TemporalUnit::Microsecond => chrono::DateTime::from_timestamp_micros(value),
                TemporalUnit::Nanosecond => {
                    let secs = value.div_euclid(1_000_000_000);
                    let nanos = value.rem_euclid(1_000_000_000) as u32;
                    chrono::DateTime::from_timestamp(secs, nanos)
                }
            }
            .ok_or_else(|| format!("py: timestamp {value} out of range"))?;
            VoxValue::DateTime(dt)
        }
        FrameCell::Duration { value, unit } => {
            let duration = match unit {
                TemporalUnit::Second => chrono::Duration::seconds(value),
                TemporalUnit::Millisecond => chrono::Duration::milliseconds(value),
                TemporalUnit::Microsecond => chrono::Duration::microseconds(value),
                TemporalUnit::Nanosecond => chrono::Duration::nanoseconds(value),
            };
            VoxValue::Duration(duration)
        }
    })
}

#[cfg(test)]
thread_local! {
    static FORCED_REPLY_BODY: std::cell::RefCell<Option<Vec<u8>>> =
        const { std::cell::RefCell::new(None) };
}

/// Supply the Arrow body [`materialize_to_list`] decodes. The numeric test
/// uses this so `i64::MIN` never has to be a Vox literal.
#[cfg(test)]
pub(crate) fn set_reply_body_for_test(body: Vec<u8>) {
    FORCED_REPLY_BODY.with(|slot| *slot.borrow_mut() = Some(body));
}

#[cfg(test)]
fn take_reply_body_for_test() -> Option<Vec<u8>> {
    FORCED_REPLY_BODY.with(|slot| slot.borrow_mut().take())
}

fn encode_host_column(plan: &super::array_plan::ArrayPlan) -> Result<Vec<u8>, String> {
    let columns = plan.host_columns();
    tracing::debug!(columns = columns.len(), "host columns sent to execute_plan");
    let mut encoded = Vec::with_capacity(columns.len());
    for (index, column) in columns.iter().enumerate() {
        match column {
            super::array_plan::HostPayload::I64(ints) => {
                tracing::debug!(
                    index,
                    len = ints.len(),
                    first = ?ints.first().copied(),
                    "from_list int column sent to execute_plan"
                );
                encoded.push(vox_python_bridge::HostColumnEncode::I64(ints));
            }
            super::array_plan::HostPayload::F64(floats) => {
                tracing::debug!(
                    index,
                    len = floats.len(),
                    "from_list float column sent to execute_plan"
                );
                encoded.push(vox_python_bridge::HostColumnEncode::F64(floats));
            }
        }
    }
    vox_python_bridge::encode_host_columns(&encoded)
}

fn fetch_cap_bytes(interp: &super::Interpreter) -> u64 {
    interp
        .python_project
        .as_ref()
        .map(|project| {
            project
                .max_fetch_mb
                .saturating_mul(1024)
                .saturating_mul(1024)
        })
        .unwrap_or(256 * 1024 * 1024)
}

fn host_list_from_body(bytes: &[u8], max_body: u64) -> VoxValue {
    tracing::debug!(
        body_len = bytes.len(),
        max_body,
        "execute_plan reply body sent to decode_column"
    );
    match vox_python_bridge::decode_column(bytes, max_body) {
        Ok(vox_python_bridge::DecodedColumn::Floats(values)) => VoxValue::Result(Ok(Box::new(
            VoxValue::list(values.into_iter().map(VoxValue::Float).collect()),
        ))),
        Ok(vox_python_bridge::DecodedColumn::Ints(values)) => VoxValue::Result(Ok(Box::new(
            VoxValue::list(values.into_iter().map(VoxValue::Int).collect()),
        ))),
        Err(err) => VoxValue::Result(Err(crate::eval::value::err_str(err))),
    }
}

/// `item` is one [`materialize_to_list`] call. The wire method stays `execute_plan`.
pub fn materialize_item(
    interp: &mut super::Interpreter,
    plan: &super::array_plan::ArrayPlan,
    caps: &crate::eval::caps::CapabilitySet,
) -> VoxValue {
    let plan = plan.appending("item");
    scalar_from_column(materialize_to_list(interp, &plan, caps))
}

/// `shape` is one [`materialize_to_list`] call. The wire method stays `execute_plan`.
pub fn materialize_shape(
    interp: &mut super::Interpreter,
    plan: &super::array_plan::ArrayPlan,
    caps: &crate::eval::caps::CapabilitySet,
) -> VoxValue {
    let plan = plan.appending("shape");
    ints_from_column(materialize_to_list(interp, &plan, caps))
}

fn scalar_from_column(value: VoxValue) -> VoxValue {
    match value {
        VoxValue::Result(Ok(inner)) => match *inner {
            VoxValue::List(items) if items.len() == 1 => {
                VoxValue::Result(Ok(Box::new(items[0].clone())))
            }
            _ => VoxValue::Result(Err(crate::eval::value::err_str(
                "py: item expected one value".to_string(),
            ))),
        },
        other => other,
    }
}

fn ints_from_column(value: VoxValue) -> VoxValue {
    match value {
        VoxValue::Result(Ok(inner)) => match *inner {
            VoxValue::List(items) => {
                let mut dims = Vec::with_capacity(items.len());
                for item in items.iter() {
                    let dim = match item {
                        VoxValue::Int(number) => *number,
                        VoxValue::Float(number) if number.is_finite() && number.fract() == 0.0 => {
                            *number as i64
                        }
                        _ => {
                            return VoxValue::Result(Err(crate::eval::value::err_str(
                                "py: shape expected integer dimensions".to_string(),
                            )));
                        }
                    };
                    dims.push(VoxValue::Int(dim));
                }
                VoxValue::Result(Ok(Box::new(VoxValue::list(dims))))
            }
            _ => VoxValue::Result(Err(crate::eval::value::err_str(
                "py: shape expected a list".to_string(),
            ))),
        },
        other => other,
    }
}

fn plan_params(plan: &super::array_plan::ArrayPlan) -> serde_json::Value {
    let ops: Vec<serde_json::Value> = plan
        .param_steps()
        .into_iter()
        .map(|step| {
            let mut op = serde_json::Map::new();
            op.insert(
                "name".into(),
                serde_json::Value::String(step.op.to_string()),
            );
            if step.op == "from_list" {
                if let Some(column) = step.column {
                    op.insert("column".into(), serde_json::json!(column));
                }
            } else if step.op == "std" {
                if let Some(correction) = step.correction {
                    op.insert("correction".into(), serde_json::json!(correction));
                }
            } else if step.op == "astype" {
                op.insert(
                    "dtype".into(),
                    serde_json::Value::String(step.dtype.unwrap_or("f64").into()),
                );
            } else if step.op == "reshape"
                && let Some(shape) = step.shape
            {
                op.insert("shape".into(), serde_json::json!(shape));
            } else if step.op == "softmax"
                && let Some(axis) = step.axis
            {
                op.insert("axis".into(), serde_json::json!(axis));
            } else if step.op == "sort"
                && let Some(nulls) = step.nulls
            {
                op.insert("nulls".into(), serde_json::Value::String(nulls.to_string()));
            }
            serde_json::Value::Object(op)
        })
        .collect();
    serde_json::json!({ "ops": ops })
}

fn frame_expr_params(expr: &super::frame_plan::FrameExpr) -> serde_json::Value {
    let mut op = serde_json::Map::new();
    op.insert(
        "name".into(),
        serde_json::Value::String(expr.op().to_string()),
    );
    if let Some(column) = expr.column() {
        op.insert(
            "column".into(),
            serde_json::Value::String(column.to_string()),
        );
    }
    if let Some(literal) = expr.literal() {
        op.insert(
            "literal".into(),
            serde_json::Value::String(literal.to_string()),
        );
    }
    if let Some(alias) = expr.alias_name() {
        op.insert("alias".into(), serde_json::Value::String(alias.to_string()));
    }
    if let Some(child) = expr.child() {
        op.insert("expr".into(), frame_expr_params(child));
    }
    serde_json::Value::Object(op)
}

/// Frame family params for [`python::execute_plan`]. Array plans stay on
/// [`plan_params`] with no `family` key.
fn frame_plan_params(plan: &super::frame_plan::FramePlan) -> serde_json::Value {
    let ops: Vec<serde_json::Value> = plan
        .param_steps()
        .into_iter()
        .map(|step| {
            let mut op = serde_json::Map::new();
            op.insert(
                "name".into(),
                serde_json::Value::String(step.op.to_string()),
            );
            if step.op == "scan_csv" {
                op.insert(
                    "path".into(),
                    serde_json::Value::String(plan.path().to_string()),
                );
            } else if step.op == "sort" {
                if let Some(column) = step.column {
                    op.insert("column".into(), serde_json::Value::String(column));
                }
                if let Some(nulls) = step.nulls {
                    op.insert("nulls".into(), serde_json::Value::String(nulls.to_string()));
                }
            } else if step.op == "group_by" {
                op.insert(
                    "keys".into(),
                    serde_json::Value::Array(
                        step.keys
                            .into_iter()
                            .map(serde_json::Value::String)
                            .collect(),
                    ),
                );
            } else if step.op == "filter" {
                if let Some(expr) = step.exprs.first() {
                    op.insert("expr".into(), frame_expr_params(expr));
                }
            } else if step.op == "agg" {
                op.insert(
                    "exprs".into(),
                    serde_json::Value::Array(step.exprs.iter().map(frame_expr_params).collect()),
                );
            }
            serde_json::Value::Object(op)
        })
        .collect();
    serde_json::json!({ "family": "frame", "ops": ops })
}

fn array_from_list(args: Vec<VoxValue>) -> VoxValue {
    let Some(VoxValue::List(items)) = args.into_iter().next() else {
        return VoxValue::_Panic("from_list expects a list".into());
    };
    if !items.is_empty() && items.iter().all(|item| matches!(item, VoxValue::Int(_))) {
        let mut values = Vec::with_capacity(items.len());
        for item in items.iter() {
            if let VoxValue::Int(number) = item {
                values.push(*number);
            }
        }
        tracing::debug!(
            len = values.len(),
            first = ?values.first().copied(),
            "from_list int payload"
        );
        return VoxValue::ArrayPlan(super::array_plan::ArrayPlan::from_ints(values));
    }
    let mut values = Vec::with_capacity(items.len());
    for item in items.iter() {
        match item {
            VoxValue::Float(number) => values.push(*number),
            other => {
                return VoxValue::_Panic(format!(
                    "from_list expects floats, found {}",
                    vox_value_type_name(other)
                ));
            }
        }
    }
    tracing::debug!(len = values.len(), "from_list float payload");
    VoxValue::ArrayPlan(super::array_plan::ArrayPlan::from_list(values))
}

fn lookup_json_field<'a>(fields: &'a [(String, VoxValue)], key: &str) -> Option<&'a VoxValue> {
    fields.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// Json accessor surface for plain `Object` values produced by `json_to_vox` (no `__namespace__`).
/// Strict-Option API per json-ergonomics-rfc-2026-05-23: every fallible
/// access returns `Option[T]`; only `to_string`/`is_null`/`has` are total.
/// Matches [`vox_actor_runtime::builtins::VoxJson`] behavior for the
/// `--mode interp` path.
fn interp_json_object_methods(
    fields: &[(String, VoxValue)],
    method: &str,
    args: &[VoxValue],
) -> Option<VoxValue> {
    let opt_some = |v: VoxValue| Some(VoxValue::Option(Some(Box::new(v))));
    let opt_none = || Some(VoxValue::Option(None));

    // Treat absent fields as JSON-null-equivalent for `is_null` and friends,
    // following serde_json's convention that a missing key and an explicit
    // null both produce `None` at the navigation layer.
    let lookup = |key: &str| lookup_json_field(fields, key);
    let arg_key = || -> Option<&str> {
        match args.first() {
            Some(VoxValue::Str(s)) => Some(s.as_ref()),
            _ => None,
        }
    };

    match method {
        // ── Navigation (Option[Json]) ─────────────────────────────────
        "get" => {
            let Some(key) = arg_key() else {
                return opt_none();
            };
            match lookup(key) {
                Some(v) => opt_some(v.clone()),
                None => opt_none(),
            }
        }
        "at" => opt_none(), // object receiver has no integer index
        "pointer" => {
            let Some(path) = arg_key() else {
                return opt_none();
            };
            // Delegate to serde_json::Value::pointer for RFC 6901 semantics.
            let serde_val = vox_to_json(VoxValue::object(fields.to_vec()));
            match serde_val.pointer(path) {
                Some(v) => opt_some(json_to_vox(v.clone())),
                None => opt_none(),
            }
        }

        // ── Leaf coercion on Object receiver: object IS object; nothing
        // else matches. ───────────────────────────────────────────────
        "as_object" => opt_some(VoxValue::object(fields.to_vec())),
        "as_str" | "as_int" | "as_float" | "as_bool" | "as_array" => opt_none(),

        // ── Inspection ────────────────────────────────────────────────
        "is_null" => Some(VoxValue::Bool(false)),
        "has" => {
            let Some(key) = arg_key() else {
                return Some(VoxValue::Bool(false));
            };
            Some(VoxValue::Bool(lookup(key).is_some()))
        }
        "length" => opt_some(VoxValue::Int(fields.len() as i64)),
        "keys" => {
            let ks: Vec<VoxValue> = fields
                .iter()
                .filter(|(k, _)| k != "__namespace__")
                .map(|(k, _)| VoxValue::Str(k.clone().into()))
                .collect();
            opt_some(VoxValue::list(ks))
        }
        "to_string" => {
            let j = vox_to_json(VoxValue::object(fields.to_vec()));
            Some(VoxValue::Str(
                serde_json::to_string(&j).unwrap_or_default().into(),
            ))
        }
        _ => None,
    }
}

fn vox_to_json(v: VoxValue) -> serde_json::Value {
    match v {
        VoxValue::Int(n) => serde_json::Value::Number(n.into()),
        VoxValue::Float(f) => serde_json::json!(f),
        VoxValue::Str(s) => serde_json::Value::String(s.to_string()),
        VoxValue::Bool(b) => serde_json::Value::Bool(b),
        VoxValue::Null => serde_json::Value::Null,
        VoxValue::List(ls) => {
            serde_json::Value::Array(ls.iter().cloned().map(vox_to_json).collect())
        }
        VoxValue::Object(fields) => {
            let mut map = serde_json::Map::new();
            for (k, v) in fields.iter().cloned() {
                if k == "__namespace__" {
                    continue;
                }
                map.insert(k, vox_to_json(v));
            }
            serde_json::Value::Object(map)
        }
        VoxValue::Tuple(ls) => {
            serde_json::Value::Array(ls.iter().cloned().map(vox_to_json).collect())
        }
        _ => serde_json::Value::Null,
    }
}

fn json_to_vox(v: serde_json::Value) -> VoxValue {
    match v {
        serde_json::Value::Null => VoxValue::Null,
        serde_json::Value::Bool(b) => VoxValue::Bool(b),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                VoxValue::Int(i)
            } else {
                VoxValue::Float(n.as_f64().unwrap_or(0.0))
            }
        }
        serde_json::Value::String(s) => VoxValue::Str(s.into()),
        serde_json::Value::Array(arr) => VoxValue::list(arr.into_iter().map(json_to_vox).collect()),
        serde_json::Value::Object(obj) => {
            let mut fields = Vec::new();
            for (k, v) in obj {
                fields.push((k, json_to_vox(v)));
            }
            VoxValue::object(fields)
        }
    }
}

/// Attempt to call a global built-in function (not a method).
/// Returns `None` if `name` is not a known global.
pub fn call_global_builtin(name: &str, args: Vec<VoxValue>) -> Option<VoxValue> {
    match name {
        "print" => {
            let msg = args
                .iter()
                .map(vox_value_display)
                .collect::<Vec<_>>()
                .join(" ");
            super::python::note_print(&msg);
            println!("{msg}");
            Some(VoxValue::Null)
        }
        "assert" => {
            let cond = args.first();
            let ok = matches!(cond, Some(VoxValue::Bool(true)));
            if !ok {
                let msg = args
                    .get(1)
                    .map(vox_value_display)
                    .unwrap_or_else(|| "Assertion failed".to_string());
                eprintln!("assertion failed: {msg}");
                // Surface as Null — callers can check via EvalError::AssertionFailed
                return None; // signals caller to raise AssertionFailed
            }
            Some(VoxValue::Null)
        }
        "len" => {
            let v = args.into_iter().next()?;
            // Measure transparently through a `Result`/`Option` container so the
            // canonical db idiom `len(db.User.all())` — where `all()` is
            // `Result[List[Record]]` and typechecks under `len` — yields the row
            // count rather than `Null`. `Err`/`None` count as 0.
            let v = match v {
                VoxValue::Result(Ok(inner)) | VoxValue::Option(Some(inner)) => *inner,
                VoxValue::Result(Err(_)) | VoxValue::Option(None) => return Some(VoxValue::Int(0)),
                other => other,
            };
            match v {
                VoxValue::List(ls) => Some(VoxValue::Int(ls.len() as i64)),
                VoxValue::Str(s) => Some(VoxValue::Int(s.len() as i64)),
                VoxValue::Object(o) => Some(VoxValue::Int(o.len() as i64)),
                _ => Some(VoxValue::Null),
            }
        }
        "str" => {
            let v = args.into_iter().next().unwrap_or(VoxValue::Null);
            Some(VoxValue::Str(vox_value_display(&v).into()))
        }
        "int" => {
            let v = args.into_iter().next().unwrap_or(VoxValue::Null);
            match v {
                VoxValue::Int(n) => Some(VoxValue::Int(n)),
                VoxValue::Float(f) => Some(VoxValue::Int(f as i64)),
                VoxValue::Str(s) => Some(VoxValue::Int(s.trim().parse::<i64>().unwrap_or(0))),
                VoxValue::Bool(b) => Some(VoxValue::Int(if b { 1 } else { 0 })),
                _ => Some(VoxValue::Int(0)),
            }
        }
        "float" => {
            let v = args.into_iter().next().unwrap_or(VoxValue::Null);
            match v {
                VoxValue::Float(f) => Some(VoxValue::Float(f)),
                VoxValue::Int(n) => Some(VoxValue::Float(n as f64)),
                VoxValue::Str(s) => Some(VoxValue::Float(s.trim().parse::<f64>().unwrap_or(0.0))),
                _ => Some(VoxValue::Float(0.0)),
            }
        }
        "bool" => {
            let v = args.into_iter().next().unwrap_or(VoxValue::Null);
            let b = match v {
                VoxValue::Bool(b) => b,
                VoxValue::Int(n) => n != 0,
                VoxValue::Float(f) => f != 0.0,
                VoxValue::Str(s) => !s.is_empty(),
                VoxValue::Null => false,
                VoxValue::List(l) => !l.is_empty(),
                _ => true,
            };
            Some(VoxValue::Bool(b))
        }
        "range" => {
            let mut it = args.into_iter();
            let (start, end) = match (it.next(), it.next()) {
                (Some(VoxValue::Int(e)), None) => (0, e),
                (Some(VoxValue::Int(s)), Some(VoxValue::Int(e))) => (s, e),
                _ => return Some(VoxValue::list(vec![])),
            };
            let list: Vec<VoxValue> = (start..end).map(VoxValue::Int).collect();
            Some(VoxValue::list(list))
        }
        "type_of" => {
            let v = args.into_iter().next().unwrap_or(VoxValue::Null);
            let t = match v {
                VoxValue::Int(_) => "int",
                VoxValue::Float(_) => "float",
                VoxValue::Str(_) => "str",
                VoxValue::Bool(_) => "bool",
                VoxValue::List(_) => "List",
                VoxValue::Object(_) => "Object",
                VoxValue::Tuple(_) => "Tuple",
                VoxValue::Null => "null",
                VoxValue::Fn { .. } => "fn",
                VoxValue::Option(_) => "Option",
                VoxValue::Result(_) => "Result",
                _ => "unknown",
            };
            Some(VoxValue::Str(t.to_string().into()))
        }
        "abs" => match args.into_iter().next()? {
            VoxValue::Int(n) => Some(VoxValue::Int(n.abs())),
            VoxValue::Float(f) => Some(VoxValue::Float(f.abs())),
            _ => None,
        },
        // floor/ceil/round/sqrt as free functions (Task 2 corollary —
        // `float_formatting.vox`, one of Task 1b's eight goldens, calls
        // `floor(1.9)` etc. rather than `(1.9).floor()`). Typeck
        // (`typeck/builtins.rs`) registers these as `(float) -> float`.
        "floor" => match args.into_iter().next()? {
            VoxValue::Float(f) => Some(VoxValue::Float(f.floor())),
            _ => None,
        },
        "ceil" => match args.into_iter().next()? {
            VoxValue::Float(f) => Some(VoxValue::Float(f.ceil())),
            _ => None,
        },
        "round" => match args.into_iter().next()? {
            VoxValue::Float(f) => Some(VoxValue::Float(f.round())),
            _ => None,
        },
        "sqrt" => match args.into_iter().next()? {
            VoxValue::Float(f) => Some(VoxValue::Float(f.sqrt())),
            _ => None,
        },
        "max" => {
            let mut it = args.into_iter();
            match (it.next(), it.next()) {
                // max(a, b) — two-argument form
                (Some(VoxValue::Int(a)), Some(VoxValue::Int(b))) => Some(VoxValue::Int(a.max(b))),
                (Some(VoxValue::Float(a)), Some(VoxValue::Float(b))) => {
                    Some(VoxValue::Float(a.max(b)))
                }
                // max(list) — single list argument
                (Some(VoxValue::List(items)), None) => items.iter().cloned().max_by(vox_value_cmp),
                _ => None,
            }
        }
        "min" => {
            let mut it = args.into_iter();
            match (it.next(), it.next()) {
                // min(a, b) — two-argument form
                (Some(VoxValue::Int(a)), Some(VoxValue::Int(b))) => Some(VoxValue::Int(a.min(b))),
                (Some(VoxValue::Float(a)), Some(VoxValue::Float(b))) => {
                    Some(VoxValue::Float(a.min(b)))
                }
                // min(list) — single list argument
                (Some(VoxValue::List(items)), None) => items.iter().cloned().min_by(vox_value_cmp),
                _ => None,
            }
        }
        // sorted(list) → List[T] — ascending sort (free-function form)
        "sorted" => {
            let v = args.into_iter().next()?;
            if let VoxValue::List(mut items) = v {
                Rc::make_mut(&mut items).sort_by(vox_value_cmp);
                Some(VoxValue::List(items))
            } else {
                None
            }
        }
        // sum(list) → int | float — sum of numeric list (free-function form)
        "sum" => {
            let v = args.into_iter().next()?;
            if let VoxValue::List(items) = v {
                let mut int_sum: i64 = 0;
                let mut float_sum: f64 = 0.0;
                let mut is_float = false;
                for item in items.iter() {
                    match item {
                        VoxValue::Int(n) => {
                            int_sum += n;
                            float_sum += *n as f64;
                        }
                        VoxValue::Float(f) => {
                            is_float = true;
                            float_sum += f;
                        }
                        _ => {}
                    }
                }
                if is_float {
                    Some(VoxValue::Float(float_sum))
                } else {
                    Some(VoxValue::Int(int_sum))
                }
            } else {
                None
            }
        }
        // chr(code: int) → str  — complement of s.ord()
        "chr" => match args.into_iter().next()? {
            VoxValue::Int(n) => {
                let ch = char::from_u32(n as u32).unwrap_or(char::REPLACEMENT_CHARACTER);
                Some(VoxValue::Str(ch.to_string().into()))
            }
            _ => None,
        },
        _ => None,
    }
}

/// Short human-readable name of a VoxValue's runtime type. Used in
/// error messages for binary/unary op type mismatches (eval/expr.rs).
pub fn vox_value_type_name(v: &VoxValue) -> &'static str {
    match v {
        VoxValue::Int(_) => "Int",
        VoxValue::Float(_) => "Float",
        VoxValue::Decimal(_) => "Decimal",
        VoxValue::Regex(_) => "Regex",
        VoxValue::ArrayPlan(_) => "ArrayPlan",
        VoxValue::FramePlan(_) => "FramePlan",
        VoxValue::FrameExpr(_) => "FrameExpr",
        VoxValue::PlotPlan(_) => "PlotPlan",
        VoxValue::TensorModel(_) => "TensorModel",
        VoxValue::PyModule { .. } => "PyModule",
        VoxValue::PyObject(_) => "PyObject",
        VoxValue::Records { .. } => "Records",
        VoxValue::Date(_) => "Date",
        VoxValue::DateTime(_) => "DateTime",
        VoxValue::Duration(_) => "Duration",
        VoxValue::Match(_) => "Match",
        VoxValue::Str(_) => "Str",
        VoxValue::Bool(_) => "Bool",
        VoxValue::List(_) => "List",
        VoxValue::Object(_) => "Object",
        VoxValue::Tuple(_) => "Tuple",
        VoxValue::Null => "Null",
        VoxValue::Fn { .. } => "Fn",
        VoxValue::Option(_) => "Option",
        VoxValue::Result(_) => "Result",
        VoxValue::Constructor(_) => "Constructor",
        VoxValue::Tagged { .. } => "Tagged",
        VoxValue::_Return(_) => "_Return",
        VoxValue::_Break => "_Break",
        VoxValue::_Continue => "_Continue",
        VoxValue::_Panic(_) => "_Panic",
        VoxValue::_Denied(_) => "_Denied",
    }
}

/// Total ordering for comparable VoxValues. Used by `sorted()`, list
/// `max()`, and list `min()`. Mixed types compare as equal to avoid panics.
pub(super) fn vox_value_cmp(a: &VoxValue, b: &VoxValue) -> std::cmp::Ordering {
    match (a, b) {
        (VoxValue::Int(x), VoxValue::Int(y)) => x.cmp(y),
        (VoxValue::Float(x), VoxValue::Float(y)) => {
            x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal)
        }
        (VoxValue::Str(x), VoxValue::Str(y)) => x.cmp(y),
        _ => std::cmp::Ordering::Equal,
    }
}

pub fn vox_value_display(v: &VoxValue) -> String {
    match v {
        VoxValue::Int(n) => n.to_string(),
        VoxValue::Float(f) => f.to_string(),
        VoxValue::Str(s) => s.to_string(),
        VoxValue::Bool(b) => b.to_string(),
        VoxValue::Null => "null".to_string(),
        VoxValue::List(ls) => {
            let items: Vec<String> = ls.iter().map(vox_value_display).collect();
            format!("[{}]", items.join(", "))
        }
        VoxValue::Object(o) => {
            let fields: Vec<String> = o
                .iter()
                .map(|(k, v)| format!("{k}: {}", vox_value_display(v)))
                .collect();
            format!("{{{}}}", fields.join(", "))
        }
        VoxValue::Tuple(t) => {
            let items: Vec<String> = t.iter().map(vox_value_display).collect();
            format!("({})", items.join(", "))
        }
        VoxValue::Decimal(d) => d.to_string(),
        VoxValue::Regex(re) => re.as_str().to_string(),
        // `display_of_composites_matches_the_surface_form` / golden
        // `display_composites.vox`: Option/Result/Tagged must print their
        // surface constructor form (`Some(3)`, `Ok(1)`), matching the
        // native-side `vox_display` (`vox-actor-runtime/src/builtins/mod.rs`)
        // so both tiers emit byte-identical text.
        VoxValue::Option(Some(inner)) => format!("Some({})", vox_value_display(inner)),
        VoxValue::Option(None) => "None".to_string(),
        VoxValue::Result(Ok(inner)) => format!("Ok({})", vox_value_display(inner)),
        VoxValue::Result(Err(inner)) => format!("Err({})", vox_value_display(inner)),
        VoxValue::Tagged { name, fields } => {
            if fields.is_empty() {
                name.clone()
            } else {
                let items: Vec<String> = fields.iter().map(vox_value_display).collect();
                format!("{name}({})", items.join(", "))
            }
        }
        VoxValue::Match(_)
        | VoxValue::ArrayPlan(_)
        | VoxValue::FramePlan(_)
        | VoxValue::FrameExpr(_)
        | VoxValue::PlotPlan(_)
        | VoxValue::TensorModel(_)
        | VoxValue::PyModule { .. }
        | VoxValue::PyObject(_)
        | VoxValue::Records { .. }
        | VoxValue::Date(_)
        | VoxValue::DateTime(_)
        | VoxValue::Duration(_)
        | VoxValue::Fn { .. }
        | VoxValue::Constructor(_)
        | VoxValue::_Return(_)
        | VoxValue::_Break
        | VoxValue::_Continue
        | VoxValue::_Panic(_)
        | VoxValue::_Denied(_) => format!("{v:?}"),
    }
}

/// Blocking HTTP GET for the `--mode interp` `std.http` tier. Runs on a dedicated
/// OS thread: the interpreter executes inside the CLI's tokio runtime, and
/// `reqwest::blocking` panics if constructed in an async runtime context. This
/// mirrors the codegen path (`vox_actor_runtime::builtins::vox_http_get_text`),
/// so `std.http.get_text` behaves the same under `--mode interp` and `--mode script`.
fn http_blocking_get_text(url: &str) -> Result<String, String> {
    let url = url.to_string();
    std::thread::spawn(move || -> Result<String, String> {
        let client = reqwest::blocking::Client::builder()
            .user_agent(concat!("vox-interp/", env!("CARGO_PKG_VERSION")))
            .timeout(HTTP_REQUEST)
            .build()
            .map_err(|e| e.to_string())?;
        let resp = client.get(&url).send().map_err(|e| e.to_string())?;
        resp.text().map_err(|e| e.to_string())
    })
    .join()
    .map_err(|_| "std.http.get_text worker thread panicked".to_string())?
}

/// Blocking HTTP POST (JSON body) for the `--mode interp` `std.http` tier. See
/// [`http_blocking_get_text`] for why this runs on a dedicated thread.
fn http_blocking_post_json(url: &str, body: &str) -> Result<String, String> {
    let url = url.to_string();
    let body = body.to_string();
    std::thread::spawn(move || -> Result<String, String> {
        let client = reqwest::blocking::Client::builder()
            .user_agent(concat!("vox-interp/", env!("CARGO_PKG_VERSION")))
            .timeout(HTTP_REQUEST)
            .build()
            .map_err(|e| e.to_string())?;
        let resp = client
            .post(&url)
            .header("content-type", "application/json")
            .body(body)
            .send()
            .map_err(|e| e.to_string())?;
        resp.text().map_err(|e| e.to_string())
    })
    .join()
    .map_err(|_| "std.http.post_json worker thread panicked".to_string())?
}

#[cfg(test)]
mod time_namespace_interp_tests {
    use super::*;

    /// Construct the `std.time` namespace object exactly as `eval/mod.rs` does
    /// (a plain Object carrying the `__namespace__` marker).
    fn time_namespace() -> VoxValue {
        VoxValue::object(vec![(
            "__namespace__".to_string(),
            VoxValue::Str("time".to_string().into()),
        )])
    }

    /// `std.time.now_ms()` must dispatch in the interpreter, matching typeck +
    /// native codegen (both map it to `vox_actor_runtime::builtins::vox_now_ms`).
    /// Regression guard: previously the interpreter had no `Some("time")` arm, so
    /// this returned `None` → `"Method now_ms not found"` under `vox run --interp`.
    #[test]
    fn std_time_now_ms_dispatches_in_interpreter() {
        let result = call_builtin_method(
            &time_namespace(),
            "now_ms",
            vec![],
            &crate::eval::caps::CapabilitySet::developer_default(),
            None,
        );
        match result {
            Some(VoxValue::Int(ms)) => {
                // A real epoch-ms timestamp is far above this 2001-09 floor.
                assert!(
                    ms > 1_000_000_000_000,
                    "std.time.now_ms should return epoch milliseconds, got {ms}"
                );
            }
            other => panic!("std.time.now_ms did not dispatch in the interpreter: {other:?}"),
        }
    }

    fn path_namespace() -> VoxValue {
        VoxValue::object(vec![(
            "__namespace__".to_string(),
            VoxValue::Str("path".to_string().into()),
        )])
    }

    /// `std.path.{basename,dirname,join_many,resolve}` must dispatch in the
    /// interpreter. They are registered for typeck + native codegen but were
    /// previously absent from the interpreter's `Some("path")` arm → runtime
    /// "Method <name> not found" despite passing `vox check`.
    #[test]
    fn std_path_basename_dirname_dispatch_in_interpreter() {
        let p = path_namespace();
        let base = call_builtin_method(
            &p,
            "basename",
            vec![VoxValue::Str("a/b/c.txt".to_string().into())],
            &crate::eval::caps::CapabilitySet::developer_default(),
            None,
        );
        assert_eq!(base, Some(VoxValue::Str("c.txt".to_string().into())));

        let dir = call_builtin_method(
            &p,
            "dirname",
            vec![VoxValue::Str("a/b/c.txt".to_string().into())],
            &crate::eval::caps::CapabilitySet::developer_default(),
            None,
        );
        match dir {
            Some(VoxValue::Str(s)) => assert!(s.ends_with("b"), "dirname got {s}"),
            other => panic!("std.path.dirname did not dispatch: {other:?}"),
        }
    }

    #[test]
    fn std_path_join_many_dispatches_in_interpreter() {
        let p = path_namespace();
        let joined = call_builtin_method(
            &p,
            "join_many",
            vec![VoxValue::list(vec![
                VoxValue::Str("a".to_string().into()),
                VoxValue::Str("b".to_string().into()),
                VoxValue::Str("c".to_string().into()),
            ])],
            &crate::eval::caps::CapabilitySet::developer_default(),
            None,
        );
        match joined {
            Some(VoxValue::Str(s)) => {
                let n = s.replace('\\', "/");
                assert_eq!(n, "a/b/c", "join_many got {s}");
            }
            other => panic!("std.path.join_many did not dispatch: {other:?}"),
        }
    }

    /// The compiled-Regex value type (Tagged "Regex") dispatches matches/find/
    /// find_all + Match.group in the interpreter, matching the typeck contract.
    /// Regression guard for the wrong-shape bug (compile used to return a bare str
    /// → `re.matches(...)` crashed under --interp).
    #[test]
    fn regex_value_type_dispatches_in_interpreter() {
        let re = VoxValue::Tagged {
            name: "Regex".to_string(),
            fields: vec![VoxValue::Str(r"(\d+)-(\d+)".to_string().into())],
        };
        assert_eq!(
            call_builtin_method(
                &re,
                "matches",
                vec![VoxValue::Str("12-34".to_string().into())],
                &crate::eval::caps::CapabilitySet::developer_default(),
                None,
            ),
            Some(VoxValue::Bool(true))
        );
        // find → Some(Match); Match.group(1) == "12".
        let found = call_builtin_method(
            &re,
            "find",
            vec![VoxValue::Str("x 12-34".to_string().into())],
            &crate::eval::caps::CapabilitySet::developer_default(),
            None,
        );
        let m = match found {
            Some(VoxValue::Option(Some(boxed))) => *boxed,
            other => panic!("regex.find did not return Some(Match): {other:?}"),
        };
        let g1 = call_builtin_method(
            &m,
            "group",
            vec![VoxValue::Int(1)],
            &crate::eval::caps::CapabilitySet::developer_default(),
            None,
        );
        assert_eq!(
            g1,
            Some(VoxValue::Option(Some(Box::new(VoxValue::Str(
                "12".to_string().into()
            )))))
        );
        // find_all → 2 matches.
        let all = call_builtin_method(
            &re,
            "find_all",
            vec![VoxValue::Str("1-2 3-4".to_string().into())],
            &crate::eval::caps::CapabilitySet::developer_default(),
            None,
        );
        match all {
            Some(VoxValue::List(items)) => assert_eq!(items.len(), 2, "find_all count"),
            other => panic!("regex.find_all did not return a list: {other:?}"),
        }
    }
}

#[cfg(test)]
mod fs_text_robustness_tests {
    use super::*;

    fn fs_namespace() -> VoxValue {
        VoxValue::object(vec![(
            "__namespace__".to_string(),
            VoxValue::Str("fs".to_string().into()),
        )])
    }
    fn result_ok_str(v: Option<VoxValue>) -> String {
        match v {
            Some(VoxValue::Result(Ok(boxed))) => match *boxed {
                VoxValue::Str(s) => s.to_string(),
                other => panic!("expected Str, got {other:?}"),
            },
            other => panic!("expected Result(Ok(Str)), got {other:?}"),
        }
    }

    #[test]
    fn interp_fs_read_normalizes() {
        let dir = std::env::temp_dir().join("vox_interp_read_norm");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.txt");
        std::fs::write(&p, b"\xEF\xBB\xBFa\r\nb\r\n").unwrap();
        let got = result_ok_str(call_builtin_method(
            &fs_namespace(),
            "read",
            vec![VoxValue::Str(p.to_string_lossy().to_string().into())],
            &crate::eval::caps::CapabilitySet::developer_default(),
            None,
        ));
        assert_eq!(got, "a\nb\n");
    }

    #[test]
    fn interp_fs_read_bytes_is_byte_exact() {
        let dir = std::env::temp_dir().join("vox_interp_read_raw");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("b.txt");
        std::fs::write(&p, b"\xEF\xBB\xBFa\r\nb\r\n").unwrap();
        let got = result_ok_str(call_builtin_method(
            &fs_namespace(),
            "read_bytes",
            vec![VoxValue::Str(p.to_string_lossy().to_string().into())],
            &crate::eval::caps::CapabilitySet::developer_default(),
            None,
        ));
        assert_eq!(got, "\u{feff}a\r\nb\r\n");
    }

    #[test]
    fn interp_fs_write_preserves_no_cr_inserted() {
        let dir = std::env::temp_dir().join("vox_interp_write_preserve");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("c.txt");
        let _ = call_builtin_method(
            &fs_namespace(),
            "write",
            vec![
                VoxValue::Str(p.to_string_lossy().to_string().into()),
                VoxValue::Str("x\ny\n".to_string().into()),
            ],
            &crate::eval::caps::CapabilitySet::developer_default(),
            None,
        );
        assert_eq!(std::fs::read(&p).unwrap(), b"x\ny\n");
    }

    /// Soft-deny must return `Null` *before* the fs arm runs. A missing-file
    /// read also yields a `Result::Err`, so this uses a real file: if the
    /// `allows_namespace` guard is deleted, the restrictive call leaks the
    /// file contents instead of `Null`.
    #[test]
    fn restrictive_caps_soft_deny_fs_read_before_the_arm() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("secret.txt");
        std::fs::write(&p, "SECRET").unwrap();
        let path = VoxValue::Str(p.to_string_lossy().to_string().into());
        let leaked = result_ok_str(call_builtin_method(
            &fs_namespace(),
            "read",
            vec![path.clone()],
            &crate::eval::caps::CapabilitySet::developer_default(),
            None,
        ));
        assert_eq!(leaked, "SECRET");
        let denied = call_builtin_method(
            &fs_namespace(),
            "read",
            vec![path],
            &crate::eval::caps::CapabilitySet::parse("").unwrap(),
            None,
        );
        assert!(
            matches!(denied, Some(VoxValue::_Denied(ref s)) if s == "fs.read"),
            "restrictive caps must deny fs.read before the arm; got {denied:?}"
        );
    }

    #[test]
    fn flush_exit_command_list_drains_the_queue() {
        let mut cmds = vec![("true".into(), Vec::<String>::new())];
        flush_exit_command_list(&mut cmds);
        assert!(cmds.is_empty());
    }
}

/// Pins the scalar/list methods nightly mutation testing found unguarded
/// (shard 24/128, 2026-10-08: 29 of 37 mutants survived in `call_builtin_method`).
#[cfg(test)]
mod scalar_method_mutation_tests {
    use super::*;

    fn call(obj: VoxValue, method: &str, args: Vec<VoxValue>) -> VoxValue {
        call_builtin_method(
            &obj,
            method,
            args,
            &crate::eval::caps::CapabilitySet::developer_default(),
            None,
        )
        .unwrap_or_else(|| panic!("method {method} not dispatched"))
    }
    fn s(x: &str) -> VoxValue {
        VoxValue::Str(x.to_string().into())
    }
    fn some(v: VoxValue) -> VoxValue {
        VoxValue::Option(Some(Box::new(v)))
    }
    fn none() -> VoxValue {
        VoxValue::Option(None)
    }

    #[test]
    fn list_sum_adds_floats() {
        let l = VoxValue::list(vec![VoxValue::Float(1.5), VoxValue::Float(2.0)]);
        assert_eq!(call(l, "sum", vec![]), VoxValue::Float(3.5));
    }

    #[test]
    fn list_at_bounds() {
        let l = || VoxValue::list(vec![VoxValue::Int(10), VoxValue::Int(20)]);
        assert_eq!(
            call(l(), "at", vec![VoxValue::Int(0)]),
            some(VoxValue::Int(10))
        );
        assert_eq!(
            call(l(), "at", vec![VoxValue::Int(1)]),
            some(VoxValue::Int(20))
        );
        assert_eq!(call(l(), "at", vec![VoxValue::Int(-1)]), none());
    }

    #[test]
    fn null_is_total() {
        assert_eq!(
            call(VoxValue::Null, "has", vec![s("k")]),
            VoxValue::Bool(false)
        );
        for m in [
            "get",
            "at",
            "pointer",
            "as_object",
            "as_array",
            "length",
            "keys",
        ] {
            assert_eq!(call(VoxValue::Null, m, vec![]), none(), "{m}");
        }
        assert_eq!(call(VoxValue::Null, "to_string", vec![]), s("null"));
    }

    #[test]
    fn str_basic_methods() {
        assert_eq!(call(s("héllo"), "len", vec![]), VoxValue::Int(6)); // bytes
        assert_eq!(call(s(""), "is_empty", vec![]), VoxValue::Bool(true));
        assert_eq!(call(s("a"), "is_empty", vec![]), VoxValue::Bool(false));
        assert_eq!(call(s("AbC"), "to_lower", vec![]), s("abc"));
        assert_eq!(call(s("  x  "), "trim_start", vec![]), s("x  "));
        assert_eq!(call(s("  x  "), "trim_end", vec![]), s("  x"));
        assert_eq!(
            call(s("vox"), "starts_with", vec![s("vo")]),
            VoxValue::Bool(true)
        );
        assert_eq!(
            call(s("vox"), "starts_with", vec![s("ox")]),
            VoxValue::Bool(false)
        );
        assert_eq!(
            call(s("vox"), "ends_with", vec![s("ox")]),
            VoxValue::Bool(true)
        );
        assert_eq!(
            call(s("vox"), "ends_with", vec![s("vo")]),
            VoxValue::Bool(false)
        );
        assert_eq!(call(s("ab"), "repeat", vec![VoxValue::Int(3)]), s("ababab"));
        assert_eq!(call(s("héllo"), "chars_count", vec![]), VoxValue::Int(5));
        assert_eq!(call(s("aaaa"), "count", vec![s("aa")]), VoxValue::Int(2));
        assert_eq!(call(s("abc"), "to_str", vec![]), s("abc"));
    }

    #[test]
    fn str_classification() {
        assert_eq!(call(s("abc"), "is_alpha", vec![]), VoxValue::Bool(true));
        assert_eq!(call(s("ab1"), "is_alpha", vec![]), VoxValue::Bool(false));
        assert_eq!(call(s("123"), "is_digit", vec![]), VoxValue::Bool(true));
        assert_eq!(call(s("12a"), "is_digit", vec![]), VoxValue::Bool(false));
        assert_eq!(call(s("a1"), "is_alnum", vec![]), VoxValue::Bool(true));
        assert_eq!(call(s("a-1"), "is_alnum", vec![]), VoxValue::Bool(false));
        assert_eq!(call(s("AB1"), "is_upper", vec![]), VoxValue::Bool(true));
        assert_eq!(call(s("Ab"), "is_upper", vec![]), VoxValue::Bool(false));
        assert_eq!(call(s("ab1"), "is_lower", vec![]), VoxValue::Bool(true));
        assert_eq!(call(s("aB"), "is_lower", vec![]), VoxValue::Bool(false));
    }

    #[test]
    fn str_chars_and_indexing() {
        assert_eq!(call(s("A"), "ord", vec![]), VoxValue::Int(65));
        assert_eq!(
            call(s("hé"), "chars", vec![]),
            VoxValue::list(vec![s("h"), s("é")])
        );
        assert_eq!(
            call(
                s("héllo"),
                "slice",
                vec![VoxValue::Int(1), VoxValue::Int(3)]
            ),
            s("él")
        );
        assert_eq!(
            call(s("héllo"), "char_at", vec![VoxValue::Int(1)]),
            some(s("é"))
        );
        assert_eq!(call(s("hé"), "char_at", vec![VoxValue::Int(9)]), none());
        assert_eq!(
            call(s("héllo"), "index_of", vec![s("l")]),
            some(VoxValue::Int(2))
        );
        assert_eq!(call(s("abc"), "index_of", vec![s("z")]), none());
    }
}

#[cfg(test)]
mod array_materialize_tests {
    use super::materialize_to_list;
    use crate::eval::Interpreter;
    use crate::eval::array_plan::ArrayPlan;
    use crate::eval::caps::CapabilitySet;
    use crate::eval::frame_plan::FramePlan;
    use crate::eval::value::VoxValue;

    #[test]
    fn materialize_to_list_denies_without_py() {
        let mut interp = Interpreter::new(1_000);
        interp.caps = CapabilitySet::parse("net:none").expect("caps");
        let plan = ArrayPlan::zscore(&[1.0, 3.0], 0);
        let caps = interp.caps.clone();
        match materialize_to_list(&mut interp, &plan, &caps) {
            VoxValue::_Denied(what) => assert_eq!(what, "py.to_list"),
            other => panic!("expected capability denial, got {other:?}"),
        }
    }

    #[test]
    fn frame_collect_without_python_is_denied() {
        let mut interp = Interpreter::new(1_000);
        interp.caps = CapabilitySet::parse("net:none").expect("caps");
        let plan = FramePlan::scan_csv("/tmp/never-opened.csv");
        let caps = interp.caps.clone();
        let before = super::collect_materialize_calls();
        match super::materialize_collect(&mut interp, &plan, &caps) {
            VoxValue::_Denied(what) => assert_eq!(what, "py.collect"),
            other => panic!("expected capability denial, got {other:?}"),
        }
        assert_eq!(
            super::collect_materialize_calls(),
            before + 1,
            "collect enters the materializer once"
        );
        assert!(
            !crate::eval::python::worker_spawned(&interp),
            "missing py must not spawn a worker"
        );
    }

    #[test]
    fn frame_collect_decodes_canned_body() {
        let mut interp = Interpreter::new(1_000);
        interp.caps = CapabilitySet::parse("py:allow").expect("caps");
        // Missing worker path — must never be spawned when a canned body is set.
        let missing = std::env::temp_dir().join(format!(
            "vox-frame-missing-worker-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        crate::eval::python::set_python_project(
            &mut interp,
            crate::eval::python::PythonProject {
                root: missing,
                max_fetch_mb: 64,
                timeout: vox_config::timeouts::D_5S,
            },
        );
        let caps = interp.caps.clone();
        let plan = FramePlan::scan_csv("/tmp/fixture.csv");

        let ts_us = 1_700_000_000_000_000_i64;
        let body = vox_python_bridge::encode_typed_frame_fixture(
            &[10, 5],
            1999,
            2,
            ts_us,
            19_723,
            3_600_000_000,
        )
        .expect("typed body");
        super::set_reply_body_for_test(body);
        let records = match super::materialize_collect(&mut interp, &plan, &caps) {
            VoxValue::Result(Ok(inner)) => *inner,
            other => panic!("expected Records Ok, got {other:?}"),
        };
        assert!(
            !crate::eval::python::worker_spawned(&interp),
            "canned body must not spawn the missing worker"
        );
        match &records {
            VoxValue::Records { columns } => {
                assert_eq!(columns[0].0, "revenue");
                assert_eq!(columns[0].1, vec![VoxValue::Int(10), VoxValue::Int(5)]);
                assert_eq!(columns[0].1.len(), 2);
            }
            other => panic!("expected Records, got {other:?}"),
        }
        let n = super::call_builtin_method(&records, "num_rows", vec![], &caps, None);
        assert_eq!(n, Some(VoxValue::Int(2)));
        let revenue = super::call_builtin_method(
            &records,
            "column",
            vec![VoxValue::Str("revenue".into())],
            &caps,
            None,
        );
        assert_eq!(
            revenue,
            Some(VoxValue::list(vec![VoxValue::Int(10), VoxValue::Int(5)]))
        );

        let price = column_values(&records, "price", &caps);
        assert!(
            matches!(price.first(), Some(VoxValue::Decimal(_))),
            "price must be Decimal, got {price:?}"
        );
        assert_eq!(
            price[0],
            VoxValue::Decimal(rust_decimal::Decimal::from_i128_with_scale(1999, 2))
        );

        let when = column_values(&records, "when", &caps);
        assert!(
            matches!(when.first(), Some(VoxValue::DateTime(_))),
            "when must be DateTime, got {when:?}"
        );
        let expected_dt =
            chrono::DateTime::from_timestamp_micros(ts_us).expect("timestamp fixture");
        assert_eq!(when[0], VoxValue::DateTime(expected_dt));

        let day = column_values(&records, "day", &caps);
        assert!(
            matches!(day.first(), Some(VoxValue::Date(_))),
            "day must be Date, got {day:?}"
        );
        let expected_day = chrono::NaiveDate::from_ymd_opt(1970, 1, 1)
            .expect("epoch")
            .checked_add_signed(chrono::Duration::days(19_723))
            .expect("date");
        assert_eq!(day[0], VoxValue::Date(expected_day));

        let elapsed = column_values(&records, "elapsed", &caps);
        assert!(
            matches!(elapsed.first(), Some(VoxValue::Duration(_))),
            "elapsed must be Duration, got {elapsed:?}"
        );
        assert_eq!(
            elapsed[0],
            VoxValue::Duration(chrono::Duration::microseconds(3_600_000_000))
        );

        // null slot → py-plan:, not Records / Option
        let null_body = vox_python_bridge::encode_nullable_i64_frame("revenue", &[Some(1), None])
            .expect("null body");
        super::set_reply_body_for_test(null_body);
        match super::materialize_collect(&mut interp, &plan, &caps) {
            VoxValue::Result(Err(err)) => {
                let msg = match err.as_ref() {
                    VoxValue::Str(s) => s.to_string(),
                    other => panic!("error must be a string, got {other:?}"),
                };
                assert!(msg.starts_with("py-plan:"), "{msg}");
                assert!(!matches!(err.as_ref(), VoxValue::Option(_)));
            }
            VoxValue::Records { .. } => panic!("null body must not become Records"),
            VoxValue::Option(_) => panic!("null body must not become Option"),
            other => panic!("null body must be an error Result, got {other:?}"),
        }
        assert!(
            !crate::eval::python::worker_spawned(&interp),
            "null canned body must not spawn the worker"
        );
    }

    fn column_values(records: &VoxValue, name: &str, caps: &CapabilitySet) -> Vec<VoxValue> {
        match super::call_builtin_method(
            records,
            "column",
            vec![VoxValue::Str(name.into())],
            caps,
            None,
        ) {
            Some(VoxValue::List(items)) => items.to_vec(),
            other => panic!("column({name}) expected a list, got {other:?}"),
        }
    }

    #[test]
    fn plan_json_keeps_host_numbers_out_of_params() {
        let plan = ArrayPlan::zscore(&[1.0, 3.0], 0);
        let text = super::plan_params(&plan).to_string();
        assert!(!text.contains("1.0"), "{text}");
        assert!(!text.contains("3.0"), "{text}");
        assert!(text.contains("mean"), "{text}");
        assert!(text.contains("std"), "{text}");
        assert!(
            text.contains("\"correction\":0") || text.contains("\"correction\": 0"),
            "{text}"
        );
    }

    #[test]
    fn item_shape_call_execute_plan() {
        let mut interp = Interpreter::new(1_000);
        interp.caps = CapabilitySet::parse("net:none").expect("caps");
        let plan = ArrayPlan::from_list(vec![1.0, 3.0]);
        let caps = interp.caps.clone();
        let before = super::materialize_calls();
        match super::materialize_item(&mut interp, &plan, &caps) {
            VoxValue::_Denied(what) => assert_eq!(what, "py.to_list"),
            other => panic!("item must call materialize_to_list, got {other:?}"),
        }
        assert_eq!(
            super::materialize_calls(),
            before + 1,
            "item calls materialize_to_list once"
        );
        match super::materialize_shape(&mut interp, &plan, &caps) {
            VoxValue::_Denied(what) => assert_eq!(what, "py.to_list"),
            other => panic!("shape must call materialize_to_list, got {other:?}"),
        }
        assert_eq!(
            super::materialize_calls(),
            before + 2,
            "shape calls materialize_to_list once"
        );
        let python_src = include_str!("python.rs");
        assert!(
            !python_src.contains("call(\"item\"") && !python_src.contains("call(\"shape\""),
            "item and shape are not Bridge::call method names"
        );
        let eval_src = include_str!("expr.rs");
        assert!(
            !eval_src.contains("call(\"item\"") && !eval_src.contains("call(\"shape\""),
            "eval must not send a wire method named item or shape"
        );
    }

    #[test]
    fn from_list_keeps_i64_max() {
        let value = super::array_from_list(vec![VoxValue::list(vec![VoxValue::Int(
            9_223_372_036_854_775_807,
        )])]);
        match value {
            VoxValue::ArrayPlan(plan) => {
                assert_eq!(plan.host_ints(), Some(&[9_223_372_036_854_775_807_i64][..]));
            }
            other => panic!("from_list of an int must stay an int plan, got {other:?}"),
        }
    }

    fn ok_list(value: VoxValue) -> Vec<VoxValue> {
        match value {
            VoxValue::Result(Ok(inner)) => match *inner {
                VoxValue::List(items) => items.to_vec(),
                other => panic!("expected a list, got {other:?}"),
            },
            other => panic!("expected Ok, got {other:?}"),
        }
    }

    fn float_list(value: VoxValue) -> Vec<f64> {
        ok_list(value)
            .into_iter()
            .map(|item| match item {
                VoxValue::Float(number) => number,
                other => panic!("expected a float, got {other:?}"),
            })
            .collect()
    }

    /// `[1, 3] + [1, 1]` and `[2, 3] * [4, 5]` through `materialize_to_list`.
    /// Op names alone stay green when `combine` drops the right-hand host.
    #[test]
    fn binary_plans_materialize_distinct_hosts() {
        let mut interp = Interpreter::new(1_000);
        interp.caps = CapabilitySet::parse("py:allow").expect("caps");
        let root = python_project_root();
        crate::eval::python::set_python_project(
            &mut interp,
            crate::eval::python::PythonProject {
                root,
                max_fetch_mb: 64,
                timeout: vox_config::timeouts::D_60S,
            },
        );
        let caps = interp.caps.clone();

        let sum = ArrayPlan::from_list(vec![1.0, 3.0]).add(&ArrayPlan::from_list(vec![1.0, 1.0]));
        assert_eq!(
            float_list(materialize_to_list(&mut interp, &sum, &caps)),
            vec![2.0, 4.0],
            "distinct hosts must not both replay the left column"
        );

        let prod = ArrayPlan::from_list(vec![2.0, 3.0]).mul(&ArrayPlan::from_list(vec![4.0, 5.0]));
        assert_eq!(
            float_list(materialize_to_list(&mut interp, &prod, &caps)),
            vec![8.0, 15.0]
        );

        let z = ArrayPlan::zscore(&[1.0, 3.0], 0);
        assert!(
            z.op_names().contains(&"mean") && z.op_names().contains(&"std"),
            "mean and std stay inside the plan: {:?}",
            z.op_names()
        );
        let before = super::materialize_calls();
        assert_eq!(
            float_list(materialize_to_list(&mut interp, &z, &caps)),
            vec![-1.0, 1.0]
        );
        assert_eq!(
            super::materialize_calls(),
            before + 1,
            "z-score is one execute_plan"
        );
    }

    /// Project root whose worker can import numpy and pyarrow.
    ///
    /// Uses `python3` when those modules are already installed. Otherwise a
    /// temp venv shim points at an interpreter that can already import the
    /// cached wheels. This does not install packages.
    fn python_project_root() -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!(
            "vox-array-plan-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&root).expect("project root");
        if python_imports_array_stack(std::path::Path::new("python3"), None) {
            return root;
        }
        let Some((python, pythonpath)) = cached_array_stack() else {
            panic!("numpy and pyarrow must import under python3 or a cached 3.12 interpreter");
        };
        write_venv_shim(&root, &python, &pythonpath);
        root
    }

    fn python_imports_array_stack(
        python: &std::path::Path,
        pythonpath: Option<&std::ffi::OsStr>,
    ) -> bool {
        let mut cmd = std::process::Command::new(python);
        cmd.arg("-c").arg("import numpy, pyarrow");
        cmd.stdout(std::process::Stdio::null());
        cmd.stderr(std::process::Stdio::null());
        if let Some(pythonpath) = pythonpath {
            cmd.env("PYTHONPATH", pythonpath);
        }
        cmd.status().is_ok_and(|status| status.success())
    }

    fn cached_array_stack() -> Option<(std::path::PathBuf, std::ffi::OsString)> {
        let home = std::env::var_os("HOME")?;
        let archive = std::path::PathBuf::from(home).join(".cache/uv/archive-v0");
        let mut numpy_parent = None;
        let mut pyarrow_parent = None;
        for entry in std::fs::read_dir(&archive).ok()?.flatten() {
            let path = entry.path();
            if numpy_parent.is_none() {
                let site = path.join("lib/python3.12/site-packages");
                if site.join("numpy").is_dir() {
                    numpy_parent = Some(site);
                }
            }
            if pyarrow_parent.is_none() {
                if path.join("pyarrow").join("__init__.py").is_file() {
                    pyarrow_parent = Some(path.clone());
                } else {
                    let site = path.join("lib/python3.12/site-packages");
                    if site.join("pyarrow").is_dir() {
                        pyarrow_parent = Some(site);
                    }
                }
            }
            if numpy_parent.is_some() && pyarrow_parent.is_some() {
                break;
            }
        }
        let numpy_parent = numpy_parent?;
        let pyarrow_parent = pyarrow_parent?;
        let pythonpath = std::env::join_paths([&numpy_parent, &pyarrow_parent]).ok()?;
        let python = python312_candidates().into_iter().find(|candidate| {
            candidate.is_file() && python_imports_array_stack(candidate, Some(&pythonpath))
        })?;
        Some((python, pythonpath))
    }

    fn python312_candidates() -> Vec<std::path::PathBuf> {
        let Some(home) = std::env::var_os("HOME") else {
            return Vec::new();
        };
        let home = std::path::PathBuf::from(home);
        let mut candidates = vec![home.join(".local/bin/python3.12")];
        let uv_pythons = home.join(".local/share/uv/python");
        if let Ok(entries) = std::fs::read_dir(uv_pythons) {
            for entry in entries.flatten() {
                let path = entry.path();
                candidates.push(path.join("bin/python3.12"));
                candidates.push(path.join("bin/python3"));
            }
        }
        candidates
    }

    fn write_venv_shim(
        root: &std::path::Path,
        python: &std::path::Path,
        pythonpath: &std::ffi::OsStr,
    ) {
        let bin_dir = root.join(".vox/python/.venv/bin");
        std::fs::create_dir_all(&bin_dir).expect("venv bin");
        let shim = bin_dir.join("python");
        let pythonpath = pythonpath.to_string_lossy();
        let script = format!(
            "#!/bin/sh\nexport PYTHONPATH=\"{pythonpath}:$PYTHONPATH\"\nexec \"{}\" \"$@\"\n",
            python.display()
        );
        std::fs::write(&shim, script).expect("venv python");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&shim, std::fs::Permissions::from_mode(0o755))
                .expect("venv python mode");
        }
    }

    #[test]
    fn array_numeric_roundtrip() {
        let mut interp = Interpreter::new(1_000);
        interp.caps = CapabilitySet::parse("py:allow").expect("caps");
        let caps = interp.caps.clone();
        let plan = ArrayPlan::from_list(vec![0.0]);

        let min_body = vox_python_bridge::encode_i64_column(&[i64::MIN]).expect("i64 body");
        super::set_reply_body_for_test(min_body);
        let mins = ok_list(materialize_to_list(&mut interp, &plan, &caps));
        assert_eq!(mins, vec![VoxValue::Int(i64::MIN)]);

        let overflow_body =
            vox_python_bridge::encode_u64_column(&[i64::MAX as u64 + 1]).expect("u64 body");
        super::set_reply_body_for_test(overflow_body);
        match materialize_to_list(&mut interp, &plan, &caps) {
            VoxValue::Result(Err(err)) => match *err {
                VoxValue::Str(text) => {
                    assert!(text.starts_with("py:"), "{text}");
                    assert!(text.contains("uint64"), "{text}");
                    assert!(!text.starts_with("py-plan:"), "{text}");
                    assert!(!text.starts_with("py-env:"), "{text}");
                }
                other => panic!("uint64 error must be a string, got {other:?}"),
            },
            other => panic!("uint64 above i64::MAX must error, got {other:?}"),
        }

        let widened = f64::from(0.1f32);
        assert_ne!(widened, 0.1f64);
        let f32_body = vox_python_bridge::encode_f32_column(&[0.1f32]).expect("f32 body");
        super::set_reply_body_for_test(f32_body);
        let floats = ok_list(materialize_to_list(&mut interp, &plan, &caps));
        assert_eq!(floats, vec![VoxValue::Float(widened)]);
    }
}

/// `Records` answers row count and a concrete column without a worker.
#[cfg(test)]
mod records_column_tests {
    use super::*;

    #[test]
    fn records_num_rows_and_column() {
        let rows = VoxValue::Records {
            columns: vec![(
                "revenue".to_string(),
                vec![VoxValue::Int(10), VoxValue::Int(5)],
            )],
        };
        let caps = crate::eval::caps::CapabilitySet::developer_default();
        let n = call_builtin_method(&rows, "num_rows", vec![], &caps, None);
        assert_eq!(n, Some(VoxValue::Int(2)));
        let col = call_builtin_method(
            &rows,
            "column",
            vec![VoxValue::Str("revenue".into())],
            &caps,
            None,
        );
        assert_eq!(
            col,
            Some(VoxValue::list(vec![VoxValue::Int(10), VoxValue::Int(5)]))
        );
        let missing = call_builtin_method(
            &rows,
            "column",
            vec![VoxValue::Str("absent".into())],
            &caps,
            None,
        );
        match missing {
            Some(VoxValue::Result(Err(err))) => {
                assert!(
                    !matches!(err.as_ref(), VoxValue::Option(_) | VoxValue::Null),
                    "missing name must not be a nullable cell"
                );
            }
            Some(VoxValue::Option(_)) => panic!("missing name returned a nullable wrapper"),
            other => panic!("missing name must be an error value, got {other:?}"),
        }
    }
}
