//! Lee el nombre del usuario y los de la PC, para poder ocultarlos en el informe.
//! Fuente: `GetUserNameW` y `GetComputerNameExW`. No pide administrador.
//!
//! Los nombres no se escriben nunca en el registro: ahí solo queda si algo no se pudo leer.

/// Cómo se llaman el usuario y la PC. Cada uno trae su motivo si no se pudo leer, para que el informe no diga
/// que ocultó un nombre que no conoce.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nombres {
    pub usuario: Result<String, String>,
    /// El nombre completo de la PC.
    pub equipo: Result<String, String>,
    /// El nombre de red viejo (NetBIOS): se corta a 15 letras, y es el que aparece en «PC\usuario».
    pub equipo_corto: Result<String, String>,
}

/// Pregunta a Windows los tres nombres.
#[cfg(windows)]
pub fn leer() -> Nombres {
    use windows::Win32::System::SystemInformation::{
        ComputerNamePhysicalDnsHostname, ComputerNamePhysicalNetBIOS,
    };

    Nombres {
        usuario: usuario(),
        equipo: equipo(ComputerNamePhysicalDnsHostname),
        equipo_corto: equipo(ComputerNamePhysicalNetBIOS),
    }
}

/// Alcanza de sobra: un usuario tiene hasta 256 letras y el nombre de una PC, hasta 63.
#[cfg(windows)]
const LARGO: u32 = 257;

#[cfg(windows)]
fn usuario() -> Result<String, String> {
    use windows::core::PWSTR;
    use windows::Win32::System::WindowsProgramming::GetUserNameW;

    let mut letras = [0u16; LARGO as usize];
    let mut largo = LARGO;
    // SAFETY: `letras` es un búfer propio de `LARGO` letras y `largo` dice justamente eso, así Windows no
    // escribe de más. Los dos viven durante toda la llamada.
    let respuesta = unsafe {
        GetUserNameW(
            Some(PWSTR(letras.as_mut_ptr())),
            std::ptr::from_mut(&mut largo),
        )
    };
    interpretar(respuesta, &letras, "tu usuario")
}

#[cfg(windows)]
fn equipo(
    cual: windows::Win32::System::SystemInformation::COMPUTER_NAME_FORMAT,
) -> Result<String, String> {
    use windows::core::PWSTR;
    use windows::Win32::System::SystemInformation::GetComputerNameExW;

    let mut letras = [0u16; LARGO as usize];
    let mut largo = LARGO;
    // SAFETY: `letras` es un búfer propio de `LARGO` letras y `largo` dice justamente eso, así Windows no
    // escribe de más. Los dos viven durante toda la llamada.
    let respuesta = unsafe {
        GetComputerNameExW(
            cual,
            Some(PWSTR(letras.as_mut_ptr())),
            std::ptr::from_mut(&mut largo),
        )
    };
    interpretar(respuesta, &letras, "la PC")
}

/// Pasa la respuesta de Windows a texto. Un nombre vacío cuenta como no leído.
#[cfg(windows)]
fn interpretar(
    respuesta: windows::core::Result<()>,
    letras: &[u16],
    que: &str,
) -> Result<String, String> {
    let motivo = |porque: String| {
        log::warn!("nombres: no se pudo leer el nombre de {que} ({porque})");
        format!("No se pudo preguntar a Windows el nombre de {que}: {porque}")
    };
    respuesta.map_err(|e| motivo(e.to_string()))?;
    let fin = letras.iter().position(|c| *c == 0).unwrap_or(letras.len());
    let nombre = String::from_utf16(&letras[..fin]).map_err(|e| motivo(e.to_string()))?;
    if nombre.trim().is_empty() {
        return Err(motivo("contestó un nombre vacío".to_owned()));
    }
    Ok(nombre)
}

/// Fuera de Windows no se pregunta.
#[cfg(not(windows))]
pub fn leer() -> Nombres {
    let motivo = || Err("Los nombres solo se leen en Windows.".to_owned());
    Nombres {
        usuario: motivo(),
        equipo: motivo(),
        equipo_corto: motivo(),
    }
}

#[cfg(all(test, windows))]
mod pruebas {
    use super::*;

    /// Pregunta de verdad a Windows (solo lectura). No imprime los nombres: los registros de GitHub son públicos.
    #[test]
    fn windows_contesta_los_tres_nombres() {
        let nombres = leer();
        for nombre in [nombres.usuario, nombres.equipo, nombres.equipo_corto] {
            assert!(nombre.is_ok_and(|n| !n.trim().is_empty() && !n.contains('\0')));
        }
    }

    #[test]
    fn si_windows_falla_o_contesta_vacio_queda_el_motivo() {
        let falla = windows::core::Error::from(windows::Win32::Foundation::E_ACCESSDENIED);
        let leido = interpretar(Err(falla), &[0; 4], "la PC");
        assert!(leido.is_err_and(|m| m.contains("el nombre de la PC")));
        assert!(interpretar(Ok(()), &[0; 4], "tu usuario").is_err());
        assert_eq!(
            interpretar(Ok(()), &[65, 110, 97, 0, 120], "tu usuario"),
            Ok("Ana".to_owned())
        );
    }
}
