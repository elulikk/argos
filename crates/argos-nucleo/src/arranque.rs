//! Integridad de memoria y arranque seguro: las dos defensas que protegen a Windows por debajo, antes de que
//! cualquier antivirus llegue a mirar.
//!
//! La lectura real vive en `argos-windows`. Acá solo se interpreta, así se prueba sin Windows.

use serde::Serialize;

use crate::control::{Control, Dato, Resultado};
use crate::Estado;

/// Cómo arranca la PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Firmware {
    /// UEFI: el arranque moderno, el único donde existe el arranque seguro.
    Uefi,
    /// BIOS heredado: no tiene arranque seguro.
    Bios,
    /// Un valor que Argos no conoce.
    Otro(u32),
}

/// Lo que se le preguntó a Windows. Cada parte puede fallar sola. `Ok(None)` quiere decir que el valor no existe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Lectura {
    /// `Enabled` de la integridad de memoria (HVCI): 1 es prendida. Si no existe, nunca se prendió.
    pub integridad: Result<Option<u32>, String>,
    /// El tipo de firmware con el que arrancó la PC.
    pub firmware: Result<Firmware, String>,
    /// `UEFISecureBootEnabled`: 1 es arranque seguro prendido.
    pub arranque_seguro: Result<Option<u32>, String>,
}

/// El control «Integridad de memoria y arranque seguro». Recibe con qué leer, así se prueba con respuestas
/// simuladas; la lectura real la da `argos-windows`.
pub struct Arranque<L> {
    leer: L,
}

impl<L> Arranque<L>
where
    L: Fn() -> Result<Lectura, String> + Send + Sync,
{
    pub const fn new(leer: L) -> Self {
        Self { leer }
    }
}

impl<L> Control for Arranque<L>
where
    L: Fn() -> Result<Lectura, String> + Send + Sync,
{
    fn id(&self) -> &'static str {
        "arranque"
    }

    fn nombre(&self) -> &'static str {
        "Integridad de memoria y arranque seguro"
    }

    fn revisar(&self) -> Resultado {
        let lectura = (self.leer)();
        evaluar(lectura.as_ref().map_err(String::as_str))
    }
}

/// Interpreta la lectura. Si no se pudo leer, el estado es `Desconocido` con su motivo.
pub fn evaluar(lectura: Result<&Lectura, &str>) -> Resultado {
    let (estado, explicacion) = interpretar(lectura);
    Resultado {
        estado,
        explicacion,
        detalle: detalle(lectura.ok()),
    }
}

const NO_SE_SABE: &str =
    "No se pudo saber si la integridad de memoria y el arranque seguro están prendidos.";

const INTEGRIDAD_APAGADA: &str = "La integridad de memoria está apagada: es la que no deja que un driver malo o modificado se meta en el corazón de Windows. Se prende en Seguridad de Windows › Seguridad del dispositivo › Aislamiento del núcleo; si algún driver viejo no es compatible, Windows te avisa antes.";

const ARRANQUE_APAGADO: &str = "El arranque seguro está apagado: sin él, un programa malo podría meterse antes de que arranque Windows, donde el antivirus no lo ve. Se prende desde la configuración del firmware (UEFI) de la PC, en la opción «Secure Boot».";

const MODO_BIOS: &str = "La PC arranca en modo BIOS heredado, donde no existe el arranque seguro: un programa malo podría meterse antes de que arranque Windows. Pasar a UEFI se puede, pero es delicado; conviene hacerlo con ayuda.";

/// Si la integridad de memoria está prendida. Que el valor no exista quiere decir que nunca se prendió.
fn integridad(valor: &Result<Option<u32>, String>) -> Result<bool, String> {
    match valor {
        Ok(Some(1)) => Ok(true),
        Ok(Some(0) | None) => Ok(false),
        Ok(Some(otro)) => Err(format!(
            "La integridad de memoria tiene un valor que Argos no conoce ({otro})."
        )),
        Err(motivo) => Err(motivo.clone()),
    }
}

/// Qué pasa con el arranque seguro.
#[derive(Debug, PartialEq, Eq)]
enum Seguro {
    Prendido,
    Apagado,
    /// La PC arranca en BIOS heredado: ahí no existe.
    NoExiste,
}

