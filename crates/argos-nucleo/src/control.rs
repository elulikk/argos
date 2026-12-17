//! El contrato común de un control. Cada «ojo» implementa lo mismo, así sumar uno no toca a los demás.
//!
//! Un control solo dice cómo está lo suyo ([`Resultado`]). El id, el nombre y la hora los pone
//! [`revisar`], igual para todos, y arman la [`Revision`] que se guarda y se muestra.

use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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
    armar((control.id(), control.nombre()), control.revisar(), ahora)
}

/// Revisa todos los controles a la vez, cada uno en su hilo, y devuelve las revisiones en el mismo orden.
///
/// Si un control se rompe o no contesta antes de `limite`, su revisión queda `Desconocido` con el motivo y
/// los demás siguen. Un control que tarda de más no se puede cortar: su hilo termina solo, y lo que conteste
/// tarde se descarta.
pub fn revisar_todos(
    controles: Vec<Box<dyn Control>>,
    ahora: SystemTime,
    limite: Duration,
) -> Vec<Revision> {
    let fin = Instant::now() + limite;
    let (enviar, recibir) = mpsc::channel::<(usize, Option<Resultado>)>();
    let mut revisiones: Vec<Option<Revision>> = Vec::with_capacity(controles.len());
    let mut nombres = Vec::with_capacity(controles.len());

    for (orden, control) in controles.into_iter().enumerate() {
        revisiones.push(None);
        nombres.push((control.id(), control.nombre()));
        let enviar = enviar.clone();
        let lanzado = thread::Builder::new()
            .name(format!("argos-{}", control.id()))
            .spawn(move || {
                // Si el control entra en pánico, se avisa con `None` en vez de esperar hasta el límite.
                let resultado = panic::catch_unwind(AssertUnwindSafe(|| control.revisar())).ok();
                // Si nadie espera más (se pasó el límite), la respuesta tardía se descarta.
                let _ = enviar.send((orden, resultado));
            });
        if let Err(error) = lanzado {
            revisiones[orden] = Some(desconocido(
                nombres[orden],
                format!("No se pudo empezar la revisión: {error}"),
                ahora,
            ));
        }
    }
    drop(enviar);

    while revisiones.iter().any(Option::is_none) {
        let resto = fin.saturating_duration_since(Instant::now());
        let Ok((orden, resultado)) = recibir.recv_timeout(resto) else {
            break; // Se pasó el límite, o ya no queda ningún hilo que pueda contestar.
        };
        let revision = match resultado {
            Some(r) => armar(nombres[orden], r, ahora),
            None => desconocido(
                nombres[orden],
                "La revisión falló de forma inesperada.".to_owned(),
                ahora,
            ),
        };
        revisiones[orden] = Some(revision);
    }

    revisiones
        .into_iter()
        .enumerate()
        .map(|(orden, revision)| {
            revision.unwrap_or_else(|| {
                desconocido(
                    nombres[orden],
                    format!(
                        "Windows no contestó a tiempo (más de {} s).",
                        limite.as_secs_f32()
                    ),
                    ahora,
                )
            })
        })
        .collect()
}

fn armar(
    (id, nombre): (&'static str, &'static str),
    resultado: Resultado,
    ahora: SystemTime,
) -> Revision {
    let Resultado {
        estado,
        explicacion,
        detalle,
    } = resultado;
    Revision {
        id,
        nombre,
        estado,
        explicacion,
        detalle,
        hora_unix_ms: hora_unix_ms(ahora),
    }
}

fn desconocido(ojo: (&'static str, &'static str), motivo: String, ahora: SystemTime) -> Revision {
    let resultado = Resultado {
        estado: Estado::Desconocido {
            motivo: motivo.clone(),
        },
        explicacion: format!("No se pudo saber cómo está. {motivo}"),
        detalle: Vec::new(),
    };
    armar(ojo, resultado, ahora)
}

