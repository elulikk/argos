//! Antivirus: qué contestó el Centro de seguridad de Windows y qué quiere decir.
//!
//! La lectura real vive en `argos-windows`. Acá solo se interpreta, así se prueba sin Windows.

use serde::Serialize;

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

/// La respuesta, lista para mostrar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Evaluacion {
    pub estado: Estado,
    pub resumen: String,
}

/// Interpreta la lectura. Si no se pudo leer, el estado es `Desconocido` con su motivo.
pub fn evaluar(lectura: Result<&Lectura, &str>) -> Evaluacion {
    let lectura = match lectura {
        Ok(lectura) => lectura,
        Err(motivo) => {
            return Evaluacion {
                estado: Estado::Desconocido {
                    motivo: motivo.to_owned(),
                },
                resumen: "No se pudo saber si hay un antivirus activo.".to_owned(),
            }
        }
    };

    let prendidos: Vec<&Producto> = lectura
        .productos
        .iter()
        .filter(|p| p.funcionamiento == Funcionamiento::Prendido)
        .collect();

    if let Some(bien) = prendidos.iter().find(|p| p.firmas_al_dia == Some(true)) {
        return Evaluacion {
            estado: Estado::Bien,
            resumen: format!("{} está activo y al día.", bien.nombre),
        };
    }

    if let Some(viejo) = prendidos.iter().find(|p| p.firmas_al_dia == Some(false)) {
        return Evaluacion {
            estado: Estado::Atencion,
            resumen: format!(
                "{} está activo, pero no tiene las últimas definiciones de virus.",
                viejo.nombre
            ),
        };
    }

    if let Some(dudoso) = prendidos.first() {
        return Evaluacion {
            estado: Estado::Desconocido {
                motivo: "Windows no dijo si las definiciones de virus están al día.".to_owned(),
            },
            resumen: format!(
                "{} está activo, pero no se sabe si está al día.",
                dudoso.nombre
            ),
        };
    }

    if !lectura.productos.is_empty() {
        return Evaluacion {
            estado: Estado::Mal,
            resumen: "Hay un antivirus instalado, pero está apagado, pospuesto o vencido."
                .to_owned(),
        };
    }

    match lectura.salud {
        SaludGeneral::Mala => Evaluacion {
            estado: Estado::Mal,
            resumen: "No hay ningún antivirus activo.".to_owned(),
        },
        SaludGeneral::NoVigilada => Evaluacion {
            estado: Estado::Desconocido {
                motivo: "El Centro de seguridad de Windows no está vigilando el antivirus."
                    .to_owned(),
            },
            resumen: "No se pudo saber si hay un antivirus activo.".to_owned(),
        },
        otra => Evaluacion {
            estado: Estado::Desconocido {
                motivo: format!(
                    "El Centro de seguridad no listó ningún antivirus y su salud general es {otra:?}."
                ),
            },
            resumen: "No se pudo saber si hay un antivirus activo.".to_owned(),
        },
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
}
