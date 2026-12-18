//! GBNF grammar emitter for `vox-grammar-export`.
//!
//! Emits a left-recursion-free GGML GBNF grammar covering full Vox modules
//! and `RunMode::Script` top-level statements.

/// Emit a complete, left-recursion-free GBNF grammar for Vox modules and scripts.
#[must_use]
pub fn emit_gbnf() -> String {
    let mut g = String::with_capacity(8192);

    g.push_str("root ::= module\n");
    g.push_str("module ::= (ws (decl | script_stmt))* ws\n");
    g.push_str("script_stmt ::= stmt\n\n");

    // ── Declarations (left-recursion-free, keyword/decorator prefixed) ───────
    g.push_str("decl ::= import_decl | type_decl | table_decl | index_decl | fn_decl\n");
    g.push_str("     | query_decl | mutation_decl | server_decl | tool_decl | resource_decl\n");
    g.push_str("     | workflow_decl | activity_decl | actor_decl | state_machine_decl\n");
    g.push_str("     | routes_decl | component_decl | test_decl | forall_decl\n");
    g.push_str("     | agent_decl | environment_decl\n\n");

    // Imports
    g.push_str("import_decl ::= \"import\" ws1 import_target (ws \",\" ws import_target)*\n");
    g.push_str("import_target ::= (\"py\" ws1 ident ws1 \"from\" ws1 string_lit) | (\"rust:\" ident) | string_lit (ws1 \"as\" ws1 ident)? | ident (\".\" ident)*\n\n");

    // Types
    g.push_str("type_decl ::= (\"pub\" ws1)? \"type\" ws1 ident (ws \"=\" ws type_body | ws struct_body)\n");
    g.push_str("type_body ::= adt_variants | struct_body | type_expr\n");
    g.push_str("adt_variants ::= \"|\" ws variant (ws \"|\" ws variant)*\n");
    g.push_str("variant ::= ident (ws \"(\" ws field_list ws \")\")?\n");
    g.push_str(
        "struct_body ::= \"{\" ws (field_def (ws \",\" ws field_def)* (ws \",\")? ws)? \"}\"\n",
    );
    g.push_str("field_list ::= field_def (ws \",\" ws field_def)*\n");
    g.push_str("field_def ::= ident ws \":\" ws type_expr\n\n");

    // Tables & Indexes
    g.push_str("table_decl ::= (decorator ws)* (\"@table\" | \"table\") ws1 (\"type\" ws1)? ident ws struct_body\n");
    g.push_str("index_decl ::= (\"@index\" | \"index\") ws1 ident \".\" ident ws1 \"on\" ws \"(\" ws ident (ws \",\" ws ident)* ws \")\"\n\n");

    // Functions & Endpoints & MCP
    g.push_str("fn_decl ::= (decorator ws)* (\"pub\" ws1)? (\"async\" ws1)? \"fn\" ws1 ident ws \"(\" ws params? ws \")\" (ws1 \"to\" ws1 type_expr)? ws block\n");
    g.push_str("query_decl ::= (decorator ws)* (\"@query\" ws1 \"fn\" | \"query\") ws1 ident ws \"(\" ws params? ws \")\" (ws1 \"to\" ws1 type_expr)? ws block\n");
    g.push_str("mutation_decl ::= (decorator ws)* (\"@mutation\" ws1 \"fn\" | \"mutation\") ws1 ident ws \"(\" ws params? ws \")\" (ws1 \"to\" ws1 type_expr)? ws block\n");
    g.push_str("server_decl ::= (decorator ws)* (\"@server\" ws1 \"fn\" | \"server\") ws1 ident ws \"(\" ws params? ws \")\" (ws1 \"to\" ws1 type_expr)? ws block\n");
    g.push_str("tool_decl ::= (\"@mcp.tool\" (ws \"(\" ws string_lit ws \")\" | ws1 string_lit)? ws1 \"fn\" | \"tool\") ws1 ident ws \"(\" ws params? ws \")\" (ws1 \"to\" ws1 type_expr)? ws block\n");
    g.push_str("resource_decl ::= (\"@mcp.resource\" (ws \"(\" ws string_lit ws \")\" | ws1 string_lit)? ws1 \"fn\" | \"resource\") ws1 ident ws \"(\" ws params? ws \")\" (ws1 \"to\" ws1 type_expr)? ws block\n");
    g.push_str("test_decl ::= \"@test\" ws1 \"fn\" ws1 ident ws \"(\" ws \")\" (ws1 \"to\" ws1 type_expr)? ws block\n");
    g.push_str("forall_decl ::= \"@forall\" (ws \"(\" ws string_lit ws \")\")? ws1 \"fn\" ws1 ident ws \"(\" ws params ws \")\" (ws1 \"to\" ws1 type_expr)? ws block\n");
    g.push_str("params ::= param (ws \",\" ws param)*\n");
    g.push_str("param ::= ident ws \":\" ws type_expr (ws \"?\")?\n\n");

    // Durable execution & Agents & Environments
    g.push_str("workflow_decl ::= \"workflow\" ws1 ident ws \"(\" ws params? ws \")\" (ws1 \"to\" ws1 type_expr)? ws block\n");
    g.push_str("activity_decl ::= \"activity\" ws1 ident ws \"(\" ws params? ws \")\" (ws1 \"to\" ws1 type_expr)? ws block\n");
    g.push_str("actor_decl ::= \"actor\" ws1 ident ws \"{\" (ws actor_member)* ws \"}\"\n");
    g.push_str("actor_member ::= state_decl | (\"on\" ws1 ident ws \"(\" ws params? ws \")\" (ws1 \"to\" ws1 type_expr)? ws block)\n");
    g.push_str("agent_decl ::= \"agent\" ws1 ident ws \"{\" (ws actor_member)* ws \"}\"\n");
    g.push_str(
        "environment_decl ::= \"environment\" ws1 ident ws \"{\" (ws env_field)* ws \"}\"\n",
    );
    g.push_str("env_field ::= ident ws \":\" ws type_expr ws \"=\" ws expr\n\n");

    // State Machines
    g.push_str("state_machine_decl ::= (\"partial\" ws1)? \"state_machine\" ws1 ident ws \"{\" (ws sm_member)* ws \"}\"\n");
    g.push_str("sm_member ::= sm_state | sm_transition\n");
    g.push_str(
        "sm_state ::= (\"terminal\" ws1)? \"state\" ws1 ident (ws \"(\" ws field_list ws \")\")?\n",
    );
    g.push_str("sm_transition ::= \"on\" ws1 ident (ws \"(\" ws ident (ws \",\" ws ident)* ws \")\")? ws1 \"from\" ws1 (ident | \"_\") ws \"->\" ws ident\n\n");

    // Routes & Components (including VUV v2 tags)
    g.push_str("routes_decl ::= \"routes\" ws \"{\" (ws route_entry)* ws \"}\"\n");
    g.push_str("route_entry ::= string_lit ws1 \"to\" ws1 ident (ws with_clause)?\n");
    g.push_str("with_clause ::= \"with\" ws \"{\" (ws ident ws \":\" ws expr)* ws \"}\"\n");
    g.push_str("component_decl ::= (\"@component\" ws1 \"fn\" ws1 ident ws \"(\" ws params? ws \")\" (ws1 \"to\" ws1 type_expr)? ws block) | (\"component\" ws1 ident ws \"(\" ws params? ws \")\" ws reactive_block)\n");
    g.push_str(
        "reactive_block ::= \"{\" (ws reactive_member)* (ws \"view:\" ws view_expr)? ws \"}\"\n",
    );
    g.push_str("reactive_member ::= state_decl | derived_decl | effect_block | mount_block | cleanup_block | stmt\n");
    g.push_str("state_decl ::= \"state\" ws1 ident (ws \":\" ws type_expr)? ws \"=\" ws expr\n");
    g.push_str(
        "derived_decl ::= \"derived\" ws1 ident (ws \":\" ws type_expr)? ws \"=\" ws expr\n",
    );
    g.push_str("effect_block ::= \"effect\" ws block\n");
    g.push_str("mount_block ::= \"mount\" ws block\n");
    g.push_str("cleanup_block ::= \"cleanup\" ws block\n");
    g.push_str("view_expr ::= vuv_view_call | expr\n");
    g.push_str("vuv_view_call ::= vuv_tag ws \"(\" ws view_args? ws \")\" (ws \"{\" (ws view_child)* ws \"}\")?\n");
    g.push_str("view_child ::= vuv_view_call | expr\n");
    g.push_str("vuv_tag ::= \"app_shell\" | \"dock_shell\" | \"split_pane\" | \"scroll_area\" | \"bento_grid\" | \"bento_card\" | \"surface_header\" | \"toolbar\" | \"status_bar\" | \"route_outlet\" | \"stat_kpi\" | \"sparkline\" | \"area_chart\" | \"data_table\" | \"terminal_well\" | \"empty_state\" | \"skeleton\" | \"combobox\" | \"dialog\" | \"sheet\" | \"popover\" | \"dropdown_menu\" | \"command_palette\" | \"tabs\" | \"tab\" | \"switch\" | \"slider\" | \"rotary_knob\" | \"icon\" | \"badge\" | \"avatar\" | ident\n");
    g.push_str("view_args ::= view_arg (ws \",\" ws view_arg)*\n");
    g.push_str("view_arg ::= ident ws \"=\" ws expr\n\n");

    // Decorators
    g.push_str("decorator ::= \"@require\" ws \"(\" ws expr ws \")\" | \"@ensure\" ws \"(\" ws expr ws \")\" | \"@invariant\" ws \"(\" ws expr ws \")\" | \"@llm\" | \"@pure\" | \"@traced\" | \"@fuzz\" | \"@uses\" ws \"(\" ws ident (ws \",\" ws ident)* ws \")\"\n\n");

    // Statements
    g.push_str("stmt ::= let_stmt | assign_stmt | return_stmt | while_stmt | loop_stmt | break_stmt | continue_stmt | expr_stmt\n");
    g.push_str(
        "let_stmt ::= \"let\" ws1 (\"mut\" ws1)? ident (ws \":\" ws type_expr)? ws \"=\" ws expr\n",
    );
    g.push_str("assign_stmt ::= ident ws assign_op ws expr\n");
    g.push_str("assign_op ::= \"=\" | \"+=\" | \"-=\" | \"*=\" | \"/=\"\n");
    g.push_str("return_stmt ::= \"return\" (ws1 expr)?\n");
    g.push_str("while_stmt ::= \"while\" ws1 expr ws block\n");
    g.push_str("loop_stmt ::= \"loop\" ws block\n");
    g.push_str("break_stmt ::= \"break\"\n");
    g.push_str("continue_stmt ::= \"continue\"\n");
    g.push_str("expr_stmt ::= pipe_expr\n");
    g.push_str("block ::= \"{\" (ws stmt)* (ws expr)? ws \"}\"\n\n");

    // Expressions (strictly iterative / stratified — zero left-recursion)
    g.push_str("expr ::= pipe_expr\n");
    g.push_str("pipe_expr ::= or_expr (ws \"|>\" ws or_expr)*\n");
    g.push_str("or_expr ::= and_expr (ws \"or\" ws1 and_expr)*\n");
    g.push_str("and_expr ::= cmp_expr (ws \"and\" ws1 cmp_expr)*\n");
    g.push_str("cmp_expr ::= add_expr (ws cmp_op ws add_expr)*\n");
    g.push_str("cmp_op ::= \"==\" | \"!=\" | \"<=\" | \">=\" | \"<\" | \">\"\n");
    g.push_str("add_expr ::= mul_expr (ws (\"+\" | \"-\") ws mul_expr)*\n");
    g.push_str("mul_expr ::= unary_expr (ws (\"*\" | \"/\" | \"%\") ws unary_expr)*\n");
    g.push_str("unary_expr ::= (\"not\" ws1 | \"-\" ws)? postfix_expr\n");
    g.push_str("postfix_expr ::= atom (ws postfix_op)*\n");
    g.push_str("postfix_op ::= \"(\" ws args? ws \")\" | \".\" ident (ws \"(\" ws args? ws \")\")? | \"[\" ws expr ws \"]\"\n");
    g.push_str("atom ::= literal | match_expr | if_expr | for_expr | lambda_expr | spawn_expr | with_expr | vuv_view_call | list_lit | record_lit | paren_or_tuple | ident\n\n");

    g.push_str("match_expr ::= \"match\" ws1 expr ws \"{\" (ws match_arm)* ws \"}\"\n");
    g.push_str("match_arm ::= pattern ws \"->\" ws expr\n");
    g.push_str("pattern ::= literal | \"_\" | ident (ws \"(\" ws (ident (ws \",\" ws ident)*)? ws \")\")?\n");
    g.push_str("if_expr ::= \"if\" ws1 expr ws block (ws \"else\" ws (block | if_expr))?\n");
    g.push_str("for_expr ::= \"for\" ws1 ident ws1 \"in\" ws1 expr ws block\n");
    g.push_str("lambda_expr ::= \"fn\" ws \"(\" ws params? ws \")\" ws (block | expr)\n");
    g.push_str("spawn_expr ::= \"spawn\" ws1 expr\n");
    g.push_str("with_expr ::= \"with\" ws1 expr ws record_lit\n");
    g.push_str("args ::= expr (ws \",\" ws expr)*\n\n");

    // Literals
    g.push_str("literal ::= float_lit | int_lit | string_lit | bool_lit | \"Unit\"\n");
    g.push_str("int_lit ::= \"-\"? [0-9]+\n");
    g.push_str("float_lit ::= \"-\"? [0-9]+ \".\" [0-9]+\n");
    g.push_str(
        "string_lit ::= \"\\\"\" ([^\"\\\\] | \"\\\\\" ([\"\\\\/bfnrt\"] | \"u\" [0-9a-fA-F]{4}))* \"\\\"\"\n",
    );
    g.push_str("bool_lit ::= \"true\" | \"false\"\n");
    g.push_str(
        "record_lit ::= \"{\" ws (field_init (ws \",\" ws field_init)* (ws \",\")? ws)? \"}\"\n",
    );
    g.push_str("field_init ::= ident ws \":\" ws expr\n");
    g.push_str("list_lit ::= \"[\" ws (expr (ws \",\" ws expr)*)? ws \"]\"\n");
    g.push_str("paren_or_tuple ::= \"(\" ws (expr (ws \",\" ws expr)*)? ws \")\"\n\n");

    // Type expressions
    g.push_str("type_expr ::= generic_type | fn_type | tuple_type | simple_type | \"Unit\"\n");
    g.push_str("simple_type ::= ident\n");
    g.push_str("generic_type ::= ident ws \"[\" ws type_expr (ws \",\" ws type_expr)* ws \"]\"\n");
    g.push_str("fn_type ::= \"fn\" ws \"(\" ws (type_expr (ws \",\" ws type_expr)*)? ws \")\" ws1 \"to\" ws1 type_expr\n");
    g.push_str("tuple_type ::= \"(\" ws type_expr ws \",\" ws (type_expr (ws \",\" ws type_expr)*)? ws \")\"\n\n");

    // Terminals & whitespace
    g.push_str("ident ::= [a-zA-Z_] [a-zA-Z0-9_]*\n");
    g.push_str("ws ::= ([ \\t\\r\\n] | \"//\" [^\\n]* \"\\n\")*\n");
    g.push_str("ws1 ::= ([ \\t\\r\\n] | \"//\" [^\\n]* \"\\n\")+\n");

    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gbnf_covers_full_module_script_and_vuv_v2() {
        let gbnf = emit_gbnf();
        assert!(gbnf.contains("root ::= module"));
        assert!(gbnf.contains("module ::= (ws (decl | script_stmt))* ws"));
        for required in [
            "import_decl",
            "type_decl",
            "table_decl",
            "index_decl",
            "fn_decl",
            "query_decl",
            "mutation_decl",
            "server_decl",
            "tool_decl",
            "resource_decl",
            "workflow_decl",
            "activity_decl",
            "actor_decl",
            "state_machine_decl",
            "routes_decl",
            "component_decl",
            "reactive_block",
            "state_decl",
            "derived_decl",
            "\"view:\"",
            "app_shell",
            "dock_shell",
            "split_pane",
            "scroll_area",
            "bento_grid",
            "script_stmt ::= stmt",
        ] {
            assert!(
                gbnf.contains(required),
                "missing GBNF token/rule: {required}"
            );
        }
    }

    #[test]
    fn gbnf_has_no_direct_left_recursion_on_any_rule() {
        let gbnf = emit_gbnf();
        for line in gbnf.lines() {
            let trimmed = line.trim();
            if let Some((lhs, rhs)) = trimmed.split_once("::=") {
                let lhs = lhs.trim();
                for alt in rhs.split('|') {
                    let first_tok = alt
                        .trim()
                        .trim_start_matches('(')
                        .split_whitespace()
                        .next()
                        .unwrap_or("");
                    assert_ne!(
                        first_tok, lhs,
                        "direct left recursion detected in rule `{lhs}`: `{trimmed}`"
                    );
                }
            }
        }
    }

    #[test]
    fn gbnf_string_lit_uses_valid_escape_class_and_all_rules_are_defined_and_reachable() {
        use std::collections::{HashMap, HashSet};

        let gbnf = emit_gbnf();
        assert!(!gbnf.contains("\"\\\\\" ."), "invalid GBNF wildcard `.`");
        assert!(
            !gbnf.contains("vuv_child"),
            "unused rule vuv_child must be removed"
        );

        let mut rules: HashMap<String, String> = HashMap::new();
        let mut current_lhs: Option<String> = None;
        for line in gbnf.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some((lhs, rhs)) = trimmed.split_once("::=") {
                let lhs = lhs.trim().to_string();
                rules.insert(lhs.clone(), rhs.trim().to_string());
                current_lhs = Some(lhs);
            } else if let Some(lhs) = &current_lhs {
                rules.entry(lhs.clone()).and_modify(|s| {
                    s.push(' ');
                    s.push_str(trimmed);
                });
            }
        }

        fn extract_non_terminals(rhs: &str) -> Vec<String> {
            let mut out = Vec::new();
            let bytes = rhs.as_bytes();
            let mut i = 0;
            while i < bytes.len() {
                match bytes[i] {
                    b'"' => {
                        i += 1;
                        while i < bytes.len() {
                            if bytes[i] == b'\\' {
                                i += 2;
                            } else if bytes[i] == b'"' {
                                i += 1;
                                break;
                            } else {
                                i += 1;
                            }
                        }
                    }
                    b'[' => {
                        i += 1;
                        while i < bytes.len() {
                            if bytes[i] == b'\\' {
                                i += 2;
                            } else if bytes[i] == b']' {
                                i += 1;
                                break;
                            } else {
                                i += 1;
                            }
                        }
                    }
                    b'{' => {
                        i += 1;
                        while i < bytes.len() && bytes[i] != b'}' {
                            i += 1;
                        }
                        i += 1;
                    }
                    b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                        let start = i;
                        while i < bytes.len()
                            && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_')
                        {
                            i += 1;
                        }
                        out.push(rhs[start..i].to_string());
                    }
                    _ => i += 1,
                }
            }
            out
        }

        let mut referenced = HashSet::new();
        for (lhs, rhs) in &rules {
            for nt in extract_non_terminals(rhs) {
                assert!(
                    rules.contains_key(&nt),
                    "rule `{lhs}` references undefined non-terminal `{nt}`"
                );
                referenced.insert(nt);
            }
        }

        for lhs in rules.keys() {
            if lhs != "root" {
                assert!(
                    referenced.contains(lhs),
                    "defined GBNF rule `{lhs}` is unused/unreachable"
                );
            }
        }
    }
}
