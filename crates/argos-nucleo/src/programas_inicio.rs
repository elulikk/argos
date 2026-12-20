//! Programas que arrancan con Windows, y si tienen una firma digital válida que diga quién los hizo.
//!
//! Lo que arranca solo es un lugar favorito de los programas malos: así vuelven después de cada reinicio. Una firma
//! válida no prueba que un programa sea bueno, pero dice quién lo hizo y que nadie lo cambió después.
//!
//! La lectura real vive en `argos-windows`. Acá se interpreta y se arma el camino al archivo a partir del comando,
//! así se prueba sin Windows.

use serde::Serialize;

use crate::control::{Control, Dato, Resultado};
use crate::Estado;

/// Dónde está anotado que el programa arranque.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Origen {
    /// `HKCU\...\Run`: solo para este usuario.
    RegistroUsuario,
    /// `HKLM\...\Run`: para todos los usuarios.
    RegistroEquipo,
    /// `HKLM\...\WOW6432Node\...\Run`: programas de 32 bits, para todos.
    RegistroEquipo32,
    /// La carpeta «Inicio» del usuario.
    CarpetaUsuario,
    /// La carpeta «Inicio» de todos los usuarios.
    CarpetaEquipo,
}

impl Origen {
    pub const fn texto(self) -> &'static str {
        match self {
            Self::RegistroUsuario => "registro, este usuario",
            Self::RegistroEquipo => "registro, todos los usuarios",
            Self::RegistroEquipo32 => "registro, todos los usuarios (32 bits)",
            Self::CarpetaUsuario => "carpeta Inicio, este usuario",
            Self::CarpetaEquipo => "carpeta Inicio, todos los usuarios",
        }
    }
}

/// Qué se supo de la firma del archivo que arranca.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum Firma {
    /// Firma válida. `firmante` es el nombre del certificado, si se pudo leer.
    Valida { firmante: Option<String> },
    /// El archivo no tiene firma.
    SinFirma,
    /// La firma no se puede confiar (vencida, de una autoridad que Windows no reconoce…).
    NoConfiable { motivo: String },
    /// La firma está rota: el archivo cambió después de firmarse, o el certificado fue revocado o bloqueado.
    Rota { motivo: String },
    /// Lo que arranca es un script (cmd, PowerShell, VBScript…): no hay firma que diga quién lo escribió.
    Script { interprete: String },
    /// El archivo no existe: la entrada quedó vieja y no arranca nada.
    NoExiste,
    /// No se pudo verificar.
    NoSeSabe { motivo: String },
}

/// Un programa anotado para arrancar con Windows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entrada {
    /// El nombre de la entrada (el valor del registro o el nombre del acceso directo).
    pub nombre: String,
    pub origen: Origen,
    /// El comando tal cual está anotado.
    pub comando: String,
    /// El archivo cuya firma se revisó, si se encontró.
    pub archivo: Option<String>,
    pub firma: Firma,
    /// Apagado desde el Administrador de tareas: está anotado, pero Windows no lo arranca.
    pub apagado: bool,
}

/// Lo que se le preguntó a Windows. `fallas` son los lugares que no se pudieron leer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
pub struct Lectura {
    pub entradas: Vec<Entrada>,
    pub fallas: Vec<String>,
}

/// El control «Programas que arrancan con Windows». Recibe con qué leer, así se prueba con respuestas simuladas.
pub struct ProgramasInicio<L> {
    leer: L,
}

impl<L> ProgramasInicio<L>
where
    L: Fn() -> Result<Lectura, String> + Send + Sync,
{
    pub const fn new(leer: L) -> Self {
        Self { leer }
    }
}

impl<L> Control for ProgramasInicio<L>
where
    L: Fn() -> Result<Lectura, String> + Send + Sync,
{
    fn id(&self) -> &'static str {
        "programas-inicio"
    }

    fn nombre(&self) -> &'static str {
        "Programas que arrancan con Windows"
    }

    fn revisar(&self) -> Resultado {
        let lectura = (self.leer)();
        evaluar(lectura.as_ref().map_err(String::as_str))
    }
}

/// Los programas que corren lo que se les pasa. Si arrancan algo, su firma (de Microsoft) no dice nada de lo que
/// en realidad se ejecuta.
const INTERPRETES: &[&str] = &[
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "wscript.exe",
    "cscript.exe",
    "mshta.exe",
];

