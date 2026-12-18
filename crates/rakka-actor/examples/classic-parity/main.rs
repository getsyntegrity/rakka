//! CLI mirroring the Java oracle (`oracle/src/main/java/pilot/Cli.java`):
//!
//! ```text
//! classic-parity path-from-string         stdin = one JSON string literal  -> one JSON result
//! classic-parity path-from-string-lines   stdin = one JSON string literal per line -> one JSON result per line
//! classic-parity scenario                 stdin = one scenario JSON (see `scenario`) -> one JSON trace
//! classic-parity scenario-lines           stdin = one scenario JSON per line -> one JSON trace per line
//! ```

mod actor_system_setup_cases;
mod become_cases;
mod bytes_cases;
mod child_names;
mod config_hocon_cases;
mod config_origin_cases;
mod config_render;
mod config_settings_cases;
mod deploy_cases;
mod deployer_cases;
mod deployer_settings_cases;
mod dynamic_access_cases;
mod event_bus_cases;
mod fronteras_cases;
mod guardian_strategies;
mod hooked;
mod json;
mod jvm_view;
mod lifecycle_cases;
mod lifecycle_context_cases;
mod lifecycle_system_cases;
mod logging_adapter_cases;
mod mailbox_cases;
mod marker_logging_cases;
mod path_address_cases;
mod path_case;
mod provider_selection_cases;
mod refusing;
mod scenario;
mod scheduler_cases;
mod serialization_cases;
mod silent_cases;
mod silent_deployment_cases;
mod structures_cases;
mod supervision_cases;
mod supervision_hooks_cases;
mod supervision_hooks_children_cases;
mod text_escape;
mod unhandled_forwarder_cases;
mod util_core_cases;
mod wildcard_winners;
mod xorshift;

use std::io::{Read, Write};
use std::process::ExitCode;

use json::parse_str;
use path_case::path_from_string;

fn usage() -> ExitCode {
    eprintln!(
        "usage: classic-parity path-from-string | path-from-string-lines | scenario | scenario-lines | path-address-case | util-core-case | util-core-all   (JSON on stdin)"
    );
    ExitCode::from(2)
}

/// The case id on stdin: the input without its final newline.
fn requested_id(input: &str) -> &str {
    input.strip_suffix('\n').unwrap_or(input)
}

/// `<family>-case`: stdin is one oracle case id (ASCII-escaped); prints the line Rust produces for it.
fn oracle_case(out: &mut impl Write, input: &str, lines: Vec<(String, String)>) -> ExitCode {
    oracle_case_for(out, input, |_| lines)
}

/// Like [`oracle_case`] for a family that can produce its lines knowing the id it was asked for (so that it skips the expensive cases that are not that one).
fn oracle_case_for(
    out: &mut impl Write,
    input: &str,
    lines_for: impl FnOnce(&str) -> Vec<(String, String)>,
) -> ExitCode {
    let id = requested_id(input);
    match lines_for(id).iter().find(|(case, _)| case == id) {
        Some((_, line)) => {
            writeln!(out, "{line}").ok();
            ExitCode::SUCCESS
        }
        None => {
            eprintln!("no Rust case for id: {id}");
            ExitCode::from(2)
        }
    }
}

/// `<family>-ids`: the case ids Rust implements (the oracle lists its own with `<family>-ids` too).
fn print_ids(out: &mut impl Write, lines: Vec<(String, String)>) {
    for (id, _) in lines {
        writeln!(out, "{id}").ok();
    }
}

/// The scripts of `ByteStringBuilder` corrupt one on purpose, and the recordings have nothing on the standard error: only the panic of
/// the builder is kept quiet, any other is reported as always.
fn expect_the_panics_of_a_corrupted_builder() {
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        let of_builder = |at: &std::panic::Location| at.file().ends_with("byte_string/builder.rs");
        if !panic.location().is_some_and(of_builder) {
            report(panic);
        }
    }));
}

