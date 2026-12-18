//! Escritorio remoto y protocolos viejos (SMBv1): si alguien de la red puede intentar entrar a la PC por
//! Escritorio remoto, si para eso tiene que identificarse antes, y si sigue instalado SMBv1, el protocolo
//! para compartir archivos que usó WannaCry.
//!
//! La lectura real vive en `argos-windows`. Acá solo se interpreta, así se prueba sin Windows.

use serde::Serialize;

use crate::control::{Control, Dato, Resultado};
use crate::Estado;

/// Un valor del registro tal cual está guardado. `Ok(None)` quiere decir que no existe.
pub type Valor = Result<Option<u32>, String>;

/// Lo que se le preguntó a Windows. Cada parte puede fallar sola.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Lectura {
    /// `fDenyTSConnections` puesto por una directiva (gana sobre el del sistema). 0 es «se permite entrar».
    pub remoto_directiva: Valor,
    /// `fDenyTSConnections` del sistema. 0 es «se permite entrar».
    pub remoto_sistema: Valor,
    /// `UserAuthentication` puesto por una directiva (gana sobre el del sistema). 1 es «pedir identificarse
    /// antes de mostrar la pantalla» (autenticación a nivel de red).
    pub identificacion_directiva: Valor,
    /// `UserAuthentication` de la conexión RDP-Tcp.
    pub identificacion_sistema: Valor,
    /// `Start` del driver del servidor SMBv1 (`srv`). No existe si la parte está desinstalada; 4 es deshabilitado.
    pub smb1_servidor_driver: Valor,
    /// `SMB1` en los parámetros del servidor de archivos. 0 lo apaga aunque el driver esté.
    pub smb1_servidor_opcion: Valor,
    /// `Start` del driver del cliente SMBv1 (`mrxsmb10`). No existe si está desinstalado; 4 es deshabilitado.
    pub smb1_cliente_driver: Valor,
}

/// El control «Escritorio remoto y SMBv1». Recibe con qué leer, así se prueba con respuestas simuladas;
/// la lectura real la da `argos-windows`.
pub struct AccesoRemoto<L> {
    leer: L,
}

impl<L> AccesoRemoto<L>
where
    L: Fn() -> Result<Lectura, String> + Send + Sync,
{
    pub const fn new(leer: L) -> Self {
        Self { leer }
    }
}

impl<L> Control for AccesoRemoto<L>
where
    L: Fn() -> Result<Lectura, String> + Send + Sync,
{
    fn id(&self) -> &'static str {
        "acceso-remoto"
    }

    fn nombre(&self) -> &'static str {
        "Escritorio remoto y SMBv1"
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

const NO_SE_SABE: &str = "No se pudo saber si la PC acepta conexiones remotas o protocolos viejos.";

/// La directiva gana si existe; si no, vale el del sistema.
fn efectivo(directiva: &Valor, sistema: &Valor) -> Valor {
    match directiva {
        Ok(Some(v)) => Ok(Some(*v)),
        Ok(None) => sistema.clone(),
        Err(motivo) => Err(motivo.clone()),
    }
}

/// Si Escritorio remoto acepta conexiones.
fn remoto_prendido(l: &Lectura) -> Result<bool, String> {
    match efectivo(&l.remoto_directiva, &l.remoto_sistema)? {
        Some(v) => Ok(v == 0),
        None => Err("Windows no tiene guardado el valor fDenyTSConnections.".to_owned()),
    }
}

/// Si Escritorio remoto pide identificarse antes de mostrar la pantalla de inicio.
fn pide_identificarse(l: &Lectura) -> Result<bool, String> {
    match efectivo(&l.identificacion_directiva, &l.identificacion_sistema)? {
        Some(v) => Ok(v != 0),
        None => Err("Windows no tiene guardado el valor UserAuthentication.".to_owned()),
    }
}

/// Un driver está activo si existe y no está deshabilitado (Start = 4).
fn driver_activo(start: &Valor) -> Result<bool, String> {
    match start {
        Ok(None) => Ok(false),
        Ok(Some(v)) => Ok(*v != 4),
        Err(motivo) => Err(motivo.clone()),
    }
}

