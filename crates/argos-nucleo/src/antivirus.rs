//! Antivirus: qué contestó el Centro de seguridad de Windows y qué quiere decir.
//!
//! La lectura real vive en `argos-windows`. Acá solo se interpreta, así se prueba sin Windows.

use serde::Serialize;

use crate::control::{Control, Dato, Resultado};
use crate::Estado;

/// Salud general del antivirus según el Centro de seguridad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum SaludGeneral {
    /// Hay al menos un antivirus prendido y al día.
    Buena,
    /// El Centro de seguridad no lo está vigilando.
    NoVigilada,
    /// Apagado, vencido, desactualizado o ausente.
    Mala,
    /// Pospuesto por un rato.
    Pospuesta,
    /// Un valor que Windows agregó y Argos todavía no conoce.
    Otra(i32),
}

/// En qué está un antivirus registrado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Funcionamiento {
    Prendido,
    Apagado,
    Pospuesto,
    /// La licencia o la suscripción se venció.
    Vencido,
    Otro(i32),
}

/// Un antivirus registrado en el Centro de seguridad. Vale cualquiera, no solo Defender.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Producto {
    pub nombre: String,
    pub funcionamiento: Funcionamiento,
    /// `None` si Windows no lo pudo decir.
    pub firmas_al_dia: Option<bool>,
}

/// Todo lo que se le preguntó al Centro de seguridad.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Lectura {
    pub salud: SaludGeneral,
    pub productos: Vec<Producto>,
}

/// El control «antivirus». Recibe con qué leer, así se prueba con respuestas simuladas;
/// la lectura real la da `argos-windows`.
pub struct Antivirus<L> {
    leer: L,
}

impl<L> Antivirus<L>
where
    L: Fn() -> Result<Lectura, String> + Send + Sync,
{
    pub const fn new(leer: L) -> Self {
        Self { leer }
    }
}

impl<L> Control for Antivirus<L>
where
    L: Fn() -> Result<Lectura, String> + Send + Sync,
{
    fn id(&self) -> &'static str {
        "antivirus"
    }

    fn nombre(&self) -> &'static str {
        "Antivirus"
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

/// Los datos técnicos de lo que se leyó.
fn detalle(lectura: Option<&Lectura>) -> Vec<Dato> {
    let mut datos = vec![Dato::new(
        "Fuente",
        "Centro de seguridad de Windows (WscGetSecurityProviderHealth y WSCProductList)",
    )];
    let Some(lectura) = lectura else {
        return datos;
    };
    let salud = match lectura.salud {
        SaludGeneral::Buena => "Buena".to_owned(),
        SaludGeneral::NoVigilada => "No vigilada".to_owned(),
        SaludGeneral::Mala => "Mala".to_owned(),
        SaludGeneral::Pospuesta => "Pospuesta".to_owned(),
        SaludGeneral::Otra(valor) => format!("Valor desconocido ({valor})"),
    };
    datos.push(Dato::new("Salud general", salud));
    if lectura.productos.is_empty() {
        datos.push(Dato::new("Antivirus registrados", "Ninguno"));
    }
    for producto in &lectura.productos {
        let funcionamiento = match producto.funcionamiento {
            Funcionamiento::Prendido => "prendido".to_owned(),
            Funcionamiento::Apagado => "apagado".to_owned(),
            Funcionamiento::Pospuesto => "pospuesto".to_owned(),
            Funcionamiento::Vencido => "vencido".to_owned(),
            Funcionamiento::Otro(valor) => format!("estado desconocido ({valor})"),
        };
        let firmas = match producto.firmas_al_dia {
            Some(true) => "definiciones al día",
            Some(false) => "definiciones desactualizadas",
            None => "sin dato de las definiciones",
        };
        datos.push(Dato::new(
            producto.nombre.clone(),
            format!("{funcionamiento}, {firmas}"),
        ));
    }
    datos
}

