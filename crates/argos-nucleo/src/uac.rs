//! Control de cuentas (UAC): si está prendido, si pregunta antes de dar permisos de administrador y si el
//! usuario con el que se usa la PC todos los días es administrador.
//!
//! La lectura real vive en `argos-windows`. Acá solo se interpreta, así se prueba sin Windows.

use serde::Serialize;

use crate::control::{Control, Dato, Resultado};
use crate::Estado;

/// Qué clase de cuenta es la del usuario que abrió Argos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Cuenta {
    /// Usuario estándar: para instalar o cambiar el sistema tiene que poner la clave de un administrador.
    Estandar,
    /// Administrador. `elevado` dice si este proceso ya corre con todos los permisos (no debería: la ventana
    /// nunca se abre como administrador).
    Administrador { elevado: bool },
}

/// Lo que se le preguntó a Windows. Cada parte puede fallar sola.
///
/// Los tres valores son los de la directiva del sistema, tal cual están guardados. `Ok(None)` quiere decir que
/// el valor no existe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Lectura {
    /// `EnableLUA`: 0 es UAC apagado.
    pub activado: Result<Option<u32>, String>,
    /// `ConsentPromptBehaviorAdmin`: qué pasa cuando un programa pide permisos de administrador. 0 es «darlos
    /// sin preguntar»; de 1 a 5, distintas formas de preguntar.
    pub aviso_administrador: Result<Option<u32>, String>,
    /// `PromptOnSecureDesktop`: 1 es mostrar el aviso con la pantalla oscurecida, donde otros programas no llegan.
    pub escritorio_seguro: Result<Option<u32>, String>,
    /// La cuenta del usuario.
    pub cuenta: Result<Cuenta, String>,
}

/// El control «Control de cuentas». Recibe con qué leer, así se prueba con respuestas simuladas;
/// la lectura real la da `argos-windows`.
pub struct ControlDeCuentas<L> {
    leer: L,
}

impl<L> ControlDeCuentas<L>
where
    L: Fn() -> Result<Lectura, String> + Send + Sync,
{
    pub const fn new(leer: L) -> Self {
        Self { leer }
    }
}

impl<L> Control for ControlDeCuentas<L>
where
    L: Fn() -> Result<Lectura, String> + Send + Sync,
{
    fn id(&self) -> &'static str {
        "uac"
    }

    fn nombre(&self) -> &'static str {
        "Control de cuentas"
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

const NO_SE_SABE: &str = "No se pudo saber si el Control de cuentas te protege.";

/// Un valor que tiene que estar. Si falta o no se pudo leer, devuelve el motivo.
fn requerido(valor: &Result<Option<u32>, String>, nombre: &str) -> Result<u32, String> {
    match valor {
        Ok(Some(v)) => Ok(*v),
        Ok(None) => Err(format!("Windows no tiene guardado el valor {nombre}.")),
        Err(motivo) => Err(motivo.clone()),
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

    let activado = requerido(&lectura.activado, "EnableLUA");
    let aviso = requerido(&lectura.aviso_administrador, "ConsentPromptBehaviorAdmin");
    let seguro = requerido(&lectura.escritorio_seguro, "PromptOnSecureDesktop");
    let administrador = match &lectura.cuenta {
        Ok(Cuenta::Administrador { .. }) => Some(true),
        Ok(Cuenta::Estandar) => Some(false),
        Err(_) => None,
    };
    let y_admin = if administrador == Some(true) {
        " Además, tu usuario es administrador."
    } else {
        ""
    };

    // Lo grave primero.
    if activado == Ok(0) {
        return (
            Estado::Mal,
            format!("El Control de cuentas está apagado: cualquier programa puede cambiar el sistema sin que te enteres. Prendelo desde «Cambiar configuración de Control de cuentas de usuario» y reiniciá.{y_admin}"),
        );
    }
    if aviso == Ok(0) {
        return (
            Estado::Mal,
            format!("El Control de cuentas no pregunta: un programa que pide permisos de administrador los recibe sin aviso. Subí el nivel en «Cambiar configuración de Control de cuentas de usuario».{y_admin}"),
        );
    }

    let mut atencion = Vec::new();
    if seguro == Ok(0) {
        atencion.push("El aviso del Control de cuentas aparece sin oscurecer la pantalla, y otro programa podría taparlo o contestarlo por vos. Conviene subir el nivel un paso en «Cambiar configuración de Control de cuentas de usuario».");
    }
    if administrador == Some(true) {
        atencion.push("Tu usuario de todos los días es administrador. Es lo más común, pero si un programa malo se cuela, le alcanza con que digas «Sí» una vez. Lo más seguro es usar una cuenta estándar y guardar la de administrador para instalar.");
    }
    if !atencion.is_empty() {
        return (Estado::Atencion, atencion.join(" "));
    }

    // Lo que no se pudo leer pesa menos que un problema conocido, pero nunca da «Bien».
    let aviso = aviso.and_then(|v| {
        if v > 5 {
            Err(format!(
                "ConsentPromptBehaviorAdmin tiene un valor que Argos no conoce ({v})."
            ))
        } else {
            Ok(v)
        }
    });
    let falta = [
        activado.err(),
        aviso.err(),
        seguro.err(),
        lectura.cuenta.clone().err(),
    ]
    .into_iter()
    .flatten()
    .next();
    if let Some(motivo) = falta {
        return (Estado::Desconocido { motivo }, NO_SE_SABE.to_owned());
    }
    (
        Estado::Bien,
        "El Control de cuentas está prendido y pregunta antes de dar permisos de administrador, y tu usuario de todos los días es estándar.".to_owned(),
    )
}

fn valor_para_detalle(
    valor: &Result<Option<u32>, String>,
    significado: fn(u32) -> &'static str,
) -> String {
    match valor {
        Ok(Some(v)) => format!("{v} ({})", significado(*v)),
        Ok(None) => "no existe".to_owned(),
        Err(motivo) => format!("no se pudo leer ({motivo})"),
    }
}

const fn significado_activado(v: u32) -> &'static str {
    if v == 0 {
        "apagado"
    } else {
        "prendido"
    }
}

