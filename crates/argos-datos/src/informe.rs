//! El informe para compartir: la revisión en texto simple, con la opción de ocultar quién es el dueño de la PC.
//!
//! Si se pide ocultar y no se sabe qué nombres hay que tapar, no se arma el informe ([`FaltaNombre`]): es peor
//! decir que está oculto y que no lo esté.

use std::fmt::{self, Write as _};
use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use argos_nucleo::Estado;

use crate::cambios::partir_entrada;
use crate::Guardado;

/// Qué hacer con los datos que dicen de quién es la PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Privacidad<'a> {
    MostrarTodo,
    /// Tapar el usuario y la PC. Cada nombre es `None` si no se le pudo preguntar a Windows.
    Ocultar {
        usuario: Option<&'a str>,
        equipo: Option<&'a str>,
        /// El nombre de red viejo (NetBIOS), que puede ser el completo cortado a 15 letras.
        equipo_corto: Option<&'a str>,
    },
}

/// Se pidió ocultar y falta saber un nombre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaltaNombre {
    Usuario,
    Equipo,
}

impl fmt::Display for FaltaNombre {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let que = match self {
            Self::Usuario => "tu usuario",
            Self::Equipo => "la PC",
        };
        write!(
            f,
            "No se pudo leer el nombre de {que}, así que el informe no se puede ocultar con seguridad."
        )
    }
}

impl std::error::Error for FaltaNombre {}

const USUARIO_OCULTO: &str = "(usuario oculto)";
const EQUIPO_OCULTO: &str = "(PC oculta)";
const CUENTA_OCULTA: &str = "(cuenta oculta)";

/// Nombres que Windows o los armadores ponen solos: no dicen quién es nadie, y taparlos como palabra suelta
/// arruinaría frases como «tu usuario es administrador». Dentro de una ruta se tapan igual.
const NOMBRES_GENERICOS: [&str; 6] = ["usuario", "user", "admin", "administrador", "pc", "equipo"];

/// Carpetas de `Users` que tienen todas las PC.
const CARPETAS_COMUNES: [&str; 4] = ["public", "default", "default user", "all users"];

/// Arma el informe. `fecha` es la de la revisión ya escrita para leer, o `None` si no se sabe.
pub fn armar(
    revision: &[Guardado],
    fecha: Option<&str>,
    privacidad: Privacidad<'_>,
) -> Result<String, FaltaNombre> {
    let nombres = match privacidad {
        Privacidad::MostrarTodo => None,
        Privacidad::Ocultar {
            usuario,
            equipo,
            equipo_corto,
        } => Some((
            conocido(usuario).ok_or(FaltaNombre::Usuario)?,
            [
                conocido(equipo).ok_or(FaltaNombre::Equipo)?,
                conocido(equipo_corto).ok_or(FaltaNombre::Equipo)?,
            ],
        )),
    };
    // Cada dato va en un solo renglón: un valor con saltos de línea no puede fingir otra parte del informe.
    let limpiar = |texto: &str| {
        let renglon = texto.replace(|c: char| c.is_control(), " ");
        match nombres {
            None => renglon,
            Some((usuario, equipos)) => ocultar(&renglon, usuario, equipos),
        }
    };

    let mut informe = format!("Informe de Argos {}\n", argos_nucleo::identidad().version);
    informe.push_str("Tiniebla Studio\n\n");
    let fecha = fecha.unwrap_or("no se sabe cuándo se hizo");
    // Escribir en un String no puede fallar.
    let _ = writeln!(informe, "Revisión: {fecha}");
    informe.push_str(if nombres.is_some() {
        "Se ocultaron el nombre de usuario y el de la PC. Leelo antes de compartirlo: un nombre de archivo o de \
         programa todavía puede decir algo tuyo.\n"
    } else {
        "Sin ocultar nada: puede incluir tu nombre de usuario y el de la PC.\n"
    });

    if revision.is_empty() {
        informe.push_str("\nNo hay ningún control revisado.\n");
    }
    for control in revision {
        let estado = match &control.estado {
            Estado::Bien => "Bien",
            Estado::Atencion => "Atención",
            Estado::Mal => "Mal",
            Estado::Desconocido { .. } => "No se pudo saber",
        };
        let _ = writeln!(informe, "\n{}: {estado}", limpiar(&control.nombre));
        let _ = writeln!(informe, "{}", limpiar(&control.explicacion));
        if let Estado::Desconocido { motivo } = &control.estado {
            let _ = writeln!(informe, "Motivo: {}", limpiar(motivo));
        }
        for dato in &control.detalle {
            // En una entrada de arranque, el «(registro, este usuario)» del final es texto de Argos.
            let nombre = match partir_entrada(&dato.nombre) {
                Some((propio, origen)) => format!("{}{origen}", limpiar(propio)),
                None => limpiar(&dato.nombre),
            };
            let _ = writeln!(informe, "  - {nombre}: {}", limpiar(&dato.valor));
        }
    }
    Ok(informe)
}

