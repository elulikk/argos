//! Actualizaciones propias: buscar al abrir y cada 3 horas, bajar aparte, verificar la firma y recién ahí ofrecer
//! «Actualizar Argos». Si algo falla en el camino no se toca nada: sigue andando la versión que estaba.
//!
//! La firma la verifica `tauri-plugin-updater` con la clave pública de `tauri.conf.json`, al terminar de bajar y otra
//! vez antes de instalar. También exige que la firma diga la misma versión que se anuncia, para que no se pueda
//! ofrecer un instalador viejo con un número nuevo.

use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

/// Cada cuánto se vuelve a buscar.
const CADA: Duration = Duration::from_secs(3 * 60 * 60);

/// Nombre del aviso que recibe la ventana cada vez que cambia el estado.
const AVISO: &str = "actualizacion";

/// En qué anda el actualizador. La ventana lo muestra tal cual.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "estado",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Estado {
    SinBuscar,
    Buscando,
    /// No hay versión nueva.
    AlDia {
        revisado_ms: Option<u64>,
    },
    Bajando {
        version: String,
        bajado: u64,
        total: Option<u64>,
    },
    /// Bajada y con la firma verificada: se puede instalar.
    Lista {
        version: String,
        novedades: String,
    },
    Instalando {
        version: String,
    },
    /// Falló algo. La versión instalada sigue igual.
    Fallo {
        /// Qué pasó, en simple.
        motivo: String,
        /// El error tal cual, para quien lo quiera ver.
        detalle: String,
        revisado_ms: Option<u64>,
    },
}

/// Lo que se guarda mientras Argos está abierto.
pub struct Actualizador {
    estado: Mutex<Estado>,
    /// La versión nueva ya bajada y verificada, lista para instalar.
    lista: Mutex<Option<(Update, Vec<u8>)>>,
}

impl Actualizador {
    pub const fn new() -> Self {
        Self {
            estado: Mutex::new(Estado::SinBuscar),
            lista: Mutex::new(None),
        }
    }

    fn estado(&self) -> Estado {
        match self.estado.lock() {
            Ok(e) => e.clone(),
            Err(veneno) => veneno.into_inner().clone(),
        }
    }
}

fn ahora_ms() -> Option<u64> {
    let desde_1970 = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(desde_1970.as_millis()).ok()
}

/// Cambia el estado y avisa a la ventana.
fn poner(app: &AppHandle, nuevo: Estado) {
    let actualizador = app.state::<Actualizador>();
    match actualizador.estado.lock() {
        Ok(mut e) => *e = nuevo.clone(),
        Err(veneno) => *veneno.into_inner() = nuevo.clone(),
    }
    if let Err(error) = app.emit(AVISO, &nuevo) {
        log::warn!("No se pudo avisar a la ventana del estado de la actualización: {error}");
    }
}

fn fallo(app: &AppHandle, motivo: &str, detalle: impl std::fmt::Display) {
    let detalle = detalle.to_string();
    log::warn!("Actualización: {motivo} ({detalle})");
    poner(
        app,
        Estado::Fallo {
            motivo: motivo.to_owned(),
            detalle,
            revisado_ms: ahora_ms(),
        },
    );
}