fn arranque_seguro(lectura: &Lectura) -> Result<Seguro, String> {
    match (&lectura.firmware, &lectura.arranque_seguro) {
        (Ok(Firmware::Bios), _) => Ok(Seguro::NoExiste),
        // El arranque seguro solo existe en UEFI: si dice que está prendido, alcanza aunque no se sepa el firmware.
        (_, Ok(Some(1))) => Ok(Seguro::Prendido),
        (_, Ok(Some(0))) => Ok(Seguro::Apagado),
        (_, Ok(Some(otro))) => Err(format!(
            "UEFISecureBootEnabled tiene un valor que Argos no conoce ({otro})."
        )),
        (_, Err(motivo)) => Err(motivo.clone()),
        (Ok(Firmware::Uefi), Ok(None)) => {
            Err("Windows no tiene guardado el valor UEFISecureBootEnabled.".to_owned())
        }
        (Ok(Firmware::Otro(tipo)), Ok(None)) => Err(format!(
            "La PC arranca con un firmware que Argos no conoce ({tipo})."
        )),
        (Err(motivo), Ok(None)) => Err(motivo.clone()),
    }
}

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

    let integridad = integridad(&lectura.integridad);
    let seguro = arranque_seguro(lectura);

    let mut atencion = Vec::new();
    if integridad == Ok(false) {
        atencion.push(INTEGRIDAD_APAGADA);
    }
    match seguro {
        Ok(Seguro::Apagado) => atencion.push(ARRANQUE_APAGADO),
        Ok(Seguro::NoExiste) => atencion.push(MODO_BIOS),
        Ok(Seguro::Prendido) | Err(_) => {}
    }
    if !atencion.is_empty() {
        return (Estado::Atencion, atencion.join(" "));
    }

    // Lo que no se pudo leer pesa menos que un problema conocido, pero nunca da «Bien».
    if let Some(motivo) = [integridad.err(), seguro.err()]
        .into_iter()
        .flatten()
        .next()
    {
        return (Estado::Desconocido { motivo }, NO_SE_SABE.to_owned());
    }
    (
        Estado::Bien,
        "La integridad de memoria y el arranque seguro están prendidos: Windows arranca solo con piezas firmadas y no deja entrar drivers dudosos.".to_owned(),
    )
}

fn valor_para_detalle(
    valor: &Result<Option<u32>, String>,
    significado: fn(u32) -> &'static str,
    si_falta: &str,
) -> String {
    match valor {
        Ok(Some(v)) => format!("{v} ({})", significado(*v)),
        Ok(None) => si_falta.to_owned(),
        Err(motivo) => format!("no se pudo leer ({motivo})"),
    }
}

const fn prendido(v: u32) -> &'static str {
    match v {
        0 => "apagado",
        1 => "prendido",
        _ => "valor desconocido",
    }
}

