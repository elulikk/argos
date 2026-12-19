//! «En vivo»: cuando Windows avisa un cambio, la ventana recibe el evento `cambio-en-windows` con los ojos
//! que conviene volver a revisar. Los avisos que llegan juntos se agrupan, para no revisar diez veces seguidas.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

/// Cuánto se espera a que Windows termine de escribir antes de avisar a la ventana.
const AGRUPAR: Duration = Duration::from_millis(1500);
pub const EVENTO: &str = "cambio-en-windows";
/// Después de una revisión, cuánto se ignoran los avisos: leer algunos datos hace que Windows escriba en el
/// registro, y sin esto la propia revisión volvería a pedir otra, sin fin. Lo que se pierda lo levanta el respaldo.
const SILENCIO_TRAS_REVISAR: Duration = Duration::from_secs(3);

/// Hasta cuándo (milisegundos desde 1970) se ignoran los avisos. Cero: no se ignoran.
static SILENCIO_HASTA: AtomicU64 = AtomicU64::new(0);

fn ahora_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

/// Lo llama `revisar` al empezar (con lo máximo que puede tardar) y al terminar.
pub fn silenciar_por(tiempo: Duration) {
    let hasta = ahora_ms().saturating_add(u64::try_from(tiempo.as_millis()).unwrap_or(u64::MAX));
    SILENCIO_HASTA.store(hasta, Ordering::Relaxed);
}

/// Silencio corto tras terminar una revisión.
pub fn revision_terminada() {
    silenciar_por(SILENCIO_TRAS_REVISAR);
}

/// Cómo quedó «en vivo», para que la ventana diga la verdad.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoEnVivo {
    pub activo: bool,
    /// Ojos con al menos una fuente escuchada.
    pub ojos: Vec<String>,
    /// Lo que no se pudo escuchar, o por qué está apagado.
    pub fallas: Vec<String>,
}

pub struct EnVivo(Mutex<EstadoEnVivo>);

impl EnVivo {
    pub fn new() -> Self {
        Self(Mutex::new(EstadoEnVivo {
            activo: false,
            ojos: Vec::new(),
            fallas: vec!["Todavía está arrancando.".to_owned()],
        }))
    }
}

#[tauri::command]
pub fn estado_en_vivo(en_vivo: tauri::State<'_, EnVivo>) -> Result<EstadoEnVivo, String> {
    en_vivo.0.lock().map(|e| e.clone()).map_err(|e| {
        log::error!("En vivo: estado inaccesible: {e}");
        format!("No se pudo leer el estado de «en vivo»: {e}")
    })
}

/// Arranca la escucha y el hilo que agrupa los avisos. Si no se puede, Argos sigue igual y lo dice.
pub fn iniciar(app: &AppHandle) {
    let (enviar, recibir) = mpsc::channel::<&'static str>();
    let estado = match argos_windows::vigilante::vigilar(move |ojo| {
        if ahora_ms() < SILENCIO_HASTA.load(Ordering::Relaxed) {
            log::debug!("En vivo: aviso de {ojo} durante una revisión, se ignora");
            return;
        }
        if enviar.send(ojo).is_err() {
            log::warn!("En vivo: llegó un aviso de {ojo} pero ya nadie lo escucha");
        }
    }) {
        Ok(escucha) => EstadoEnVivo {
            activo: true,
            ojos: escucha.ojos.iter().map(|o| (*o).to_owned()).collect(),
            fallas: escucha.fallas,
        },
        Err(e) => {
            log::warn!("En vivo apagado: {e}");
            EstadoEnVivo {
                activo: false,
                ojos: Vec::new(),
                fallas: vec![e],
            }
        }
    };
    let activo = estado.activo;
    match app.state::<EnVivo>().0.lock() {
        Ok(mut guardado) => *guardado = estado,
        Err(e) => log::error!("En vivo: no se pudo guardar el estado: {e}"),
    }
    if !activo {
        return;
    }
    let app = app.clone();
    let hilo = std::thread::Builder::new()
        .name("argos-en-vivo".to_owned())
        .spawn(move || {
            while let Ok(primero) = recibir.recv() {
                let mut ojos = BTreeSet::from([primero]);
                while let Ok(otro) = recibir.recv_timeout(AGRUPAR) {
                    ojos.insert(otro);
                }
                log::info!("En vivo: Windows avisó cambios en {ojos:?}");
                if let Err(e) = app.emit(EVENTO, ojos.into_iter().collect::<Vec<_>>()) {
                    log::warn!("En vivo: no se pudo avisar a la ventana: {e}");
                }
            }
        });
    if let Err(e) = hilo {
        log::error!("En vivo: no arrancó el hilo que avisa a la ventana: {e}");
    }
}
