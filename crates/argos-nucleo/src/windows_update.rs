//! Windows Update: cuándo se instalaron actualizaciones por última vez y si falta reiniciar.
//!
//! La lectura real vive en `argos-windows`. Acá solo se interpreta, así se prueba sin Windows.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::control::{Control, Dato, Resultado};
use crate::Estado;

/// Más días que estos sin instalar actualizaciones es «Atención». Windows publica arreglos todos los meses.
pub const DIAS_ATENCION: u64 = 45;
/// Más días que estos es «Mal»: ya se perdieron al menos tres tandas de arreglos.
pub const DIAS_MAL: u64 = 90;

const MS_POR_DIA: u64 = 86_400_000;

/// Lo que se le preguntó a Windows Update. Cada parte puede fallar sola.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Lectura {
    /// Última instalación correcta, en milisegundos desde 1970 (UTC). `Ok(None)` si Windows no tiene ninguna registrada.
    pub ultima_instalacion: Result<Option<u64>, String>,
    /// Última búsqueda correcta de actualizaciones, igual que la anterior. Solo va al detalle.
    pub ultima_busqueda: Result<Option<u64>, String>,
    /// Si hay actualizaciones instaladas que esperan un reinicio.
    pub reinicio_pendiente: Result<bool, String>,
}

/// El control «Windows Update». Recibe con qué leer, así se prueba con respuestas simuladas;
/// la lectura real la da `argos-windows`.
pub struct WindowsUpdate<L> {
    leer: L,
}

impl<L> WindowsUpdate<L>
where
    L: Fn() -> Result<Lectura, String> + Send + Sync,
{
    pub const fn new(leer: L) -> Self {
        Self { leer }
    }
}

impl<L> Control for WindowsUpdate<L>
where
    L: Fn() -> Result<Lectura, String> + Send + Sync,
{
    fn id(&self) -> &'static str {
        "windows_update"
    }

    fn nombre(&self) -> &'static str {
        "Windows Update"
    }

    fn revisar(&self) -> Resultado {
        let lectura = (self.leer)();
        evaluar(lectura.as_ref().map_err(String::as_str), SystemTime::now())
    }
}

/// Interpreta la lectura a la hora `ahora`. Si no se pudo leer, el estado es `Desconocido` con su motivo.
pub fn evaluar(lectura: Result<&Lectura, &str>, ahora: SystemTime) -> Resultado {
    let ahora_ms = ahora
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| u64::try_from(d.as_millis()).ok());
    let (estado, explicacion) = interpretar(lectura, ahora_ms);
    Resultado {
        estado,
        explicacion,
        detalle: detalle(lectura.ok(), ahora_ms),
    }
}

/// Días enteros entre una fecha y ahora. Una fecha en el futuro (reloj corrido) cuenta como hoy.
const fn dias_desde(fecha_ms: u64, ahora_ms: u64) -> u64 {
    ahora_ms.saturating_sub(fecha_ms) / MS_POR_DIA
}

/// «hoy», «ayer», «hace 12 días».
fn hace(dias: u64) -> String {
    match dias {
        0 => "hoy".to_owned(),
        1 => "ayer".to_owned(),
        n => format!("hace {n} días"),
    }
}

/// Fecha y hora UTC legibles: «2026-12-10 14:03 UTC». Sin dependencias: calendario gregoriano a mano.
fn fecha_utc(ms: u64) -> String {
    let dias = ms / MS_POR_DIA;
    let minutos_del_dia = (ms % MS_POR_DIA) / 60_000;
    // Algoritmo «civil from days» (Howard Hinnant), para días desde 1970-01-01.
    let z = dias + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dia = doy - (153 * mp + 2) / 5 + 1;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    let anio = yoe + era * 400 + u64::from(mes <= 2);
    format!(
        "{anio:04}-{mes:02}-{dia:02} {:02}:{:02} UTC",
        minutos_del_dia / 60,
        minutos_del_dia % 60
    )
}

fn fecha_para_detalle(fecha: &Result<Option<u64>, String>, ahora_ms: Option<u64>) -> String {
    match fecha {
        Ok(Some(ms)) => match ahora_ms {
            Some(ahora) => format!("{} ({})", fecha_utc(*ms), hace(dias_desde(*ms, ahora))),
            None => fecha_utc(*ms),
        },
        Ok(None) => "sin registro".to_owned(),
        Err(motivo) => format!("no se pudo leer ({motivo})"),
    }
}