/// Cómo se llama el archivo del informe.
const ARCHIVO: &str = "Informe de Argos";

/// Cuántos informes con el mismo nombre se aceptan en una carpeta antes de pedir que se borre alguno.
const MAXIMO_DE_COPIAS: u32 = 100;

/// Guarda el informe en `carpeta`, que tiene que existir, y devuelve dónde quedó.
///
/// Nunca pisa un archivo: si «Informe de Argos.txt» ya está, usa «Informe de Argos (2).txt», y así. Si no se puede
/// escribir entero, no queda un informe cortado.
pub fn guardar(carpeta: &Path, informe: &str) -> io::Result<PathBuf> {
    guardar_con(carpeta, |archivo| {
        archivo.write_all(informe.as_bytes())?;
        archivo.sync_all()
    })
}

fn guardar_con(
    carpeta: &Path,
    escribir: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<PathBuf> {
    for copia in 1..=MAXIMO_DE_COPIAS {
        let ruta = carpeta.join(match copia {
            1 => format!("{ARCHIVO}.txt"),
            _ => format!("{ARCHIVO} ({copia}).txt"),
        });
        // `create_new` falla si ya existe: entre mirar y crear no hay un hueco donde pisar el archivo de otro.
        let mut archivo = match File::create_new(&ruta) {
            Ok(archivo) => archivo,
            // Una carpeta con ese nombre contesta «acceso denegado» en Windows, no «ya existe».
            Err(_) if ruta.exists() => continue,
            Err(e) => return Err(e),
        };
        if let Err(e) = escribir(&mut archivo) {
            drop(archivo);
            // El archivo lo acabamos de crear nosotros: se puede sacar.
            return Err(match fs::remove_file(&ruta) {
                Ok(()) => e,
                Err(al_borrar) => io::Error::new(
                    e.kind(),
                    format!("{e}. Además quedó un informe incompleto que no se pudo borrar: {al_borrar}"),
                ),
            });
        }
        return Ok(ruta);
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "Ya hay demasiados informes guardados en esa carpeta. Borrá alguno y probá de nuevo.",
    ))
}

fn conocido(nombre: Option<&str>) -> Option<&str> {
    nombre.map(str::trim).filter(|n| !n.is_empty())
}

/// Tapa, en este orden: las carpetas de usuario de las rutas, los identificadores de cuenta y los nombres sueltos.
fn ocultar(texto: &str, usuario: &str, equipos: [&str; 2]) -> String {
    let mut texto = ocultar_cuentas(&ocultar_carpetas(texto));
    for equipo in equipos {
        texto = ocultar_palabra(&texto, equipo, EQUIPO_OCULTO);
    }
    ocultar_palabra(&texto, usuario, USUARIO_OCULTO)
}

fn igual_sin_mayusculas(a: char, b: char) -> bool {
    a.to_lowercase().eq(b.to_lowercase())
}

fn empieza_con(texto: &[char], que: &[char]) -> bool {
    texto.len() >= que.len()
        && texto
            .iter()
            .zip(que)
            .all(|(a, b)| igual_sin_mayusculas(*a, *b))
}

fn es_separador(c: char) -> bool {
    c == '\\' || c == '/'
}

