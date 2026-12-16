//! Le pregunta al Centro de seguridad de Windows por los antivirus registrados (cualquiera, no solo Defender).
//!
//! Fuentes: `WscGetSecurityProviderHealth` para la salud general y la lista de productos de `wscapi`
//! (`WSCProductList`) para saber cuál es, si está prendido y si tiene las definiciones al día. No pide administrador.

use argos_nucleo::antivirus::Lectura;

/// Lee el estado del antivirus. Si algo falla, devuelve el motivo, para mostrarlo como «Desconocido».
#[cfg(windows)]
pub fn leer() -> Result<Lectura, String> {
    imp::leer()
}

/// Fuera de Windows no hay Centro de seguridad.
#[cfg(not(windows))]
pub fn leer() -> Result<Lectura, String> {
    Err("El Centro de seguridad solo existe en Windows.".to_owned())
}

#[cfg(windows)]
mod imp {
    use argos_nucleo::antivirus::{Funcionamiento, Lectura, Producto, SaludGeneral};
    use windows::core::{s, w, HRESULT};
    use windows::Win32::Foundation::{FreeLibrary, HMODULE, RPC_E_CHANGED_MODE};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_MULTITHREADED,
    };
    use windows::Win32::System::LibraryLoader::{
        GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
    };
    use windows::Win32::System::SecurityCenter::{
        IWSCProductList, WSCProductList, WSC_SECURITY_PRODUCT_OUT_OF_DATE,
        WSC_SECURITY_PRODUCT_STATE_EXPIRED, WSC_SECURITY_PRODUCT_STATE_OFF,
        WSC_SECURITY_PRODUCT_STATE_ON, WSC_SECURITY_PRODUCT_STATE_SNOOZED,
        WSC_SECURITY_PRODUCT_UP_TO_DATE, WSC_SECURITY_PROVIDER_ANTIVIRUS,
        WSC_SECURITY_PROVIDER_HEALTH, WSC_SECURITY_PROVIDER_HEALTH_GOOD,
        WSC_SECURITY_PROVIDER_HEALTH_NOTMONITORED, WSC_SECURITY_PROVIDER_HEALTH_POOR,
        WSC_SECURITY_PROVIDER_HEALTH_SNOOZE,
    };

    /// Mantiene COM iniciado en este hilo mientras se lee, y lo cierra solo si lo abrió.
    struct Com {
        cerrar: bool,
    }

    impl Com {
        fn iniciar() -> Result<Self, String> {
            // SAFETY: no se pasa puntero reservado; la llamada solo configura COM para el hilo actual.
            let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            if hr == RPC_E_CHANGED_MODE {
                // El hilo ya tenía COM en otro modo: se usa ese y no se cierra.
                return Ok(Self { cerrar: false });
            }
            hr.ok()
                .map(|()| Self { cerrar: true })
                .map_err(|e| format!("No se pudo iniciar COM: {e}"))
        }
    }

    impl Drop for Com {
        fn drop(&mut self) {
            if self.cerrar {
                // SAFETY: equilibra el `CoInitializeEx` exitoso de `iniciar`, en el mismo hilo.
                unsafe { CoUninitialize() };
            }
        }
    }

    pub(super) fn leer() -> Result<Lectura, String> {
        let salud = salud_general()?;
        let _com = Com::iniciar()?;
        let productos = productos()?;
        Ok(Lectura { salud, productos })
    }

    /// Firma de `WscGetSecurityProviderHealth`, según la documentación de Windows.
    type WscGetSecurityProviderHealth =
        unsafe extern "system" fn(u32, *mut WSC_SECURITY_PROVIDER_HEALTH) -> HRESULT;

    /// Libera `wscapi.dll` al terminar.
    struct Biblioteca(HMODULE);

    impl Drop for Biblioteca {
        fn drop(&mut self) {
            // SAFETY: el módulo lo cargó `LoadLibraryExW` y no se usa después de esto.
            if let Err(e) = unsafe { FreeLibrary(self.0) } {
                log::warn!("No se pudo liberar wscapi.dll: {e}");
            }
        }
    }

    /// `wscapi.dll` se carga a mano y no al abrir Argos: hay Windows sin Centro de seguridad
    /// (Windows Server, por ejemplo) y ahí Argos tiene que abrir igual y decir «no se pudo saber».
    fn salud_general() -> Result<SaludGeneral, String> {
        // SAFETY: nombre constante terminado en cero; se busca solo en System32.
        let modulo =
            unsafe { LoadLibraryExW(w!("wscapi.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }
                .map_err(|e| {
                    format!("Esta PC no tiene el Centro de seguridad de Windows (wscapi.dll): {e}")
                })?;
        let biblioteca = Biblioteca(modulo);
        // SAFETY: el módulo es válido mientras viva `biblioteca`; el nombre es constante.
        let direccion = unsafe { GetProcAddress(biblioteca.0, s!("WscGetSecurityProviderHealth")) }
            .ok_or_else(|| {
                "El Centro de seguridad de esta PC no tiene WscGetSecurityProviderHealth."
                    .to_owned()
            })?;
        // SAFETY: es la función exportada con ese nombre, y su firma es la documentada arriba.
        let consultar = unsafe {
            std::mem::transmute::<unsafe extern "system" fn() -> isize, WscGetSecurityProviderHealth>(
                direccion,
            )
        };
        let mut salud = WSC_SECURITY_PROVIDER_HEALTH::default();
        // SAFETY: `salud` es una variable local válida y el módulo sigue cargado durante la llamada.
        unsafe { consultar(WSC_SECURITY_PROVIDER_ANTIVIRUS.0 as u32, &mut salud) }
            .ok()
            .map_err(|e| format!("El Centro de seguridad no contestó: {e}"))?;
        drop(biblioteca);
        Ok(match salud {
            WSC_SECURITY_PROVIDER_HEALTH_GOOD => SaludGeneral::Buena,
            WSC_SECURITY_PROVIDER_HEALTH_NOTMONITORED => SaludGeneral::NoVigilada,
            WSC_SECURITY_PROVIDER_HEALTH_POOR => SaludGeneral::Mala,
            WSC_SECURITY_PROVIDER_HEALTH_SNOOZE => SaludGeneral::Pospuesta,
            otra => SaludGeneral::Otra(otra.0),
        })
    }

    fn productos() -> Result<Vec<Producto>, String> {
        // SAFETY: COM está iniciado en este hilo (ver `Com`); el CLSID es el de la lista de productos de wscapi.
        let lista: IWSCProductList =
            unsafe { CoCreateInstance(&WSCProductList, None, CLSCTX_INPROC_SERVER) }
                .map_err(|e| format!("No se pudo abrir la lista de antivirus: {e}"))?;
        // SAFETY: `lista` es una interfaz válida recién creada.
        unsafe { lista.Initialize(WSC_SECURITY_PROVIDER_ANTIVIRUS) }
            .map_err(|e| format!("No se pudo cargar la lista de antivirus: {e}"))?;
        // SAFETY: `lista` ya está inicializada.
        let cantidad = unsafe { lista.Count() }
            .map_err(|e| format!("No se pudo contar los antivirus: {e}"))?;
        let cantidad = u32::try_from(cantidad).map_err(|_| {
            format!("Windows informó una cantidad inválida de antivirus: {cantidad}")
        })?;

        let mut productos = Vec::new();
        for i in 0..cantidad {
            // SAFETY: `i` está entre 0 y la cantidad que informó la misma lista.
            let item = unsafe { lista.get_Item(i) }
                .map_err(|e| format!("No se pudo leer el antivirus {i}: {e}"))?;
            // SAFETY: `item` es una interfaz válida devuelta por la lista.
            let nombre = unsafe { item.ProductName() }
                .map(|n| n.to_string())
                .unwrap_or_else(|e| {
                    log::warn!("antivirus {i}: sin nombre ({e})");
                    "Antivirus sin nombre".to_owned()
                });
            // SAFETY: `item` sigue siendo válida.
            let funcionamiento = match unsafe { item.ProductState() } {
                Ok(WSC_SECURITY_PRODUCT_STATE_ON) => Funcionamiento::Prendido,
                Ok(WSC_SECURITY_PRODUCT_STATE_OFF) => Funcionamiento::Apagado,
                Ok(WSC_SECURITY_PRODUCT_STATE_SNOOZED) => Funcionamiento::Pospuesto,
                Ok(WSC_SECURITY_PRODUCT_STATE_EXPIRED) => Funcionamiento::Vencido,
                Ok(otro) => Funcionamiento::Otro(otro.0),
                Err(e) => return Err(format!("No se pudo saber si {nombre} está prendido: {e}")),
            };
            // SAFETY: `item` sigue siendo válida.
            let firmas_al_dia = match unsafe { item.SignatureStatus() } {
                Ok(WSC_SECURITY_PRODUCT_UP_TO_DATE) => Some(true),
                Ok(WSC_SECURITY_PRODUCT_OUT_OF_DATE) => Some(false),
                Ok(otro) => {
                    log::warn!("{nombre}: estado de definiciones desconocido ({})", otro.0);
                    None
                }
                Err(e) => {
                    log::warn!("{nombre}: no se pudo leer el estado de definiciones ({e})");
                    None
                }
            };
            productos.push(Producto {
                nombre,
                funcionamiento,
                firmas_al_dia,
            });
        }
        Ok(productos)
    }
}

#[cfg(test)]
mod pruebas {
    use argos_nucleo::antivirus::Antivirus;
    use argos_nucleo::control::revisar;

    /// Pregunta de verdad al Centro de seguridad (solo lectura). En equipos sin él, como Windows Server,
    /// tiene que volver un motivo, no romperse.
    #[test]
    fn leer_no_se_rompe_y_siempre_da_una_respuesta() {
        let control = Antivirus::new(super::leer);
        let revision = revisar(&control, std::time::SystemTime::now());
        println!("estado leído: {:?}", revision.estado);
        assert!(!revision.explicacion.is_empty());
    }
}
