//! «En vivo»: se queda escuchando los avisos de Windows y dice qué ojo conviene volver a revisar.
//!
//! Fuentes, todas sin administrador y solo para mirar:
//! - `RegNotifyChangeKeyValue` sobre las claves del registro de donde leen los ojos (firewall, Windows Update,
//!   Control de cuentas, Escritorio remoto y SMBv1, integridad de memoria y arranque seguro).
//! - `WscRegisterForChanges` del Centro de seguridad, para el antivirus.
//!
//! No cambia nada en el sistema. Si una fuente no se puede escuchar, se registra y se sigue con las demás.

/// Una clave del registro (bajo `HKEY_LOCAL_MACHINE`) que, si cambia, pide revisar un ojo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Vigilada {
    /// Id del control a volver a revisar, el mismo de `Control::id`.
    pub ojo: &'static str,
    pub clave: &'static str,
    /// Si también avisan las subclaves. Se evita donde Windows escribe seguido (reglas del firewall, por ejemplo).
    pub subclaves: bool,
}

/// Lo que se escucha. Sumar un ojo nuevo con fuente en el registro es agregar sus claves acá.
pub const VIGILADAS: &[Vigilada] = &[
    v(
        "firewall",
        r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\DomainProfile",
        false,
    ),
    v(
        "firewall",
        r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\StandardProfile",
        false,
    ),
    v(
        "firewall",
        r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\PublicProfile",
        false,
    ),
    v(
        "firewall",
        r"SOFTWARE\Policies\Microsoft\WindowsFirewall",
        true,
    ),
    // Sin subclaves: leer Windows Update hace que Windows escriba debajo, y eso volvería a avisar.
    v(
        "windows_update",
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update",
        false,
    ),
    v(
        "windows_update",
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing",
        false,
    ),
    v(
        "uac",
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
        false,
    ),
    v(
        "acceso-remoto",
        r"SYSTEM\CurrentControlSet\Control\Terminal Server",
        false,
    ),
    v(
        "acceso-remoto",
        r"SYSTEM\CurrentControlSet\Control\Terminal Server\WinStations\RDP-Tcp",
        false,
    ),
    v(
        "acceso-remoto",
        r"SOFTWARE\Policies\Microsoft\Windows NT\Terminal Services",
        false,
    ),
    v(
        "acceso-remoto",
        r"SYSTEM\CurrentControlSet\Services\srv",
        false,
    ),
    v(
        "acceso-remoto",
        r"SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters",
        false,
    ),
    v(
        "acceso-remoto",
        r"SYSTEM\CurrentControlSet\Services\mrxsmb10",
        false,
    ),
    v(
        "arranque",
        r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity",
        false,
    ),
    v(
        "arranque",
        r"SYSTEM\CurrentControlSet\Control\SecureBoot\State",
        false,
    ),
];

const fn v(ojo: &'static str, clave: &'static str, subclaves: bool) -> Vigilada {
    Vigilada {
        ojo,
        clave,
        subclaves,
    }
}

/// La clave de arriba: `A\B\C` → `A\B`. `None` si ya no hay de dónde subir.
pub fn clave_padre(clave: &str) -> Option<&str> {
    clave
        .rfind('\\')
        .map(|corte| &clave[..corte])
        .filter(|p| !p.is_empty())
}

/// Qué quedó escuchando. Se muestra en la ventana, para decir la verdad sobre «en vivo».
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Escucha {
    /// Ojos que tienen al menos una fuente escuchada, sin repetir y en orden.
    pub ojos: Vec<&'static str>,
    /// Lo que no se pudo escuchar, con su motivo.
    pub fallas: Vec<String>,
}

