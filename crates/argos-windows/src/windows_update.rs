//! Le pregunta a Windows Update cuándo instaló actualizaciones por última vez y si falta reiniciar.
//! Fuente: Windows Update Agent (`IAutomaticUpdates2` e `ISystemInformation`). Solo lectura, no pide
//! administrador.

use argos_nucleo::windows_update::Lectura;

/// Lee el estado de Windows Update. Si algo falla, devuelve el motivo, para mostrarlo como «Desconocido».
#[cfg(windows)]
pub fn leer() -> Result<Lectura, String> {
    imp::leer()
}

/// Fuera de Windows no hay Windows Update.
#[cfg(not(windows))]
pub fn leer() -> Result<Lectura, String> {
    Err("Windows Update solo existe en Windows.".to_owned())
}

/// Convierte una fecha OLE (días desde 1899-12-30, UTC según la documentación de Windows Update)
/// a milisegundos desde 1970.
#[cfg_attr(not(windows), allow(dead_code))]
fn fecha_ole_a_unix_ms(fecha: f64) -> Result<u64, String> {
    /// Días entre 1899-12-30 y 1970-01-01.
    const DIAS_HASTA_1970: f64 = 25_569.0;
    let ms = ((fecha - DIAS_HASTA_1970) * 86_400_000.0).round();
    // Hasta el año 9999, que es lo más lejos que llega una fecha OLE.
    if !ms.is_finite() || !(0.0..=253_402_300_800_000.0).contains(&ms) {
        return Err(format!(
            "Windows dio una fecha que no tiene sentido ({fecha})."
        ));
    }
    // El rango ya se comprobó: entra en u64 sin perder nada que importe.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Ok(ms as u64)
}

#[cfg(windows)]
mod imp {
    use argos_nucleo::windows_update::Lectura;
    use windows::core::Interface;
    use windows::Win32::System::Com::{
        CoCreateInstance, CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER,
    };
    use windows::Win32::System::UpdateAgent::{
        AutomaticUpdates, IAutomaticUpdates, IAutomaticUpdates2, IAutomaticUpdatesResults,
        ISystemInformation, SystemInformation,
    };
    use windows::Win32::System::Variant::{VariantClear, VARIANT, VT_DATE, VT_EMPTY, VT_NULL};

    use crate::com::Com;

    pub(super) fn leer() -> Result<Lectura, String> {
        let _com = Com::iniciar()?;

        let (ultima_instalacion, ultima_busqueda) = match resultados() {
            // SAFETY: `r` es una interfaz válida recién pedida.
            Ok(r) => (
                fecha(
                    unsafe { r.LastInstallationSuccessDate() },
                    "última instalación",
                ),
                fecha(unsafe { r.LastSearchSuccessDate() }, "última búsqueda"),
            ),
            Err(motivo) => (Err(motivo.clone()), Err(motivo)),
        };
        let reinicio_pendiente = reinicio();

        if ultima_instalacion.is_err() && ultima_busqueda.is_err() && reinicio_pendiente.is_err() {
            return Err(format!(
                "No se pudo leer nada de Windows Update. {}",
                ultima_instalacion.err().unwrap_or_default()
            ));
        }
        Ok(Lectura {
            ultima_instalacion,
            ultima_busqueda,
            reinicio_pendiente,
        })
    }

    fn resultados() -> Result<IAutomaticUpdatesResults, String> {
        // SAFETY: COM está iniciado en este hilo (ver `Com`); el CLSID es el de las actualizaciones automáticas.
        let au: IAutomaticUpdates = unsafe {
            CoCreateInstance(
                &AutomaticUpdates,
                None,
                CLSCTX_INPROC_SERVER | CLSCTX_LOCAL_SERVER,
            )
        }
        .map_err(|e| {
            log::warn!("windows update: no se pudo abrir ({e})");
            format!("No se pudo abrir Windows Update: {e}")
        })?;
        let au2: IAutomaticUpdates2 = au.cast().map_err(|e| {
            log::warn!("windows update: sin IAutomaticUpdates2 ({e})");
            format!("Esta versión de Windows Update no informa fechas: {e}")
        })?;
        // SAFETY: `au2` es una interfaz válida recién obtenida.
        unsafe { au2.Results() }.map_err(|e| {
            log::warn!("windows update: no se pudieron leer los resultados ({e})");
            format!("Windows Update no contestó: {e}")
        })
    }

