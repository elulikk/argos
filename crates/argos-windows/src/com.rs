//! COM, compartido por las lecturas que lo usan (Centro de seguridad, firewall).

use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

/// Mantiene COM iniciado en este hilo mientras se lee, y lo cierra solo si lo abrió.
pub(crate) struct Com {
    cerrar: bool,
}

impl Com {
    pub(crate) fn iniciar() -> Result<Self, String> {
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
