//! TPM: el chip (o el firmware) que guarda las claves de Windows Hello, del cifrado del disco y del arranque
//! medido, de forma que no se puedan copiar a otra PC.
//!
//! La lectura real vive en `argos-windows`, que solo transporta bytes. Acá se arma el comando que se le manda
//! al TPM, se lee su respuesta y se interpreta, así todo se prueba sin Windows.

use serde::Serialize;

use crate::control::{Control, Dato, Resultado};
use crate::Estado;

/// De qué versión es el TPM, según Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Version {
    /// TPM 1.2: viejo, Windows 11 pide 2.0.
    Tpm12,
    /// TPM 2.0.
    Tpm20,
    /// Un valor que Argos no conoce.
    Otra(u32),
}

/// Lo que contestó el propio TPM 2.0 cuando se le preguntaron sus propiedades.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Propiedades {
    /// `TPM_PT_PERMANENT` (TPMA_PERMANENT).
    pub permanente: u32,
    /// `TPM_PT_STARTUP_CLEAR` (TPMA_STARTUP_CLEAR).
    pub arranque: u32,
    /// `TPM_PT_MANUFACTURER`, como texto: «INTC», «AMD», «MSFT». `None` si no contestó.
    pub fabricante: Option<String>,
}

/// Lo que se le preguntó a Windows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum Lectura {
    /// Windows no encuentra ningún TPM: no hay, o está apagado en el firmware.
    SinTpm,
    /// Hay un TPM.
    Con {
        version: Version,
        /// Por dónde se conecta, como lo numera Windows (`TPM_IFTYPE_*`).
        interfaz: u32,
        /// Solo se le pregunta a un TPM 2.0. Puede fallar aunque se sepa que hay uno.
        propiedades: Result<Propiedades, String>,
    },
}

/// El control «TPM». Recibe con qué leer, así se prueba con respuestas simuladas; la lectura real la da
/// `argos-windows`.
pub struct Tpm<L> {
    leer: L,
}

impl<L> Tpm<L>
where
    L: Fn() -> Result<Lectura, String> + Send + Sync,
{
    pub const fn new(leer: L) -> Self {
        Self { leer }
    }
}

impl<L> Control for Tpm<L>
where
    L: Fn() -> Result<Lectura, String> + Send + Sync,
{
    fn id(&self) -> &'static str {
        "tpm"
    }

    fn nombre(&self) -> &'static str {
        "TPM"
    }

    fn revisar(&self) -> Resultado {
        let lectura = (self.leer)();
        evaluar(lectura.as_ref().map_err(String::as_str))
    }
}

// ---------------------------------------------------------------------------------------------------------
// El comando TPM2_GetCapability: solo pregunta, no cambia nada en el TPM.

/// Propiedad `TPM_PT_MANUFACTURER`.
pub const PT_FABRICANTE: u32 = 0x105;
/// Propiedad `TPM_PT_PERMANENT`. La siguiente, `TPM_PT_STARTUP_CLEAR`, es 0x201.
pub const PT_PERMANENTE: u32 = 0x200;
const PT_ARRANQUE: u32 = 0x201;

const TPM_ST_NO_SESSIONS: u16 = 0x8001;
const TPM_CC_GET_CAPABILITY: u32 = 0x17A;
const TPM_CAP_TPM_PROPERTIES: u32 = 6;

/// Arma un `TPM2_GetCapability` que pide `cuantas` propiedades desde `desde`. Es de solo lectura.
pub fn comando_propiedades(desde: u32, cuantas: u32) -> Vec<u8> {
    let mut c = Vec::with_capacity(22);
    c.extend_from_slice(&TPM_ST_NO_SESSIONS.to_be_bytes());
    c.extend_from_slice(&22u32.to_be_bytes());
    c.extend_from_slice(&TPM_CC_GET_CAPABILITY.to_be_bytes());
    c.extend_from_slice(&TPM_CAP_TPM_PROPERTIES.to_be_bytes());
    c.extend_from_slice(&desde.to_be_bytes());
    c.extend_from_slice(&cuantas.to_be_bytes());
    c
}

