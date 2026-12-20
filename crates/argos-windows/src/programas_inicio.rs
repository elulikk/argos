//! Lee qué programas arrancan con Windows y verifica su firma digital.
//!
//! Fuentes, todas solo lectura y sin administrador:
//! - Registro: `Run` de este usuario, de todos (64 y 32 bits) y `StartupApproved` (lo que se apagó desde el
//!   Administrador de tareas).
//! - Las carpetas «Inicio» del usuario y de todos (`SHGetKnownFolderPath`); los accesos directos se abren con
//!   `IShellLinkW`.
//! - `WinVerifyTrust` para la firma: primero la que lleva el archivo y, si no tiene, la de los catálogos de
//!   Windows (así se firman muchos programas del propio Windows). Sin revisar revocaciones por internet: solo lo
//!   que Windows ya tiene guardado.

use argos_nucleo::programas_inicio::Lectura;

#[cfg(windows)]
mod real {
    use std::path::Path;

    use argos_nucleo::programas_inicio::{
        apagado_segun, argumentos, candidatos, objetivo, Entrada, Firma, Lectura, Objetivo, Origen,
    };
    use windows::core::{w, Interface, HSTRING, PCWSTR};
    use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    use crate::registro::{texto, valores};

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const RUN_32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
    const APROBADOS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

    const REG_SZ: u32 = 1;
    const REG_EXPAND_SZ: u32 = 2;

    pub fn leer() -> Result<Lectura, String> {
        let _com = crate::com::Com::iniciar()?;
        let mut lectura = Lectura::default();

        let registros: [(HKEY, &str, Origen, &str, &str); 3] = [
            (
                HKEY_CURRENT_USER,
                RUN,
                Origen::RegistroUsuario,
                "HKCU",
                "Run",
            ),
            (
                HKEY_LOCAL_MACHINE,
                RUN,
                Origen::RegistroEquipo,
                "HKLM",
                "Run",
            ),
            (
                HKEY_LOCAL_MACHINE,
                RUN_32,
                Origen::RegistroEquipo32,
                "HKLM",
                "Run32",
            ),
        ];
        for (raiz, clave, origen, raiz_texto, aprobado) in registros {
            match valores(raiz, clave) {
                Ok(Some(lista)) => {
                    let apagados = apagados(aprobado, &mut lectura.fallas);
                    for valor in lista {
                        if valor.tipo != REG_SZ && valor.tipo != REG_EXPAND_SZ {
                            continue;
                        }
                        let comando = texto(&valor.datos);
                        if comando.trim().is_empty() {
                            continue;
                        }
                        let apagado = apagados
                            .iter()
                            .any(|n| n.eq_ignore_ascii_case(&valor.nombre));
                        lectura
                            .entradas
                            .push(entrada(valor.nombre, origen, &comando, apagado));
                    }
                }
                Ok(None) => {}
                Err(motivo) => lectura
                    .fallas
                    .push(format!(r"{raiz_texto}\{clave}: {motivo}")),
            }
        }

        let apagados_carpeta = apagados("StartupFolder", &mut lectura.fallas);
        let carpetas = [
            (
                &windows::Win32::UI::Shell::FOLDERID_Startup,
                Origen::CarpetaUsuario,
            ),
            (
                &windows::Win32::UI::Shell::FOLDERID_CommonStartup,
                Origen::CarpetaEquipo,
            ),
        ];
        for (carpeta, origen) in carpetas {
            match carpeta_inicio(carpeta) {
                Ok(archivos) => {
                    for archivo in archivos {
                        let nombre = archivo
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        let apagado = apagados_carpeta
                            .iter()
                            .any(|n| n.eq_ignore_ascii_case(&nombre));
                        lectura
                            .entradas
                            .push(entrada_de_carpeta(nombre, origen, &archivo, apagado));
                    }
                }
                Err(motivo) => lectura.fallas.push(format!("{}: {motivo}", origen.texto())),
            }
        }

        if lectura.entradas.is_empty() && lectura.fallas.len() >= 5 {
            return Err(format!(
                "No se pudo leer ningún lugar de arranque. {}",
                lectura.fallas.first().cloned().unwrap_or_default()
            ));
        }
        Ok(lectura)
    }

    /// Los nombres apagados desde el Administrador de tareas, en `StartupApproved\<sub>` de los dos lados.
    fn apagados(sub: &str, fallas: &mut Vec<String>) -> Vec<String> {
        let clave = format!(r"{APROBADOS}\{sub}");
        let mut nombres = Vec::new();
        for (raiz, raiz_texto) in [(HKEY_CURRENT_USER, "HKCU"), (HKEY_LOCAL_MACHINE, "HKLM")] {
            match valores(raiz, &clave) {
                Ok(Some(lista)) => nombres.extend(
                    lista
                        .into_iter()
                        .filter(|v| apagado_segun(&v.datos))
                        .map(|v| v.nombre),
                ),
                Ok(None) => {}
                Err(motivo) => fallas.push(format!(r"{raiz_texto}\{clave}: {motivo}")),
            }
        }
        nombres
    }

