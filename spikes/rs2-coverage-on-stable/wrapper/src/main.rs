//! `RUSTC_WORKSPACE_WRAPPER` for RS2: adds the sanitizer-coverage flags to the workspace's own
//! crates, so std and the dependencies are left as they are. cargo runs it as
//! `rs2-wrapper <rustc> <args…>` for each workspace crate only.
//!
//! What it adds is set by `RS2_SANCOV`, a comma-separated list, `counters,pcs,cmp` by default:
//! - `off`: nothing, the build as it would be;
//! - `counters`: `-sanitizer-coverage-inline-8bit-counters`;
//! - `pcs`: `-sanitizer-coverage-pc-table`;
//! - `cmp`: `-sanitizer-coverage-trace-compares`;
//! - `level=N`: `-sanitizer-coverage-level=N`, 3 (edges) by default.
//!
//! It never instruments a crate that can't link the callbacks, or mustn't:
//! - the probes themselves (`RS2_SKIP`, `probes` by default), whose callbacks would call
//!   themselves;
//! - build scripts, unless `RS2_INSTRUMENT_BUILD_SCRIPTS=1`, which shows why not;
//! - proc macros, which run inside the compiler.
//!
//! With `RS2_LINK_PROBES` set to the probes' rlib, it also hands that to the linker of each
//! instrumented binary (`--crate-type bin`), which otherwise can't link: see [`probes_link_arg`].
//!
//! With `RS2_WRAPPER_LOG` set, it appends `crate<TAB>types<TAB>yes|no` to that file for each crate.

use std::env;
use std::fs::OpenOptions;
use std::io::Write;
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let Some(rustc) = args.next() else {
        eprintln!("rs2-wrapper: run me as RUSTC_WORKSPACE_WRAPPER");
        return ExitCode::from(2);
    };
    let args: Vec<String> = args.map(|arg| arg.to_string_lossy().into_owned()).collect();
    let crate_name = value_after(&args, "--crate-name").unwrap_or_default();
    let crate_types: Vec<&str> = values_after(&args, "--crate-type");
    let instrumented = should_instrument(crate_name, &crate_types);
    log(crate_name, &crate_types, instrumented);

    let mut command = Command::new(rustc);
    command.args(&args);
    if instrumented {
        command.args(sancov_flags());
        if crate_types.contains(&"bin") {
            command.args(probes_link_arg());
        }
    }
    match command.status() {
        Ok(status) => ExitCode::from(status.code().unwrap_or(1) as u8),
        Err(error) => {
            eprintln!("rs2-wrapper: couldn't run rustc: {error}");
            ExitCode::from(2)
        }
    }
}

fn value_after<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    values_after(args, flag).into_iter().next()
}

fn values_after<'a>(args: &'a [String], flag: &str) -> Vec<&'a str> {
    args.windows(2)
        .filter(|pair| pair[0] == flag)
        .map(|pair| pair[1].as_str())
        .collect()
}

fn should_instrument(crate_name: &str, crate_types: &[&str]) -> bool {
    let wanted = env::var("RS2_SANCOV").unwrap_or_default();
    if wanted == "off" || crate_name.is_empty() || crate_name == "___" {
        return false;
    }
    let skipped = env::var("RS2_SKIP").unwrap_or_else(|_| "probes".to_owned());
    let is_skipped = skipped.split(',').any(|name| name == crate_name);
    let is_build_script = crate_name.starts_with("build_script_")
        && env::var("RS2_INSTRUMENT_BUILD_SCRIPTS").as_deref() != Ok("1");
    let is_proc_macro = crate_types.contains(&"proc-macro");
    !(is_skipped || is_build_script || is_proc_macro)
}

fn sancov_flags() -> Vec<String> {
    let wanted = env::var("RS2_SANCOV").unwrap_or_default();
    let wanted = if wanted.is_empty() {
        "counters,pcs,cmp"
    } else {
        wanted.as_str()
    };
    let mut level = "3";
    let mut llvm_args = Vec::new();
    for part in wanted.split(',') {
        match part {
            "counters" => llvm_args.push("-sanitizer-coverage-inline-8bit-counters"),
            "pcs" => llvm_args.push("-sanitizer-coverage-pc-table"),
            "cmp" => llvm_args.push("-sanitizer-coverage-trace-compares"),
            other => {
                if let Some(chosen) = other.strip_prefix("level=") {
                    level = chosen;
                }
            }
        }
    }
    let mut flags = vec![
        "-Cpasses=sancov-module".to_owned(),
        format!("-Cllvm-args=-sanitizer-coverage-level={level}"),
    ];
    flags.extend(llvm_args.iter().map(|arg| format!("-Cllvm-args={arg}")));
    flags
}

/// `RS2_LINK_PROBES`, the path of the probes' rlib: handed to the linker of each instrumented
/// binary, so one that doesn't depend on the probes still finds the callbacks. The linker takes
/// from an archive only what is still undefined, so a binary that has the probes already takes
/// nothing from it.
fn probes_link_arg() -> Option<String> {
    let rlib = env::var("RS2_LINK_PROBES")
        .ok()
        .filter(|path| !path.is_empty())?;
    Some(format!("-Clink-arg={rlib}"))
}

fn log(crate_name: &str, crate_types: &[&str], instrumented: bool) {
    let Ok(path) = env::var("RS2_WRAPPER_LOG") else {
        return;
    };
    let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) else {
        return;
    };
    let answer = if instrumented { "yes" } else { "no" };
    let _ = writeln!(file, "{crate_name}\t{}\t{answer}", crate_types.join(","));
}
