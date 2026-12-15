//! Núcleo de Argos: reglas y tipos que no dependen de Windows ni de la ventana.

use serde::Serialize;

pub mod novedades;

/// Quién es esta app. La ventana lo pide al motor para no escribir la versión en dos lados.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Identidad {
    pub nombre: &'static str,
    pub version: &'static str,
    pub estudio: &'static str,
}

pub const fn identidad() -> Identidad {
    Identidad {
        nombre: "Argos",
        version: env!("CARGO_PKG_VERSION"),
        estudio: "Tiniebla Studio",
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_identidad_dice_quien_es() {
        let yo = identidad();
        assert_eq!(yo.nombre, "Argos");
        assert_eq!(yo.estudio, "Tiniebla Studio");
    }

    #[test]
    fn la_version_tiene_tres_numeros() {
        let partes: Vec<_> = identidad()
            .version
            .split('.')
            .map(str::parse::<u32>)
            .collect();
        assert_eq!(partes.len(), 3);
        assert!(partes.iter().all(Result::is_ok));
    }
}