/// Busca una versión nueva y, si hay, la baja y la verifica. No instala nada.
async fn buscar(app: &AppHandle) {
    // Si ya se está buscando, bajando o hay una lista, no se empieza otra vez.
    match app.state::<Actualizador>().estado() {
        Estado::Buscando
        | Estado::Bajando { .. }
        | Estado::Lista { .. }
        | Estado::Instalando { .. } => return,
        Estado::SinBuscar | Estado::AlDia { .. } | Estado::Fallo { .. } => {}
    }
    poner(app, Estado::Buscando);

    let actualizador = match app.updater() {
        Ok(a) => a,
        Err(error) => return fallo(app, "No se pudo preparar el actualizador.", error),
    };
    let update = match actualizador.check().await {
        Ok(Some(update)) => update,
        Ok(None) => {
            log::info!("Argos está al día");
            return poner(
                app,
                Estado::AlDia {
                    revisado_ms: ahora_ms(),
                },
            );
        }
        Err(error) => return fallo(
            app,
            "No se pudo consultar si hay versión nueva: puede faltar internet, o todavía no hay \
                 versiones publicadas.",
            error,
        ),
    };

    let version = update.version.clone();
    log::info!("Hay versión nueva: {version}. Bajándola aparte.");
    poner(
        app,
        Estado::Bajando {
            version: version.clone(),
            bajado: 0,
            total: None,
        },
    );

    let mut bajado: u64 = 0;
    let mut ultimo_aviso: u64 = 0;
    let app_progreso = app.clone();
    let version_progreso = version.clone();
    let resultado = update
        .download(
            move |pedazo, total| {
                bajado = bajado.saturating_add(pedazo as u64);
                // Un aviso cada ~256 KB alcanza para mover la barra sin inundar la ventana.
                if bajado - ultimo_aviso >= 256 * 1024 || Some(bajado) == total {
                    ultimo_aviso = bajado;
                    poner(
                        &app_progreso,
                        Estado::Bajando {
                            version: version_progreso.clone(),
                            bajado,
                            total,
                        },
                    );
                }
            },
            || {},
        )
        .await;

    // `download` verifica la firma al terminar: si no coincide, devuelve error y no queda nada guardado.
    let bytes = match resultado {
        Ok(bytes) => bytes,
        Err(error) => {
            return fallo(
                app,
                &format!(
                    "Se descartó la versión {version}: no se pudo bajar entera o su firma no es válida."
                ),
                error,
            )
        }
    };

    let novedades = update.body.clone().unwrap_or_default();
    match app.state::<Actualizador>().lista.lock() {
        Ok(mut lista) => *lista = Some((update, bytes)),
        Err(veneno) => *veneno.into_inner() = Some((update, bytes)),
    }
    log::info!("Versión {version} bajada y verificada. Se ofrece «Actualizar Argos».");
    poner(app, Estado::Lista { version, novedades });
}

/// Arranca la búsqueda al abrir y cada 3 horas.
pub fn iniciar(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            buscar(&app).await;
            tokio::time::sleep(CADA).await;
        }
    });
}

#[tauri::command]
pub fn estado_actualizacion(actualizador: State<'_, Actualizador>) -> Estado {
    actualizador.estado()
}

/// «Buscar ahora», desde la ventana.
#[tauri::command]
pub async fn buscar_actualizacion(app: AppHandle) {
    buscar(&app).await;
}

/// «Actualizar Argos». En Windows abre el instalador (con su barra de progreso) y cierra Argos; el instalador lo
/// vuelve a abrir al terminar. Si no se pudo lanzar, Argos sigue abierto con la versión que estaba.
#[tauri::command]
pub fn instalar_actualizacion(app: AppHandle) -> Result<(), String> {
    let lista = match app.state::<Actualizador>().lista.lock() {
        Ok(mut lista) => lista.take(),
        Err(veneno) => veneno.into_inner().take(),
    };
    let Some((update, bytes)) = lista else {
        return Err("No hay ninguna versión nueva lista para instalar.".to_owned());
    };
    let version = update.version.clone();
    log::info!("Instalando la versión {version}");
    poner(
        &app,
        Estado::Instalando {
            version: version.clone(),
        },
    );
    // Vuelve a verificar la firma antes de lanzar el instalador.
    if let Err(error) = update.install(&bytes) {
        let motivo = format!("No se pudo instalar la versión {version}.");
        fallo(&app, &motivo, &error);
        return Err(format!("{motivo} Sigue la que tenías. ({error})"));
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::Estado;

    /// La ventana (`actualizacion.tsx`) lee exactamente estos nombres.
    #[test]
    fn la_ventana_recibe_el_formato_que_espera() {
        let bajando = Estado::Bajando {
            version: "0.4.1".to_owned(),
            bajado: 10,
            total: Some(20),
        };
        assert_eq!(
            serde_json::to_value(&bajando).ok(),
            Some(
                serde_json::json!({"estado": "bajando", "version": "0.4.1", "bajado": 10, "total": 20})
            )
        );
        let fallo = Estado::Fallo {
            motivo: "m".to_owned(),
            detalle: "d".to_owned(),
            revisado_ms: None,
        };
        assert_eq!(
            serde_json::to_value(&fallo).ok(),
            Some(
                serde_json::json!({"estado": "fallo", "motivo": "m", "detalle": "d", "revisadoMs": null})
            )
        );
        assert_eq!(
            serde_json::to_value(Estado::SinBuscar).ok(),
            Some(serde_json::json!({"estado": "sinBuscar"}))
        );
    }
}
