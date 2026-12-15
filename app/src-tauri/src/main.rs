// Sin consola negra detrás de la ventana en la versión final
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use argos_nucleo::Identidad;
use tauri::{AppHandle, Manager};

#[tauri::command]
fn identidad() -> Identidad {
    argos_nucleo::identidad()
}

#[tauri::command]
fn novedades() -> Vec<argos_nucleo::novedades::Version> {
    argos_nucleo::novedades::novedades()
}

/// Trae al frente la ventana que ya está abierta.
fn mostrar_ventana(app: &AppHandle) {
    let Some(ventana) = app.get_webview_window("main") else {
        log::warn!("Se pidió mostrar la ventana, pero no existe");
        return;
    };
    for (accion, resultado) in [
        ("restaurar", ventana.unminimize()),
        ("mostrar", ventana.show()),
        ("enfocar", ventana.set_focus()),
    ] {
        if let Err(error) = resultado {
            log::warn!("No se pudo {accion} la ventana: {error}");
        }
    }
}

fn main() {
    let resultado = tauri::Builder::default()
        // Va primero: si Argos ya está abierto, esta copia avisa a la otra y se cierra
        .plugin(tauri_plugin_single_instance::init(
            |app, _args, _carpeta| {
                mostrar_ventana(app);
            },
        ))
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .build(),
        )
        .invoke_handler(tauri::generate_handler![identidad, novedades])
        .setup(|_app| {
            log::info!("Argos {} abierto", argos_nucleo::identidad().version);
            Ok(())
        })
        .run(tauri::generate_context!());

    if let Err(error) = resultado {
        log::error!("Argos no pudo abrir: {error}");
        eprintln!("Argos no pudo abrir: {error}");
        std::process::exit(1);
    }
}