/// Si el servidor SMBv1 atiende: el driver está y la opción `SMB1` no lo apaga (si falta, vale prendido).
fn smb1_servidor(l: &Lectura) -> Result<bool, String> {
    if !driver_activo(&l.smb1_servidor_driver)? {
        return Ok(false);
    }
    match &l.smb1_servidor_opcion {
        Ok(Some(0)) => Ok(false),
        Ok(_) => Ok(true),
        Err(motivo) => Err(motivo.clone()),
    }
}

fn interpretar(lectura: Result<&Lectura, &str>) -> (Estado, String) {
    let l = match lectura {
        Ok(l) => l,
        Err(motivo) => {
            return (
                Estado::Desconocido {
                    motivo: motivo.to_owned(),
                },
                NO_SE_SABE.to_owned(),
            )
        }
    };

    let remoto = remoto_prendido(l);
    // Solo importa si Escritorio remoto está prendido.
    let identificacion = if remoto == Ok(true) {
        pide_identificarse(l)
    } else {
        Ok(true)
    };
    let servidor = smb1_servidor(l);
    let cliente = driver_activo(&l.smb1_cliente_driver);

    let mut mal = Vec::new();
    let mut atencion = Vec::new();
    if remoto == Ok(true) {
        if identificacion == Ok(false) {
            mal.push("Escritorio remoto está prendido y muestra la pantalla de inicio a cualquiera que se conecte, sin pedirle que se identifique antes. Si no lo usás, apagalo en Configuración › Sistema › Escritorio remoto; si lo usás, activá «Requerir que los dispositivos usen la autenticación a nivel de red».");
        } else {
            atencion.push("Escritorio remoto está prendido: alguien de la red puede intentar entrar con tu usuario y tu clave. Si no lo usás, apagalo en Configuración › Sistema › Escritorio remoto.");
        }
    }
    if servidor == Ok(true) {
        mal.push("SMBv1 está prendido para compartir archivos. Es un protocolo viejo, con fallas que usaron virus como WannaCry para pasar de una PC a otra. Sacalo en «Activar o desactivar las características de Windows», destildando «Compatibilidad con el protocolo para compartir archivos SMB 1.0/CIFS».");
    } else if cliente == Ok(true) {
        atencion.push("Sigue instalado el cliente de SMBv1, un protocolo viejo para abrir carpetas compartidas. Solo hace falta con aparatos muy antiguos. Si no tenés ninguno, sacalo en «Activar o desactivar las características de Windows», destildando «Compatibilidad con el protocolo para compartir archivos SMB 1.0/CIFS».");
    }
    if !mal.is_empty() {
        mal.extend(atencion);
        return (Estado::Mal, mal.join(" "));
    }
    if !atencion.is_empty() {
        return (Estado::Atencion, atencion.join(" "));
    }

    // Lo que no se pudo leer pesa menos que un problema conocido, pero nunca da «Bien».
    let falta = [
        remoto.err(),
        identificacion.err(),
        servidor.err(),
        cliente.err(),
    ]
    .into_iter()
    .flatten()
    .next();
    if let Some(motivo) = falta {
        return (Estado::Desconocido { motivo }, NO_SE_SABE.to_owned());
    }
    (
        Estado::Bien,
        "Escritorio remoto está apagado y SMBv1, el protocolo viejo para compartir archivos, no está instalado."
            .to_owned(),
    )
}

fn valor_para_detalle(valor: &Valor, significado: fn(u32) -> &'static str) -> String {
    match valor {
        Ok(Some(v)) => format!("{v} ({})", significado(*v)),
        Ok(None) => "no existe".to_owned(),
        Err(motivo) => format!("no se pudo leer ({motivo})"),
    }
}

const fn significado_remoto(v: u32) -> &'static str {
    if v == 0 {
        "acepta conexiones"
    } else {
        "no acepta conexiones"
    }
}

const fn significado_identificacion(v: u32) -> &'static str {
    if v == 0 {
        "no pide identificarse antes"
    } else {
        "pide identificarse antes"
    }
}

const fn significado_driver(v: u32) -> &'static str {
    match v {
        0 => "arranca con el sistema",
        1 => "arranca con el núcleo",
        2 => "automático",
        3 => "a pedido",
        4 => "deshabilitado",
        _ => "valor desconocido",
    }
}

const fn significado_opcion_smb1(v: u32) -> &'static str {
    if v == 0 {
        "apagado"
    } else {
        "prendido"
    }
}

