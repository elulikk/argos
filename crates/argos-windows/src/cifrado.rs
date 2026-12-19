//! Lee si el disco de Windows está cifrado con BitLocker.
//! Fuente: la propiedad del Shell `System.Volume.BitLockerProtection` de la unidad donde está Windows (la misma
//! que usa el Explorador para el candado). No pide administrador; WMI (`Win32_EncryptableVolume`) sí lo pediría.

use argos_nucleo::cifrado::Lectura;

/// Lee el estado de BitLocker de la unidad de Windows. Si no se sabe ni qué unidad es, devuelve el motivo, para
/// mostrarlo como «Desconocido».
#[cfg(windows)]
pub fn leer() -> Result<Lectura, String> {
    let unidad = unidad_de_windows()?;
    let proteccion = proteccion(&unidad);
    Ok(Lectura { unidad, proteccion })
}

/// La raíz de la unidad donde está Windows, como `C:\`.
#[cfg(windows)]
fn unidad_de_windows() -> Result<String, String> {
    use windows::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;

    let mut buffer = [0u16; 260];
    // SAFETY: el buffer es propio y la función recibe su largo real; escribe como mucho eso.
    let largo = unsafe { GetSystemWindowsDirectoryW(Some(&mut buffer)) } as usize;
    if largo == 0 || largo >= buffer.len() {
        let error = windows::core::Error::from_thread();
        log::warn!("cifrado: GetSystemWindowsDirectoryW falló ({error})");
        return Err(format!(
            "No se pudo saber en qué disco está Windows: {error}"
        ));
    }
    let carpeta = String::from_utf16_lossy(buffer.get(..largo).unwrap_or_default());
    match carpeta.get(..2) {
        Some(letra) if letra.ends_with(':') => Ok(format!(r"{letra}\")),
        _ => Err(format!(
            "Windows está en una carpeta que no empieza con una letra de unidad ({carpeta})."
        )),
    }
}

/// Pide al Shell `System.Volume.BitLockerProtection` de la unidad. `Ok(None)` si vino vacío.
#[cfg(windows)]
fn proteccion(unidad: &str) -> Result<Option<i32>, String> {
    use windows::core::{w, HSTRING};
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToInt32};
    use windows::Win32::System::Variant::VT_EMPTY;
    use windows::Win32::UI::Shell::PropertiesSystem::PSGetPropertyKeyFromName;
    use windows::Win32::UI::Shell::{IShellItem2, SHCreateItemFromParsingName};

    let _com = crate::com::Com::iniciar()?;

    let mut clave = PROPERTYKEY::default();
    // SAFETY: el nombre es un literal UTF-16 terminado en cero y `clave` es una variable propia viva en la llamada.
    unsafe { PSGetPropertyKeyFromName(w!("System.Volume.BitLockerProtection"), &raw mut clave) }
        .map_err(|e| {
            log::warn!("cifrado: PSGetPropertyKeyFromName falló ({e})");
            format!("Este Windows no conoce la propiedad del estado de BitLocker: {e}")
        })?;

    let ruta = HSTRING::from(unidad);
    // SAFETY: `ruta` vive durante toda la llamada; no se pasa contexto de enlace.
    let item: IShellItem2 = unsafe { SHCreateItemFromParsingName(&ruta, None) }.map_err(|e| {
        log::warn!("cifrado: SHCreateItemFromParsingName({unidad}) falló ({e})");
        format!("No se pudo abrir la unidad {unidad} para preguntar por BitLocker: {e}")
    })?;

    // SAFETY: `clave` es una PROPERTYKEY válida obtenida arriba; el valor devuelto es nuestro y se libera abajo.
    let mut valor = unsafe { item.GetProperty(&raw const clave) }.map_err(|e| {
        log::warn!("cifrado: GetProperty falló ({e})");
        format!("No se pudo leer el estado de BitLocker de {unidad}: {e}")
    })?;

    // SAFETY: leer el tipo de un PROPVARIANT inicializado por Windows es siempre válido.
    let vacio = unsafe { valor.Anonymous.Anonymous.vt } == VT_EMPTY;
    let resultado = if vacio {
        Ok(None)
    } else {
        // SAFETY: `valor` es un PROPVARIANT válido devuelto por GetProperty.
        unsafe { PropVariantToInt32(&raw const valor) }
            .map(Some)
            .map_err(|e| {
                log::warn!("cifrado: el estado de BitLocker no es un número ({e})");
                format!("El estado de BitLocker de {unidad} vino en un formato que Argos no espera: {e}")
            })
    };
    // SAFETY: libera lo que GetProperty reservó en `valor`; no se vuelve a usar después.
    if let Err(e) = unsafe { PropVariantClear(&raw mut valor) } {
        log::warn!("cifrado: PropVariantClear falló ({e})");
    }
    resultado
}

/// Fuera de Windows no hay BitLocker que mirar.
#[cfg(not(windows))]
pub fn leer() -> Result<Lectura, String> {
    Err("El cifrado del disco solo se revisa en Windows.".to_owned())
}

#[cfg(test)]
mod pruebas {
    use argos_nucleo::cifrado::Cifrado;
    use argos_nucleo::control::revisar;

    /// Pregunta de verdad a Windows (solo lectura). Si algo falla, tiene que volver un motivo, no romperse.
    #[test]
    fn leer_no_se_rompe_y_siempre_da_una_respuesta() {
        let control = Cifrado::new(super::leer);
        let revision = revisar(&control, std::time::SystemTime::now());
        println!(
            "estado leído: {:?} — {:?}",
            revision.estado, revision.detalle
        );
        assert!(!revision.explicacion.is_empty());
    }
}