fn detalle(lectura: Option<&Lectura>) -> Vec<Dato> {
    let mut datos = vec![Dato::new(
        "Fuente",
        r"Registro HKLM\SYSTEM\CurrentControlSet\Control (DeviceGuard y SecureBoot) y GetFirmwareType",
    )];
    let Some(lectura) = lectura else {
        return datos;
    };
    datos.push(Dato::new(
        "Integridad de memoria (Enabled)",
        valor_para_detalle(
            &lectura.integridad,
            prendido,
            "no existe (nunca se prendió)",
        ),
    ));
    let firmware = match &lectura.firmware {
        Ok(Firmware::Uefi) => "UEFI".to_owned(),
        Ok(Firmware::Bios) => "BIOS heredado".to_owned(),
        Ok(Firmware::Otro(tipo)) => format!("desconocido ({tipo})"),
        Err(motivo) => format!("no se pudo leer ({motivo})"),
    };
    datos.push(Dato::new("Firmware", firmware));
    datos.push(Dato::new(
        "UEFISecureBootEnabled",
        valor_para_detalle(&lectura.arranque_seguro, prendido, "no existe"),
    ));
    datos.push(Dato::new(
        "Nota",
        "La integridad de memoria se lee como está configurada: un cambio recién hecho se aplica al reiniciar.",
    ));
    datos
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Una PC con las dos defensas prendidas.
    fn protegida() -> Lectura {
        Lectura {
            integridad: Ok(Some(1)),
            firmware: Ok(Firmware::Uefi),
            arranque_seguro: Ok(Some(1)),
        }
    }

    fn motivo(r: &Resultado) -> String {
        match &r.estado {
            Estado::Desconocido { motivo } => motivo.clone(),
            otro => panic!("tenía que ser Desconocido y fue {otro:?}"),
        }
    }

    #[test]
    fn las_dos_prendidas_es_bien() {
        assert_eq!(evaluar(Ok(&protegida())).estado, Estado::Bien);
    }

    #[test]
    fn integridad_apagada_es_atencion() {
        let mut l = protegida();
        l.integridad = Ok(Some(0));
        let r = evaluar(Ok(&l));
        assert_eq!(r.estado, Estado::Atencion);
        assert!(
            r.explicacion.contains("Aislamiento del núcleo"),
            "{}",
            r.explicacion
        );
    }

    #[test]
    fn integridad_que_nunca_se_prendio_es_atencion() {
        let mut l = protegida();
        l.integridad = Ok(None);
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Atencion);
    }

    #[test]
    fn arranque_seguro_apagado_es_atencion() {
        let mut l = protegida();
        l.arranque_seguro = Ok(Some(0));
        let r = evaluar(Ok(&l));
        assert_eq!(r.estado, Estado::Atencion);
        assert!(r.explicacion.contains("Secure Boot"), "{}", r.explicacion);
    }

    #[test]
    fn modo_bios_es_atencion_aunque_falte_el_valor() {
        let mut l = protegida();
        l.firmware = Ok(Firmware::Bios);
        l.arranque_seguro = Ok(None);
        let r = evaluar(Ok(&l));
        assert_eq!(r.estado, Estado::Atencion);
        assert!(r.explicacion.contains("BIOS heredado"), "{}", r.explicacion);
    }

    #[test]
    fn las_dos_apagadas_suman_las_dos_explicaciones() {
        let l = Lectura {
            integridad: Ok(Some(0)),
            firmware: Ok(Firmware::Uefi),
            arranque_seguro: Ok(Some(0)),
        };
        let r = evaluar(Ok(&l));
        assert_eq!(r.estado, Estado::Atencion);
        assert!(
            r.explicacion.contains("integridad de memoria"),
            "{}",
            r.explicacion
        );
        assert!(
            r.explicacion.contains("arranque seguro"),
            "{}",
            r.explicacion
        );
    }

    #[test]
    fn en_uefi_sin_el_valor_no_se_da_por_bien() {
        let mut l = protegida();
        l.arranque_seguro = Ok(None);
        assert!(motivo(&evaluar(Ok(&l))).contains("UEFISecureBootEnabled"));
    }

    #[test]
    fn un_valor_raro_no_se_da_por_bien() {
        let mut l = protegida();
        l.integridad = Ok(Some(7));
        assert!(motivo(&evaluar(Ok(&l))).contains('7'));

        let mut l = protegida();
        l.firmware = Ok(Firmware::Otro(3));
        l.arranque_seguro = Ok(None);
        assert!(motivo(&evaluar(Ok(&l))).contains('3'));
    }

    #[test]
    fn sin_saber_el_firmware_alcanza_con_el_valor() {
        let mut l = protegida();
        l.firmware = Err("sin respuesta".to_owned());
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Bien);
        l.arranque_seguro = Ok(None);
        assert_eq!(motivo(&evaluar(Ok(&l))), "sin respuesta");
    }

    #[test]
    fn un_problema_conocido_pesa_mas_que_uno_sin_leer() {
        let mut l = protegida();
        l.integridad = Err("sin respuesta".to_owned());
        l.arranque_seguro = Ok(Some(0));
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Atencion);
    }

    #[test]
    fn si_no_se_pudo_leer_una_parte_es_desconocido() {
        let mut l = protegida();
        l.integridad = Err("acceso denegado".to_owned());
        assert_eq!(motivo(&evaluar(Ok(&l))), "acceso denegado");
    }

    #[test]
    fn si_no_se_pudo_leer_es_desconocido_con_motivo() {
        let r = evaluar(Err("el registro no respondió"));
        assert_eq!(
            r.estado,
            Estado::Desconocido {
                motivo: "el registro no respondió".to_owned()
            }
        );
        assert_eq!(r.detalle.len(), 1);
    }

    #[test]
    fn el_detalle_muestra_los_valores() {
        let mut l = protegida();
        l.integridad = Ok(None);
        let detalle = evaluar(Ok(&l)).detalle;
        assert!(detalle.contains(&Dato::new(
            "Integridad de memoria (Enabled)",
            "no existe (nunca se prendió)"
        )));
        assert!(detalle.contains(&Dato::new("Firmware", "UEFI")));
        assert!(detalle.contains(&Dato::new("UEFISecureBootEnabled", "1 (prendido)")));
    }

    #[test]
    fn como_control_usa_su_lector_y_su_id() {
        let control = Arranque::new(|| Err("lectura simulada que falla".to_owned()));
        let revision = crate::control::revisar(&control, std::time::UNIX_EPOCH);
        assert_eq!(revision.id, "arranque");
        assert_eq!(revision.nombre, "Integridad de memoria y arranque seguro");
        assert!(matches!(revision.estado, Estado::Desconocido { .. }));
    }
}