fn u32_en(bytes: &[u8], desde: usize) -> Option<u32> {
    let trozo = bytes.get(desde..desde.checked_add(4)?)?;
    Some(u32::from_be_bytes(trozo.try_into().ok()?))
}

/// Lee la respuesta de un `TPM2_GetCapability` de propiedades: pares (propiedad, valor).
pub fn leer_respuesta(r: &[u8]) -> Result<Vec<(u32, u32)>, String> {
    let corta = || format!("El TPM contestó algo incompleto ({} bytes).", r.len());
    let largo = u32_en(r, 2).ok_or_else(corta)?;
    if usize::try_from(largo).ok() != Some(r.len()) {
        return Err(format!(
            "El TPM dijo que contestaba {largo} bytes y llegaron {}.",
            r.len()
        ));
    }
    let codigo = u32_en(r, 6).ok_or_else(corta)?;
    if codigo != 0 {
        return Err(format!(
            "El TPM contestó con el código de error 0x{codigo:X}."
        ));
    }
    // 10: moreData (1 byte) · 11: capacidad · 15: cantidad · 19: los pares.
    if u32_en(r, 11).ok_or_else(corta)? != TPM_CAP_TPM_PROPERTIES {
        return Err("El TPM contestó otra cosa que la que se le preguntó.".to_owned());
    }
    let cantidad = u32_en(r, 15).ok_or_else(corta)?;
    (0..cantidad)
        .map(|i| {
            let i = usize::try_from(i).map_err(|_| corta())?;
            let desde = 19 + i * 8;
            Ok((
                u32_en(r, desde).ok_or_else(corta)?,
                u32_en(r, desde + 4).ok_or_else(corta)?,
            ))
        })
        .collect()
}

/// Busca en la respuesta las dos propiedades de estado. Falta alguna → error con el motivo.
pub fn estado_desde(pares: &[(u32, u32)]) -> Result<(u32, u32), String> {
    let buscar = |p: u32| pares.iter().find(|(prop, _)| *prop == p).map(|(_, v)| *v);
    match (buscar(PT_PERMANENTE), buscar(PT_ARRANQUE)) {
        (Some(permanente), Some(arranque)) => Ok((permanente, arranque)),
        _ => Err(
            "El TPM no contestó su estado (TPM_PT_PERMANENT y TPM_PT_STARTUP_CLEAR).".to_owned(),
        ),
    }
}

/// El fabricante viene como cuatro letras ASCII; se sacan los espacios y los ceros del final.
pub fn fabricante_desde(pares: &[(u32, u32)]) -> Option<String> {
    let (_, valor) = pares.iter().find(|(prop, _)| *prop == PT_FABRICANTE)?;
    let texto: String = valor
        .to_be_bytes()
        .iter()
        .filter(|b| b.is_ascii_graphic())
        .map(|b| char::from(*b))
        .collect();
    (!texto.is_empty()).then_some(texto)
}

// ---------------------------------------------------------------------------------------------------------
// Interpretación.

/// TPMA_STARTUP_CLEAR: jerarquía de almacenamiento (la que usa Windows para sus claves).
const SH_ENABLE: u32 = 1 << 1;
/// TPMA_STARTUP_CLEAR: jerarquía de respaldo (endorsement).
const EH_ENABLE: u32 = 1 << 2;
/// TPMA_PERMANENT: bloqueado por demasiados intentos fallidos.
const IN_LOCKOUT: u32 = 1 << 9;
/// TPMA_PERMANENT: Windows ya tomó posesión del TPM.
const OWNER_AUTH_SET: u32 = 1 << 0;

/// Interpreta la lectura. Si no se pudo leer, el estado es `Desconocido` con su motivo.
pub fn evaluar(lectura: Result<&Lectura, &str>) -> Resultado {
    let (estado, explicacion) = interpretar(lectura);
    Resultado {
        estado,
        explicacion,
        detalle: detalle(lectura.ok()),
    }
}

const NO_SE_SABE: &str = "No se pudo saber si la PC tiene un TPM listo para usar.";

