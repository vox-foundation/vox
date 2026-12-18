//! `vox-lsp` binary — Language Server Protocol frontend for Vox sources.

use std::process::ExitCode;

#[derive(Debug, PartialEq, Eq)]
enum CliAction {
    RunServer,
    PrintVersion,
    PrintHelp,
}

fn parse_cli_action<'a>(args: impl IntoIterator<Item = &'a str>) -> Result<CliAction, String> {
    let mut iter = args.into_iter();
    let _bin = iter.next();
    for arg in iter {
        match arg {
            "--version" | "-V" => return Ok(CliAction::PrintVersion),
            "--help" | "-h" => return Ok(CliAction::PrintHelp),
            "--stdio" => {}
            other => {
                return Err(format!(
                    "vox-lsp: unknown argument `{other}` (try `--help` or `--version`)"
                ));
            }
        }
    }
    Ok(CliAction::RunServer)
}

fn version_line() -> String {
    format!("vox-lsp {}", env!("CARGO_PKG_VERSION"))
}

fn help_text() -> String {
    format!(
        "{}\nVox Language Server Protocol frontend (JSON-RPC over stdio).\n\nUSAGE:\n    vox-lsp [OPTIONS]\n\nOPTIONS:\n    --stdio          Use stdio JSON-RPC transport (default)\n    -h, --help       Print help information\n    -V, --version    Print version information\n",
        version_line()
    )
}

fn main() -> ExitCode {
    let raw_args: Vec<String> = std::env::args().collect();
    let arg_refs: Vec<&str> = raw_args.iter().map(String::as_str).collect();
    match parse_cli_action(arg_refs) {
        Ok(CliAction::PrintVersion) => {
            println!("{}", version_line());
            ExitCode::SUCCESS
        }
        Ok(CliAction::PrintHelp) => {
            print!("{}", help_text());
            ExitCode::SUCCESS
        }
        Ok(CliAction::RunServer) => {
            let rt = match tokio::runtime::Runtime::new() {
                Ok(rt) => rt,
                Err(e) => {
                    eprintln!("vox-lsp: failed to initialize Tokio runtime: {e}");
                    return ExitCode::FAILURE;
                }
            };
            rt.block_on(vox_lsp::server::run());
            ExitCode::SUCCESS
        }
        Err(msg) => {
            eprintln!("{msg}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_action_recognizes_version_and_help_flags() {
        assert_eq!(
            parse_cli_action(["vox-lsp", "--version"]),
            Ok(CliAction::PrintVersion)
        );
        assert_eq!(
            parse_cli_action(["vox-lsp", "-V"]),
            Ok(CliAction::PrintVersion)
        );
        assert_eq!(
            parse_cli_action(["vox-lsp", "--help"]),
            Ok(CliAction::PrintHelp)
        );
        assert_eq!(
            parse_cli_action(["vox-lsp", "-h"]),
            Ok(CliAction::PrintHelp)
        );
        assert_eq!(parse_cli_action(["vox-lsp"]), Ok(CliAction::RunServer));
        assert_eq!(
            parse_cli_action(["vox-lsp", "--stdio"]),
            Ok(CliAction::RunServer)
        );
        assert!(parse_cli_action(["vox-lsp", "--bogus"]).is_err());
    }

    #[test]
    fn version_line_has_binary_and_pkg_version() {
        assert_eq!(
            version_line(),
            format!("vox-lsp {}", env!("CARGO_PKG_VERSION"))
        );
    }
}
