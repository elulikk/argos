//! Lee la configuración del Control de cuentas (UAC) y si el usuario es administrador.
//! Fuente: la directiva del sistema en el registro (`RegGetValueW`, solo lectura) y el token del propio proceso
//! (`GetTokenInformation` y `CheckTokenMembership`). No pide administrador.

use argos_nucleo::uac::Lectura;

/// Lee el estado del Control de cuentas. Si algo falla, devuelve el motivo, para mostrarlo como «Desconocido».
#[cfg(windows)]
pub fn leer() -> Result<Lectura, String> {
    imp::leer()
}

/// Fuera de Windows no hay Control de cuentas.
#[cfg(not(windows))]
pub fn leer() -> Result<Lectura, String> {
    Err("El Control de cuentas solo existe en Windows.".to_owned())
}

#[cfg(windows)]
mod imp {
    use argos_nucleo::uac::{Cuenta, Lectura};
    use windows::core::{BOOL, PCWSTR};
    use windows::Win32::Foundation::{CloseHandle, ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, HANDLE};
    use windows::Win32::Security::{
        CheckTokenMembership, CreateWellKnownSid, GetTokenInformation, TokenElevationType,
        TokenElevationTypeDefault, TokenElevationTypeFull, TokenElevationTypeLimited,
        WinBuiltinAdministratorsSid, PSID, SECURITY_MAX_SID_SIZE, TOKEN_ELEVATION_TYPE,
        TOKEN_QUERY,
    };
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    const DIRECTIVA: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System";

    pub(super) fn leer() -> Result<Lectura, String> {
        let lectura = Lectura {
            activado: dword("EnableLUA"),
            aviso_administrador: dword("ConsentPromptBehaviorAdmin"),
            escritorio_seguro: dword("PromptOnSecureDesktop"),
            cuenta: cuenta(),
        };
        if lectura.activado.is_err()
            && lectura.aviso_administrador.is_err()
            && lectura.escritorio_seguro.is_err()
            && lectura.cuenta.is_err()
        {
            return Err(format!(
                "No se pudo leer nada del Control de cuentas. {}",
                lectura.activado.err().unwrap_or_default()
            ));
        }
        Ok(lectura)
    }

    fn ancho(texto: &str) -> Vec<u16> {
        texto.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Lee un DWORD de la directiva. `Ok(None)` si no existe.
    fn dword(nombre: &str) -> Result<Option<u32>, String> {
        let clave = ancho(DIRECTIVA);
        let valor = ancho(nombre);
        let mut dato: u32 = 0;
        let mut largo = u32::try_from(std::mem::size_of::<u32>()).unwrap_or(4);
        // SAFETY: las dos cadenas terminan en cero y viven hasta el final de la llamada; `dato` es un u32 propio
        // y `largo` dice su tamaño, así Windows no escribe de más. RRF_RT_REG_DWORD rechaza cualquier otro tipo.
        let codigo = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(clave.as_ptr()),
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
                log::warn!("uac: no se pudo leer {nombre} ({e})");
                Err(format!("No se pudo leer {nombre} del registro: {e}"))
            }
        }
    }

    /// El token del propio proceso, que se cierra solo.
    struct Token(HANDLE);

    impl Drop for Token {
        fn drop(&mut self) {
            // SAFETY: el handle lo abrió `OpenProcessToken` y se cierra una sola vez.
            if let Err(e) = unsafe { CloseHandle(self.0) } {
                log::warn!("uac: no se pudo cerrar el token ({e})");
            }
        }
    }

    fn cuenta() -> Result<Cuenta, String> {
        let mut handle = HANDLE::default();
        // SAFETY: `GetCurrentProcess` da un pseudo-handle siempre válido; `handle` recibe el token, que se cierra
        // con `Token` al salir.
        unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut handle) }.map_err(
            |e| {
                log::warn!("uac: no se pudo abrir el token ({e})");
                format!("No se pudo saber qué clase de cuenta usás: {e}")
            },
        )?;
        let token = Token(handle);

        let mut tipo = TOKEN_ELEVATION_TYPE::default();
        let mut largo = 0u32;
        let tamanio = u32::try_from(std::mem::size_of::<TOKEN_ELEVATION_TYPE>()).unwrap_or(4);
        // SAFETY: `token.0` es un token abierto con TOKEN_QUERY; `tipo` es del tamaño que se declara.
        unsafe {
            GetTokenInformation(
                token.0,
                TokenElevationType,
                Some(std::ptr::from_mut(&mut tipo).cast()),
                tamanio,
                &mut largo,
            )
        }
        .map_err(|e| {
            log::warn!("uac: no se pudo leer el tipo de token ({e})");
            format!("No se pudo saber qué clase de cuenta usás: {e}")
        })?;

        if tipo == TokenElevationTypeLimited {
            // Administrador con UAC: corre con el token filtrado y puede elevar.
            Ok(Cuenta::Administrador { elevado: false })
        } else if tipo == TokenElevationTypeFull {
            Ok(Cuenta::Administrador { elevado: true })
        } else if tipo == TokenElevationTypeDefault {
            // Sin token partido: o es estándar, o es administrador con UAC apagado. Se pregunta al grupo.
            if es_del_grupo_administradores()? {
                Ok(Cuenta::Administrador { elevado: true })
            } else {
                Ok(Cuenta::Estandar)
            }
        } else {
            Err(format!(
                "Windows dio un tipo de cuenta que Argos no conoce ({}).",
                tipo.0
            ))
        }
    }

    fn es_del_grupo_administradores() -> Result<bool, String> {
        let mut sid = [0u8; SECURITY_MAX_SID_SIZE as usize];
        let mut largo = SECURITY_MAX_SID_SIZE;
        let psid = PSID(sid.as_mut_ptr().cast());
        // SAFETY: `sid` tiene el tamaño máximo de un SID y `largo` lo dice.
        unsafe { CreateWellKnownSid(WinBuiltinAdministratorsSid, None, Some(psid), &mut largo) }
            .map_err(|e| {
                log::warn!("uac: no se pudo armar el SID de administradores ({e})");
                format!("No se pudo saber si sos administrador: {e}")
            })?;
        let mut es = BOOL::default();
        // SAFETY: sin token, Windows usa una copia del token de este hilo; `psid` apunta a un SID válido en `sid`.
        unsafe { CheckTokenMembership(None, psid, &mut es) }.map_err(|e| {
            log::warn!("uac: no se pudo comprobar el grupo de administradores ({e})");
            format!("No se pudo saber si sos administrador: {e}")
        })?;
        Ok(es.as_bool())
    }
}

#[cfg(test)]
mod pruebas {
    use argos_nucleo::control::revisar;
    use argos_nucleo::uac::ControlDeCuentas;

    /// Pregunta de verdad a Windows (solo lectura). Si algo falla, tiene que volver un motivo, no romperse.
    #[test]
    fn leer_no_se_rompe_y_siempre_da_una_respuesta() {
        let control = ControlDeCuentas::new(super::leer);
        let revision = revisar(&control, std::time::SystemTime::now());
        println!(
            "estado leído: {:?} — {:?}",
            revision.estado, revision.detalle
        );
        assert!(!revision.explicacion.is_empty());
    }
}
