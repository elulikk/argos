//! Lee si la integridad de memoria y el arranque seguro están prendidos.
//! Fuente: el registro (`RegGetValueW`, solo lectura) y `GetFirmwareType`. No pide administrador.

use argos_nucleo::arranque::Lectura;

/// Lee la integridad de memoria, el firmware y el arranque seguro. Si todo falla, devuelve el motivo, para
/// mostrarlo como «Desconocido».
#[cfg(windows)]
pub fn leer() -> Result<Lectura, String> {
    use crate::registro::dword;

    const INTEGRIDAD: &str =
        r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity";
    const ARRANQUE_SEGURO: &str = r"SYSTEM\CurrentControlSet\Control\SecureBoot\State";

    let lectura = Lectura {
        integridad: dword(INTEGRIDAD, "Enabled"),
        firmware: firmware(),
        arranque_seguro: dword(ARRANQUE_SEGURO, "UEFISecureBootEnabled"),
    };
    if lectura.integridad.is_err() && lectura.firmware.is_err() && lectura.arranque_seguro.is_err()
    {
        return Err(format!(
            "No se pudo leer nada. {}",
            lectura.integridad.err().unwrap_or_default()
        ));
    }
    Ok(lectura)
}

/// Pregunta con qué firmware arrancó la PC.
#[cfg(windows)]
fn firmware() -> Result<argos_nucleo::arranque::Firmware, String> {
    use argos_nucleo::arranque::Firmware;
    use windows::Win32::System::SystemInformation::{
        FirmwareTypeBios, FirmwareTypeUefi, GetFirmwareType, FIRMWARE_TYPE,
    };

    let mut tipo = FIRMWARE_TYPE::default();
    // SAFETY: `tipo` es una variable propia, viva durante toda la llamada, del tipo que la función espera.
    unsafe { GetFirmwareType(&raw mut tipo) }.map_err(|e| {
        log::warn!("arranque: GetFirmwareType falló ({e})");
        format!("No se pudo saber con qué firmware arranca la PC: {e}")
    })?;
    Ok(if tipo == FirmwareTypeUefi {
        Firmware::Uefi
    } else if tipo == FirmwareTypeBios {
        Firmware::Bios
    } else {
        Firmware::Otro(u32::try_from(tipo.0).unwrap_or(u32::MAX))
    })
}

/// Fuera de Windows no hay nada de esto que mirar.
#[cfg(not(windows))]
pub fn leer() -> Result<Lectura, String> {
    Err("La integridad de memoria y el arranque seguro solo se revisan en Windows.".to_owned())
}

#[cfg(test)]
mod pruebas {
    use argos_nucleo::arranque::Arranque;
    use argos_nucleo::control::revisar;

    /// Pregunta de verdad a Windows (solo lectura). Si algo falla, tiene que volver un motivo, no romperse.
    #[test]
    fn leer_no_se_rompe_y_siempre_da_una_respuesta() {
        let control = Arranque::new(super::leer);
        let revision = revisar(&control, std::time::SystemTime::now());
        println!(
            "estado leído: {:?} — {:?}",
            revision.estado, revision.detalle
        );
        assert!(!revision.explicacion.is_empty());
    }
}
