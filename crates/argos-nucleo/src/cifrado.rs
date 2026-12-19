//! Cifrado del disco: si el disco donde está Windows está cifrado con BitLocker (o con el «cifrado del
//! dispositivo», que es BitLocker con menos opciones). Sin cifrado, quien se lleve la PC o saque el disco puede
//! leer todos los archivos sin saber la clave de Windows.
//!
//! La lectura real vive en `argos-windows`. Acá solo se interpreta, así se prueba sin Windows.

use serde::Serialize;

use crate::control::{Control, Dato, Resultado};
use crate::Estado;

/// Lo que se le preguntó a Windows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Lectura {
    /// La unidad donde está Windows, como `C:\`.
    pub unidad: String,
    /// `System.Volume.BitLockerProtection` de esa unidad. `Ok(None)` quiere decir que Windows no dio el valor.
    pub proteccion: Result<Option<i32>, String>,
}

/// El control «Cifrado del disco». Recibe con qué leer, así se prueba con respuestas simuladas; la lectura real
/// la da `argos-windows`.
pub struct Cifrado<L> {
    leer: L,
}

impl<L> Cifrado<L>
where
    L: Fn() -> Result<Lectura, String> + Send + Sync,
{
    pub const fn new(leer: L) -> Self {
        Self { leer }
    }
}

impl<L> Control for Cifrado<L>
where
    L: Fn() -> Result<Lectura, String> + Send + Sync,
{
    fn id(&self) -> &'static str {
        "cifrado"
    }

    fn nombre(&self) -> &'static str {
        "Cifrado del disco"
    }

    fn revisar(&self) -> Resultado {
        let lectura = (self.leer)();
        evaluar(lectura.as_ref().map_err(String::as_str))
    }
}

/// Los estados que Windows define para `System.Volume.BitLockerProtection`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Proteccion {
    Prendido,
    Apagado,
    Cifrando,
    Descifrando,
    Suspendido,
    Bloqueado,
    NoCifrable,
    EsperandoActivacion,
}

const fn proteccion(valor: i32) -> Option<Proteccion> {
    Some(match valor {
        1 => Proteccion::Prendido,
        2 => Proteccion::Apagado,
        3 => Proteccion::Cifrando,
        4 => Proteccion::Descifrando,
        5 => Proteccion::Suspendido,
        6 => Proteccion::Bloqueado,
        7 => Proteccion::NoCifrable,
        8 => Proteccion::EsperandoActivacion,
        _ => return None,
    })
}