const SIN_TPM: &str = "Windows no encuentra un TPM. Sin él, Windows Hello y el cifrado del disco guardan sus claves con menos protección, y Windows 11 lo pide. Casi todas las PC de los últimos años tienen uno: suele estar apagado en la configuración del firmware (UEFI), con un nombre como «TPM», «PTT» (Intel) o «fTPM» (AMD).";

const TPM_VIEJO: &str = "La PC tiene un TPM 1.2, una versión vieja: Windows 11 pide 2.0 y algunas protecciones modernas no lo usan. En algunas PC se puede pasar a 2.0 con una actualización del fabricante; si no, queda como está.";

const DESHABILITADO: &str = "Hay un TPM 2.0, pero está deshabilitado: Windows no puede guardar claves en él. Se habilita desde la configuración del firmware (UEFI) de la PC.";

const BLOQUEADO: &str = "El TPM 2.0 está bloqueado por demasiados intentos fallidos (por ejemplo, de un PIN). Mientras tanto Windows Hello o el cifrado pueden pedir otra forma de entrar. Se desbloquea solo con el tiempo, sin hacer nada.";

const LISTO: &str = "La PC tiene un TPM 2.0 listo para usar: Windows guarda ahí las claves de Windows Hello y del cifrado del disco, y no se pueden copiar a otra PC.";

fn interpretar(lectura: Result<&Lectura, &str>) -> (Estado, String) {
    let lectura = match lectura {
        Ok(lectura) => lectura,
        Err(motivo) => {
            return (
                Estado::Desconocido {
                    motivo: motivo.to_owned(),
                },
                NO_SE_SABE.to_owned(),
            )
        }
    };
    let (version, propiedades) = match lectura {
        Lectura::SinTpm => return (Estado::Atencion, SIN_TPM.to_owned()),
        Lectura::Con {
            version,
            propiedades,
            ..
        } => (version, propiedades),
    };
    match version {
        Version::Tpm12 => return (Estado::Atencion, TPM_VIEJO.to_owned()),
        Version::Otra(v) => {
            return (
                Estado::Desconocido {
                    motivo: format!(
                        "Windows dice que el TPM es de una versión que Argos no conoce ({v})."
                    ),
                },
                NO_SE_SABE.to_owned(),
            )
        }
        Version::Tpm20 => {}
    }
    let p = match propiedades {
        Ok(p) => p,
        Err(motivo) => {
            return (
                Estado::Desconocido {
                    motivo: motivo.clone(),
                },
                "La PC tiene un TPM 2.0, pero no se pudo saber si está listo para usar.".to_owned(),
            )
        }
    };
    if p.arranque & SH_ENABLE == 0 || p.arranque & EH_ENABLE == 0 {
        return (Estado::Atencion, DESHABILITADO.to_owned());
    }
    if p.permanente & IN_LOCKOUT != 0 {
        return (Estado::Atencion, BLOQUEADO.to_owned());
    }
    (Estado::Bien, LISTO.to_owned())
}

const fn si_no(prendido: bool) -> &'static str {
    if prendido {
        "sí"
    } else {
        "no"
    }
}