/// Arranca un hilo que escucha para siempre y llama a `aviso` con el id del ojo que cambió.
/// Devuelve qué se pudo escuchar. Es `Err` solo si no se pudo escuchar nada.
#[cfg(windows)]
pub fn vigilar(aviso: impl Fn(&'static str) + Send + 'static) -> Result<Escucha, String> {
    imp::vigilar(aviso)
}

/// Fuera de Windows no hay nada que escuchar.
#[cfg(not(windows))]
pub fn vigilar(_aviso: impl Fn(&'static str) + Send + 'static) -> Result<Escucha, String> {
    Err("«En vivo» solo funciona en Windows.".to_owned())
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::sync::mpsc;

    use windows::core::{s, w, HRESULT, PCWSTR};
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::LibraryLoader::{
        GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
    };
    use windows::Win32::System::Registry::{
        RegNotifyChangeKeyValue, RegOpenKeyExW, HKEY, HKEY_LOCAL_MACHINE, KEY_NOTIFY,
        REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME,
    };
    use windows::Win32::System::Threading::{
        CreateEventW, SetEvent, WaitForMultipleObjects, INFINITE,
    };

    use super::{clave_padre, Escucha, Vigilada, VIGILADAS};

    /// Una fuente escuchada: el evento que Windows marca y, si es del registro, la clave para volver a pedir aviso.
    pub(super) struct Fuente {
        ojo: &'static str,
        evento: HANDLE,
        registro: Option<(HKEY, bool)>,
    }

    pub(super) fn vigilar(
        aviso: impl Fn(&'static str) + Send + 'static,
    ) -> Result<Escucha, String> {
        // El pedido de aviso del registro queda atado al hilo que lo hace: se arma todo adentro del hilo que escucha.
        let (listo, resultado) = mpsc::channel();
        std::thread::Builder::new()
            .name("argos-vigilante".to_owned())
            .spawn(move || {
                let (fuentes, escucha) = preparar();
                let hay_algo = !fuentes.is_empty();
                if listo.send(escucha).is_err() {
                    log::warn!("vigilante: nadie esperaba el resultado de la preparación");
                }
                if hay_algo {
                    escuchar(&fuentes, &aviso);
                }
            })
            .map_err(|e| format!("No se pudo arrancar el hilo de «en vivo»: {e}"))?;
        let escucha = resultado
            .recv()
            .map_err(|e| format!("El hilo de «en vivo» terminó antes de arrancar: {e}"))?;
        if escucha.ojos.is_empty() {
            return Err(format!(
                "No se pudo escuchar ningún aviso de Windows ({}).",
                escucha.fallas.join("; ")
            ));
        }
        Ok(escucha)
    }

    fn preparar() -> (Vec<Fuente>, Escucha) {
        let mut fuentes = Vec::new();
        let mut escucha = Escucha::default();
        for vigilada in VIGILADAS {
            match del_registro(HKEY_LOCAL_MACHINE, vigilada) {
                Ok(fuente) => fuentes.push(fuente),
                Err(e) => {
                    log::warn!("vigilante: {e}");
                    escucha.fallas.push(e);
                }
            }
        }
        match del_centro_de_seguridad() {
            Ok(fuente) => fuentes.push(fuente),
            Err(e) => {
                log::warn!("vigilante: {e}");
                escucha.fallas.push(e);
            }
        }
        for fuente in &fuentes {
            if !escucha.ojos.contains(&fuente.ojo) {
                escucha.ojos.push(fuente.ojo);
            }
        }
        log::info!(
            "En vivo: escuchando {} fuentes de {:?}",
            fuentes.len(),
            escucha.ojos
        );
        (fuentes, escucha)
    }

    fn evento_nuevo() -> Result<HANDLE, String> {
        // SAFETY: sin atributos ni nombre; evento de reinicio automático, que se apaga solo al despertar la espera.
        unsafe { CreateEventW(None, false, false, PCWSTR::null()) }
            .map_err(|e| format!("No se pudo crear un evento: {e}"))
    }

    /// Abre la clave para escuchar. Si todavía no existe (una directiva que nadie puso, por ejemplo),
    /// escucha la de arriba con sus subclaves: así se entera si alguien la crea.
    fn del_registro(raiz: HKEY, vigilada: &Vigilada) -> Result<Fuente, String> {
        let mut clave = vigilada.clave;
        let mut subclaves = vigilada.subclaves;
        loop {
            let ancha: Vec<u16> = clave.encode_utf16().chain(std::iter::once(0)).collect();
            let mut abierta = HKEY::default();
            // SAFETY: la cadena termina en cero y vive durante la llamada; `abierta` es una variable propia.
            // Solo se pide permiso para avisos (KEY_NOTIFY), no para leer ni escribir.
            let codigo = unsafe {
                RegOpenKeyExW(raiz, PCWSTR(ancha.as_ptr()), None, KEY_NOTIFY, &mut abierta)
            };
            if codigo == ERROR_SUCCESS {
                let evento = evento_nuevo()?;
                pedir_aviso(abierta, subclaves, evento)?;
                return Ok(Fuente {
                    ojo: vigilada.ojo,
                    evento,
                    registro: Some((abierta, subclaves)),
                });
            }
            if codigo != ERROR_FILE_NOT_FOUND {
                let e = windows::core::Error::from(codigo.to_hresult());
                return Err(format!("no se puede escuchar {clave}: {e}"));
            }
            clave = clave_padre(clave)
                .ok_or_else(|| format!("no existe ninguna parte de {}", vigilada.clave))?;
            subclaves = true;
        }
    }

    /// Pide a Windows que marque `evento` la próxima vez que cambie la clave. Vale una sola vez: se repite después de cada aviso.
    fn pedir_aviso(clave: HKEY, subclaves: bool, evento: HANDLE) -> Result<(), String> {
        // SAFETY: `clave` está abierta con KEY_NOTIFY y `evento` es un evento válido; los dos viven mientras
        // corra Argos (no se cierran nunca), así Windows nunca marca un evento que ya no existe.
        let codigo = unsafe {
            RegNotifyChangeKeyValue(
                clave,
                subclaves,
                REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET,
                Some(evento),
                true,
            )
        };
        if codigo == ERROR_SUCCESS {
            Ok(())
        } else {
            let e = windows::core::Error::from(codigo.to_hresult());
            Err(format!(
                "Windows no aceptó el pedido de aviso del registro: {e}"
            ))
        }
    }

    /// Firma de `WscRegisterForChanges`, según la documentación de Windows.
    type WscRegisterForChanges = unsafe extern "system" fn(
        *mut c_void,
        *mut HANDLE,
        Option<unsafe extern "system" fn(*mut c_void) -> u32>,
        *mut c_void,
    ) -> HRESULT;

    /// Lo llama el Centro de seguridad, en un hilo suyo, cuando cambia algún producto de seguridad.
    unsafe extern "system" fn al_cambiar_seguridad(contexto: *mut c_void) -> u32 {
        // SAFETY: el contexto es el evento creado en `del_centro_de_seguridad`, que nunca se cierra.
        if let Err(e) = unsafe { SetEvent(HANDLE(contexto)) } {
            log::warn!("vigilante: no se pudo marcar el aviso del Centro de seguridad: {e}");
        }
        0
    }

    /// `wscapi.dll` se carga a mano, como en el ojo del antivirus: hay Windows sin Centro de seguridad.
    /// Queda cargada mientras corra Argos, porque Windows llama a la función de aviso en cualquier momento.
    fn del_centro_de_seguridad() -> Result<Fuente, String> {
        // SAFETY: nombre constante terminado en cero; se busca solo en System32.
        let modulo =
            unsafe { LoadLibraryExW(w!("wscapi.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }
                .map_err(|e| {
                    format!("no hay Centro de seguridad para escuchar el antivirus: {e}")
                })?;
        // SAFETY: el módulo queda cargado para siempre; el nombre es constante.
        let direccion = unsafe { GetProcAddress(modulo, s!("WscRegisterForChanges")) }
            .ok_or_else(|| "el Centro de seguridad no tiene WscRegisterForChanges".to_owned())?;
        // SAFETY: es la función exportada con ese nombre, y su firma es la documentada arriba.
        let registrar = unsafe {
            std::mem::transmute::<unsafe extern "system" fn() -> isize, WscRegisterForChanges>(
                direccion,
            )
        };
        let evento = evento_nuevo()?;
        let mut registro = HANDLE::default();
        // SAFETY: el reservado va nulo como pide la documentación; `registro` es una variable propia; la función
        // de aviso es `extern "system"` con la firma correcta, y su contexto es un evento que vive para siempre.
        unsafe {
            registrar(
                std::ptr::null_mut(),
                &mut registro,
                Some(al_cambiar_seguridad),
                evento.0,
            )
        }
        .ok()
        .map_err(|e| format!("el Centro de seguridad no aceptó el pedido de aviso: {e}"))?;
        Ok(Fuente {
            ojo: "antivirus",
            evento,
            registro: None,
        })
    }

    pub(super) fn escuchar(fuentes: &[Fuente], aviso: &impl Fn(&'static str)) {
        let eventos: Vec<HANDLE> = fuentes.iter().map(|f| f.evento).collect();
        loop {
            // SAFETY: todos los eventos son válidos y viven para siempre; son menos de 64, el máximo de Windows.
            let despierto = unsafe { WaitForMultipleObjects(&eventos, false, INFINITE) };
            let indice = despierto.0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
            let Some(fuente) = fuentes.get(indice) else {
                log::error!(
                    "vigilante: la espera de avisos falló ({:#x}); «en vivo» se apaga",
                    despierto.0
                );
                return;
            };
            if let Some((clave, subclaves)) = fuente.registro {
                if let Err(e) = pedir_aviso(clave, subclaves, fuente.evento) {
                    log::warn!("vigilante: {e}; se deja de escuchar esa clave");
                }
            }
            aviso(fuente.ojo);
        }
    }

    #[cfg(test)]
    mod pruebas {
        use std::sync::mpsc;
        use std::time::Duration;

        use windows::Win32::System::Registry::{
            RegCreateKeyW, RegDeleteTreeW, RegSetValueExW, HKEY_CURRENT_USER, REG_DWORD,
        };

        use super::*;

        /// Usa una clave propia y descartable del usuario (no del sistema): la crea, la escucha, la cambia y la borra.
        #[test]
        fn avisa_cuando_cambia_una_clave() {
            const CLAVE: &str = r"Software\ArgosPruebaVigilante";
            let ancha: Vec<u16> = CLAVE.encode_utf16().chain(std::iter::once(0)).collect();
            let mut creada = HKEY::default();
            // SAFETY: prueba; cadena terminada en cero y variable propia.
            assert_eq!(
                unsafe { RegCreateKeyW(HKEY_CURRENT_USER, PCWSTR(ancha.as_ptr()), &mut creada) },
                ERROR_SUCCESS
            );

            let (enviar, recibir) = mpsc::channel();
            std::thread::spawn(move || {
                let vigilada = Vigilada {
                    ojo: "prueba",
                    clave: CLAVE,
                    subclaves: false,
                };
                let fuente = del_registro(HKEY_CURRENT_USER, &vigilada).unwrap();
                enviar.send("lista").unwrap();
                let avisar = move |ojo: &'static str| {
                    let _ = enviar.send(ojo);
                };
                escuchar(&[fuente], &avisar);
            });
            assert_eq!(recibir.recv_timeout(Duration::from_secs(5)), Ok("lista"));

            let dato = 1u32.to_le_bytes();
            // SAFETY: prueba; la clave está abierta y el dato es un DWORD propio.
            let escrito =
                unsafe { RegSetValueExW(creada, w!("Valor"), None, REG_DWORD, Some(&dato)) };
            assert_eq!(escrito, ERROR_SUCCESS);
            let aviso = recibir.recv_timeout(Duration::from_secs(5));
            // SAFETY: prueba; borra solo la clave que creó arriba.
            let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(ancha.as_ptr())) };
            assert_eq!(aviso, Ok("prueba"));
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sube_a_la_clave_padre() {
        assert_eq!(
            clave_padre(r"SOFTWARE\Policies\Microsoft"),
            Some(r"SOFTWARE\Policies")
        );
        assert_eq!(clave_padre("SOFTWARE"), None);
    }

    #[test]
    fn cada_clave_vigilada_apunta_a_un_ojo_que_existe() {
        let ojos = [
            "antivirus",
            "firewall",
            "windows_update",
            "uac",
            "acceso-remoto",
            "arranque",
        ];
        for vigilada in VIGILADAS {
            assert!(
                ojos.contains(&vigilada.ojo),
                "ojo desconocido: {}",
                vigilada.ojo
            );
            assert!(!vigilada.clave.starts_with('\\') && !vigilada.clave.ends_with('\\'));
        }
        assert!(
            VIGILADAS.len() < 63,
            "WaitForMultipleObjects acepta hasta 64 eventos"
        );
    }

    #[cfg(windows)]
    #[test]
    fn arranca_y_escucha_algo() {
        let escucha = vigilar(|_| {}).unwrap();
        assert!(escucha.ojos.contains(&"firewall"));
    }
}
