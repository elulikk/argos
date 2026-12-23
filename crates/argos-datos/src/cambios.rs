//! Qué cambió entre dos revisiones guardadas: protecciones que empeoraron o mejoraron, ojos que dejaron de poder
//! leerse y programas nuevos en el arranque.
//!
//! Solo se afirma lo que las dos revisiones permiten saber. Si antes no se pudo leer algo, no se dice que empeoró,
//! que mejoró ni que es nuevo.

use argos_nucleo::programas_inicio::Origen;
use argos_nucleo::Estado;

use crate::Guardado;

/// Una diferencia entre la revisión de antes y la de ahora.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cambio {
    /// El ojo está peor: por ejemplo, se apagó una protección.
    Empeoro {
        id: String,
        nombre: String,
        antes: Estado,
        ahora: Estado,
        /// La explicación de ahora.
        explicacion: String,
    },
    /// Un programa que antes no estaba anotado para arrancar con Windows.
    ProgramaNuevo {
        /// El nombre de la entrada, con dónde está anotada.
        nombre: String,
        /// La firma y el archivo, como se ven en el detalle técnico.
        datos: String,
    },
    /// Antes se sabía cómo estaba y ahora no se puede leer.
    DejoDeSaberse {
        id: String,
        nombre: String,
        motivo: String,
    },
    /// El ojo está mejor.
    Mejoro {
        id: String,
        nombre: String,
        antes: Estado,
        ahora: Estado,
        explicacion: String,
    },
}

impl Cambio {
    /// Para ordenar: primero lo que más importa.
    fn peso(&self) -> u8 {
        match self {
            Self::Empeoro {
                ahora: Estado::Mal, ..
            } => 0,
            Self::Empeoro { .. } => 1,
            Self::ProgramaNuevo { .. } => 2,
            Self::DejoDeSaberse { .. } => 3,
            Self::Mejoro { .. } => 4,
        }
    }
}

/// Cuán mal está. `None` si no se sabe: no es mejor ni peor que nada.
fn gravedad(estado: &Estado) -> Option<u8> {
    match estado {
        Estado::Bien => Some(0),
        Estado::Atencion => Some(1),
        Estado::Mal => Some(2),
        Estado::Desconocido { .. } => None,
    }
}

/// Compara la revisión de `antes` con la de `ahora`, ojo por ojo según su id. Lo más importante va primero.
///
/// Un ojo que está en una sola de las dos (otra versión de Argos) no cuenta como cambio.
pub fn comparar(antes: &[Guardado], ahora: &[Guardado]) -> Vec<Cambio> {
    let mut cambios = Vec::new();
    for nuevo in ahora {
        let Some(viejo) = antes.iter().find(|v| v.id == nuevo.id) else {
            continue;
        };
        cambios.extend(cambio_de_estado(viejo, nuevo));
        if nuevo.id == PROGRAMAS_DE_INICIO {
            cambios.extend(programas_nuevos(viejo, nuevo));
        }
    }
    // El orden es estable: entre iguales queda el de la revisión.
    cambios.sort_by_key(Cambio::peso);
    cambios
}

fn cambio_de_estado(viejo: &Guardado, nuevo: &Guardado) -> Option<Cambio> {
    let id = nuevo.id.clone();
    let nombre = nuevo.nombre.clone();
    let antes = gravedad(&viejo.estado)?;
    let Some(ahora) = gravedad(&nuevo.estado) else {
        let Estado::Desconocido { motivo } = &nuevo.estado else {
            return None;
        };
        return Some(Cambio::DejoDeSaberse {
            id,
            nombre,
            motivo: motivo.clone(),
        });
    };
    if ahora > antes {
        Some(Cambio::Empeoro {
            id,
            nombre,
            antes: viejo.estado.clone(),
            ahora: nuevo.estado.clone(),
            explicacion: nuevo.explicacion.clone(),
        })
    } else if ahora < antes {
        Some(Cambio::Mejoro {
            id,
            nombre,
            antes: viejo.estado.clone(),
            ahora: nuevo.estado.clone(),
            explicacion: nuevo.explicacion.clone(),
        })
    } else {
        None
    }
}

const PROGRAMAS_DE_INICIO: &str = "programas-inicio";

const ORIGENES: [Origen; 5] = [
    Origen::RegistroUsuario,
    Origen::RegistroEquipo,
    Origen::RegistroEquipo32,
    Origen::CarpetaUsuario,
    Origen::CarpetaEquipo,
];

/// Si un dato del detalle es una entrada de arranque (su nombre termina con dónde está anotada), la separa en el
/// nombre propio y ese final.
pub(crate) fn partir_entrada(nombre: &str) -> Option<(&str, String)> {
    ORIGENES.iter().find_map(|o| {
        let origen = format!(" ({})", o.texto());
        nombre.strip_suffix(&origen).map(|propio| (propio, origen))
    })
}

/// Si la lista de antes está entera: la lectura contestó (deja su «Nota») y no quedó ningún lugar sin leer.
fn lista_completa(revision: &Guardado) -> bool {
    revision.detalle.iter().any(|d| d.nombre == "Nota")
        && !revision
            .detalle
            .iter()
            .any(|d| d.nombre == "No se pudo leer")
}