    /// Arma una entrada a partir de un comando: busca el programa, decide qué revisar y verifica la firma.
    fn entrada(nombre: String, origen: Origen, comando: &str, apagado: bool) -> Entrada {
        let comando_expandido = expandir(comando);
        let (archivo, firma) = match programa(&comando_expandido) {
            Some((programa, tal_cual)) => {
                let args = argumentos(&comando_expandido, &tal_cual);
                revisar_objetivo(objetivo(&programa, args))
            }
            None => (None, Firma::NoExiste),
        };
        Entrada {
            nombre,
            origen,
            comando: comando.to_owned(),
            archivo,
            firma,
            apagado,
        }
    }

    fn entrada_de_carpeta(
        nombre: String,
        origen: Origen,
        archivo: &Path,
        apagado: bool,
    ) -> Entrada {
        let es_acceso = archivo
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
        if !es_acceso {
            let camino = archivo.to_string_lossy().into_owned();
            let (archivo, firma) = revisar_objetivo(objetivo(&camino, ""));
            return Entrada {
                nombre,
                origen,
                comando: camino,
                archivo,
                firma,
                apagado,
            };
        }
        match acceso_directo(archivo) {
            Ok((destino, args)) if !destino.is_empty() => {
                let comando = if args.is_empty() {
                    format!("\"{destino}\"")
                } else {
                    format!("\"{destino}\" {args}")
                };
                let mut e = entrada(nombre, origen, &comando, apagado);
                e.comando = comando;
                e
            }
            Ok(_) => Entrada {
                nombre,
                origen,
                comando: archivo.to_string_lossy().into_owned(),
                archivo: None,
                firma: Firma::NoSeSabe {
                    motivo: "el acceso directo no apunta a un archivo".to_owned(),
                },
                apagado,
            },
            Err(motivo) => Entrada {
                nombre,
                origen,
                comando: archivo.to_string_lossy().into_owned(),
                archivo: None,
                firma: Firma::NoSeSabe { motivo },
                apagado,
            },
        }
    }

    fn revisar_objetivo(objetivo: Objetivo) -> (Option<String>, Firma) {
        match objetivo {
            Objetivo::Script(interprete) => (None, Firma::Script { interprete }),
            Objetivo::Archivo(camino) => match resolver(&camino) {
                Some(camino) => {
                    let firma = crate::firma::verificar(&camino);
                    (Some(camino), firma)
                }
                None => (Some(camino), Firma::NoExiste),
            },
        }
    }

    /// El programa de un comando: (camino resuelto, cómo estaba escrito).
    fn programa(comando: &str) -> Option<(String, String)> {
        candidatos(comando)
            .into_iter()
            .find_map(|c| resolver(&c).map(|resuelto| (resuelto, c)))
    }

    /// Un camino existente para lo escrito: tal cual, con `.exe` o buscado en las carpetas de Windows.
    fn resolver(camino: &str) -> Option<String> {
        let camino = camino.trim();
        if camino.is_empty() {
            return None;
        }
        let tiene_carpeta = camino.contains('\\') || camino.contains('/');
        if tiene_carpeta {
            if Path::new(camino).is_file() {
                return Some(camino.to_owned());
            }
            let con_exe = format!("{camino}.exe");
            return Path::new(&con_exe).is_file().then_some(con_exe);
        }
        buscar(camino)
    }

    /// `SearchPathW`: busca un nombre suelto como lo haría Windows al arrancarlo.
    fn buscar(nombre: &str) -> Option<String> {
        use windows::Win32::Storage::FileSystem::SearchPathW;
        let nombre = HSTRING::from(nombre);
        let mut buffer = vec![0u16; 1024];
        // SAFETY: `nombre` vive durante la llamada; el buffer es propio y se pasa su largo real.
        let largo =
            unsafe { SearchPathW(PCWSTR::null(), &nombre, w!(".exe"), Some(&mut buffer), None) }
                as usize;
        if largo == 0 || largo >= buffer.len() {
            return None;
        }
        Some(String::from_utf16_lossy(
            buffer.get(..largo).unwrap_or_default(),
        ))
    }

    /// Expande `%ProgramFiles%` y parecidos.
    fn expandir(texto: &str) -> String {
        use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
        if !texto.contains('%') {
            return texto.to_owned();
        }
        let fuente = HSTRING::from(texto);
        let mut buffer = vec![0u16; 4096];
        // SAFETY: `fuente` vive durante la llamada; el buffer es propio y se pasa su largo real.
        let largo = unsafe { ExpandEnvironmentStringsW(&fuente, Some(&mut buffer)) } as usize;
        if largo == 0 || largo > buffer.len() {
            log::warn!("programas-inicio: no se pudo expandir un comando");
            return texto.to_owned();
        }
        // `largo` cuenta el cero final.
        String::from_utf16_lossy(buffer.get(..largo.saturating_sub(1)).unwrap_or_default())
    }

