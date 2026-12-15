// SPDX-License-Identifier: AGPL-3.0-or-later
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use tauri::menu::{MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let inspect = MenuItemBuilder::with_id("inspect", "Inspeccionar proyecto").build(app)?;
            let verify = MenuItemBuilder::with_id("verify", "Verificar integridad").build(app)?;
            let backup = MenuItemBuilder::with_id("backup", "Crear copia verificada").build(app)?;
            let tools = SubmenuBuilder::new(app, "Motor Rust").items(&[&inspect, &verify, &backup]).build()?;
            app.set_menu(MenuBuilder::new(app).item(&tools).build()?)?;
            let busy = Arc::new(AtomicBool::new(false));
            app.on_menu_event(move |app, event| {
                let full = event.id() == "verify";
                let copying = event.id() == "backup";
                if event.id() != "inspect" && !full && !copying { return; }
                if busy.swap(true, Ordering::AcqRel) { return; }
                let app = app.clone();
                let busy = busy.clone();
                std::thread::spawn(move || {
                    run_operation(&app, full, copying);
                    busy.store(false, Ordering::Release);
                });
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("No se pudo iniciar eXe Rust Lab");
}

fn run_operation(app: &tauri::AppHandle, full: bool, copying: bool) {
    let Some(selected) = app.dialog().file().add_filter("Proyecto eXeLearning", &["elpx", "elp"]).blocking_pick_file() else { return; };
    let path = match selected.into_path() { Ok(p) => p, Err(e) => { show_error(app, e.to_string()); return; } };
    let result = if copying {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("elpx");
        let name = format!("{}_copia.{ext}", path.file_stem().and_then(|s| s.to_str()).unwrap_or("proyecto"));
        let Some(dest) = app.dialog().file().add_filter("Proyecto", &[ext]).set_file_name(name).blocking_save_file() else { return; };
        let dest = match dest.into_path() { Ok(p) => p, Err(e) => { show_error(app, e.to_string()); return; } };
        exe_rust_core::backup(&path, &dest)
    } else { exe_rust_core::inspect(&path, full) };
    match result {
        Ok(report) => { app.dialog().message(report.to_string()).title(if copying { "Copia verificada" } else { "Motor Rust - Informe" }).blocking_show(); }
        Err(e) => show_error(app, e.to_string()),
    }
}
fn show_error(app: &tauri::AppHandle, message: String) {
    app.dialog().message(message).title("Error del motor Rust").kind(MessageDialogKind::Error).blocking_show();
}
