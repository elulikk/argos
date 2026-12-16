//! El contrato común de un control. Cada «ojo» implementa lo mismo, así sumar uno no toca a los demás.
//!
//! Un control solo dice cómo está lo suyo ([`Resultado`]). El id, el nombre y la hora los pone
//! [`revisar`], igual para todos, y arman la [`Revision`] que se guarda y se muestra.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::Estado;

/// Un dato técnico, para quien lo quiera ver: «Salud general» → «Buena».
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Dato {
    pub nombre: String,
    pub valor: String,
}

impl Dato {
    pub fn new(nombre: impl Into<String>, valor: impl Into<String>) -> Self {
        Self {
            nombre: nombre.into(),
            valor: valor.into(),
        }
    }
}

/// Lo que contesta un control cuando se lo revisa.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Resultado {
    pub estado: Estado,
    /// La explicación simple: «Microsoft Defender está activo y al día.»
    pub explicacion: String,
    /// Lo técnico, a un clic. Puede estar vacío.
    pub detalle: Vec<Dato>,
}

/// Una revisión completa de un control, lista para mostrar o guardar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Revision {
    /// Fijo y en minúsculas: «antivirus». No cambia entre versiones.
    pub id: &'static str,
    /// Para mostrar: «Antivirus».
    pub nombre: &'static str,
    pub estado: Estado,
    pub explicacion: String,
    pub detalle: Vec<Dato>,
    /// Cuándo se revisó, en milisegundos desde 1970 (UTC). `None` si el reloj de la PC marca una
    /// fecha anterior: se dice que no se sabe en vez de inventar una hora.
    pub hora_unix_ms: Option<u64>,
}

/// Lo que implementa cada ojo.
pub trait Control: Send + Sync {
    /// Identificador fijo y en minúsculas, sin espacios: «antivirus».
    fn id(&self) -> &'static str;
    /// Nombre para mostrar: «Antivirus».
    fn nombre(&self) -> &'static str;
    /// Mira cómo está. Si no pudo leer, el estado es `Desconocido` con su motivo: nunca `Bien`.
    fn revisar(&self) -> Resultado;
}

/// Revisa un control y le pone su id, su nombre y la hora (`ahora`, que llega de afuera para poder probarlo).
pub fn revisar(control: &dyn Control, ahora: SystemTime) -> Revision {
    let Resultado {
        estado,
        explicacion,
        detalle,
    } = control.revisar();
    Revision {
        id: control.id(),
        nombre: control.nombre(),
        estado,
        explicacion,
        detalle,
        hora_unix_ms: hora_unix_ms(ahora),
    }
}

fn hora_unix_ms(hora: SystemTime) -> Option<u64> {
    let desde_1970 = hora.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(desde_1970.as_millis()).ok()
}

#[cfg(test)]
mod pruebas {
    use std::time::Duration;

    use super::*;

    struct DePrueba(Resultado);

    impl Control for DePrueba {
        fn id(&self) -> &'static str {
            "prueba"
        }
        fn nombre(&self) -> &'static str {
            "Control de prueba"
        }
        fn revisar(&self) -> Resultado {
            self.0.clone()
        }
    }

    fn resultado(estado: Estado) -> Resultado {
        Resultado {
            estado,
            explicacion: "Explicación de prueba.".to_owned(),
            detalle: vec![Dato::new("Dato", "valor")],
        }
    }

    #[test]
    fn la_revision_lleva_id_nombre_resultado_y_hora() {
        let control = DePrueba(resultado(Estado::Atencion));
        let ahora = UNIX_EPOCH + Duration::from_millis(1_765_000_000_123);
        let r = revisar(&control, ahora);
        assert_eq!(r.id, "prueba");
        assert_eq!(r.nombre, "Control de prueba");
        assert_eq!(r.estado, Estado::Atencion);
        assert_eq!(r.explicacion, "Explicación de prueba.");
        assert_eq!(r.detalle, vec![Dato::new("Dato", "valor")]);
        assert_eq!(r.hora_unix_ms, Some(1_765_000_000_123));
    }

    #[test]
    fn el_desconocido_conserva_su_motivo() {
        let control = DePrueba(resultado(Estado::Desconocido {
            motivo: "no respondió".to_owned(),
        }));
        let r = revisar(&control, UNIX_EPOCH);
        assert_eq!(
            r.estado,
            Estado::Desconocido {
                motivo: "no respondió".to_owned()
            }
        );
    }

    #[test]
    fn un_reloj_antes_de_1970_no_inventa_hora() {
        let control = DePrueba(resultado(Estado::Bien));
        let antes = UNIX_EPOCH - Duration::from_secs(1);
        assert_eq!(revisar(&control, antes).hora_unix_ms, None);
    }

    #[test]
    fn se_puede_usar_como_objeto() {
        let ojos: Vec<Box<dyn Control>> = vec![Box::new(DePrueba(resultado(Estado::Mal)))];
        let revisiones: Vec<Revision> = ojos
            .iter()
            .map(|c| revisar(c.as_ref(), UNIX_EPOCH))
            .collect();
        assert_eq!(revisiones.len(), 1);
        assert_eq!(revisiones[0].estado, Estado::Mal);
    }
}
