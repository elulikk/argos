//! Verifica la firma digital (Authenticode) de un archivo con `WinVerifyTrust`, sin mostrar nada en pantalla y sin
//! ir a internet a buscar revocaciones: se usa solo lo que Windows ya tiene guardado.
//!
//! Primero se mira la firma que lleva el archivo adentro. Si no tiene, se busca en los catálogos de Windows: así
//! están firmados muchos programas del propio Windows, que si no parecerían «sin firma».

use argos_nucleo::programas_inicio::Firma;

use windows::core::{GUID, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::{
    CERT_E_CHAINING, CERT_E_EXPIRED, CERT_E_REVOKED, CERT_E_UNTRUSTEDROOT, CRYPT_E_FILE_ERROR,
    HANDLE, HWND, TRUST_E_BAD_DIGEST, TRUST_E_EXPLICIT_DISTRUST, TRUST_E_NOSIGNATURE,
    TRUST_E_PROVIDER_UNKNOWN, TRUST_E_SUBJECT_FORM_UNKNOWN, TRUST_E_TIME_STAMP,
};
use windows::Win32::Security::WinTrust::{
    WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData, WinVerifyTrust,
    WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_CATALOG_INFO, WINTRUST_DATA, WINTRUST_DATA_0,
    WINTRUST_FILE_INFO, WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_CATALOG, WTD_CHOICE_FILE,
    WTD_REVOCATION_CHECK_NONE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY,
    WTD_UI_NONE,
};

/// Verifica la firma de `camino`.
pub(crate) fn verificar(camino: &str) -> Firma {
    let ruta = HSTRING::from(camino);
    let mut archivo = WINTRUST_FILE_INFO {
        cbStruct: tamano::<WINTRUST_FILE_INFO>(),
        pcwszFilePath: PCWSTR(ruta.as_ptr()),
        ..Default::default()
    };
    let datos = WINTRUST_DATA {
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 {
            pFile: &raw mut archivo,
        },
        ..base()
    };
    let (codigo, firmante) = confiar(datos);
    match interpretar(codigo, firmante) {
        Firma::SinFirma => match por_catalogo(camino) {
            Ok(Some(firma)) => firma,
            Ok(None) => Firma::SinFirma,
            Err(motivo) => Firma::NoSeSabe { motivo },
        },
        otra => otra,
    }
}

fn tamano<T>() -> u32 {
    u32::try_from(std::mem::size_of::<T>()).unwrap_or(u32::MAX)
}

/// Lo común a las dos formas de preguntar: sin pantalla, sin revocaciones por internet, guardando el estado para
/// poder leer quién firmó.
fn base() -> WINTRUST_DATA {
    WINTRUST_DATA {
        cbStruct: tamano::<WINTRUST_DATA>(),
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL | WTD_REVOCATION_CHECK_NONE,
        ..Default::default()
    }
}

/// Llama a `WinVerifyTrust`, lee el firmante si salió bien y cierra el estado.
fn confiar(mut datos: WINTRUST_DATA) -> (HRESULT, Option<String>) {
    let mut accion: GUID = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    // SAFETY: `datos` y lo que apunta (`WINTRUST_FILE_INFO` o `WINTRUST_CATALOG_INFO` y sus cadenas) viven en el
    // que llama hasta que termina esta función; sin ventana (`WTD_UI_NONE`).
    let codigo = HRESULT(unsafe {
        WinVerifyTrust(HWND::default(), &raw mut accion, (&raw mut datos).cast())
    });
    let firmante = if codigo.is_ok() {
        firmante(datos.hWVTStateData)
    } else {
        None
    };
    datos.dwStateAction = WTD_STATEACTION_CLOSE;
    // SAFETY: cierra el estado que dejó la llamada anterior, con los mismos datos.
    let cierre =
        unsafe { WinVerifyTrust(HWND::default(), &raw mut accion, (&raw mut datos).cast()) };
    if cierre != 0 {
        log::warn!("firma: no se pudo cerrar el estado de WinVerifyTrust ({cierre:#x})");
    }
    (codigo, firmante)
}

/// El nombre del certificado que firmó, del estado que guardó `WinVerifyTrust`.
fn firmante(estado: HANDLE) -> Option<String> {
    use windows::Win32::Security::Cryptography::{
        CertGetNameStringW, CERT_NAME_SIMPLE_DISPLAY_TYPE,
    };

    // SAFETY: `estado` es el que devolvió una verificación exitosa y todavía no se cerró.
    let proveedor = unsafe { WTHelperProvDataFromStateData(estado) };
    if proveedor.is_null() {
        return None;
    }
    // SAFETY: `proveedor` no es nulo y sigue vivo mientras no se cierre el estado.
    let firmante = unsafe { WTHelperGetProvSignerFromChain(proveedor, 0, false, 0) };
    if firmante.is_null() {
        return None;
    }
    // SAFETY: `firmante` no es nulo; se lee su cadena de certificados sin cambiarla.
    let (cantidad, cadena) = unsafe { ((*firmante).csCertChain, (*firmante).pasCertChain) };
    if cantidad == 0 || cadena.is_null() {
        return None;
    }
    // SAFETY: hay al menos un certificado en la cadena; el primero es el de quien firmó.
    let certificado = unsafe { (*cadena).pCert };
    if certificado.is_null() {
        return None;
    }
    let mut buffer = vec![0u16; 512];
    // SAFETY: el certificado es válido mientras el estado esté abierto; el buffer es propio, con su largo.
    let largo = unsafe {
        CertGetNameStringW(
            certificado,
            CERT_NAME_SIMPLE_DISPLAY_TYPE,
            0,
            None,
            Some(&mut buffer),
        )
    } as usize;
    // `largo` cuenta el cero final; 1 es una cadena vacía.
    if largo <= 1 {
        return None;
    }
    Some(String::from_utf16_lossy(
        buffer.get(..largo - 1).unwrap_or_default(),
    ))
}

/// Qué quiere decir lo que contestó `WinVerifyTrust`.
fn interpretar(codigo: HRESULT, firmante: Option<String>) -> Firma {
    if codigo.is_ok() {
        return Firma::Valida { firmante };
    }
    match codigo {
        c if c == TRUST_E_NOSIGNATURE
            || c == TRUST_E_SUBJECT_FORM_UNKNOWN
            || c == TRUST_E_PROVIDER_UNKNOWN =>
        {
            Firma::SinFirma
        }
        c if c == TRUST_E_BAD_DIGEST => Firma::Rota {
            motivo: "el archivo cambió después de firmarse".to_owned(),
        },
        c if c == TRUST_E_EXPLICIT_DISTRUST => Firma::Rota {
            motivo: "el certificado está bloqueado".to_owned(),
        },
        c if c == CERT_E_REVOKED => Firma::Rota {
            motivo: "el certificado fue anulado".to_owned(),
        },
        c if c == CERT_E_EXPIRED || c == TRUST_E_TIME_STAMP => Firma::NoConfiable {
            motivo: "el certificado venció".to_owned(),
        },
        c if c == CERT_E_UNTRUSTEDROOT || c == CERT_E_CHAINING => Firma::NoConfiable {
            motivo: "lo firmó una autoridad que Windows no reconoce".to_owned(),
        },
        c if c == CRYPT_E_FILE_ERROR => Firma::NoSeSabe {
            motivo: "no se pudo abrir el archivo".to_owned(),
        },
        otro => {
            log::warn!("firma: WinVerifyTrust devolvió {:#010x}", otro.0);
            Firma::NoSeSabe {
                motivo: format!("Windows contestó {:#010x}", otro.0),
            }
        }
    }
}

/// Busca el archivo en los catálogos de Windows. `Ok(None)` si no está en ninguno.
fn por_catalogo(camino: &str) -> Result<Option<Firma>, String> {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Security::Cryptography::Catalog::{
        CryptCATAdminAcquireContext2, CryptCATAdminCalcHashFromFileHandle2,
        CryptCATAdminEnumCatalogFromHash, CryptCATAdminReleaseCatalogContext,
        CryptCATAdminReleaseContext, CryptCATCatalogInfoFromContext, CATALOG_INFO,
    };

    let archivo = std::fs::File::open(camino).map_err(|e| {
        log::warn!("firma: no se pudo abrir el archivo para buscarlo en los catálogos ({e})");
        format!("no se pudo abrir el archivo: {e}")
    })?;
    let manija = HANDLE(archivo.as_raw_handle());

    // Los catálogos nuevos usan SHA256; los viejos, SHA1.
    for algoritmo in [windows::core::w!("SHA256"), windows::core::w!("SHA1")] {
        let mut admin: isize = 0;
        // SAFETY: `admin` es una variable propia; el nombre del algoritmo es un literal terminado en cero.
        if let Err(e) =
            unsafe { CryptCATAdminAcquireContext2(&raw mut admin, None, algoritmo, None, None) }
        {
            log::warn!("firma: CryptCATAdminAcquireContext2 falló ({e})");
            continue;
        }
        let resultado = (|| {
            let mut largo = 0u32;
            // SAFETY: primera llamada solo para saber el largo del hash; `largo` es propio.
            unsafe {
                CryptCATAdminCalcHashFromFileHandle2(admin, manija, &raw mut largo, None, None)
            }
            .map_err(|e| format!("no se pudo calcular el hash: {e}"))?;
            let mut hash = vec![0u8; usize::try_from(largo).unwrap_or(0)];
            // SAFETY: el buffer tiene el largo que pidió Windows; la manija del archivo sigue abierta.
            unsafe {
                CryptCATAdminCalcHashFromFileHandle2(
                    admin,
                    manija,
                    &raw mut largo,
                    Some(hash.as_mut_ptr()),
                    None,
                )
            }
            .map_err(|e| format!("no se pudo calcular el hash: {e}"))?;

            // SAFETY: `hash` está completo; se busca el primer catálogo que lo contenga.
            let catalogo = unsafe { CryptCATAdminEnumCatalogFromHash(admin, &hash, None, None) };
            if catalogo == 0 {
                return Ok(None);
            }
            let mut info = CATALOG_INFO {
                cbStruct: tamano::<CATALOG_INFO>(),
                ..Default::default()
            };
            // SAFETY: `catalogo` es un contexto válido recién devuelto; `info` es propio.
            let leido = unsafe { CryptCATCatalogInfoFromContext(catalogo, &raw mut info, 0) };
            let firma = match leido {
                Ok(()) => {
                    let etiqueta: String = hash.iter().map(|b| format!("{b:02X}")).collect();
                    let etiqueta = HSTRING::from(etiqueta);
                    let ruta = HSTRING::from(camino);
                    let mut datos_catalogo = WINTRUST_CATALOG_INFO {
                        cbStruct: tamano::<WINTRUST_CATALOG_INFO>(),
                        pcwszCatalogFilePath: PCWSTR(info.wszCatalogFile.as_ptr()),
                        pcwszMemberTag: PCWSTR(etiqueta.as_ptr()),
                        pcwszMemberFilePath: PCWSTR(ruta.as_ptr()),
                        hMemberFile: manija,
                        pbCalculatedFileHash: hash.as_mut_ptr(),
                        cbCalculatedFileHash: largo,
                        hCatAdmin: admin,
                        ..Default::default()
                    };
                    let datos = WINTRUST_DATA {
                        dwUnionChoice: WTD_CHOICE_CATALOG,
                        Anonymous: WINTRUST_DATA_0 {
                            pCatalog: &raw mut datos_catalogo,
                        },
                        ..base()
                    };
                    let (codigo, firmante) = confiar(datos);
                    Ok(Some(interpretar(codigo, firmante)))
                }
                Err(e) => Err(format!("no se pudo leer el catálogo: {e}")),
            };
            // SAFETY: libera el contexto del catálogo que devolvió EnumCatalogFromHash, una vez.
            if !unsafe { CryptCATAdminReleaseCatalogContext(admin, catalogo, 0) }.as_bool() {
                log::warn!("firma: no se pudo liberar el contexto del catálogo");
            }
            firma
        })();
        // SAFETY: libera el contexto que se adquirió arriba, una vez.
        if !unsafe { CryptCATAdminReleaseContext(admin, 0) }.as_bool() {
            log::warn!("firma: no se pudo liberar el contexto de catálogos");
        }
        match resultado {
            Ok(None) => continue,
            otro => return otro,
        }
    }
    drop(archivo);
    Ok(None)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn temporal(nombre: &str, bytes: &[u8]) -> std::path::PathBuf {
        let camino =
            std::env::temp_dir().join(format!("argos-prueba-{}-{nombre}", std::process::id()));
        std::fs::write(&camino, bytes).unwrap();
        camino
    }

    #[test]
    fn un_archivo_sin_firma_es_sin_firma() {
        let camino = temporal("sin-firma.exe", b"MZ esto no es un programa firmado");
        let firma = verificar(&camino.to_string_lossy());
        std::fs::remove_file(&camino).unwrap();
        assert_eq!(firma, Firma::SinFirma);
    }

    /// Copia un programa con firma propia, le cambia un byte del medio y la firma tiene que salir rota.
    #[test]
    fn un_programa_firmado_y_modificado_tiene_la_firma_rota() {
        let original = [
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\Microsoft OneDrive\OneDrive.exe",
            r"C:\Program Files\Windows Defender\MpCmdRun.exe",
            r"C:\Windows\explorer.exe",
        ]
        .into_iter()
        .find(|c| {
            std::path::Path::new(c).is_file()
                && matches!(verificar_sin_catalogo(c), Firma::Valida { .. })
        });
        let Some(original) = original else {
            println!("no hay en esta PC un programa con firma propia para la prueba");
            return;
        };
        let mut bytes = std::fs::read(original).unwrap();
        let medio = bytes.len() / 2;
        bytes[medio] ^= 0xFF;
        let camino = temporal("modificado.exe", &bytes);
        let firma = verificar(&camino.to_string_lossy());
        std::fs::remove_file(&camino).unwrap();
        assert!(matches!(firma, Firma::Rota { .. }), "{original}: {firma:?}");
    }

    fn verificar_sin_catalogo(camino: &str) -> Firma {
        let ruta = HSTRING::from(camino);
        let mut archivo = WINTRUST_FILE_INFO {
            cbStruct: tamano::<WINTRUST_FILE_INFO>(),
            pcwszFilePath: PCWSTR(ruta.as_ptr()),
            ..Default::default()
        };
        let datos = WINTRUST_DATA {
            dwUnionChoice: WTD_CHOICE_FILE,
            Anonymous: WINTRUST_DATA_0 {
                pFile: &raw mut archivo,
            },
            ..base()
        };
        let (codigo, firmante) = confiar(datos);
        interpretar(codigo, firmante)
    }
}