fn main() -> ExitCode {
    expect_the_panics_of_a_corrupted_builder();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 1 {
        return usage();
    }
    let mut input = String::new();
    if std::io::stdin().read_to_string(&mut input).is_err() {
        eprintln!("stdin is not valid UTF-8");
        return ExitCode::from(2);
    }
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    match args[0].as_str() {
        "config-render-lines" => {
            for line in input.split('\n').filter(|l| !l.is_empty()) {
                writeln!(out, "{}", config_render::line(line)).ok();
            }
        }
        "wildcard-winners" => {
            for line in input.split('\n').filter(|l| !l.is_empty()) {
                writeln!(out, "{}", wildcard_winners::winner(line)).ok();
            }
        }
        "scenario-lines" => {
            for line in input.split('\n').filter(|l| !l.is_empty()) {
                match scenario::run(line) {
                    Ok(trace) => {
                        writeln!(out, "{trace}").ok();
                    }
                    Err(e) => {
                        eprintln!("{e}");
                        return ExitCode::from(2);
                    }
                }
            }
        }
        "become" => match become_cases::run(&input) {
            Ok(line) => {
                writeln!(out, "{line}").ok();
            }
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::from(2);
            }
        },
        "lifecycle" => match lifecycle_cases::run(&input) {
            Ok(line) => {
                writeln!(out, "{line}").ok();
            }
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::from(2);
            }
        },
        "silent" => match silent_cases::run(&input) {
            Ok(line) => {
                writeln!(out, "{line}").ok();
            }
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::from(2);
            }
        },
        "supervision" => match supervision_cases::run(&input) {
            Ok(line) => {
                writeln!(out, "{line}").ok();
            }
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::from(2);
            }
        },
        "scenario" => match scenario::run(&input) {
            Ok(trace) => {
                writeln!(out, "{trace}").ok();
            }
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::from(2);
            }
        },
        "path-from-string" => {
            let lit = input.strip_suffix('\n').unwrap_or(&input);
            match parse_str(lit) {
                Ok(s) => writeln!(out, "{}", path_from_string(&s)).ok(),
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::from(2);
                }
            };
        }
        "path-address-ids" => print_ids(&mut out, path_address_cases::rust_lines()),
        "util-core-ids" => print_ids(&mut out, util_core_cases::rust_lines()),
        "util-core-all" => {
            for (_, line) in util_core_cases::rust_lines() {
                writeln!(out, "{line}").ok();
            }
        }
        "path-address-case" => {
            return oracle_case(&mut out, &input, path_address_cases::rust_lines());
        }
        "util-core-case" => {
            return oracle_case_for(&mut out, &input, |id| {
                util_core_cases::rust_lines_for(Some(id))
            });
        }
        "config-hocon-ids" => print_ids(&mut out, config_hocon_cases::rust_lines()),
        "config-hocon-all" => {
            for (_, line) in config_hocon_cases::rust_lines() {
                writeln!(out, "{line}").ok();
            }
        }
        "config-hocon-case" => {
            return oracle_case(&mut out, &input, config_hocon_cases::rust_lines());
        }
        "config-origin-ids" => print_ids(&mut out, config_origin_cases::rust_lines()),
        "config-origin-case" => {
            return oracle_case(&mut out, &input, config_origin_cases::rust_lines());
        }
        "serialization-ids" => print_ids(&mut out, serialization_cases::rust_lines()),
        "serialization-case" => {
            return oracle_case(&mut out, &input, serialization_cases::rust_lines());
        }
        "dynamic-access-ids" => print_ids(&mut out, dynamic_access_cases::rust_lines()),
        "dynamic-access-all" => {
            for (_, line) in dynamic_access_cases::rust_lines() {
                writeln!(out, "{line}").ok();
            }
        }
        "dynamic-access-case" => {
            return oracle_case(&mut out, &input, dynamic_access_cases::rust_lines());
        }
        "unhandled-forwarder-case" => {
            return oracle_case_for(&mut out, &input, |id| {
                unhandled_forwarder_cases::rust_lines_where(|case| case == id)
            });
        }
        "logging-adapter-ids" => print_ids(&mut out, logging_adapter_cases::rust_lines()),
        "logging-adapter-case" => {
            return oracle_case(&mut out, &input, logging_adapter_cases::rust_lines());
        }
        "marker-logging-ids" => print_ids(&mut out, marker_logging_cases::rust_lines()),
        "marker-logging-case" => {
            return oracle_case(&mut out, &input, marker_logging_cases::rust_lines());
        }
        "provider-selection-ids" => print_ids(&mut out, provider_selection_cases::rust_lines()),
        "provider-selection-all" => {
            for (_, line) in provider_selection_cases::rust_lines() {
                writeln!(out, "{line}").ok();
            }
        }
        "provider-selection-case" => {
            return oracle_case(&mut out, &input, provider_selection_cases::rust_lines());
        }
        "actor-system-setup-ids" => print_ids(&mut out, actor_system_setup_cases::rust_lines()),
        "actor-system-setup-all" => {
            for (_, line) in actor_system_setup_cases::rust_lines() {
                writeln!(out, "{line}").ok();
            }
        }
        "actor-system-setup-case" => {
            return oracle_case(&mut out, &input, actor_system_setup_cases::rust_lines());
        }
        "deploy-ids" => print_ids(&mut out, deploy_cases::rust_lines()),
        "deploy-all" => {
            for (_, line) in deploy_cases::rust_lines() {
                writeln!(out, "{line}").ok();
            }
        }
        "deploy-case" => return oracle_case(&mut out, &input, deploy_cases::rust_lines()),
        "deployer-ids" => print_ids(&mut out, deployer_cases::rust_lines()),
        "deployer-all" => {
            for (_, line) in deployer_cases::rust_lines() {
                writeln!(out, "{line}").ok();
            }
        }
        "deployer-case" => return oracle_case(&mut out, &input, deployer_cases::rust_lines()),
        "event-bus-ids" => print_ids(&mut out, event_bus_cases::rust_lines()),
        "event-bus-case" => return oracle_case(&mut out, &input, event_bus_cases::rust_lines()),
        "scheduler-ids" => print_ids(&mut out, scheduler_cases::rust_ids()),
        "scheduler-case" => {
            return oracle_case_for(&mut out, &input, |wanted| {
                scheduler_cases::rust_lines_where(|id| id == wanted)
            });
        }
        "mailbox-ids" => print_ids(&mut out, mailbox_cases::rust_lines()),
        "mailbox-all" => {
            for (_, line) in mailbox_cases::rust_lines() {
                writeln!(out, "{line}").ok();
            }
        }
        "mailbox-case" => return oracle_case(&mut out, &input, mailbox_cases::rust_lines()),
        "deployer-settings-ids" => print_ids(&mut out, deployer_settings_cases::rust_lines()),
        "deployer-settings-all" => {
            for (_, line) in deployer_settings_cases::rust_lines() {
                writeln!(out, "{line}").ok();
            }
        }
        "deployer-settings-case" => {
            return oracle_case(&mut out, &input, deployer_settings_cases::rust_lines());
        }
        "config-settings-ids" => print_ids(&mut out, config_settings_cases::rust_lines()),
        "config-settings-all" => {
            for (_, line) in config_settings_cases::rust_lines() {
                writeln!(out, "{line}").ok();
            }
        }
        "config-settings-case" => {
            return oracle_case_for(&mut out, &input, |id| {
                config_settings_cases::rust_lines_for(Some(id))
            });
        }
        "path-from-string-lines" => {
            let mut buf = String::new();
            for line in input.split('\n').filter(|l| !l.is_empty()) {
                match parse_str(line) {
                    Ok(s) => {
                        buf.push_str(&path_from_string(&s));
                        buf.push('\n');
                    }
                    Err(e) => {
                        eprintln!("{e}");
                        return ExitCode::from(2);
                    }
                }
            }
            out.write_all(buf.as_bytes()).ok();
        }
        _ => return usage(),
    }
    out.flush().ok();
    ExitCode::SUCCESS
}