const fn significado_aviso(v: u32) -> &'static str {
    match v {
        0 => "da permisos sin preguntar",
        1 => "pide clave en pantalla segura",
        2 => "pregunta siempre, en pantalla segura",
        3 => "pide clave",
        4 => "pregunta siempre",
        5 => "pregunta por programas que no son de Windows",
        _ => "valor desconocido",
    }
}

const fn significado_seguro(v: u32) -> &'static str {
    if v == 0 {
        "sin oscurecer la pantalla"
    } else {
        "con la pantalla oscurecida"
    }
}

fn detalle(lectura: Option<&Lectura>) -> Vec<Dato> {
    let mut datos = vec![Dato::new(
        "Fuente",
        r"Registro HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System y token del proceso",
    )];
    let Some(lectura) = lectura else {
        return datos;
    };
    datos.push(Dato::new(
        "EnableLUA",
        valor_para_detalle(&lectura.activado, significado_activado),
    ));
    datos.push(Dato::new(
        "ConsentPromptBehaviorAdmin",
        valor_para_detalle(&lectura.aviso_administrador, significado_aviso),
    ));
    datos.push(Dato::new(
        "PromptOnSecureDesktop",
        valor_para_detalle(&lectura.escritorio_seguro, significado_seguro),
    ));
    let cuenta = match &lectura.cuenta {
        Ok(Cuenta::Estandar) => "estándar".to_owned(),
        Ok(Cuenta::Administrador { elevado: false }) => {
            "administrador (Argos corre sin elevar)".to_owned()
        }
        Ok(Cuenta::Administrador { elevado: true }) => {
            "administrador (Argos corre elevado)".to_owned()
        }
        Err(motivo) => format!("no se pudo leer ({motivo})"),
    };
    datos.push(Dato::new("Cuenta del usuario", cuenta));
    datos
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Como viene Windows 11 de fábrica, con un usuario estándar.
    fn de_fabrica() -> Lectura {
        Lectura {
            activado: Ok(Some(1)),
            aviso_administrador: Ok(Some(5)),
            escritorio_seguro: Ok(Some(1)),
            cuenta: Ok(Cuenta::Estandar),
        }
    }

    fn es_desconocido(r: &Resultado) -> bool {
        matches!(r.estado, Estado::Desconocido { .. })
    }

    #[test]
    fn de_fabrica_con_usuario_estandar_es_bien() {
        assert_eq!(evaluar(Ok(&de_fabrica())).estado, Estado::Bien);
    }

    #[test]
    fn todos_los_niveles_que_preguntan_son_bien() {
        for v in 1..=5 {
            let mut l = de_fabrica();
            l.aviso_administrador = Ok(Some(v));
            assert_eq!(evaluar(Ok(&l)).estado, Estado::Bien, "nivel {v}");
        }
    }

    #[test]
    fn usuario_administrador_es_atencion() {
        let mut l = de_fabrica();
        l.cuenta = Ok(Cuenta::Administrador { elevado: false });
        let r = evaluar(Ok(&l));
        assert_eq!(r.estado, Estado::Atencion);
        assert!(r.explicacion.contains("administrador"), "{}", r.explicacion);
    }

    #[test]
    fn uac_apagado_es_mal() {
        let mut l = de_fabrica();
        l.activado = Ok(Some(0));
        l.cuenta = Ok(Cuenta::Administrador { elevado: false });
        let r = evaluar(Ok(&l));
        assert_eq!(r.estado, Estado::Mal);
        assert!(r.explicacion.contains("apagado"), "{}", r.explicacion);
        assert!(
            r.explicacion.contains("tu usuario es administrador"),
            "{}",
            r.explicacion
        );
    }

    #[test]
    fn dar_permisos_sin_preguntar_es_mal() {
        let mut l = de_fabrica();
        l.aviso_administrador = Ok(Some(0));
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Mal);
    }

    #[test]
    fn sin_pantalla_segura_es_atencion_y_suma_la_cuenta() {
        let mut l = de_fabrica();
        l.escritorio_seguro = Ok(Some(0));
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Atencion);
        l.cuenta = Ok(Cuenta::Administrador { elevado: false });
        let r = evaluar(Ok(&l));
        assert!(r.explicacion.contains("oscurecer"), "{}", r.explicacion);
        assert!(r.explicacion.contains("administrador"), "{}", r.explicacion);
    }

    #[test]
    fn un_valor_que_falta_no_se_da_por_bien() {
        let mut l = de_fabrica();
        l.escritorio_seguro = Ok(None);
        let r = evaluar(Ok(&l));
        let Estado::Desconocido { motivo } = r.estado else {
            panic!("tenía que ser Desconocido");
        };
        assert!(motivo.contains("PromptOnSecureDesktop"), "{motivo}");
    }

    #[test]
    fn si_no_se_pudo_leer_la_cuenta_no_se_da_por_bien() {
        let mut l = de_fabrica();
        l.cuenta = Err("acceso denegado".to_owned());
        assert!(es_desconocido(&evaluar(Ok(&l))));
    }

    #[test]
    fn un_nivel_desconocido_no_se_da_por_bien() {
        let mut l = de_fabrica();
        l.aviso_administrador = Ok(Some(9));
        assert!(es_desconocido(&evaluar(Ok(&l))));
    }

    #[test]
    fn un_problema_conocido_pesa_mas_que_uno_sin_leer() {
        let mut l = de_fabrica();
        l.activado = Err("sin respuesta".to_owned());
        l.cuenta = Ok(Cuenta::Administrador { elevado: false });
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Atencion);

        let mut l = de_fabrica();
        l.aviso_administrador = Ok(Some(0));
        l.cuenta = Err("sin respuesta".to_owned());
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Mal);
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
    fn el_detalle_muestra_los_valores_y_la_cuenta() {
        let mut l = de_fabrica();
        l.escritorio_seguro = Ok(None);
        l.cuenta = Ok(Cuenta::Administrador { elevado: false });
        let detalle = evaluar(Ok(&l)).detalle;
        assert!(detalle.contains(&Dato::new("EnableLUA", "1 (prendido)")));
        assert!(detalle.contains(&Dato::new(
            "ConsentPromptBehaviorAdmin",
            "5 (pregunta por programas que no son de Windows)"
        )));
        assert!(detalle.contains(&Dato::new("PromptOnSecureDesktop", "no existe")));
        assert!(detalle.contains(&Dato::new(
            "Cuenta del usuario",
            "administrador (Argos corre sin elevar)"
        )));
    }

    #[test]
    fn como_control_usa_su_lector_y_su_id() {
        let control = ControlDeCuentas::new(|| Err("lectura simulada que falla".to_owned()));
        let revision = crate::control::revisar(&control, std::time::UNIX_EPOCH);
        assert_eq!(revision.id, "uac");
        assert_eq!(revision.nombre, "Control de cuentas");
        assert!(matches!(revision.estado, Estado::Desconocido { .. }));
    }
}