const fn significado(valor: i32) -> &'static str {
    match proteccion(valor) {
        Some(Proteccion::Prendido) => "BitLocker prendido",
        Some(Proteccion::Apagado) => "BitLocker apagado",
        Some(Proteccion::Cifrando) => "cifrando",
        Some(Proteccion::Descifrando) => "descifrando",
        Some(Proteccion::Suspendido) => "protección suspendida",
        Some(Proteccion::Bloqueado) => "bloqueado",
        Some(Proteccion::NoCifrable) => "no se puede cifrar",
        Some(Proteccion::EsperandoActivacion) => "esperando activación",
        None => "valor desconocido",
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

const NO_SE_SABE: &str = "No se pudo saber si el disco de Windows está cifrado.";

fn interpretar(lectura: Result<&Lectura, &str>) -> (Estado, String) {
    let lectura = match lectura {
        Ok(lectura) => lectura,
        Err(motivo) => return desconocido(motivo.to_owned()),
    };
    let unidad = lectura.unidad.trim_end_matches('\\');
    let valor = match &lectura.proteccion {
        Ok(Some(valor)) => *valor,
        Ok(None) => {
            return desconocido(format!(
                "Windows no dio el estado de BitLocker de {unidad} (el valor vino vacío)."
            ))
        }
        Err(motivo) => return desconocido(motivo.clone()),
    };
    let Some(estado) = proteccion(valor) else {
        return desconocido(format!(
            "El estado de BitLocker de {unidad} tiene un valor que Argos no conoce ({valor})."
        ));
    };

    let atencion = |texto: String| (Estado::Atencion, texto);
    match estado {
        Proteccion::Prendido | Proteccion::Bloqueado => (
            Estado::Bien,
            format!("El disco de Windows ({unidad}) está cifrado con BitLocker: si alguien se lleva la PC o saca el disco, no puede leer tus archivos sin tu clave."),
        ),
        Proteccion::Apagado => atencion(format!(
            "El disco de Windows ({unidad}) no está cifrado: si alguien se lleva la PC o saca el disco, puede leer tus archivos sin saber tu clave. Importa sobre todo en una notebook. Se prende en Configuración › Privacidad y seguridad › Cifrado del dispositivo (o «BitLocker», según tu Windows); antes, guardá la clave de recuperación donde no se pierda."
        )),
        Proteccion::Cifrando => atencion(format!(
            "Windows está cifrando el disco ({unidad}). Podés seguir usando la PC; cuando termine, este ojo se pone en verde."
        )),
        Proteccion::Descifrando => atencion(format!(
            "Windows está sacando el cifrado del disco ({unidad}): cuando termine, quien se lleve la PC o saque el disco va a poder leer tus archivos. Si no lo pediste vos, revisá BitLocker en Configuración."
        )),
        Proteccion::Suspendido => atencion(format!(
            "El disco ({unidad}) está cifrado, pero la protección de BitLocker está suspendida: mientras tanto la clave queda a la vista en el disco. Suele pasar durante una actualización y vuelve sola al reiniciar; si sigue así, se reanuda en Configuración › BitLocker."
        )),
        Proteccion::EsperandoActivacion => atencion(format!(
            "El disco ({unidad}) ya está cifrado, pero el cifrado todavía no se activó: la clave está guardada sin proteger y cualquiera podría usarla. Se activa iniciando sesión con una cuenta Microsoft o prendiendo BitLocker en Configuración; así también queda guardada la clave de recuperación."
        )),
        Proteccion::NoCifrable => atencion(format!(
            "Windows dice que el disco ({unidad}) no se puede cifrar con BitLocker. Sin cifrado, quien se lleve la PC o saque el disco puede leer tus archivos."
        )),
    }
}

fn desconocido(motivo: String) -> (Estado, String) {
    (Estado::Desconocido { motivo }, NO_SE_SABE.to_owned())
}

fn detalle(lectura: Option<&Lectura>) -> Vec<Dato> {
    let mut datos = vec![Dato::new(
        "Fuente",
        "Propiedad del Shell System.Volume.BitLockerProtection (no pide administrador)",
    )];
    let Some(lectura) = lectura else {
        return datos;
    };
    datos.push(Dato::new("Unidad", lectura.unidad.clone()));
    let valor = match &lectura.proteccion {
        Ok(Some(v)) => format!("{v} ({})", significado(*v)),
        Ok(None) => "vacío".to_owned(),
        Err(motivo) => format!("no se pudo leer ({motivo})"),
    };
    datos.push(Dato::new("System.Volume.BitLockerProtection", valor));
    datos.push(Dato::new(
        "Nota",
        "Solo se mira el disco donde está Windows. Los otros discos y los pendrives todavía no.",
    ));
    datos
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn con(valor: Result<Option<i32>, String>) -> Lectura {
        Lectura {
            unidad: r"C:\".to_owned(),
            proteccion: valor,
        }
    }

    fn motivo(r: &Resultado) -> String {
        match &r.estado {
            Estado::Desconocido { motivo } => motivo.clone(),
            otro => panic!("tenía que ser Desconocido y fue {otro:?}"),
        }
    }

    #[test]
    fn bitlocker_prendido_es_bien() {
        let r = evaluar(Ok(&con(Ok(Some(1)))));
        assert_eq!(r.estado, Estado::Bien);
        assert!(r.explicacion.contains("C:"), "{}", r.explicacion);
    }

    #[test]
    fn bloqueado_tambien_es_bien() {
        assert_eq!(evaluar(Ok(&con(Ok(Some(6))))).estado, Estado::Bien);
    }

    #[test]
    fn apagado_es_atencion_con_donde_prenderlo() {
        let r = evaluar(Ok(&con(Ok(Some(2)))));
        assert_eq!(r.estado, Estado::Atencion);
        assert!(
            r.explicacion.contains("Cifrado del dispositivo"),
            "{}",
            r.explicacion
        );
        assert!(r.explicacion.contains("clave de recuperación"));
    }

    #[test]
    fn los_estados_a_medias_son_atencion() {
        for valor in [3, 4, 5, 7, 8] {
            let r = evaluar(Ok(&con(Ok(Some(valor)))));
            assert_eq!(r.estado, Estado::Atencion, "valor {valor}");
            assert!(!r.explicacion.is_empty());
        }
    }

    #[test]
    fn valor_desconocido_no_es_bien() {
        for valor in [0, 9, -1] {
            let r = evaluar(Ok(&con(Ok(Some(valor)))));
            assert!(motivo(&r).contains(&valor.to_string()), "valor {valor}");
        }
    }

    #[test]
    fn valor_vacio_es_desconocido() {
        let r = evaluar(Ok(&con(Ok(None))));
        assert!(motivo(&r).contains("vacío"));
    }

    #[test]
    fn error_de_lectura_es_desconocido_con_su_motivo() {
        let r = evaluar(Ok(&con(Err("se cortó".to_owned()))));
        assert_eq!(motivo(&r), "se cortó");
        let r = evaluar(Err("sin Windows"));
        assert_eq!(motivo(&r), "sin Windows");
        assert_eq!(r.detalle.len(), 1);
    }

    #[test]
    fn el_detalle_muestra_el_valor_y_su_significado() {
        let r = evaluar(Ok(&con(Ok(Some(2)))));
        assert!(r.detalle.contains(&Dato::new(
            "System.Volume.BitLockerProtection",
            "2 (BitLocker apagado)"
        )));
        assert!(r.detalle.contains(&Dato::new("Unidad", r"C:\")));
    }

    #[test]
    fn el_control_usa_lo_que_lee() {
        let control = Cifrado::new(|| Ok(con(Ok(Some(1)))));
        assert_eq!(control.id(), "cifrado");
        assert_eq!(control.revisar().estado, Estado::Bien);
    }
}