fn detalle(lectura: Option<&Lectura>) -> Vec<Dato> {
    let mut datos = vec![Dato::new(
        "Fuente",
        "TPM Base Services (Tbsi_GetDeviceInfo) y TPM2_GetCapability, solo lectura",
    )];
    let Some(lectura) = lectura else {
        return datos;
    };
    let Lectura::Con {
        version,
        interfaz,
        propiedades,
    } = lectura
    else {
        datos.push(Dato::new("TPM", "no encontrado (TBS_E_TPM_NOT_FOUND)"));
        return datos;
    };
    let version = match version {
        Version::Tpm12 => "1.2".to_owned(),
        Version::Tpm20 => "2.0".to_owned(),
        Version::Otra(v) => format!("desconocida ({v})"),
    };
    datos.push(Dato::new("Versión", version));
    let interfaz = match interfaz {
        1 => "TPM 1.2",
        2 => "TrustZone (en el procesador)",
        3 => "chip o firmware (hardware)",
        4 => "emulador",
        5 => "bus SPB",
        _ => "desconocida",
    };
    datos.push(Dato::new("Interfaz", interfaz));
    match propiedades {
        Ok(p) => {
            if let Some(fabricante) = &p.fabricante {
                datos.push(Dato::new("Fabricante", fabricante.clone()));
            }
            datos.push(Dato::new(
                "Habilitado (shEnable y ehEnable)",
                si_no(p.arranque & SH_ENABLE != 0 && p.arranque & EH_ENABLE != 0),
            ));
            datos.push(Dato::new(
                "Bloqueado por intentos (inLockout)",
                si_no(p.permanente & IN_LOCKOUT != 0),
            ));
            datos.push(Dato::new(
                "Con dueño (ownerAuthSet)",
                si_no(p.permanente & OWNER_AUTH_SET != 0),
            ));
            datos.push(Dato::new(
                "TPMA_PERMANENT / TPMA_STARTUP_CLEAR",
                format!("0x{:08X} / 0x{:08X}", p.permanente, p.arranque),
            ));
        }
        Err(motivo) => datos.push(Dato::new("Estado", format!("no se pudo leer ({motivo})"))),
    }
    datos
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un TPM 2.0 habilitado y sin bloqueo.
    fn listo() -> Lectura {
        Lectura::Con {
            version: Version::Tpm20,
            interfaz: 3,
            propiedades: Ok(Propiedades {
                permanente: OWNER_AUTH_SET,
                arranque: 0x8000_000F,
                fabricante: Some("INTC".to_owned()),
            }),
        }
    }

    fn con_propiedades(permanente: u32, arranque: u32) -> Lectura {
        Lectura::Con {
            version: Version::Tpm20,
            interfaz: 3,
            propiedades: Ok(Propiedades {
                permanente,
                arranque,
                fabricante: None,
            }),
        }
    }

    fn motivo(r: &Resultado) -> String {
        match &r.estado {
            Estado::Desconocido { motivo } => motivo.clone(),
            otro => panic!("tenía que ser Desconocido y fue {otro:?}"),
        }
    }

    #[test]
    fn tpm_20_listo_es_bien() {
        assert_eq!(evaluar(Ok(&listo())).estado, Estado::Bien);
    }

    #[test]
    fn sin_tpm_es_atencion_con_donde_prenderlo() {
        let r = evaluar(Ok(&Lectura::SinTpm));
        assert_eq!(r.estado, Estado::Atencion);
        assert!(r.explicacion.contains("fTPM"), "{}", r.explicacion);
    }

    #[test]
    fn tpm_12_es_atencion() {
        let l = Lectura::Con {
            version: Version::Tpm12,
            interfaz: 1,
            propiedades: Err("no se pregunta".to_owned()),
        };
        let r = evaluar(Ok(&l));
        assert_eq!(r.estado, Estado::Atencion);
        assert!(r.explicacion.contains("1.2"), "{}", r.explicacion);
    }

    #[test]
    fn deshabilitado_es_atencion() {
        let r = evaluar(Ok(&con_propiedades(0, 0x8000_0009)));
        assert_eq!(r.estado, Estado::Atencion);
        assert!(r.explicacion.contains("deshabilitado"), "{}", r.explicacion);
    }

    #[test]
    fn bloqueado_es_atencion_y_dice_que_se_pasa_solo() {
        let r = evaluar(Ok(&con_propiedades(IN_LOCKOUT, 0x8000_000F)));
        assert_eq!(r.estado, Estado::Atencion);
        assert!(
            r.explicacion.contains("solo con el tiempo"),
            "{}",
            r.explicacion
        );
    }

    #[test]
    fn version_rara_no_se_da_por_bien() {
        let l = Lectura::Con {
            version: Version::Otra(9),
            interfaz: 3,
            propiedades: Err("x".to_owned()),
        };
        assert!(motivo(&evaluar(Ok(&l))).contains('9'));
    }

    #[test]
    fn tpm_20_sin_estado_es_desconocido_con_motivo() {
        let l = Lectura::Con {
            version: Version::Tpm20,
            interfaz: 3,
            propiedades: Err("el servicio TBS no responde".to_owned()),
        };
        let r = evaluar(Ok(&l));
        assert_eq!(motivo(&r), "el servicio TBS no responde");
        assert!(r.explicacion.contains("TPM 2.0"), "{}", r.explicacion);
    }

    #[test]
    fn si_no_se_pudo_leer_es_desconocido_con_motivo() {
        let r = evaluar(Err("tbs.dll no respondió"));
        assert_eq!(motivo(&r), "tbs.dll no respondió");
        assert_eq!(r.detalle.len(), 1);
    }

    #[test]
    fn el_detalle_muestra_version_fabricante_y_estado() {
        let detalle = evaluar(Ok(&listo())).detalle;
        assert!(detalle.contains(&Dato::new("Versión", "2.0")));
        assert!(detalle.contains(&Dato::new("Fabricante", "INTC")));
        assert!(detalle.contains(&Dato::new("Habilitado (shEnable y ehEnable)", "sí")));
        assert!(detalle.contains(&Dato::new("Bloqueado por intentos (inLockout)", "no")));
    }

    #[test]
    fn el_comando_es_un_get_capability_bien_armado() {
        let c = comando_propiedades(PT_PERMANENTE, 2);
        assert_eq!(
            c,
            [0x80, 0x01, 0, 0, 0, 22, 0, 0, 0x01, 0x7A, 0, 0, 0, 6, 0, 0, 0x02, 0x00, 0, 0, 0, 2]
        );
    }

    /// Arma una respuesta como la de un TPM real.
    fn respuesta(codigo: u32, pares: &[(u32, u32)]) -> Vec<u8> {
        let mut r = Vec::new();
        r.extend_from_slice(&0x8001u16.to_be_bytes());
        r.extend_from_slice(&0u32.to_be_bytes()); // largo, se completa abajo
        r.extend_from_slice(&codigo.to_be_bytes());
        if codigo == 0 {
            r.push(0); // moreData
            r.extend_from_slice(&TPM_CAP_TPM_PROPERTIES.to_be_bytes());
            r.extend_from_slice(&u32::try_from(pares.len()).unwrap().to_be_bytes());
            for (p, v) in pares {
                r.extend_from_slice(&p.to_be_bytes());
                r.extend_from_slice(&v.to_be_bytes());
            }
        }
        let largo = u32::try_from(r.len()).unwrap().to_be_bytes();
        r[2..6].copy_from_slice(&largo);
        r
    }

    #[test]
    fn lee_una_respuesta_de_propiedades() {
        let r = respuesta(0, &[(PT_PERMANENTE, 0x401), (PT_ARRANQUE, 0x8000_0007)]);
        let pares = leer_respuesta(&r).unwrap();
        assert_eq!(estado_desde(&pares), Ok((0x401, 0x8000_0007)));
    }

    #[test]
    fn lee_el_fabricante() {
        let r = respuesta(0, &[(PT_FABRICANTE, u32::from_be_bytes(*b"AMD\0"))]);
        let pares = leer_respuesta(&r).unwrap();
        assert_eq!(fabricante_desde(&pares).as_deref(), Some("AMD"));
        assert!(estado_desde(&pares).is_err());
    }

    #[test]
    fn una_respuesta_con_error_o_rota_no_se_acepta() {
        assert!(leer_respuesta(&respuesta(0x101, &[]))
            .unwrap_err()
            .contains("0x101"));
        let mut r = respuesta(0, &[(PT_PERMANENTE, 1), (PT_ARRANQUE, 2)]);
        r.pop();
        assert!(leer_respuesta(&r).is_err());
        assert!(leer_respuesta(&[0x80]).is_err());
    }

    #[test]
    fn como_control_usa_su_lector_y_su_id() {
        let control = Tpm::new(|| Err("lectura simulada que falla".to_owned()));
        let revision = crate::control::revisar(&control, std::time::UNIX_EPOCH);
        assert_eq!(revision.id, "tpm");
        assert_eq!(revision.nombre, "TPM");
        assert!(matches!(revision.estado, Estado::Desconocido { .. }));
    }
}
