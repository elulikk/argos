//! Firewall de Windows: si está prendido en cada uno de sus tres perfiles y qué quiere decir.
//!
//! La lectura real vive en `argos-windows`. Acá solo se interpreta, así se prueba sin Windows.

use serde::Serialize;

use crate::control::{Control, Dato, Resultado};
use crate::Estado;

/// Los tres perfiles del firewall de Windows. Cada red conectada usa uno.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Perfil {
    /// Redes de una empresa, con dominio.
    Dominio,
    /// Redes de confianza, como la de casa.
    Privado,
    /// Redes de afuera: un bar, un aeropuerto, un hotel.
    Publico,
}

impl Perfil {
    pub const TODOS: [Self; 3] = [Self::Dominio, Self::Privado, Self::Publico];

    /// Qué redes cubre, para armar la frase: «redes públicas».
    pub const fn adjetivo(self) -> &'static str {
        match self {
            Self::Dominio => "de dominio",
            Self::Privado => "privadas",
            Self::Publico => "públicas",
        }
    }

    const fn titulo(self) -> &'static str {
        match self {
            Self::Dominio => "Perfil dominio",
            Self::Privado => "Perfil privado",
            Self::Publico => "Perfil público",
        }
    }
}

/// Lo que se leyó de un perfil.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EstadoDePerfil {
    pub perfil: Perfil,
    /// `Ok(true)` prendido, `Ok(false)` apagado, `Err` con el motivo si no se pudo leer.
    pub prendido: Result<bool, String>,
    /// Si alguna red conectada ahora mismo usa este perfil. `None` si Windows no lo dijo.
    pub en_uso: Option<bool>,
}

/// Todo lo que se le preguntó al firewall.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Lectura {
    pub perfiles: Vec<EstadoDePerfil>,
}

/// El control «firewall». Recibe con qué leer, así se prueba con respuestas simuladas;
/// la lectura real la da `argos-windows`.
pub struct Firewall<L> {
    leer: L,
}

impl<L> Firewall<L>
where
    L: Fn() -> Result<Lectura, String> + Send + Sync,
{
    pub const fn new(leer: L) -> Self {
        Self { leer }
    }
}

impl<L> Control for Firewall<L>
where
    L: Fn() -> Result<Lectura, String> + Send + Sync,
{
    fn id(&self) -> &'static str {
        "firewall"
    }

    fn nombre(&self) -> &'static str {
        "Firewall"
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

/// Une los nombres: «redes privadas y públicas».
fn enumerar(perfiles: &[Perfil]) -> String {
    let nombres: Vec<&str> = perfiles.iter().map(|p| p.adjetivo()).collect();
    match nombres.as_slice() {
        [] => String::new(),
        [uno] => format!("redes {uno}"),
        [primeros @ .., ultimo] => format!("redes {} y {ultimo}", primeros.join(", ")),
    }
}

fn detalle(lectura: Option<&Lectura>) -> Vec<Dato> {
    let mut datos = vec![Dato::new(
        "Fuente",
        "Firewall de Windows (INetFwPolicy2: FirewallEnabled y CurrentProfileTypes)",
    )];
    let Some(lectura) = lectura else {
        return datos;
    };
    for perfil in Perfil::TODOS {
        let valor = match lectura.perfiles.iter().find(|e| e.perfil == perfil) {
            None => "sin dato".to_owned(),
            Some(e) => {
                let estado = match &e.prendido {
                    Ok(true) => "prendido".to_owned(),
                    Ok(false) => "apagado".to_owned(),
                    Err(motivo) => format!("no se pudo leer ({motivo})"),
                };
                match e.en_uso {
                    Some(true) => format!("{estado}, en uso ahora"),
                    Some(false) => format!("{estado}, sin redes conectadas"),
                    None => estado,
                }
            }
        };
        datos.push(Dato::new(perfil.titulo(), valor));
    }
    datos
}