/// Las entradas que están ahora y antes no. Las apagadas en el Administrador de tareas no arrancan: no cuentan.
fn programas_nuevos(viejo: &Guardado, nuevo: &Guardado) -> Vec<Cambio> {
    if !lista_completa(viejo) {
        return Vec::new();
    }
    nuevo
        .detalle
        .iter()
        .filter(|d| partir_entrada(&d.nombre).is_some())
        .filter(|d| !d.valor.contains(" · apagado en el Administrador de tareas"))
        .filter(|d| !viejo.detalle.iter().any(|v| v.nombre == d.nombre))
        .map(|d| Cambio::ProgramaNuevo {
            nombre: d.nombre.clone(),
            datos: d.valor.clone(),
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use argos_nucleo::programas_inicio::{evaluar, Entrada, Firma, Lectura};

    use super::*;

    fn ojo(id: &str, estado: Estado) -> Guardado {
        Guardado {
            id: id.to_owned(),
            nombre: id.to_uppercase(),
            estado,
            explicacion: "Explicación.".to_owned(),
            detalle: Vec::new(),
            hora_unix_ms: None,
        }
    }

    fn no_se() -> Estado {
        Estado::Desconocido {
            motivo: "Windows no contestó.".to_owned(),
        }
    }

    fn entrada(nombre: &str, apagado: bool) -> Entrada {
        Entrada {
            nombre: nombre.to_owned(),
            origen: Origen::RegistroUsuario,
            comando: format!(r"C:\Programas\{nombre}.exe"),
            archivo: None,
            firma: Firma::SinFirma,
            apagado,
        }
    }

    /// El ojo de arranque tal como lo arma el control de verdad, así un cambio en su detalle rompe estas pruebas.
    fn arranque(lectura: Result<&Lectura, &str>) -> Guardado {
        let resultado = evaluar(lectura);
        let mut guardado = ojo(PROGRAMAS_DE_INICIO, resultado.estado);
        guardado.detalle = resultado.detalle;
        guardado
    }

    fn con(entradas: Vec<Entrada>, fallas: &[&str]) -> Guardado {
        arranque(Ok(&Lectura {
            entradas,
            fallas: fallas.iter().map(|f| (*f).to_owned()).collect(),
        }))
    }

    fn nuevos(cambios: &[Cambio]) -> Vec<&str> {
        cambios
            .iter()
            .filter_map(|c| match c {
                Cambio::ProgramaNuevo { nombre, .. } => Some(nombre.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn sin_diferencias_no_hay_cambios() {
        let revision = [
            ojo("firewall", Estado::Mal),
            ojo("tpm", no_se()),
            con(vec![entrada("uno", false)], &[]),
        ];
        assert!(comparar(&revision, &revision).is_empty());
    }

    #[test]
    fn apagar_una_proteccion_es_empeorar_y_va_primero() {
        let antes = [
            ojo("uac", Estado::Atencion),
            ojo("tpm", Estado::Bien),
            ojo("firewall", Estado::Bien),
        ];
        let ahora = [
            ojo("uac", Estado::Bien),
            ojo("tpm", Estado::Atencion),
            ojo("firewall", Estado::Mal),
        ];
        let cambios = comparar(&antes, &ahora);
        assert!(matches!(&cambios[..], [
            Cambio::Empeoro { id: a, ahora: Estado::Mal, antes: Estado::Bien, .. },
            Cambio::Empeoro { id: b, .. },
            Cambio::Mejoro { id: c, .. },
        ] if a == "firewall" && b == "tpm" && c == "uac"));
    }

    #[test]
    fn dejar_de_saber_se_dice_con_su_motivo() {
        let cambios = comparar(&[ojo("tpm", Estado::Bien)], &[ojo("tpm", no_se())]);
        assert!(matches!(
            &cambios[..],
            [Cambio::DejoDeSaberse { motivo, .. }] if motivo == "Windows no contestó."
        ));
    }

    #[test]
    fn si_antes_no_se_sabia_no_se_afirma_nada() {
        for estado in [Estado::Bien, Estado::Atencion, Estado::Mal, no_se()] {
            assert!(comparar(&[ojo("tpm", no_se())], &[ojo("tpm", estado)]).is_empty());
        }
    }

    #[test]
    fn un_ojo_que_esta_en_una_sola_no_cuenta() {
        assert!(comparar(&[], &[ojo("tpm", Estado::Mal)]).is_empty());
        assert!(comparar(&[ojo("tpm", Estado::Bien)], &[]).is_empty());
    }

    #[test]
    fn un_programa_de_inicio_nuevo_se_avisa() {
        let antes = con(vec![entrada("uno", false)], &[]);
        let ahora = con(vec![entrada("uno", false), entrada("dos", false)], &[]);
        let cambios = comparar(&[antes], &[ahora]);
        assert_eq!(nuevos(&cambios), ["dos (registro, este usuario)"]);
    }

    #[test]
    fn un_programa_nuevo_se_avisa_aunque_antes_no_hubiera_ninguno() {
        let antes = con(Vec::new(), &[]);
        let ahora = con(vec![entrada("uno", false)], &[]);
        assert_eq!(nuevos(&comparar(&[antes], &[ahora])).len(), 1);
    }

    #[test]
    fn un_programa_apagado_o_que_se_vuelve_a_prender_no_es_nuevo() {
        let antes = con(vec![entrada("uno", true)], &[]);
        let ahora = con(vec![entrada("uno", false), entrada("dos", true)], &[]);
        assert!(nuevos(&comparar(&[antes], &[ahora])).is_empty());
    }

    #[test]
    fn si_antes_no_se_pudo_leer_todo_nada_se_da_por_nuevo() {
        let ahora = con(vec![entrada("uno", false), entrada("dos", false)], &[]);
        for antes in [
            arranque(Err("sin Windows")),
            con(vec![entrada("uno", false)], &["No se pudo leer HKLM Run"]),
        ] {
            assert!(nuevos(&comparar(&[antes], std::slice::from_ref(&ahora))).is_empty());
        }
    }
}
