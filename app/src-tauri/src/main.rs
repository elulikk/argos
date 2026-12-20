// Sin consola negra detrás de la ventana en la versión final
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actualizador;
mod en_vivo;

use std::time::{Duration, SystemTime};

use argos_nucleo::acceso_remoto::AccesoRemoto;
use argos_nucleo::antivirus::Antivirus;
use argos_nucleo::arranque::Arranque;
use argos_nucleo::cifrado::Cifrado;
use argos_nucleo::control::{self, Control, Revision};
use argos_nucleo::firewall::Firewall;
use argos_nucleo::programas_inicio::ProgramasInicio;
use argos_nucleo::tpm::Tpm;
use argos_nucleo::uac::ControlDeCuentas;
use argos_nucleo::windows_update::WindowsUpdate;
use argos_nucleo::Identidad;
use tauri::{AppHandle, Manager};

/// Cuánto se espera a cada ojo. Si Windows no contesta antes, ese ojo queda «no se sabe» y los demás siguen.
const LIMITE_POR_REVISION: Duration = Duration::from_secs(15);

#[tauri::command]
fn identidad() -> Identidad {
    argos_nucleo::identidad()
}

#[tauri::command]
fn novedades() -> Vec<argos_nucleo::novedades::Version> {
    argos_nucleo::novedades::novedades()
}

/// Los ojos que Argos revisa, en el orden en que se muestran. Sumar uno es agregarlo acá.
fn controles() -> Vec<Box<dyn Control>> {
    vec![
        Box::new(Antivirus::new(argos_windows::antivirus::leer)),
        Box::new(Firewall::new(argos_windows::firewall::leer)),
        Box::new(WindowsUpdate::new(argos_windows::windows_update::leer)),
        Box::new(ControlDeCuentas::new(argos_windows::uac::leer)),
        Box::new(AccesoRemoto::new(argos_windows::acceso_remoto::leer)),
        Box::new(Arranque::new(argos_windows::arranque::leer)),
        Box::new(Tpm::new(argos_windows::tpm::leer)),
        Box::new(Cifrado::new(argos_windows::cifrado::leer)),
        Box::new(ProgramasInicio::new(argos_windows::programas_inicio::leer)),
    ]
}

/// Revisa todos los controles a la vez. Corre aparte para no trabar la ventana mientras Windows contesta.
#[tauri::command]
async fn revisar() -> Result<Vec<Revision>, String> {
    en_vivo::silenciar_por(LIMITE_POR_REVISION * 2);
    let revisiones = tauri::async_runtime::spawn_blocking(|| {
        control::revisar_todos(controles(), SystemTime::now(), LIMITE_POR_REVISION)
    })
    .await;
    en_vivo::revision_terminada();
    let revisiones = revisiones.map_err(|error| {
        log::error!("La revisión se cortó antes de terminar: {error}");
        format!("La revisión se cortó antes de terminar: {error}")
    })?;
    for r in &revisiones {
        log::info!("Revisado {}: {:?}", r.id, r.estado);
    }
    Ok(revisiones)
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
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(actualizador::Actualizador::new())
        .manage(en_vivo::EnVivo::new())
        .invoke_handler(tauri::generate_handler![
            identidad,
            novedades,
            revisar,
            en_vivo::estado_en_vivo,
            actualizador::estado_actualizacion,
            actualizador::buscar_actualizacion,
            actualizador::instalar_actualizacion
        ])
        .setup(|app| {
            log::info!("Argos {} abierto", argos_nucleo::identidad().version);
            actualizador::iniciar(app.handle());
            en_vivo::iniciar(app.handle());
            Ok(())
        })
        .run(tauri::generate_context!());

    if let Err(error) = resultado {
        log::error!("Argos no pudo abrir: {error}");
        eprintln!("Argos no pudo abrir: {error}");
        std::process::exit(1);
    }
}
