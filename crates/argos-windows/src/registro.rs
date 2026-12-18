//! Lectura de valores del registro, solo lectura, con `RegGetValueW`. La usan varios ojos.

use windows::core::PCWSTR;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD};

fn ancho(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain(std::iter::once(0)).collect()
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
