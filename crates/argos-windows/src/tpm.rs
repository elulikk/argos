//! Lee si hay un TPM, de qué versión y cómo está.
//! Fuente: TPM Base Services (`tbs.dll`): `Tbsi_GetDeviceInfo` y un `TPM2_GetCapability`, que solo pregunta.
//! No pide administrador. El armado del comando y la lectura de la respuesta viven en `argos-nucleo`.

use argos_nucleo::tpm::Lectura;

/// Pregunta a Windows por el TPM. Si no se puede ni saber si hay uno, devuelve el motivo, para mostrarlo como
/// «Desconocido».
#[cfg(windows)]
pub fn leer() -> Result<Lectura, String> {
    use argos_nucleo::tpm::Version;
    use windows::Win32::Foundation::TBS_E_TPM_NOT_FOUND;
    use windows::Win32::System::TpmBaseServices::{
        Tbsi_GetDeviceInfo, TPM_DEVICE_INFO, TPM_VERSION_12, TPM_VERSION_20,
    };

    let mut info = TPM_DEVICE_INFO::default();
    let tamano = u32::try_from(std::mem::size_of::<TPM_DEVICE_INFO>()).unwrap_or(16);
    // SAFETY: `info` es una variable propia, viva durante toda la llamada, y `tamano` es su tamaño exacto:
    // Windows no escribe más allá.
    let codigo = unsafe { Tbsi_GetDeviceInfo(tamano, std::ptr::from_mut(&mut info).cast()) };
    if hresult(codigo) == TBS_E_TPM_NOT_FOUND {
        return Ok(Lectura::SinTpm);
    }
    if codigo != 0 {
        let e = windows::core::Error::from(hresult(codigo));
        log::warn!("tpm: Tbsi_GetDeviceInfo falló ({e})");
        return Err(format!("No se pudo preguntar a Windows por el TPM: {e}"));
    }

    let version = match info.tpmVersion {
        TPM_VERSION_12 => Version::Tpm12,
        TPM_VERSION_20 => Version::Tpm20,
        otra => Version::Otra(otra),
    };
    let propiedades = if version == Version::Tpm20 {
        propiedades()
    } else {
        Err("Solo se le pregunta el estado a un TPM 2.0.".to_owned())
    };
    Ok(Lectura::Con {
        version,
        interfaz: info.tpmInterfaceType,
        propiedades,
    })
}

#[cfg(windows)]
const fn hresult(codigo: u32) -> windows::core::HRESULT {
    windows::core::HRESULT(codigo.cast_signed())
}

