//! El texto de la notificación: solo cuando una protección empeoró.
//!
//! Que algo mejore, que deje de poder leerse o que aparezca un programa de inicio no interrumpe a nadie: eso se ve
//! al abrir Argos. Y que no haya aviso no quiere decir que esté todo bien.

use crate::cambios::Cambio;

/// Lo que dice una notificación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aviso {
    pub titulo: String,
    pub cuerpo: String,
}

/// Arma el aviso a partir de [`crate::cambios::comparar`], o `None` si nada empeoró.
///
/// Para no perderse un empeoramiento con una lectura fallida en el medio, lo de «antes» tiene que ser
/// [`crate::Base::ultimo_conocido`] y no la revisión anterior.
///
/// Si empeoró una sola cosa se explica; si fueron varias se nombran, en el orden en que llegan (lo peor primero).
pub fn armar(cambios: &[Cambio]) -> Option<Aviso> {
    let peores: Vec<(&str, &str)> = cambios
        .iter()
        .filter_map(|c| match c {
            Cambio::Empeoro {
                nombre,
                explicacion,
                ..
            } => Some((nombre.as_str(), explicacion.as_str())),
            _ => None,
        })
        .collect();
    match peores.as_slice() {
        [] => None,
        [(nombre, explicacion)] => Some(Aviso {
            titulo: format!("{nombre}: empeoró"),
            cuerpo: (*explicacion).to_owned(),
        }),
        [primeros @ .., (ultimo, _)] => {
            let primeros: Vec<&str> = primeros.iter().map(|(nombre, _)| *nombre).collect();
            Some(Aviso {
                titulo: format!("{} protecciones empeoraron", peores.len()),
                cuerpo: format!(
                    "{} y {ultimo}. Abrí Argos para ver qué hacer.",
                    primeros.join(", ")
                ),
            })
        }
    }
}

#[cfg(test)]
mod pruebas {
    use argos_nucleo::Estado;

    use super::*;
    use crate::cambios::comparar;
    use crate::Guardado;

    fn ojo(nombre: &str, estado: Estado) -> Guardado {
        Guardado {
            id: nombre.to_lowercase(),
            nombre: nombre.to_owned(),
            estado,
            explicacion: format!("Así está {nombre}."),
            detalle: Vec::new(),
            hora_unix_ms: None,
        }
    }

    fn no_se() -> Estado {
        Estado::Desconocido {
            motivo: "Windows no contestó.".to_owned(),
        }
    }

    fn aviso(antes: &[Guardado], ahora: &[Guardado]) -> Option<Aviso> {
        armar(&comparar(antes, ahora))
    }

    #[test]
    fn si_nada_cambia_o_mejora_no_hay_aviso() {
        assert_eq!(armar(&[]), None);
        let antes = [ojo("Firewall", Estado::Mal)];
        assert_eq!(aviso(&antes, &antes), None);
        assert_eq!(aviso(&antes, &[ojo("Firewall", Estado::Bien)]), None);
    }

    #[test]
    fn lo_que_no_se_pudo_leer_no_se_avisa_como_empeorado() {
        let bien = [ojo("Firewall", Estado::Bien)];
        let sin_leer = [ojo("Firewall", no_se())];
        assert_eq!(aviso(&bien, &sin_leer), None);
        assert_eq!(aviso(&sin_leer, &[ojo("Firewall", Estado::Mal)]), None);
    }

    #[test]
    fn una_lectura_fallida_en_el_medio_no_tapa_que_empeoro() {
        let carpeta = tempfile::tempdir().unwrap();
        let mut base = crate::Base::abrir(&carpeta.path().join("historial.db")).unwrap();
        let revision = |estado| {
            [argos_nucleo::control::Revision {
                id: "firewall",
                nombre: "Firewall",
                estado,
                explicacion: "Está apagado.".to_owned(),
                detalle: Vec::new(),
                hora_unix_ms: None,
            }]
        };
        base.guardar(&revision(Estado::Bien)).unwrap();
        base.guardar(&revision(no_se())).unwrap();

        let ahora = [ojo("Firewall", Estado::Mal)];
        let resultado = aviso(&base.ultimo_conocido().unwrap(), &ahora);
        assert_eq!(
            resultado.map(|a| a.titulo).as_deref(),
            Some("Firewall: empeoró")
        );

        // Una vez guardado lo nuevo, no se vuelve a avisar lo mismo.
        base.guardar(&revision(Estado::Mal)).unwrap();
        assert_eq!(aviso(&base.ultimo_conocido().unwrap(), &ahora), None);
    }

    #[test]
    fn un_programa_de_inicio_nuevo_solo_no_interrumpe() {
        let nuevo = Cambio::ProgramaNuevo {
            nombre: "uno (registro, este usuario)".to_owned(),
            datos: "Sin firma".to_owned(),
        };
        assert_eq!(armar(&[nuevo]), None);
    }

    #[test]
    fn una_sola_cosa_se_explica() {
        let resultado = aviso(
            &[ojo("Firewall", Estado::Bien), ojo("TPM", Estado::Atencion)],
            &[ojo("Firewall", Estado::Mal), ojo("TPM", Estado::Bien)],
        );
        assert_eq!(
            resultado,
            Some(Aviso {
                titulo: "Firewall: empeoró".to_owned(),
                cuerpo: "Así está Firewall.".to_owned(),
            })
        );
    }

    #[test]
    fn varias_se_nombran_con_lo_peor_primero() {
        let nombres = ["TPM", "Cifrado", "Firewall"];
        let antes = nombres.map(|n| ojo(n, Estado::Bien));
        let ahora = [
            ojo("TPM", Estado::Atencion),
            ojo("Cifrado", Estado::Atencion),
            ojo("Firewall", Estado::Mal),
        ];
        assert_eq!(
            aviso(&antes, &ahora),
            Some(Aviso {
                titulo: "3 protecciones empeoraron".to_owned(),
                cuerpo: "Firewall, TPM y Cifrado. Abrí Argos para ver qué hacer.".to_owned(),
            })
        );
    }
}
