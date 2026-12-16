//! Le pregunta al firewall de Windows si está prendido en cada perfil (dominio, privado y público)
//! y cuáles están en uso. Fuente: `INetFwPolicy2`. Solo lectura, no pide administrador.

use argos_nucleo::firewall::Lectura;

/// Lee el estado del firewall. Si algo falla, devuelve el motivo, para mostrarlo como «Desconocido».
#[cfg(windows)]
pub fn leer() -> Result<Lectura, String> {
    imp::leer()
}

/// Fuera de Windows no hay firewall de Windows.
#[cfg(not(windows))]
pub fn leer() -> Result<Lectura, String> {
    Err("El firewall de Windows solo existe en Windows.".to_owned())
}

#[cfg(windows)]
mod imp {
    use argos_nucleo::firewall::{EstadoDePerfil, Lectura, Perfil};
    use windows::Win32::NetworkManagement::WindowsFirewall::{
        INetFwPolicy2, NetFwPolicy2, NET_FW_PROFILE2_DOMAIN, NET_FW_PROFILE2_PRIVATE,
        NET_FW_PROFILE2_PUBLIC, NET_FW_PROFILE_TYPE2,
    };
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

    use crate::com::Com;

    const fn tipo(perfil: Perfil) -> NET_FW_PROFILE_TYPE2 {
        match perfil {
            Perfil::Dominio => NET_FW_PROFILE2_DOMAIN,
            Perfil::Privado => NET_FW_PROFILE2_PRIVATE,
            Perfil::Publico => NET_FW_PROFILE2_PUBLIC,
        }
    }

    pub(super) fn leer() -> Result<Lectura, String> {
        let _com = Com::iniciar()?;
        // SAFETY: COM está iniciado en este hilo (ver `Com`); el CLSID es el de la política del firewall.
        let politica: INetFwPolicy2 =
            unsafe { CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER) }
                .map_err(|e| format!("No se pudo abrir el firewall de Windows: {e}"))?;

        // SAFETY: `politica` es una interfaz válida recién creada.
        let en_uso = match unsafe { politica.CurrentProfileTypes() } {
            Ok(mascara) => Some(mascara),
            Err(e) => {
                log::warn!("firewall: no se pudo saber qué perfiles están en uso ({e})");
                None
            }
        };

        let perfiles = Perfil::TODOS
            .into_iter()
            .map(|perfil| {
                // SAFETY: `politica` sigue siendo válida y el tipo de perfil es uno de los documentados.
                let prendido = unsafe { politica.get_FirewallEnabled(tipo(perfil)) }
                    .map(|v| v.as_bool())
                    .map_err(|e| {
                        log::warn!("firewall: no se pudo leer el {perfil:?} ({e})");
                        format!("Windows no contestó: {e}")
                    });
                EstadoDePerfil {
                    perfil,
                    prendido,
                    en_uso: en_uso.map(|mascara| mascara & tipo(perfil).0 != 0),
                }
            })
            .collect();
        Ok(Lectura { perfiles })
    }
}

#[cfg(test)]
mod pruebas {
    use argos_nucleo::control::revisar;
    use argos_nucleo::firewall::Firewall;

    /// Pregunta de verdad al firewall (solo lectura). Si algo falla, tiene que volver un motivo, no romperse.
    #[test]
    fn leer_no_se_rompe_y_siempre_da_una_respuesta() {
        let control = Firewall::new(super::leer);
        let revision = revisar(&control, std::time::SystemTime::now());
        println!("estado leído: {:?}", revision.estado);
        assert!(!revision.explicacion.is_empty());
    }
}