/// Abre una conexión con el TPM 2.0, le pregunta su estado y su fabricante, y la cierra.
#[cfg(windows)]
fn propiedades() -> Result<argos_nucleo::tpm::Propiedades, String> {
    use argos_nucleo::tpm::{
        comando_propiedades, estado_desde, fabricante_desde, leer_respuesta, Propiedades,
        PT_FABRICANTE, PT_PERMANENTE,
    };
    use windows::Win32::System::TpmBaseServices::{
        Tbsi_Context_Create, Tbsip_Context_Close, TBS_CONTEXT_PARAMS, TBS_CONTEXT_PARAMS2,
        TBS_CONTEXT_PARAMS2_0, TBS_CONTEXT_VERSION_TWO,
    };

    /// `includeTpm20` en el campo de bits de `TBS_CONTEXT_PARAMS2`.
    const INCLUIR_TPM20: u32 = 1 << 2;

    let parametros = TBS_CONTEXT_PARAMS2 {
        version: TBS_CONTEXT_VERSION_TWO,
        Anonymous: TBS_CONTEXT_PARAMS2_0 {
            asUINT32: INCLUIR_TPM20,
        },
    };
    let mut contexto: *mut core::ffi::c_void = std::ptr::null_mut();
    // SAFETY: `parametros` es un TBS_CONTEXT_PARAMS2 propio con version = 2, que es lo que la función espera
    // detrás del puntero a TBS_CONTEXT_PARAMS; `contexto` es una variable propia donde Windows deja el puntero.
    let codigo = unsafe {
        Tbsi_Context_Create(
            std::ptr::from_ref(&parametros).cast::<TBS_CONTEXT_PARAMS>(),
            &raw mut contexto,
        )
    };
    if codigo != 0 {
        let e = windows::core::Error::from(hresult(codigo));
        log::warn!("tpm: Tbsi_Context_Create falló ({e})");
        return Err(format!("No se pudo abrir una conexión con el TPM: {e}"));
    }

    let estado = enviar(contexto, &comando_propiedades(PT_PERMANENTE, 2))
        .and_then(|r| leer_respuesta(&r))
        .and_then(|pares| estado_desde(&pares));
    // El fabricante es solo para el detalle: si no contesta, no cambia el estado.
    let fabricante = enviar(contexto, &comando_propiedades(PT_FABRICANTE, 1))
        .and_then(|r| leer_respuesta(&r))
        .map_err(|e| log::warn!("tpm: no se pudo leer el fabricante ({e})"))
        .ok()
        .and_then(|pares| fabricante_desde(&pares));

    // SAFETY: `contexto` es el que abrió Tbsi_Context_Create más arriba y no se vuelve a usar después.
    let cierre = unsafe { Tbsip_Context_Close(contexto) };
    if cierre != 0 {
        log::warn!(
            "tpm: Tbsip_Context_Close falló ({})",
            windows::core::Error::from(hresult(cierre))
        );
    }

    let (permanente, arranque) = estado?;
    Ok(Propiedades {
        permanente,
        arranque,
        fabricante,
    })
}

/// Manda un comando al TPM y devuelve su respuesta tal cual.
#[cfg(windows)]
fn enviar(contexto: *mut core::ffi::c_void, comando: &[u8]) -> Result<Vec<u8>, String> {
    use windows::Win32::System::TpmBaseServices::{
        Tbsip_Submit_Command, TBS_COMMAND_LOCALITY_ZERO, TBS_COMMAND_PRIORITY_NORMAL,
    };

    let mut respuesta = vec![0u8; 4096];
    let mut largo = u32::try_from(respuesta.len()).unwrap_or(4096);
    // SAFETY: `contexto` está abierto; `respuesta` es un búfer propio de `largo` bytes, así el TPM no escribe
    // de más, y `largo` vuelve con lo que escribió.
    let codigo = unsafe {
        Tbsip_Submit_Command(
            contexto,
            TBS_COMMAND_LOCALITY_ZERO,
            TBS_COMMAND_PRIORITY_NORMAL,
            comando,
            respuesta.as_mut_ptr(),
            &raw mut largo,
        )
    };
    if codigo != 0 {
        let e = windows::core::Error::from(hresult(codigo));
        log::warn!("tpm: Tbsip_Submit_Command falló ({e})");
        return Err(format!("El TPM no contestó: {e}"));
    }
    respuesta.truncate(usize::try_from(largo).unwrap_or(0));
    Ok(respuesta)
}

/// Fuera de Windows no hay TPM que mirar.
#[cfg(not(windows))]
pub fn leer() -> Result<Lectura, String> {
    Err("El TPM solo se revisa en Windows.".to_owned())
}

#[cfg(test)]
mod pruebas {
    use argos_nucleo::control::revisar;
    use argos_nucleo::tpm::Tpm;

    /// Pregunta de verdad a Windows (solo lectura). Si algo falla, tiene que volver un motivo, no romperse.
    #[test]
    fn leer_no_se_rompe_y_siempre_da_una_respuesta() {
        let control = Tpm::new(super::leer);
        let revision = revisar(&control, std::time::SystemTime::now());
        println!(
            "estado leído: {:?} — {:?}",
            revision.estado, revision.detalle
        );
        assert!(!revision.explicacion.is_empty());
    }
}