    /// Los archivos de una carpeta «Inicio», sin `desktop.ini`.
    fn carpeta_inicio(id: &windows::core::GUID) -> Result<Vec<std::path::PathBuf>, String> {
        use windows::Win32::System::Com::CoTaskMemFree;
        use windows::Win32::UI::Shell::{SHGetKnownFolderPath, KF_FLAG_DEFAULT};

        // SAFETY: `id` apunta a un GUID constante; no se pasa token (el usuario actual).
        let camino = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) }.map_err(|e| {
            log::warn!("programas-inicio: SHGetKnownFolderPath falló ({e})");
            format!("No se pudo saber dónde está la carpeta Inicio: {e}")
        })?;
        // SAFETY: Windows devolvió una cadena válida terminada en cero; se copia y después se libera una vez.
        let texto = unsafe { camino.to_string() };
        // SAFETY: libera la memoria que reservó SHGetKnownFolderPath, como pide su documentación.
        unsafe { CoTaskMemFree(Some(camino.as_ptr().cast())) };
        let texto =
            texto.map_err(|e| format!("La carpeta Inicio tiene un nombre ilegible: {e}"))?;

        let lista = match std::fs::read_dir(&texto) {
            Ok(lista) => lista,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => {
                log::warn!("programas-inicio: no se pudo abrir la carpeta Inicio ({e})");
                return Err(format!("No se pudo abrir la carpeta Inicio: {e}"));
            }
        };
        let mut archivos = Vec::new();
        for item in lista {
            match item {
                Ok(item) => {
                    let camino = item.path();
                    let es_ini = camino
                        .file_name()
                        .is_some_and(|n| n.eq_ignore_ascii_case("desktop.ini"));
                    if camino.is_file() && !es_ini {
                        archivos.push(camino);
                    }
                }
                Err(e) => {
                    log::warn!("programas-inicio: no se pudo leer un archivo de Inicio ({e})")
                }
            }
        }
        archivos.sort();
        Ok(archivos)
    }

    /// A dónde apunta un acceso directo y con qué argumentos.
    fn acceso_directo(archivo: &Path) -> Result<(String, String), String> {
        use windows::Win32::System::Com::{
            CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ,
        };
        use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

        let fallo = |que: &str, e: windows::core::Error| {
            log::warn!("programas-inicio: {que} falló ({e})");
            format!("No se pudo abrir el acceso directo: {e}")
        };
        // SAFETY: crea el objeto ShellLink de Windows; no se pasa agregador.
        let enlace: IShellLinkW =
            unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }
                .map_err(|e| fallo("CoCreateInstance(ShellLink)", e))?;
        let persistente: IPersistFile = enlace.cast().map_err(|e| fallo("IPersistFile", e))?;
        let ruta = HSTRING::from(archivo.as_os_str());
        // SAFETY: `ruta` vive durante la llamada; se abre solo para leer.
        unsafe { persistente.Load(&ruta, STGM_READ) }.map_err(|e| fallo("Load", e))?;

        let mut destino = vec![0u16; 1024];
        // SAFETY: el buffer es propio y se pasa como slice con su largo; no se pide WIN32_FIND_DATA.
        unsafe { enlace.GetPath(&mut destino, std::ptr::null_mut(), 0) }
            .map_err(|e| fallo("GetPath", e))?;
        let mut args = vec![0u16; 2048];
        // SAFETY: igual que arriba.
        unsafe { enlace.GetArguments(&mut args) }.map_err(|e| fallo("GetArguments", e))?;
        Ok((hasta_cero(&destino), hasta_cero(&args)))
    }

    fn hasta_cero(buffer: &[u16]) -> String {
        let fin = buffer.iter().position(|&u| u == 0).unwrap_or(buffer.len());
        String::from_utf16_lossy(buffer.get(..fin).unwrap_or_default())
    }
}

/// Lee los programas que arrancan con Windows y sus firmas.
#[cfg(windows)]
pub fn leer() -> Result<Lectura, String> {
    real::leer()
}

/// Fuera de Windows no hay nada de esto que mirar.
#[cfg(not(windows))]
pub fn leer() -> Result<Lectura, String> {
    Err("Los programas que arrancan con Windows solo se revisan en Windows.".to_owned())
}

#[cfg(test)]
mod pruebas {
    use argos_nucleo::control::revisar;
    use argos_nucleo::programas_inicio::ProgramasInicio;

    /// Pregunta de verdad a Windows (solo lectura). Si algo falla, tiene que volver un motivo, no romperse.
    #[test]
    fn leer_no_se_rompe_y_siempre_da_una_respuesta() {
        let inicio = std::time::Instant::now();
        if let Ok(lectura) = super::leer() {
            for entrada in &lectura.entradas {
                println!("{} → {:?}", entrada.nombre, entrada.firma);
            }
            println!("fallas: {:?}", lectura.fallas);
        }
        let control = ProgramasInicio::new(super::leer);
        let revision = revisar(&control, std::time::SystemTime::now());
        println!(
            "estado leído: {:?} — {} ({:?})",
            revision.estado,
            revision.explicacion,
            inicio.elapsed()
        );
        assert!(!revision.explicacion.is_empty());
    }
}