/// `C:\Users\quien-sea\…`: la carpeta puede no llamarse como el usuario (nombre corto, cuenta renombrada, otra
/// persona de la misma PC), así que se tapa sea cual sea.
fn ocultar_carpetas(texto: &str) -> String {
    let letras: Vec<char> = texto.chars().collect();
    let users: Vec<char> = "users".chars().collect();
    let mut salida = String::with_capacity(texto.len());
    let mut i = 0;
    while i < letras.len() {
        let resto = &letras[i..];
        let es_users = i > 0
            && es_separador(letras[i - 1])
            && empieza_con(resto, &users)
            && resto.get(users.len()).copied().is_some_and(es_separador);
        if !es_users {
            salida.push(letras[i]);
            i += 1;
            continue;
        }
        let mut desde = i + users.len();
        while desde < letras.len() && es_separador(letras[desde]) {
            desde += 1;
        }
        let largo = letras[desde..]
            .iter()
            .position(|c| es_separador(*c) || "\":*?<>|".contains(*c))
            .unwrap_or(letras.len() - desde);
        let carpeta: String = letras[desde..desde + largo].iter().collect();
        salida.extend(&letras[i..desde]);
        if largo == 0 || CARPETAS_COMUNES.contains(&carpeta.to_lowercase().as_str()) {
            salida.push_str(&carpeta);
        } else {
            salida.push_str(USUARIO_OCULTO);
        }
        i = desde + largo;
    }
    salida
}

/// Los identificadores de una cuenta o de la PC (`S-1-5-21-…`).
fn ocultar_cuentas(texto: &str) -> String {
    const PREFIJO: &str = "S-1-5-21-";
    let mut partes = texto.split(PREFIJO);
    let mut salida = partes.next().unwrap_or_default().to_owned();
    for parte in partes {
        salida.push_str(CUENTA_OCULTA);
        salida.push_str(parte.trim_start_matches(|c: char| c.is_ascii_digit() || c == '-'));
    }
    salida
}

/// Tapa `nombre` donde aparece entero, sin mirar mayúsculas: «ana» no toca «ventana».
fn ocultar_palabra(texto: &str, nombre: &str, reemplazo: &str) -> String {
    if NOMBRES_GENERICOS.contains(&nombre.to_lowercase().as_str()) {
        return texto.to_owned();
    }
    let letras: Vec<char> = texto.chars().collect();
    let buscado: Vec<char> = nombre.chars().collect();
    let mut salida = String::with_capacity(texto.len());
    let mut i = 0;
    while i < letras.len() {
        let fin = i + buscado.len();
        let entero = empieza_con(&letras[i..], &buscado)
            && (i == 0 || !letras[i - 1].is_alphanumeric())
            && !letras.get(fin).is_some_and(|c| c.is_alphanumeric());
        if entero {
            salida.push_str(reemplazo);
            i = fin;
        } else {
            salida.push(letras[i]);
            i += 1;
        }
    }
    salida
}

#[cfg(test)]
mod pruebas {
    use argos_nucleo::control::Dato;

    use super::*;

    fn ojo(estado: Estado, explicacion: &str, detalle: Vec<Dato>) -> Guardado {
        Guardado {
            id: "uno".to_owned(),
            nombre: "Un ojo".to_owned(),
            estado,
            explicacion: explicacion.to_owned(),
            detalle,
            hora_unix_ms: None,
        }
    }