/// El estado y la explicación simple.
fn interpretar(lectura: Result<&Lectura, &str>) -> (Estado, String) {
    let lectura = match lectura {
        Ok(lectura) => lectura,
        Err(motivo) => {
            return (
                Estado::Desconocido {
                    motivo: motivo.to_owned(),
                },
                "No se pudo saber si hay un antivirus activo.".to_owned(),
            )
        }
    };

    let prendidos: Vec<&Producto> = lectura
        .productos
        .iter()
        .filter(|p| p.funcionamiento == Funcionamiento::Prendido)
        .collect();

    if let Some(bien) = prendidos.iter().find(|p| p.firmas_al_dia == Some(true)) {
        return (
            Estado::Bien,
            format!("{} está activo y al día.", bien.nombre),
        );
    }

    if let Some(viejo) = prendidos.iter().find(|p| p.firmas_al_dia == Some(false)) {
        return (
            Estado::Atencion,
            format!(
                "{} está activo, pero no tiene las últimas definiciones de virus.",
                viejo.nombre
            ),
        );
    }

    if let Some(dudoso) = prendidos.first() {
        return (
            Estado::Desconocido {
                motivo: "Windows no dijo si las definiciones de virus están al día.".to_owned(),
            },
            format!(
                "{} está activo, pero no se sabe si está al día.",
                dudoso.nombre
            ),
        );
    }

    if !lectura.productos.is_empty() {
        return (
            Estado::Mal,
            "Hay un antivirus instalado, pero está apagado, pospuesto o vencido.".to_owned(),
        );
    }

    let no_se_sabe = "No se pudo saber si hay un antivirus activo.".to_owned();
    match lectura.salud {
        SaludGeneral::Mala => (Estado::Mal, "No hay ningún antivirus activo.".to_owned()),
        SaludGeneral::NoVigilada => (
            Estado::Desconocido {
                motivo: "El Centro de seguridad de Windows no está vigilando el antivirus."
                    .to_owned(),
            },
            no_se_sabe,
        ),
        otra => (
            Estado::Desconocido {
                motivo: format!(
                    "El Centro de seguridad no listó ningún antivirus y su salud general es {otra:?}."
                ),
            },
            no_se_sabe,
        ),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn producto(funcionamiento: Funcionamiento, firmas_al_dia: Option<bool>) -> Producto {
        Producto {
            nombre: "Antivirus de prueba".to_owned(),
            funcionamiento,
            firmas_al_dia,
        }
    }

    fn lectura(salud: SaludGeneral, productos: Vec<Producto>) -> Lectura {
        Lectura { salud, productos }
    }

    #[test]
    fn prendido_y_al_dia_es_bien() {
        let l = lectura(
            SaludGeneral::Buena,
            vec![producto(Funcionamiento::Prendido, Some(true))],
        );
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Bien);
    }

    #[test]
    fn vale_cualquiera_de_los_instalados() {
        let l = lectura(
            SaludGeneral::Buena,
            vec![
                producto(Funcionamiento::Apagado, Some(true)),
                producto(Funcionamiento::Prendido, Some(true)),
            ],
        );
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Bien);
    }

    #[test]
    fn prendido_pero_viejo_es_atencion() {
        let l = lectura(
            SaludGeneral::Mala,
            vec![producto(Funcionamiento::Prendido, Some(false))],
        );
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Atencion);
    }

    #[test]
    fn apagado_es_mal() {
        let l = lectura(
            SaludGeneral::Mala,
            vec![producto(Funcionamiento::Apagado, Some(true))],
        );
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Mal);
    }

    #[test]
    fn sin_ninguno_es_mal() {
        let l = lectura(SaludGeneral::Mala, Vec::new());
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Mal);
    }

    #[test]
    fn sin_lista_y_salud_buena_no_se_da_por_bien() {
        let l = lectura(SaludGeneral::Buena, Vec::new());
        assert!(matches!(evaluar(Ok(&l)).estado, Estado::Desconocido { .. }));
    }

    #[test]
    fn si_no_se_sabe_la_firma_no_es_bien() {
        let l = lectura(
            SaludGeneral::Buena,
            vec![producto(Funcionamiento::Prendido, None)],
        );
        assert!(matches!(evaluar(Ok(&l)).estado, Estado::Desconocido { .. }));
    }

    #[test]
    fn si_no_se_pudo_leer_es_desconocido_con_motivo() {
        let e = evaluar(Err("el servicio no respondió"));
        assert_eq!(
            e.estado,
            Estado::Desconocido {
                motivo: "el servicio no respondió".to_owned()
            }
        );
    }

    #[test]
    fn pospuesto_o_vencido_es_mal() {
        for funcionamiento in [Funcionamiento::Pospuesto, Funcionamiento::Vencido] {
            let l = lectura(
                SaludGeneral::Mala,
                vec![producto(funcionamiento, Some(true))],
            );
            assert_eq!(evaluar(Ok(&l)).estado, Estado::Mal, "{funcionamiento:?}");
        }
    }

    #[test]
    fn un_estado_que_argos_no_conoce_no_cuenta_como_prendido() {
        let l = lectura(
            SaludGeneral::Otra(99),
            vec![producto(Funcionamiento::Otro(7), Some(true))],
        );
        assert_ne!(evaluar(Ok(&l)).estado, Estado::Bien);
    }

    #[test]
    fn sin_vigilancia_es_desconocido_con_motivo() {
        let l = lectura(SaludGeneral::NoVigilada, Vec::new());
        let Estado::Desconocido { motivo } = evaluar(Ok(&l)).estado else {
            panic!("tenía que ser Desconocido");
        };
        assert!(motivo.contains("no está vigilando"));
    }

    #[test]
    fn una_salud_nueva_de_windows_no_se_da_por_bien() {
        for salud in [SaludGeneral::Pospuesta, SaludGeneral::Otra(42)] {
            let l = lectura(salud, Vec::new());
            assert!(
                matches!(evaluar(Ok(&l)).estado, Estado::Desconocido { .. }),
                "{salud:?}"
            );
        }
    }

    #[test]
    fn si_no_se_pudo_leer_el_detalle_dice_la_fuente_y_nada_mas() {
        let detalle = evaluar(Err("sin respuesta")).detalle;
        assert_eq!(detalle.len(), 1);
        assert_eq!(detalle[0].nombre, "Fuente");
    }

    #[test]
    fn el_detalle_lista_cada_antivirus() {
        let l = lectura(
            SaludGeneral::Buena,
            vec![producto(Funcionamiento::Prendido, Some(false))],
        );
        let detalle = evaluar(Ok(&l)).detalle;
        assert!(detalle.contains(&Dato::new("Salud general", "Buena")));
        assert!(detalle.contains(&Dato::new(
            "Antivirus de prueba",
            "prendido, definiciones desactualizadas"
        )));
    }

    #[test]
    fn como_control_usa_su_lector_y_su_id() {
        let control = Antivirus::new(|| Err("lectura simulada que falla".to_owned()));
        let revision = crate::control::revisar(&control, std::time::UNIX_EPOCH);
        assert_eq!(revision.id, "antivirus");
        assert_eq!(revision.nombre, "Antivirus");
        assert_eq!(
            revision.estado,
            Estado::Desconocido {
                motivo: "lectura simulada que falla".to_owned()
            }
        );
    }
}