fn detalle(lectura: Option<&Lectura>) -> Vec<Dato> {
    let mut datos = vec![Dato::new(
        "Fuente",
        r"Registro HKLM: Control\Terminal Server, Policies\Microsoft\Windows NT\Terminal Services, Services\srv, Services\LanmanServer\Parameters y Services\mrxsmb10",
    )];
    let Some(l) = lectura else {
        return datos;
    };
    datos.push(Dato::new(
        "fDenyTSConnections (directiva)",
        valor_para_detalle(&l.remoto_directiva, significado_remoto),
    ));
    datos.push(Dato::new(
        "fDenyTSConnections",
        valor_para_detalle(&l.remoto_sistema, significado_remoto),
    ));
    datos.push(Dato::new(
        "UserAuthentication (directiva)",
        valor_para_detalle(&l.identificacion_directiva, significado_identificacion),
    ));
    datos.push(Dato::new(
        "UserAuthentication (RDP-Tcp)",
        valor_para_detalle(&l.identificacion_sistema, significado_identificacion),
    ));
    datos.push(Dato::new(
        "Driver del servidor SMBv1 (srv)",
        valor_para_detalle(&l.smb1_servidor_driver, significado_driver),
    ));
    datos.push(Dato::new(
        "Opción SMB1 del servidor",
        valor_para_detalle(&l.smb1_servidor_opcion, significado_opcion_smb1),
    ));
    datos.push(Dato::new(
        "Driver del cliente SMBv1 (mrxsmb10)",
        valor_para_detalle(&l.smb1_cliente_driver, significado_driver),
    ));
    datos
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Como viene Windows 11 de fábrica: Escritorio remoto apagado y SMBv1 sin instalar.
    fn de_fabrica() -> Lectura {
        Lectura {
            remoto_directiva: Ok(None),
            remoto_sistema: Ok(Some(1)),
            identificacion_directiva: Ok(None),
            identificacion_sistema: Ok(Some(1)),
            smb1_servidor_driver: Ok(None),
            smb1_servidor_opcion: Ok(None),
            smb1_cliente_driver: Ok(None),
        }
    }

    fn es_desconocido(r: &Resultado) -> bool {
        matches!(r.estado, Estado::Desconocido { .. })
    }

    #[test]
    fn de_fabrica_es_bien() {
        assert_eq!(evaluar(Ok(&de_fabrica())).estado, Estado::Bien);
    }

    #[test]
    fn escritorio_remoto_prendido_con_identificacion_es_atencion() {
        let mut l = de_fabrica();
        l.remoto_sistema = Ok(Some(0));
        let r = evaluar(Ok(&l));
        assert_eq!(r.estado, Estado::Atencion);
        assert!(
            r.explicacion.contains("Escritorio remoto"),
            "{}",
            r.explicacion
        );
    }

    #[test]
    fn escritorio_remoto_sin_identificacion_es_mal() {
        let mut l = de_fabrica();
        l.remoto_sistema = Ok(Some(0));
        l.identificacion_sistema = Ok(Some(0));
        let r = evaluar(Ok(&l));
        assert_eq!(r.estado, Estado::Mal);
        assert!(r.explicacion.contains("identifique"), "{}", r.explicacion);
    }

    #[test]
    fn la_directiva_gana_sobre_el_sistema() {
        let mut l = de_fabrica();
        l.remoto_directiva = Ok(Some(0));
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Atencion);

        let mut l = de_fabrica();
        l.remoto_sistema = Ok(Some(0));
        l.remoto_directiva = Ok(Some(1));
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Bien);

        let mut l = de_fabrica();
        l.remoto_sistema = Ok(Some(0));
        l.identificacion_directiva = Ok(Some(0));
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Mal);
    }

    #[test]
    fn con_escritorio_remoto_apagado_no_importa_la_identificacion() {
        let mut l = de_fabrica();
        l.identificacion_sistema = Err("sin respuesta".to_owned());
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Bien);
    }

    #[test]
    fn servidor_smb1_prendido_es_mal() {
        let mut l = de_fabrica();
        l.smb1_servidor_driver = Ok(Some(3));
        let r = evaluar(Ok(&l));
        assert_eq!(r.estado, Estado::Mal);
        assert!(r.explicacion.contains("WannaCry"), "{}", r.explicacion);
    }

    #[test]
    fn servidor_smb1_apagado_por_opcion_o_deshabilitado_no_cuenta() {
        let mut l = de_fabrica();
        l.smb1_servidor_driver = Ok(Some(3));
        l.smb1_servidor_opcion = Ok(Some(0));
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Bien);

        let mut l = de_fabrica();
        l.smb1_servidor_driver = Ok(Some(4));
        l.smb1_servidor_opcion = Err("no importa".to_owned());
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Bien);
    }

    #[test]
    fn cliente_smb1_instalado_es_atencion() {
        let mut l = de_fabrica();
        l.smb1_cliente_driver = Ok(Some(3));
        let r = evaluar(Ok(&l));
        assert_eq!(r.estado, Estado::Atencion);
        assert!(r.explicacion.contains("cliente"), "{}", r.explicacion);

        l.smb1_cliente_driver = Ok(Some(4));
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Bien);
    }

    #[test]
    fn mal_y_atencion_se_suman_en_la_explicacion() {
        let mut l = de_fabrica();
        l.smb1_servidor_driver = Ok(Some(3));
        l.remoto_sistema = Ok(Some(0));
        let r = evaluar(Ok(&l));
        assert_eq!(r.estado, Estado::Mal);
        assert!(r.explicacion.contains("SMBv1"), "{}", r.explicacion);
        assert!(
            r.explicacion.contains("Escritorio remoto"),
            "{}",
            r.explicacion
        );
    }

    #[test]
    fn un_valor_que_falta_no_se_da_por_bien() {
        let mut l = de_fabrica();
        l.remoto_sistema = Ok(None);
        let r = evaluar(Ok(&l));
        let Estado::Desconocido { motivo } = r.estado else {
            panic!("tenía que ser Desconocido");
        };
        assert!(motivo.contains("fDenyTSConnections"), "{motivo}");

        let mut l = de_fabrica();
        l.remoto_sistema = Ok(Some(0));
        l.identificacion_sistema = Ok(None);
        // Prendido pesa más que no saber si pide identificarse: queda en atención, no en «Bien».
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Atencion);
    }

    #[test]
    fn una_parte_sin_leer_no_se_da_por_bien() {
        let mut l = de_fabrica();
        l.smb1_cliente_driver = Err("acceso denegado".to_owned());
        assert!(es_desconocido(&evaluar(Ok(&l))));

        let mut l = de_fabrica();
        l.remoto_directiva = Err("acceso denegado".to_owned());
        assert!(es_desconocido(&evaluar(Ok(&l))));

        let mut l = de_fabrica();
        l.smb1_servidor_driver = Ok(Some(3));
        l.smb1_servidor_opcion = Err("acceso denegado".to_owned());
        assert!(es_desconocido(&evaluar(Ok(&l))));
    }

    #[test]
    fn un_problema_conocido_pesa_mas_que_uno_sin_leer() {
        let mut l = de_fabrica();
        l.smb1_cliente_driver = Ok(Some(3));
        l.remoto_sistema = Err("sin respuesta".to_owned());
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Atencion);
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
    fn el_detalle_muestra_los_valores() {
        let mut l = de_fabrica();
        l.smb1_cliente_driver = Ok(Some(4));
        let detalle = evaluar(Ok(&l)).detalle;
        assert!(detalle.contains(&Dato::new("fDenyTSConnections", "1 (no acepta conexiones)")));
        assert!(detalle.contains(&Dato::new("fDenyTSConnections (directiva)", "no existe")));
        assert!(detalle.contains(&Dato::new(
            "Driver del cliente SMBv1 (mrxsmb10)",
            "4 (deshabilitado)"
        )));
        assert!(detalle.contains(&Dato::new("Driver del servidor SMBv1 (srv)", "no existe")));
    }

    #[test]
    fn como_control_usa_su_lector_y_su_id() {
        let control = AccesoRemoto::new(|| Err("lectura simulada que falla".to_owned()));
        let revision = crate::control::revisar(&control, std::time::UNIX_EPOCH);
        assert_eq!(revision.id, "acceso-remoto");
        assert_eq!(revision.nombre, "Escritorio remoto y SMBv1");
        assert!(matches!(revision.estado, Estado::Desconocido { .. }));
    }
}
