// SPDX-License-Identifier: AGPL-3.0-or-later
use std::{path::Path, process::ExitCode};
fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let result = match args.as_slice() {
        [cmd, file] if cmd == "inspect" => exe_rust_core::inspect(Path::new(file), false),
        [cmd, file] if cmd == "verify" => exe_rust_core::inspect(Path::new(file), true),
        [cmd, source, dest] if cmd == "backup" => exe_rust_core::backup(Path::new(source), Path::new(dest)),
        _ => { eprintln!("Uso: exe-rust-core inspect archivo | verify archivo | backup origen destino"); return ExitCode::from(2); }
    };
    match result { Ok(report) => { println!("{report}"); ExitCode::SUCCESS }, Err(err) => { eprintln!("Error: {err}"); ExitCode::FAILURE } }
}