/// Los que cargan una DLL: lo que importa es la firma de la DLL.
const CARGADORES_DE_DLL: &[&str] = &["rundll32.exe", "regsvr32.exe"];

/// Qué archivo hay que revisar para un comando.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Objetivo {
    /// Revisar la firma de este archivo.
    Archivo(String),
    /// El comando arranca un script con este intérprete.
    Script(String),
}

/// Los caminos posibles del programa de un comando, del más corto al más largo, como los prueba Windows cuando
/// el camino no está entre comillas (`C:\Program Files\X\x.exe -a` → `C:\Program`, `C:\Program Files\X\x.exe`…).
pub fn candidatos(comando: &str) -> Vec<String> {
    let comando = comando.trim();
    if let Some(resto) = comando.strip_prefix('"') {
        return resto
            .split('"')
            .next()
            .filter(|camino| !camino.is_empty())
            .map(|camino| vec![camino.to_owned()])
            .unwrap_or_default();
    }
    let mut caminos = Vec::new();
    for (posicion, caracter) in comando.char_indices() {
        if caracter.is_whitespace() {
            if let Some(prefijo) = comando.get(..posicion) {
                if !prefijo.is_empty() && !prefijo.ends_with(char::is_whitespace) {
                    caminos.push(prefijo.to_owned());
                }
            }
        }
    }
    if !comando.is_empty() {
        caminos.push(comando.to_owned());
    }
    caminos
}

/// Lo que viene después del programa en el comando.
pub fn argumentos<'a>(comando: &'a str, programa_tal_cual: &str) -> &'a str {
    let comando = comando.trim();
    let resto = comando
        .strip_prefix('"')
        .and_then(|r| r.strip_prefix(programa_tal_cual))
        .and_then(|r| r.strip_prefix('"'))
        .or_else(|| comando.strip_prefix(programa_tal_cual))
        .unwrap_or("");
    resto.trim()
}

fn nombre_de_archivo(camino: &str) -> String {
    camino
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(camino)
        .to_lowercase()
}

/// Decide qué revisar, una vez que se sabe qué programa arranca (`programa`, ya resuelto) y con qué argumentos.
/// Para `rundll32` y `regsvr32` devuelve la DLL (todavía sin resolver: puede venir sin camino).
pub fn objetivo(programa: &str, argumentos: &str) -> Objetivo {
    let nombre = nombre_de_archivo(programa);
    if INTERPRETES.contains(&nombre.as_str()) {
        return Objetivo::Script(nombre);
    }
    if CARGADORES_DE_DLL.contains(&nombre.as_str()) {
        if let Some(dll) = dll_de(argumentos) {
            return Objetivo::Archivo(dll);
        }
    }
    Objetivo::Archivo(programa.to_owned())
}

/// La DLL de `rundll32 x.dll,Funcion` o de `regsvr32 /s x.dll`.
fn dll_de(argumentos: &str) -> Option<String> {
    // Primero se saltean las opciones (`/s`, `/i`, `-u`…).
    let mut argumentos = argumentos.trim();
    while argumentos.starts_with('/') || argumentos.starts_with('-') {
        argumentos = argumentos
            .split_once(char::is_whitespace)
            .map_or("", |(_, resto)| resto.trim_start());
    }
    let dll = if let Some(resto) = argumentos.strip_prefix('"') {
        resto.split('"').next()?.to_owned()
    } else {
        argumentos
            .split_whitespace()
            .next()?
            .split(',')
            .next()?
            .to_owned()
    };
    let dll = dll.trim().trim_end_matches(',').to_owned();
    (!dll.is_empty()).then_some(dll)
}