fn interpretar(lectura: Result<&Lectura, &str>) -> (Estado, String) {
    let lectura = match lectura {
        Ok(lectura) => lectura,
        Err(motivo) => {
            return (
                Estado::Desconocido {
                    motivo: motivo.to_owned(),
                },
                "No se pudo saber si el firewall está prendido.".to_owned(),
            )
        }
    };

    let mut apagados = Vec::new();
    let mut apagados_en_uso = Vec::new();
    let mut sin_leer = Vec::new();
    for perfil in Perfil::TODOS {
        match lectura.perfiles.iter().find(|e| e.perfil == perfil) {
            Some(EstadoDePerfil {
                prendido: Ok(true), ..
            }) => {}
            Some(EstadoDePerfil {
                prendido: Ok(false),
                en_uso,
                ..
            }) => {
                apagados.push(perfil);
                // Si Windows no dijo qué red se usa, se piensa lo peor.
                if *en_uso != Some(false) {
                    apagados_en_uso.push(perfil);
                }
            }
            Some(EstadoDePerfil {
                prendido: Err(_), ..
            })
            | None => sin_leer.push(perfil),
        }
    }

    if !apagados_en_uso.is_empty() {
        return (
            Estado::Mal,
            format!(
                "El firewall de Windows está apagado en las {}, y la red que estás usando es de ese tipo. Otros equipos de esa red pueden intentar conectarse a tu PC sin filtro.",
                enumerar(&apagados_en_uso)
            ),
        );
    }
    if !apagados.is_empty() {
        return (
            Estado::Atencion,
            format!(
                "El firewall de Windows está apagado en las {}. Ahora no estás en una red de ese tipo, pero conviene prenderlo antes de conectarte a una.",
                enumerar(&apagados)
            ),
        );
    }
    if !sin_leer.is_empty() {
        return (
            Estado::Desconocido {
                motivo: format!(
                    "No se pudo leer el firewall en las {}.",
                    enumerar(&sin_leer)
                ),
            },
            "No se pudo saber si el firewall está prendido en todas las redes.".to_owned(),
        );
    }
    (
        Estado::Bien,
        "El firewall de Windows está prendido en todas las redes.".to_owned(),
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn perfil(
        perfil: Perfil,
        prendido: Result<bool, String>,
        en_uso: Option<bool>,
    ) -> EstadoDePerfil {
        EstadoDePerfil {
            perfil,
            prendido,
            en_uso,
        }
    }

    /// Los tres prendidos, con la red privada en uso.
    fn casa() -> Lectura {
        Lectura {
            perfiles: vec![
                perfil(Perfil::Dominio, Ok(true), Some(false)),
                perfil(Perfil::Privado, Ok(true), Some(true)),
                perfil(Perfil::Publico, Ok(true), Some(false)),
            ],
        }
    }

    fn con(cambio: EstadoDePerfil) -> Lectura {
        let mut l = casa();
        for e in &mut l.perfiles {
            if e.perfil == cambio.perfil {
                *e = cambio.clone();
            }
        }
        l
    }

    #[test]
    fn los_tres_prendidos_es_bien() {
        assert_eq!(evaluar(Ok(&casa())).estado, Estado::Bien);
    }

    #[test]
    fn apagado_en_la_red_que_se_usa_es_mal() {
        let l = con(perfil(Perfil::Privado, Ok(false), Some(true)));
        let r = evaluar(Ok(&l));
        assert_eq!(r.estado, Estado::Mal);
        assert!(r.explicacion.contains("privadas"), "{}", r.explicacion);
    }

    #[test]
    fn apagado_en_una_red_que_no_se_usa_es_atencion() {
        let l = con(perfil(Perfil::Publico, Ok(false), Some(false)));
        let r = evaluar(Ok(&l));
        assert_eq!(r.estado, Estado::Atencion);
        assert!(r.explicacion.contains("públicas"), "{}", r.explicacion);
    }

    #[test]
    fn si_no_se_sabe_que_red_se_usa_un_apagado_es_mal() {
        let l = con(perfil(Perfil::Publico, Ok(false), None));
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Mal);
    }

    #[test]
    fn un_perfil_que_no_se_pudo_leer_no_se_da_por_bien() {
        let l = con(perfil(
            Perfil::Dominio,
            Err("acceso denegado".to_owned()),
            None,
        ));
        let Estado::Desconocido { motivo } = evaluar(Ok(&l)).estado else {
            panic!("tenía que ser Desconocido");
        };
        assert!(motivo.contains("dominio"), "{motivo}");
    }

    #[test]
    fn un_perfil_que_falta_no_se_da_por_bien() {
        let mut l = casa();
        l.perfiles.retain(|e| e.perfil != Perfil::Publico);
        assert!(matches!(evaluar(Ok(&l)).estado, Estado::Desconocido { .. }));
    }

    #[test]
    fn un_apagado_pesa_mas_que_uno_sin_leer() {
        let mut l = con(perfil(
            Perfil::Dominio,
            Err("sin respuesta".to_owned()),
            None,
        ));
        for e in &mut l.perfiles {
            if e.perfil == Perfil::Publico {
                e.prendido = Ok(false);
            }
        }
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Atencion);
    }

    #[test]
    fn si_no_se_pudo_leer_es_desconocido_con_motivo() {
        let r = evaluar(Err("el firewall no respondió"));
        assert_eq!(
            r.estado,
            Estado::Desconocido {
                motivo: "el firewall no respondió".to_owned()
            }
        );
        assert_eq!(r.detalle.len(), 1);
    }

    #[test]
    fn el_detalle_lista_los_tres_perfiles() {
        let l = con(perfil(Perfil::Publico, Ok(false), Some(false)));
        let detalle = evaluar(Ok(&l)).detalle;
        assert!(detalle.contains(&Dato::new("Perfil privado", "prendido, en uso ahora")));
        assert!(detalle.contains(&Dato::new(
            "Perfil público",
            "apagado, sin redes conectadas"
        )));
        assert!(detalle.iter().any(|d| d.nombre == "Perfil dominio"));
    }

    #[test]
    fn enumera_con_comas_y_la_y() {
        assert_eq!(enumerar(&[Perfil::Publico]), "redes públicas");
        assert_eq!(
            enumerar(&Perfil::TODOS),
            "redes de dominio, privadas y públicas"
        );
    }

    #[test]
    fn como_control_usa_su_lector_y_su_id() {
        let control = Firewall::new(|| Err("lectura simulada que falla".to_owned()));
        let revision = crate::control::revisar(&control, std::time::UNIX_EPOCH);
        assert_eq!(revision.id, "firewall");
        assert_eq!(revision.nombre, "Firewall");
        assert!(matches!(revision.estado, Estado::Desconocido { .. }));
    }
}
