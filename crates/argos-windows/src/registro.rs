//! Lectura de valores del registro, solo lectura, con `RegGetValueW`. La usan varios ojos.

use windows::core::PCWSTR;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD};

fn ancho(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Un valor de una clave: nombre, tipo (`REG_SZ`, `REG_BINARY`…) y los bytes tal cual.
pub(crate) struct Valor {
    pub nombre: String,
    pub tipo: u32,
    pub datos: Vec<u8>,
}

/// Todos los valores de `<raiz>\<clave>`, solo lectura. `Ok(None)` si la clave no existe.
pub(crate) fn valores(
    raiz: windows::Win32::System::Registry::HKEY,
    clave: &str,
) -> Result<Option<Vec<Valor>>, String> {
    use windows::Win32::Foundation::{ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumValueW, RegOpenKeyExW, HKEY, KEY_READ,
    };

    let clave_ancha = ancho(clave);
    let mut abierta = HKEY::default();
    // SAFETY: la cadena termina en cero y vive durante la llamada; `abierta` es una variable propia. Solo lectura.
    let codigo = unsafe {
        RegOpenKeyExW(
            raiz,
            PCWSTR(clave_ancha.as_ptr()),
            None,
            KEY_READ,
            &raw mut abierta,
        )
    };
    if codigo == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if codigo != ERROR_SUCCESS {
        let e = windows::core::Error::from(codigo.to_hresult());
        log::warn!("registro: no se pudo abrir {clave} ({e})");
        return Err(format!(r"No se pudo abrir {clave} del registro: {e}"));
    }

    let mut lista = Vec::new();
    let mut nombre = vec![0u16; 16_384];
    let mut datos = vec![0u8; 4_096];
    let mut indice = 0u32;
    let resultado = loop {
        let mut largo_nombre = u32::try_from(nombre.len()).unwrap_or(u32::MAX);
        let mut largo_datos = u32::try_from(datos.len()).unwrap_or(u32::MAX);
        let mut tipo = 0u32;
        // SAFETY: los dos buffers son propios y se pasa su tamaño real; Windows no escribe de más.
        let codigo = unsafe {
            RegEnumValueW(
                abierta,
                indice,
                Some(windows::core::PWSTR(nombre.as_mut_ptr())),
                &raw mut largo_nombre,
                None,
                Some(&raw mut tipo),
                Some(datos.as_mut_ptr()),
                Some(&raw mut largo_datos),
            )
        };
        if codigo == ERROR_NO_MORE_ITEMS {
            break Ok(Some(lista));
        }
        if codigo == ERROR_MORE_DATA {
            // El dato no entró: se agranda y se vuelve a pedir el mismo valor.
            let nuevo = usize::try_from(largo_datos)
                .unwrap_or(0)
                .max(datos.len() * 2);
            if nuevo > 1 << 20 {
                break Err(format!(
                    "Un valor de {clave} es demasiado grande para leerlo."
                ));
            }
            datos.resize(nuevo, 0);
            continue;
        }
        if codigo != ERROR_SUCCESS {
            let e = windows::core::Error::from(codigo.to_hresult());
            log::warn!("registro: no se pudo leer un valor de {clave} ({e})");
            break Err(format!("No se pudo leer {clave} del registro: {e}"));
        }
        let largo_nombre = usize::try_from(largo_nombre).unwrap_or(0);
        let largo_datos = usize::try_from(largo_datos).unwrap_or(0);
        lista.push(Valor {
            nombre: String::from_utf16_lossy(nombre.get(..largo_nombre).unwrap_or_default()),
            tipo,
            datos: datos.get(..largo_datos).unwrap_or_default().to_vec(),
        });
        indice += 1;
    };
    // SAFETY: cierra la clave abierta arriba, una sola vez.
    let cierre = unsafe { RegCloseKey(abierta) };
    if cierre != ERROR_SUCCESS {
        log::warn!("registro: no se pudo cerrar {clave} ({cierre:?})");
    }
    resultado
}

/// Un texto `REG_SZ` o `REG_EXPAND_SZ` como String, sin el cero del final.
pub(crate) fn texto(datos: &[u8]) -> String {
    let unidades: Vec<u16> = datos
        .as_chunks::<2>()
        .0
        .iter()
        .map(|par| u16::from_le_bytes(*par))
        .take_while(|&u| u != 0)
        .collect();
    String::from_utf16_lossy(&unidades)
}

/// Lee un DWORD de `HKEY_LOCAL_MACHINE\<clave>`. `Ok(None)` si la clave o el valor no existen.
pub(crate) fn dword(clave: &str, nombre: &str) -> Result<Option<u32>, String> {
    let clave_ancha = ancho(clave);
    let valor = ancho(nombre);
    let mut dato: u32 = 0;
    let mut largo = u32::try_from(std::mem::size_of::<u32>()).unwrap_or(4);
    // SAFETY: las dos cadenas terminan en cero y viven hasta el final de la llamada; `dato` es un u32 propio
    // y `largo` dice su tamaño, así Windows no escribe de más. RRF_RT_REG_DWORD rechaza cualquier otro tipo.
    let codigo = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(clave_ancha.as_ptr()),
            PCWSTR(valor.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(std::ptr::from_mut(&mut dato).cast()),
            Some(&mut largo),
        )
    };
    match codigo {
        ERROR_SUCCESS => Ok(Some(dato)),
        ERROR_FILE_NOT_FOUND => Ok(None),
        otro => {
            let e = windows::core::Error::from(otro.to_hresult());
            log::warn!("registro: no se pudo leer {nombre} de {clave} ({e})");
            Err(format!("No se pudo leer {nombre} del registro: {e}"))
        }
    }
}
