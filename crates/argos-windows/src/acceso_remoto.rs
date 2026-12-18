//! Lee si Escritorio remoto acepta conexiones y si SMBv1 está instalado.
//! Fuente: el registro (`RegGetValueW`, solo lectura). No pide administrador.

use argos_nucleo::acceso_remoto::Lectura;

/// Lee Escritorio remoto y SMBv1. Si algo falla, devuelve el motivo, para mostrarlo como «Desconocido».
#[cfg(windows)]
pub fn leer() -> Result<Lectura, String> {
    use crate::registro::dword;

    const SISTEMA: &str = r"SYSTEM\CurrentControlSet\Control\Terminal Server";
    const CONEXION: &str = r"SYSTEM\CurrentControlSet\Control\Terminal Server\WinStations\RDP-Tcp";
    const DIRECTIVA: &str = r"SOFTWARE\Policies\Microsoft\Windows NT\Terminal Services";
    const SERVIDOR_SMB1: &str = r"SYSTEM\CurrentControlSet\Services\srv";
    const SERVIDOR: &str = r"SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters";
    const CLIENTE_SMB1: &str = r"SYSTEM\CurrentControlSet\Services\mrxsmb10";

    let lectura = Lectura {
        remoto_directiva: dword(DIRECTIVA, "fDenyTSConnections"),
        remoto_sistema: dword(SISTEMA, "fDenyTSConnections"),
        identificacion_directiva: dword(DIRECTIVA, "UserAuthentication"),
        identificacion_sistema: dword(CONEXION, "UserAuthentication"),
        smb1_servidor_driver: dword(SERVIDOR_SMB1, "Start"),
        smb1_servidor_opcion: dword(SERVIDOR, "SMB1"),
        smb1_cliente_driver: dword(CLIENTE_SMB1, "Start"),
    };
    let partes = [
        &lectura.remoto_directiva,
        &lectura.remoto_sistema,
        &lectura.identificacion_directiva,
        &lectura.identificacion_sistema,
        &lectura.smb1_servidor_driver,
        &lectura.smb1_servidor_opcion,
        &lectura.smb1_cliente_driver,
    ];
    if partes.iter().all(|p| p.is_err()) {
        return Err(format!(
            "No se pudo leer nada del registro. {}",
            lectura.remoto_sistema.err().unwrap_or_default()
        ));
    }
    Ok(lectura)
}

/// Fuera de Windows no hay Escritorio remoto ni SMBv1 que mirar.
#[cfg(not(windows))]
pub fn leer() -> Result<Lectura, String> {
    Err("Escritorio remoto y SMBv1 solo se revisan en Windows.".to_owned())
}

#[cfg(test)]
mod pruebas {
    use argos_nucleo::acceso_remoto::AccesoRemoto;
    use argos_nucleo::control::revisar;

    /// Pregunta de verdad a Windows (solo lectura). Si algo falla, tiene que volver un motivo, no romperse.
    #[test]
    fn leer_no_se_rompe_y_siempre_da_una_respuesta() {
        let control = AccesoRemoto::new(super::leer);
        let revision = revisar(&control, std::time::SystemTime::now());
        println!(
            "estado leído: {:?} — {:?}",
            revision.estado, revision.detalle
        );
        assert!(!revision.explicacion.is_empty());
    }
}
