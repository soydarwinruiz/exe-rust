// SPDX-License-Identifier: AGPL-3.0-or-later
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use tauri::menu::{MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

fn main() {
    let close_prompt = Arc::new(AtomicBool::new(false));
    tauri::Builder::default()
        .on_window_event(move |window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if close_prompt.swap(true, Ordering::AcqRel) { return; }
                let window = window.clone();
                let prompt = close_prompt.clone();
                std::thread::spawn(move || {
                    let close = window.dialog()
                        .message("Antes de cerrar, verifica que guardaste el proyecto y sus cambios. ¿Cerrar eXe Rust Lab?")
                        .title("Cerrar aplicación")
                        .kind(MessageDialogKind::Warning)
                        .buttons(MessageDialogButtons::OkCancel)
                        .blocking_show();
                    if close { let _ = window.destroy(); }
                    prompt.store(false, Ordering::Release);
                });
            }
        })
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let inspect = MenuItemBuilder::with_id("inspect", "Inspeccionar proyecto").build(app)?;
            let verify = MenuItemBuilder::with_id("verify", "Verificar integridad").build(app)?;
            let backup = MenuItemBuilder::with_id("backup", "Crear copia verificada").build(app)?;
            let compare = MenuItemBuilder::with_id("compare", "Comparar versiones de proyectos").build(app)?;
            let audit = MenuItemBuilder::with_id("audit", "Auditar recursos y tamaño").build(app)?;
            let about = MenuItemBuilder::with_id("about", "Acerca de eXe Rust Lab").build(app)?;
            let tools = SubmenuBuilder::new(app, "Motor Rust").items(&[&inspect, &verify, &backup, &compare, &audit]).build()?;
            let help = SubmenuBuilder::new(app, "Ayuda").item(&about).build()?;
            app.set_menu(MenuBuilder::new(app).items(&[&tools, &help]).build()?)?;
            let busy = Arc::new(AtomicBool::new(false));
            app.on_menu_event(move |app, event| {
                if event.id() == "about" {
                    app.dialog().message(format!(
                        "eXe Rust Lab {}\nEditor educativo sin conexión. Motor nativo Rust y Tauri.\nProyecto independiente de eXeLearning (Cedec-INTEF), AGPL-3.0-or-later.\nVersiones y código: github.com/soydarwinruiz/exe-rust\nConserva una copia de tus proyectos. La paridad con el editor original sigue en desarrollo.",
                        env!("CARGO_PKG_VERSION")
                    )).title("Acerca de eXe Rust Lab").show(|_| {});
                    return;
                }
                let full = event.id() == "verify";
                let copying = event.id() == "backup";
                let comparing = event.id() == "compare";
                let auditing = event.id() == "audit";
                if event.id() != "inspect" && !full && !copying && !comparing && !auditing { return; }
                if busy.swap(true, Ordering::AcqRel) { return; }
                let app = app.clone();
                let busy = busy.clone();
                std::thread::spawn(move || {
                    if comparing { compare_projects(&app); } else if auditing { audit_project(&app); } else { run_operation(&app, full, copying); }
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

fn compare_projects(app: &tauri::AppHandle) {
    let Some(before) = app.dialog().file().set_title("Seleccionar versión anterior").add_filter("Proyecto eXeLearning", &["elpx","elp"]).blocking_pick_file() else { return; };
    let before = match before.into_path() { Ok(p) => p, Err(e) => { show_error(app, e.to_string()); return; } };
    let Some(after) = app.dialog().file().set_title("Seleccionar versión nueva").add_filter("Proyecto eXeLearning", &["elpx","elp"]).blocking_pick_file() else { return; };
    let after = match after.into_path() { Ok(p) => p, Err(e) => { show_error(app, e.to_string()); return; } };
    let report = match exe_rust_core::comparison::compare(&before, &after) {
        Ok(r) => r, Err(e) => { show_error(app, e.to_string()); return; }
    };
    app.dialog().message(report.render(5)).title("Comparador de proyectos · SHA-256").blocking_show();
    if !app.dialog().message("¿Guardar el informe completo de diferencias como texto?").title("Exportar informe").buttons(MessageDialogButtons::OkCancel).blocking_show() { return; }
    let Some(dest) = app.dialog().file().set_title("Guardar informe sin sobrescribir").add_filter("Informe de texto", &["txt"]).set_file_name("comparacion-proyectos.txt").blocking_save_file() else { return; };
    let dest = match dest.into_path() { Ok(p) => p, Err(e) => { show_error(app, e.to_string()); return; } };
    match report.save_report(&dest) {
        Ok(()) => { app.dialog().message("Informe guardado. Los proyectos originales no se modificaron.").title("Comparación guardada").blocking_show(); }
        Err(e) => show_error(app, e.to_string()),
    }
}

fn audit_project(app: &tauri::AppHandle) {
    let Some(file) = app.dialog().file().set_title("Seleccionar proyecto para auditar").add_filter("Proyecto eXeLearning", &["elpx","elp"]).blocking_pick_file() else { return; };
    let file = match file.into_path() { Ok(p) => p, Err(e) => { show_error(app, e.to_string()); return; } };
    let report = match exe_rust_core::comparison::audit(&file) {
        Ok(r) => r, Err(e) => { show_error(app, e.to_string()); return; }
    };
    app.dialog().message(report.render(3)).title("Auditor de recursos · SHA-256").blocking_show();
    if !app.dialog().message("¿Guardar el informe completo de recursos?").title("Exportar informe").buttons(MessageDialogButtons::OkCancel).blocking_show() { return; }
    let Some(dest) = app.dialog().file().set_title("Guardar auditoría sin sobrescribir").add_filter("Informe de texto", &["txt"]).set_file_name("auditoria-recursos.txt").blocking_save_file() else { return; };
    let dest = match dest.into_path() { Ok(p) => p, Err(e) => { show_error(app, e.to_string()); return; } };
    match report.save_report(&dest) {
        Ok(()) => { app.dialog().message("Informe guardado. El proyecto original no se modificó.").title("Auditoría guardada").blocking_show(); }
        Err(e) => show_error(app, e.to_string()),
    }
}