    const OCULTAR: Privacidad<'static> = Privacidad::Ocultar {
        usuario: Some("ana"),
        equipo: Some("PC-DE-ANA"),
        equipo_corto: Some("PC-DE-ANA"),
    };

    fn informe(revision: &[Guardado], privacidad: Privacidad<'_>) -> String {
        armar(revision, Some("hoy"), privacidad).unwrap()
    }

    #[test]
    fn dice_cada_estado_con_palabras_y_el_motivo_de_lo_que_no_se_supo() {
        let revision = [
            ojo(Estado::Bien, "Primera.", Vec::new()),
            ojo(Estado::Atencion, "Segunda.", Vec::new()),
            ojo(Estado::Mal, "Tercera.", vec![Dato::new("Salud", "Mala")]),
            ojo(
                Estado::Desconocido {
                    motivo: "Windows no contestó.".to_owned(),
                },
                "Cuarta.",
                Vec::new(),
            ),
        ];
        let texto = informe(&revision, Privacidad::MostrarTodo);
        for parte in [
            "Revisión: hoy\n",
            "Un ojo: Bien\nPrimera.\n",
            "Un ojo: Atención\nSegunda.\n",
            "Un ojo: Mal\nTercera.\n  - Salud: Mala\n",
            "Un ojo: No se pudo saber\nCuarta.\nMotivo: Windows no contestó.\n",
        ] {
            assert!(texto.contains(parte), "falta {parte:?} en:\n{texto}");
        }
    }

    #[test]
    fn sin_fecha_o_sin_controles_no_se_inventa() {
        let texto = armar(&[], None, Privacidad::MostrarTodo).unwrap();
        assert!(texto.contains("no se sabe cuándo se hizo"));
        assert!(texto.contains("No hay ningún control revisado."));
        assert!(!texto.contains("Bien"));
    }

    #[test]
    fn si_no_se_pudo_leer_un_nombre_no_hay_informe_oculto() {
        let pc = Some("PC-1");
        for (usuario, equipo, equipo_corto, falta) in [
            (None, pc, pc, FaltaNombre::Usuario),
            (Some("  "), pc, pc, FaltaNombre::Usuario),
            (Some("ana"), None, pc, FaltaNombre::Equipo),
            (Some("ana"), Some(""), pc, FaltaNombre::Equipo),
            (Some("ana"), pc, None, FaltaNombre::Equipo),
        ] {
            let privacidad = Privacidad::Ocultar {
                usuario,
                equipo,
                equipo_corto,
            };
            assert_eq!(armar(&[], None, privacidad), Err(falta));
        }
    }

    #[test]
    fn oculta_usuario_y_pc_en_todos_los_textos() {
        let mut control = ojo(
            Estado::Desconocido {
                motivo: r"Acceso denegado a PC-de-Ana\Ana.".to_owned(),
            },
            "Ana es administrador.",
            vec![Dato::new("Cuenta de ANA", r"pc-de-ana\ana")],
        );
        control.nombre = "Ojo de ana".to_owned();
        let texto = informe(&[control], OCULTAR);
        assert!(!texto.to_lowercase().contains("ana:"), "{texto}");
        assert!(!texto.to_lowercase().contains("pc-de-ana"), "{texto}");
        assert!(texto.contains("(usuario oculto) es administrador."));
        assert!(texto.contains(r"  - Cuenta de (usuario oculto): (PC oculta)\(usuario oculto)"));
        assert!(texto.contains(r"Motivo: Acceso denegado a (PC oculta)\(usuario oculto)."));
    }

    #[test]
    fn el_nombre_corto_de_la_pc_tambien_se_oculta() {
        let privacidad = Privacidad::Ocultar {
            usuario: Some("ana"),
            equipo: Some("NOTEBOOK-DE-LA-CASA"),
            equipo_corto: Some("NOTEBOOK-DE-LA-"),
        };
        let control = ojo(
            Estado::Bien,
            r"NOTEBOOK-DE-LA-\ana en notebook-de-la-casa.",
            Vec::new(),
        );
        assert!(informe(&[control], privacidad)
            .contains(r"(PC oculta)\(usuario oculto) en (PC oculta)."));
    }

    #[test]
    fn un_nombre_dentro_de_otra_palabra_no_se_toca() {
        assert_eq!(
            ocultar("La ventana de Ana, ana_2 y anaranjado", "ana", ["X-1"; 2]),
            "La ventana de (usuario oculto), (usuario oculto)_2 y anaranjado"
        );
    }

    #[test]
    fn la_carpeta_de_usuario_de_una_ruta_se_oculta_se_llame_como_se_llame() {
        for (ruta, esperada) in [
            (
                r#""C:\Users\Otra Persona\App\a.exe" --ya"#,
                r#""C:\Users\(usuario oculto)\App\a.exe" --ya"#,
            ),
            (
                r"c:\USERS\ANAPER~1\a.exe",
                r"c:\USERS\(usuario oculto)\a.exe",
            ),
            ("D:/Users/juan", "D:/Users/(usuario oculto)"),
            (r"C:\Users\Public\a.exe", r"C:\Users\Public\a.exe"),
            (r"C:\Users\", r"C:\Users\"),
            (r"C:\Superusers\x", r"C:\Superusers\x"),
        ] {
            assert_eq!(ocultar(ruta, "nadie", ["X-1"; 2]), esperada);
        }
    }

    #[test]
    fn los_identificadores_de_cuenta_se_ocultan() {
        assert_eq!(
            ocultar("Tarea S-1-5-21-111-222-333-1001.", "nadie", ["X-1"; 2]),
            "Tarea (cuenta oculta)."
        );
    }

    #[test]
    fn un_nombre_generico_no_arruina_las_frases_pero_en_la_ruta_se_oculta() {
        let texto = ocultar(r"Tu usuario: C:\Users\Usuario\a.exe", "Usuario", ["PC"; 2]);
        assert_eq!(texto, r"Tu usuario: C:\Users\(usuario oculto)\a.exe");
    }

    #[test]
    fn el_origen_de_una_entrada_de_arranque_queda_legible() {
        let control = ojo(
            Estado::Bien,
            "x",
            vec![Dato::new("Copia de este (registro, este usuario)", "a")],
        );
        let privacidad = Privacidad::Ocultar {
            usuario: Some("este"),
            equipo: Some("X-1"),
            equipo_corto: Some("X-1"),
        };
        assert!(informe(&[control], privacidad)
            .contains("  - Copia de (usuario oculto) (registro, este usuario): a\n"));
    }

    #[test]
    fn sin_ocultar_queda_todo_y_se_avisa() {
        let control = ojo(Estado::Bien, r"C:\Users\ana", Vec::new());
        let texto = informe(&[control], Privacidad::MostrarTodo);
        assert!(texto.contains(r"C:\Users\ana"));
        assert!(texto.contains("Sin ocultar nada"));
    }

    #[test]
    fn un_dato_con_saltos_de_linea_no_finge_otro_control() {
        let control = ojo(
            Estado::Mal,
            "x",
            vec![Dato::new("Programa", "a\r\n\nAntivirus: Bien")],
        );
        let texto = informe(&[control], Privacidad::MostrarTodo);
        assert!(!texto.lines().any(|l| l.starts_with("Antivirus")));
    }

    #[test]
    fn guarda_el_informe_tal_cual() {
        let carpeta = tempfile::tempdir().unwrap();
        let ruta = guardar(carpeta.path(), "Revisión: hoy\n").unwrap();
        assert_eq!(ruta, carpeta.path().join("Informe de Argos.txt"));
        assert_eq!(fs::read_to_string(ruta).unwrap(), "Revisión: hoy\n");
    }

    #[test]
    fn no_pisa_lo_que_ya_esta() {
        let carpeta = tempfile::tempdir().unwrap();
        let primero = guardar(carpeta.path(), "uno").unwrap();
        fs::create_dir(carpeta.path().join("Informe de Argos (2).txt")).unwrap();
        let tercero = guardar(carpeta.path(), "tres").unwrap();
        assert_eq!(tercero, carpeta.path().join("Informe de Argos (3).txt"));
        assert_eq!(fs::read_to_string(primero).unwrap(), "uno");
    }

    #[test]
    fn si_no_se_puede_escribir_no_queda_un_informe_cortado() {
        let carpeta = tempfile::tempdir().unwrap();
        let error = guardar_con(carpeta.path(), |archivo| {
            archivo.write_all(b"a medias")?;
            Err(io::Error::from(io::ErrorKind::StorageFull))
        })
        .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::StorageFull);
        assert_eq!(fs::read_dir(carpeta.path()).unwrap().count(), 0);
    }

    #[test]
    fn sin_la_carpeta_es_un_error_y_no_se_crea() {
        let carpeta = tempfile::tempdir().unwrap();
        let falta = carpeta.path().join("no está");
        let error = guardar(&falta, "x").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert!(!falta.exists());
    }

    #[test]
    fn con_demasiados_informes_se_dice() {
        let carpeta = tempfile::tempdir().unwrap();
        for _ in 0..MAXIMO_DE_COPIAS {
            guardar(carpeta.path(), "x").unwrap();
        }
        let error = guardar(carpeta.path(), "x").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
    }
}