fn detalle(lectura: Option<&Lectura>, ahora_ms: Option<u64>) -> Vec<Dato> {
    let mut datos = vec![Dato::new(
        "Fuente",
        "Windows Update Agent (IAutomaticUpdates2.Results e ISystemInformation.RebootRequired)",
    )];
    let Some(lectura) = lectura else {
        return datos;
    };
    datos.push(Dato::new(
        "Última instalación",
        fecha_para_detalle(&lectura.ultima_instalacion, ahora_ms),
    ));
    datos.push(Dato::new(
        "Última búsqueda",
        fecha_para_detalle(&lectura.ultima_busqueda, ahora_ms),
    ));
    let reinicio = match &lectura.reinicio_pendiente {
        Ok(true) => "sí".to_owned(),
        Ok(false) => "no".to_owned(),
        Err(motivo) => format!("no se pudo leer ({motivo})"),
    };
    datos.push(Dato::new("Falta reiniciar", reinicio));
    datos
}

const REINICIAR: &str =
    "Windows instaló actualizaciones y falta reiniciar para que terminen de aplicarse. Reiniciá cuando puedas.";

fn interpretar(lectura: Result<&Lectura, &str>, ahora_ms: Option<u64>) -> (Estado, String) {
    let lectura = match lectura {
        Ok(lectura) => lectura,
        Err(motivo) => {
            return (
                Estado::Desconocido {
                    motivo: motivo.to_owned(),
                },
                "No se pudo saber si Windows está al día con sus actualizaciones.".to_owned(),
            )
        }
    };

    // Días desde la última instalación, o por qué no se sabe.
    let dias = match (&lectura.ultima_instalacion, ahora_ms) {
        (Ok(Some(fecha)), Some(ahora)) => Ok(dias_desde(*fecha, ahora)),
        (Ok(Some(_)), None) => Err("El reloj de la PC marca una fecha anterior a 1970.".to_owned()),
        (Ok(None), _) => {
            Err("Windows no tiene registrada ninguna instalación de actualizaciones.".to_owned())
        }
        (Err(motivo), _) => Err(motivo.clone()),
    };
    let reiniciar = lectura.reinicio_pendiente.as_ref().ok().copied();
    let y_reiniciar = if reiniciar == Some(true) {
        " Además, falta reiniciar para terminar de aplicar las últimas."
    } else {
        ""
    };

    match dias {
        Ok(d) if d > DIAS_MAL => {
            return (
                Estado::Mal,
                format!(
                    "Windows no instala actualizaciones desde {}. En ese tiempo salieron arreglos de seguridad que tu PC no tiene: abrí Windows Update y buscá actualizaciones.{y_reiniciar}",
                    hace(d)
                ),
            )
        }
        Ok(d) if d > DIAS_ATENCION => {
            return (
                Estado::Atencion,
                format!(
                    "Windows no instala actualizaciones desde {}. Conviene abrir Windows Update y fijarte si hay alguna pendiente.{y_reiniciar}",
                    hace(d)
                ),
            )
        }
        _ => {}
    }
    if reiniciar == Some(true) {
        return (Estado::Atencion, REINICIAR.to_owned());
    }

    let falta = match (dias.as_ref(), &lectura.reinicio_pendiente) {
        (Err(motivo), _) | (Ok(_), Err(motivo)) => motivo.clone(),
        (Ok(&d), Ok(_)) => {
            return (
                Estado::Bien,
                format!(
                    "Windows está al día: instaló actualizaciones {} y no falta reiniciar.",
                    hace(d)
                ),
            )
        }
    };
    (
        Estado::Desconocido { motivo: falta },
        "No se pudo saber si Windows está al día con sus actualizaciones.".to_owned(),
    )
}

#[cfg(test)]
mod pruebas {
    use std::time::Duration;

    use super::*;

    /// 2026-12-17 12:00 UTC.
    const AHORA_MS: u64 = 1_797_508_800_000;

    fn ahora() -> SystemTime {
        UNIX_EPOCH + Duration::from_millis(AHORA_MS)
    }

    fn hace_dias(dias: u64) -> u64 {
        AHORA_MS - dias * MS_POR_DIA
    }

    fn lectura(dias: u64, reinicio: bool) -> Lectura {
        Lectura {
            ultima_instalacion: Ok(Some(hace_dias(dias))),
            ultima_busqueda: Ok(Some(hace_dias(0))),
            reinicio_pendiente: Ok(reinicio),
        }
    }

    fn es_desconocido(r: &Resultado) -> bool {
        matches!(r.estado, Estado::Desconocido { .. })
    }

    #[test]
    fn reciente_y_sin_reinicio_es_bien() {
        let r = evaluar(Ok(&lectura(6, false)), ahora());
        assert_eq!(r.estado, Estado::Bien);
        assert!(r.explicacion.contains("hace 6 días"), "{}", r.explicacion);
    }

    #[test]
    fn falta_reiniciar_es_atencion() {
        let r = evaluar(Ok(&lectura(1, true)), ahora());
        assert_eq!(r.estado, Estado::Atencion);
        assert!(r.explicacion.contains("reiniciar"), "{}", r.explicacion);
    }

