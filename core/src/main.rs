// SPDX-License-Identifier: AGPL-3.0-or-later
use std::{path::Path, process::ExitCode};
fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if matches!(args.first(), Some(cmd) if cmd == "audit") {
        let result = match args.as_slice() {
            [_, file] => exe_rust_core::comparison::audit(Path::new(file)).map(|r| print!("{}", r.render(usize::MAX))),
            [_, file, report] => exe_rust_core::comparison::audit(Path::new(file)).and_then(|r| r.save_report(Path::new(report))),
            _ => { eprintln!("Uso: exe-rust-core audit proyecto.elpx [informe.txt]"); return ExitCode::from(2); }
        };
        return match result { Ok(()) => ExitCode::SUCCESS, Err(e) => { eprintln!("Error: {e}"); ExitCode::FAILURE } };
    }
    if matches!(args.as_slice(), [cmd, _, ..] if cmd == "compare") {
        let result = match args.as_slice() {
            [_, before, after] => exe_rust_core::comparison::compare(Path::new(before), Path::new(after)).map(|r| print!("{}", r.render(usize::MAX))),
            [_, before, after, report] => exe_rust_core::comparison::compare(Path::new(before), Path::new(after)).and_then(|r| r.save_report(Path::new(report))),
            _ => { eprintln!("Uso: exe-rust-core compare antiguo.elpx nuevo.elpx [informe.txt]"); return ExitCode::from(2); }
        };
        return match result { Ok(()) => ExitCode::SUCCESS, Err(e) => { eprintln!("Error: {e}"); ExitCode::FAILURE } };
    }
    let result = match args.as_slice() {
        [cmd, file] if cmd == "inspect" => exe_rust_core::inspect(Path::new(file), false),
        [cmd, file] if cmd == "verify" => exe_rust_core::inspect(Path::new(file), true),
        [cmd, source, dest] if cmd == "backup" => exe_rust_core::backup(Path::new(source), Path::new(dest)),
        _ => { eprintln!("Uso: exe-rust-core inspect archivo | verify archivo | backup origen destino | compare antiguo nuevo [informe.txt] | audit archivo [informe.txt]"); return ExitCode::from(2); }
    };
    match result { Ok(report) => { println!("{report}"); ExitCode::SUCCESS }, Err(err) => { eprintln!("Error: {err}"); ExitCode::FAILURE } }
}