fn hora_unix_ms(hora: SystemTime) -> Option<u64> {
    let desde_1970 = hora.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(desde_1970.as_millis()).ok()
}

#[cfg(test)]
mod pruebas {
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

    struct Lento(Duration);

    impl Control for Lento {
        fn id(&self) -> &'static str {
            "lento"
        }
        fn nombre(&self) -> &'static str {
            "Control lento"
        }
        fn revisar(&self) -> Resultado {
            thread::sleep(self.0);
            resultado(Estado::Bien)
        }
    }

    struct Roto;

    impl Control for Roto {
        fn id(&self) -> &'static str {
            "roto"
        }
        fn nombre(&self) -> &'static str {
            "Control roto"
        }
        fn revisar(&self) -> Resultado {
            panic!("falla simulada")
        }
    }

    fn es_desconocido(r: &Revision) -> bool {
        matches!(r.estado, Estado::Desconocido { .. })
    }

    #[test]
    fn todos_juntos_respetan_el_orden() {
        let ojos: Vec<Box<dyn Control>> = vec![
            Box::new(DePrueba(resultado(Estado::Mal))),
            Box::new(Lento(Duration::from_millis(50))),
            Box::new(DePrueba(resultado(Estado::Atencion))),
        ];
        let r = revisar_todos(ojos, UNIX_EPOCH, Duration::from_secs(5));
        let estados: Vec<_> = r.iter().map(|x| x.estado.clone()).collect();
        assert_eq!(estados, vec![Estado::Mal, Estado::Bien, Estado::Atencion]);
        assert_eq!(r[1].id, "lento");
    }

    #[test]
    fn corren_a_la_vez_y_no_uno_tras_otro() {
        let ojos: Vec<Box<dyn Control>> = (0..4)
            .map(|_| Box::new(Lento(Duration::from_millis(300))) as Box<dyn Control>)
            .collect();
        let inicio = Instant::now();
        let r = revisar_todos(ojos, UNIX_EPOCH, Duration::from_secs(5));
        assert!(r.iter().all(|x| x.estado == Estado::Bien));
        // Uno tras otro serían 1,2 s.
        assert!(inicio.elapsed() < Duration::from_millis(1_000));
    }

    #[test]
    fn el_que_tarda_queda_desconocido_y_los_demas_siguen() {
        let ojos: Vec<Box<dyn Control>> = vec![
            Box::new(Lento(Duration::from_secs(3))),
            Box::new(DePrueba(resultado(Estado::Bien))),
        ];
        let inicio = Instant::now();
        let r = revisar_todos(ojos, UNIX_EPOCH, Duration::from_millis(200));
        assert!(inicio.elapsed() < Duration::from_secs(2));
        assert!(es_desconocido(&r[0]));
        assert_eq!(r[0].id, "lento");
        assert_eq!(r[0].nombre, "Control lento");
        assert!(r[0].explicacion.contains("no contestó a tiempo"));
        assert_eq!(r[1].estado, Estado::Bien);
    }

    #[test]
    fn el_que_se_rompe_queda_desconocido_y_los_demas_siguen() {
        let ojos: Vec<Box<dyn Control>> = vec![
            Box::new(DePrueba(resultado(Estado::Atencion))),
            Box::new(Roto),
        ];
        let inicio = Instant::now();
        let r = revisar_todos(ojos, UNIX_EPOCH, Duration::from_secs(5));
        // No espera hasta el límite para darlo por roto.
        assert!(inicio.elapsed() < Duration::from_secs(2));
        assert_eq!(r[0].estado, Estado::Atencion);
        assert!(es_desconocido(&r[1]));
        assert_eq!(r[1].id, "roto");
        assert_ne!(r[1].estado, Estado::Bien);
    }

    #[test]
    fn sin_controles_no_hay_revisiones() {
        assert!(revisar_todos(Vec::new(), UNIX_EPOCH, Duration::from_secs(1)).is_empty());
    }
}