/// Lo que dicen los bytes de `StartupApproved` (el Administrador de tareas): primer byte impar es «apagado».
pub fn apagado_segun(datos: &[u8]) -> bool {
    datos.first().is_some_and(|primero| primero % 2 == 1)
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

const NO_SE_SABE: &str =
    "No se pudo saber qué programas arrancan con Windows ni si están firmados.";

const COMO_APAGAR: &str = "Si no reconocés alguno, se apaga en el Administrador de tareas › Aplicaciones de arranque, sin borrar nada.";

fn lista(nombres: &[&str]) -> String {
    match nombres {
        [] => String::new(),
        [uno] => format!("«{uno}»"),
        [primeros @ .., ultimo] => format!(
            "{} y «{ultimo}»",
            primeros
                .iter()
                .map(|n| format!("«{n}»"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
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
    if lectura.entradas.is_empty() {
        if let Some(motivo) = lectura.fallas.first() {
            return (
                Estado::Desconocido {
                    motivo: motivo.clone(),
                },
                NO_SE_SABE.to_owned(),
            );
        }
    }

    let prendidas: Vec<&Entrada> = lectura.entradas.iter().filter(|e| !e.apagado).collect();
    let con = |prueba: fn(&Firma) -> bool| -> Vec<&str> {
        prendidas
            .iter()
            .filter(|e| prueba(&e.firma))
            .map(|e| e.nombre.as_str())
            .collect()
    };
    let rotas = con(|f| matches!(f, Firma::Rota { .. }));
    let sin_firma = con(|f| matches!(f, Firma::SinFirma | Firma::NoConfiable { .. }));
    let scripts = con(|f| matches!(f, Firma::Script { .. }));
    let dudosas = con(|f| matches!(f, Firma::NoSeSabe { .. }));

    if !rotas.is_empty() {
        let mut texto = format!(
            "La firma digital de {} está rota: el archivo cambió después de que su autor lo firmó, o su certificado fue anulado. Puede ser una actualización a medias, pero también un programa malo que se hace pasar por otro. Conviene apagarlo en el Administrador de tareas › Aplicaciones de arranque y pasarle un análisis completo del antivirus.",
            lista(&rotas)
        );
        if !sin_firma.is_empty() || !scripts.is_empty() {
            texto.push_str(" Hay otros sin firma: están en el detalle.");
        }
        return (Estado::Mal, texto);
    }

    let mut partes = Vec::new();
    if !sin_firma.is_empty() {
        let verbo = if sin_firma.len() == 1 {
            "arranca con Windows sin una firma digital válida"
        } else {
            "arrancan con Windows sin una firma digital válida"
        };
        partes.push(format!(
            "{} {verbo}, así que no hay forma de saber quién lo hizo ni si alguien lo cambió. No quiere decir que sea malo: muchos programas chicos no se firman.",
            lista(&sin_firma)
        ));
    }
    if !scripts.is_empty() {
        let verbo = if scripts.len() == 1 {
            "arranca un script"
        } else {
            "arrancan scripts"
        };
        partes.push(format!(
            "{} {verbo}: un script no tiene firma que diga quién lo escribió.",
            lista(&scripts)
        ));
    }
    if !partes.is_empty() {
        partes.push(COMO_APAGAR.to_owned());
        return (Estado::Atencion, partes.join(" "));
    }

    if let Some(motivo) = dudosas
        .first()
        .map(|nombre| format!("No se pudo verificar la firma de «{nombre}»."))
        .or_else(|| lectura.fallas.first().cloned())
    {
        return (Estado::Desconocido { motivo }, NO_SE_SABE.to_owned());
    }

    let cantidad = prendidas
        .iter()
        .filter(|e| matches!(e.firma, Firma::Valida { .. }))
        .count();
    let texto = match cantidad {
        0 => "No hay programas anotados para arrancar con Windows, fuera de los del propio Windows.".to_owned(),
        1 => "El programa que arranca con Windows tiene una firma digital válida: se sabe quién lo hizo y que nadie lo cambió.".to_owned(),
        n => format!("Los {n} programas que arrancan con Windows tienen firma digital válida: se sabe quién los hizo y que nadie los cambió."),
    };
    (Estado::Bien, texto)
}

fn firma_texto(firma: &Firma) -> String {
    match firma {
        Firma::Valida {
            firmante: Some(quien),
        } => format!("firmado por {quien}"),
        Firma::Valida { firmante: None } => "firma válida".to_owned(),
        Firma::SinFirma => "sin firma".to_owned(),
        Firma::NoConfiable { motivo } => format!("firma no confiable ({motivo})"),
        Firma::Rota { motivo } => format!("firma rota ({motivo})"),
        Firma::Script { interprete } => format!("script, lo corre {interprete}"),
        Firma::NoExiste => "el archivo no existe: no arranca nada".to_owned(),
        Firma::NoSeSabe { motivo } => format!("no se pudo verificar ({motivo})"),
    }
}

fn detalle(lectura: Option<&Lectura>) -> Vec<Dato> {
    let mut datos = vec![Dato::new(
        "Fuente",
        r"Registro (HKCU y HKLM ...\CurrentVersion\Run, también 32 bits), carpetas Inicio, StartupApproved del Administrador de tareas y WinVerifyTrust para las firmas (también las de catálogo de Windows)",
    )];
    let Some(lectura) = lectura else {
        return datos;
    };
    for entrada in &lectura.entradas {
        let mut valor = firma_texto(&entrada.firma);
        if entrada.apagado {
            valor.push_str(" · apagado en el Administrador de tareas");
        }
        valor.push_str(" · ");
        valor.push_str(entrada.archivo.as_deref().unwrap_or(&entrada.comando));
        datos.push(Dato::new(
            format!("{} ({})", entrada.nombre, entrada.origen.texto()),
            valor,
        ));
    }
    for falla in &lectura.fallas {
        datos.push(Dato::new("No se pudo leer", falla.clone()));
    }
    datos.push(Dato::new(
        "Nota",
        "Todavía no se miran las tareas programadas ni los servicios, que también pueden arrancar programas.",
    ));
    datos
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn entrada(nombre: &str, firma: Firma) -> Entrada {
        Entrada {
            nombre: nombre.to_owned(),
            origen: Origen::RegistroUsuario,
            comando: format!(r"C:\Programas\{nombre}.exe"),
            archivo: Some(format!(r"C:\Programas\{nombre}.exe")),
            firma,
            apagado: false,
        }
    }

    fn valida() -> Firma {
        Firma::Valida {
            firmante: Some("Microsoft Corporation".to_owned()),
        }
    }

    fn con(entradas: Vec<Entrada>) -> Lectura {
        Lectura {
            entradas,
            fallas: Vec::new(),
        }
    }

    fn motivo(r: &Resultado) -> String {
        match &r.estado {
            Estado::Desconocido { motivo } => motivo.clone(),
            otro => panic!("tenía que ser Desconocido y fue {otro:?}"),
        }
    }

    #[test]
    fn candidatos_con_comillas() {
        assert_eq!(
            candidatos(r#""C:\Program Files\X\x.exe" --tray"#),
            vec![r"C:\Program Files\X\x.exe"]
        );
    }

    #[test]
    fn candidatos_sin_comillas_van_del_mas_corto_al_mas_largo() {
        assert_eq!(
            candidatos(r"C:\Program Files\X\x.exe /min"),
            vec![
                r"C:\Program",
                r"C:\Program Files\X\x.exe",
                r"C:\Program Files\X\x.exe /min"
            ]
        );
        assert_eq!(candidatos("  "), Vec::<String>::new());
    }

    #[test]
    fn argumentos_despues_del_programa() {
        assert_eq!(argumentos(r#""C:\a b\x.exe" -s"#, r"C:\a b\x.exe"), "-s");
        assert_eq!(
            argumentos(r"rundll32.exe C:\m\malo.dll,Run", "rundll32.exe"),
            r"C:\m\malo.dll,Run"
        );
    }

    #[test]
    fn rundll32_revisa_la_dll() {
        assert_eq!(
            objetivo(
                r"C:\Windows\System32\rundll32.exe",
                r"C:\m\malo.dll,Arrancar"
            ),
            Objetivo::Archivo(r"C:\m\malo.dll".to_owned())
        );
        assert_eq!(
            objetivo(r"C:\Windows\System32\regsvr32.exe", r#"/s "C:\a b\x.dll""#),
            Objetivo::Archivo(r"C:\a b\x.dll".to_owned())
        );
        assert_eq!(
            objetivo(r"C:\Windows\System32\regsvr32.exe", r"/s /i x.dll"),
            Objetivo::Archivo("x.dll".to_owned())
        );
    }

    #[test]
    fn interpretes_son_script() {
        assert_eq!(
            objetivo(r"C:\Windows\System32\WScript.exe", r"C:\x.vbs"),
            Objetivo::Script("wscript.exe".to_owned())
        );
        assert_eq!(
            objetivo(r"C:\Programas\app.exe", "-x"),
            Objetivo::Archivo(r"C:\Programas\app.exe".to_owned())
        );
    }

    #[test]
    fn startup_approved() {
        assert!(!apagado_segun(&[2, 0, 0]));
        assert!(!apagado_segun(&[6]));
        assert!(apagado_segun(&[3, 0]));
        assert!(apagado_segun(&[7]));
        assert!(!apagado_segun(&[]));
    }

    #[test]
    fn todo_firmado_es_bien() {
        let r = evaluar(Ok(&con(vec![
            entrada("uno", valida()),
            entrada("dos", Firma::Valida { firmante: None }),
        ])));
        assert_eq!(r.estado, Estado::Bien);
        assert!(r.explicacion.contains("Los 2"), "{}", r.explicacion);
    }

    #[test]
    fn sin_entradas_es_bien() {
        assert_eq!(evaluar(Ok(&Lectura::default())).estado, Estado::Bien);
    }

    #[test]
    fn sin_firma_es_atencion_y_dice_donde_apagarlo() {
        let r = evaluar(Ok(&con(vec![
            entrada("bueno", valida()),
            entrada("raro", Firma::SinFirma),
        ])));
        assert_eq!(r.estado, Estado::Atencion);
        assert!(r.explicacion.contains("«raro»"), "{}", r.explicacion);
        assert!(!r.explicacion.contains("«bueno»"));
        assert!(r.explicacion.contains("Aplicaciones de arranque"));
    }

    #[test]
    fn script_es_atencion() {
        let r = evaluar(Ok(&con(vec![entrada(
            "tarea",
            Firma::Script {
                interprete: "cmd.exe".to_owned(),
            },
        )])));
        assert_eq!(r.estado, Estado::Atencion);
        assert!(r.explicacion.contains("script"));
    }

    #[test]
    fn firma_rota_es_mal() {
        let r = evaluar(Ok(&con(vec![
            entrada("sin", Firma::SinFirma),
            entrada(
                "rota",
                Firma::Rota {
                    motivo: "cambió".to_owned(),
                },
            ),
        ])));
        assert_eq!(r.estado, Estado::Mal);
        assert!(r.explicacion.contains("«rota»"));
        assert!(r.explicacion.contains("detalle"));
    }

    #[test]
    fn lo_apagado_no_cuenta() {
        let mut apagada = entrada("raro", Firma::SinFirma);
        apagada.apagado = true;
        let r = evaluar(Ok(&con(vec![apagada, entrada("bueno", valida())])));
        assert_eq!(r.estado, Estado::Bien);
        assert!(r
            .detalle
            .iter()
            .any(|d| d.valor.contains("apagado en el Administrador")));
    }

    #[test]
    fn archivo_que_no_existe_no_es_problema() {
        let r = evaluar(Ok(&con(vec![entrada("viejo", Firma::NoExiste)])));
        assert_eq!(r.estado, Estado::Bien);
    }

    #[test]
    fn firma_sin_verificar_no_da_bien() {
        let r = evaluar(Ok(&con(vec![
            entrada("bueno", valida()),
            entrada(
                "duda",
                Firma::NoSeSabe {
                    motivo: "x".to_owned(),
                },
            ),
        ])));
        assert!(motivo(&r).contains("«duda»"));
    }

    #[test]
    fn un_lugar_sin_leer_no_da_bien() {
        let mut l = con(vec![entrada("bueno", valida())]);
        l.fallas.push("No se pudo leer HKLM Run".to_owned());
        assert_eq!(motivo(&evaluar(Ok(&l))), "No se pudo leer HKLM Run");
        let l = Lectura {
            entradas: Vec::new(),
            fallas: vec!["nada".to_owned()],
        };
        assert_eq!(motivo(&evaluar(Ok(&l))), "nada");
    }

    #[test]
    fn un_problema_conocido_pesa_mas_que_lo_que_no_se_sabe() {
        let mut l = con(vec![entrada("raro", Firma::SinFirma)]);
        l.fallas.push("x".to_owned());
        assert_eq!(evaluar(Ok(&l)).estado, Estado::Atencion);
    }

    #[test]
    fn error_de_lectura_es_desconocido() {
        let r = evaluar(Err("sin Windows"));
        assert_eq!(motivo(&r), "sin Windows");
        assert_eq!(r.detalle.len(), 1);
    }

    #[test]
    fn el_detalle_lista_cada_entrada() {
        let r = evaluar(Ok(&con(vec![entrada("uno", valida())])));
        assert!(r.detalle.contains(&Dato::new(
            "uno (registro, este usuario)",
            r"firmado por Microsoft Corporation · C:\Programas\uno.exe"
        )));
    }

    #[test]
    fn lista_con_y() {
        assert_eq!(lista(&["a"]), "«a»");
        assert_eq!(lista(&["a", "b", "c"]), "«a», «b» y «c»");
    }
}