    #[test]
    fn sin_instalar_hace_mas_de_45_dias_es_atencion() {
        assert_eq!(
            evaluar(Ok(&lectura(DIAS_ATENCION, false)), ahora()).estado,
            Estado::Bien
        );
        let r = evaluar(Ok(&lectura(DIAS_ATENCION + 1, false)), ahora());
        assert_eq!(r.estado, Estado::Atencion);
        assert!(r.explicacion.contains("hace 46 días"), "{}", r.explicacion);
    }

    #[test]
    fn sin_instalar_hace_mas_de_90_dias_es_mal_y_suma_el_reinicio() {
        let r = evaluar(Ok(&lectura(DIAS_MAL + 10, true)), ahora());
        assert_eq!(r.estado, Estado::Mal);
        assert!(
            r.explicacion.contains("falta reiniciar"),
            "{}",
            r.explicacion
        );
    }

    #[test]
    fn sin_ninguna_instalacion_registrada_no_se_da_por_bien() {
        let mut l = lectura(0, false);
        l.ultima_instalacion = Ok(None);
        let r = evaluar(Ok(&l), ahora());
        let Estado::Desconocido { motivo } = r.estado else {
            panic!("tenía que ser Desconocido");
        };
        assert!(motivo.contains("ninguna instalación"), "{motivo}");
    }

    #[test]
    fn si_no_se_pudo_leer_el_reinicio_no_se_da_por_bien() {
        let mut l = lectura(3, false);
        l.reinicio_pendiente = Err("Windows no contestó".to_owned());
        assert!(es_desconocido(&evaluar(Ok(&l), ahora())));
    }

    #[test]
    fn un_problema_conocido_pesa_mas_que_uno_sin_leer() {
        let mut l = lectura(0, true);
        l.ultima_instalacion = Err("acceso denegado".to_owned());
        assert_eq!(evaluar(Ok(&l), ahora()).estado, Estado::Atencion);

        let mut l = lectura(DIAS_MAL + 1, false);
        l.reinicio_pendiente = Err("sin respuesta".to_owned());
        assert_eq!(evaluar(Ok(&l), ahora()).estado, Estado::Mal);
    }

    #[test]
    fn si_no_se_pudo_leer_es_desconocido_con_motivo() {
        let r = evaluar(Err("Windows Update no respondió"), ahora());
        assert_eq!(
            r.estado,
            Estado::Desconocido {
                motivo: "Windows Update no respondió".to_owned()
            }
        );
        assert_eq!(r.detalle.len(), 1);
    }

    #[test]
    fn un_reloj_antes_de_1970_no_inventa_dias() {
        let antes = UNIX_EPOCH - Duration::from_secs(1);
        assert!(es_desconocido(&evaluar(Ok(&lectura(3, false)), antes)));
    }

    #[test]
    fn una_fecha_en_el_futuro_cuenta_como_hoy() {
        let mut l = lectura(0, false);
        l.ultima_instalacion = Ok(Some(AHORA_MS + 5 * MS_POR_DIA));
        let r = evaluar(Ok(&l), ahora());
        assert_eq!(r.estado, Estado::Bien);
        assert!(r.explicacion.contains("hoy"), "{}", r.explicacion);
    }

    #[test]
    fn el_detalle_muestra_fechas_y_reinicio() {
        let mut l = lectura(1, true);
        l.ultima_busqueda = Err("sin respuesta".to_owned());
        let detalle = evaluar(Ok(&l), ahora()).detalle;
        assert!(detalle.contains(&Dato::new(
            "Última instalación",
            "2026-12-16 12:00 UTC (ayer)"
        )));
        assert!(detalle.contains(&Dato::new(
            "Última búsqueda",
            "no se pudo leer (sin respuesta)"
        )));
        assert!(detalle.contains(&Dato::new("Falta reiniciar", "sí")));
    }

    #[test]
    fn las_fechas_salen_bien_escritas() {
        assert_eq!(fecha_utc(0), "1970-01-01 00:00 UTC");
        assert_eq!(fecha_utc(951_782_400_000), "2000-02-29 00:00 UTC");
        assert_eq!(fecha_utc(AHORA_MS + 3 * 60_000), "2026-12-17 12:03 UTC");
    }

    #[test]
    fn como_control_usa_su_lector_y_su_id() {
        let control = WindowsUpdate::new(|| Err("lectura simulada que falla".to_owned()));
        let revision = crate::control::revisar(&control, UNIX_EPOCH);
        assert_eq!(revision.id, "windows_update");
        assert_eq!(revision.nombre, "Windows Update");
        assert!(matches!(revision.estado, Estado::Desconocido { .. }));
    }
}