    /// Saca la fecha de un VARIANT y lo libera. Vacío o nulo quiere decir «nunca».
    fn fecha(variante: windows::core::Result<VARIANT>, que: &str) -> Result<Option<u64>, String> {
        let mut v = variante.map_err(|e| {
            log::warn!("windows update: no se pudo leer la {que} ({e})");
            format!("Windows Update no contestó: {e}")
        })?;
        // SAFETY: `vt` siempre es válido en un VARIANT devuelto por Windows, y `date` solo se lee si `vt` es VT_DATE.
        let leido = unsafe {
            let interno = &v.Anonymous.Anonymous;
            match interno.vt {
                VT_DATE => super::fecha_ole_a_unix_ms(interno.Anonymous.date).map(Some),
                VT_EMPTY | VT_NULL => Ok(None),
                otro => Err(format!(
                    "Windows dio un tipo de dato inesperado ({}).",
                    otro.0
                )),
            }
        };
        // SAFETY: `v` es un VARIANT inicializado que es nuestro; se libera una sola vez.
        if let Err(e) = unsafe { VariantClear(&mut v) } {
            log::warn!("windows update: no se pudo liberar la {que} ({e})");
        }
        if let Err(motivo) = &leido {
            log::warn!("windows update: {que}: {motivo}");
        }
        leido
    }

    fn reinicio() -> Result<bool, String> {
        // SAFETY: COM está iniciado en este hilo; el CLSID es el de la información del sistema de Windows Update.
        let info: ISystemInformation = unsafe {
            CoCreateInstance(
                &SystemInformation,
                None,
                CLSCTX_INPROC_SERVER | CLSCTX_LOCAL_SERVER,
            )
        }
        .map_err(|e| {
            log::warn!("windows update: no se pudo abrir la información del sistema ({e})");
            format!("No se pudo preguntar si falta reiniciar: {e}")
        })?;
        // SAFETY: `info` es una interfaz válida recién creada.
        unsafe { info.RebootRequired() }
            .map(|v| v.as_bool())
            .map_err(|e| {
                log::warn!("windows update: no se pudo saber si falta reiniciar ({e})");
                format!("Windows no contestó si falta reiniciar: {e}")
            })
    }
}

#[cfg(test)]
mod pruebas {
    use argos_nucleo::control::revisar;
    use argos_nucleo::windows_update::WindowsUpdate;

    use super::fecha_ole_a_unix_ms;

    #[test]
    fn convierte_fechas_ole() {
        assert_eq!(fecha_ole_a_unix_ms(25_569.0), Ok(0));
        // 2026-12-17 12:00 UTC.
        assert_eq!(fecha_ole_a_unix_ms(46_373.5), Ok(1_797_508_800_000));
        assert!(fecha_ole_a_unix_ms(0.0).is_err());
        assert!(fecha_ole_a_unix_ms(f64::NAN).is_err());
    }

    /// Pregunta de verdad a Windows Update (solo lectura). Si algo falla, tiene que volver un motivo, no romperse.
    #[test]
    fn leer_no_se_rompe_y_siempre_da_una_respuesta() {
        let control = WindowsUpdate::new(super::leer);
        let revision = revisar(&control, std::time::SystemTime::now());
        println!(
            "estado leído: {:?} — {:?}",
            revision.estado, revision.detalle
        );
        assert!(!revision.explicacion.is_empty());
    }
}
