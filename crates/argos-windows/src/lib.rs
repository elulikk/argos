//! Lecturas reales de Windows, con sus API. Es el único lugar de Argos donde se permite `unsafe`,
//! y cada uso lleva su comentario `// SAFETY:`.
//!
//! Todo es solo lectura: nada de acá cambia el sistema.

#![allow(unsafe_code)]

pub mod acceso_remoto;
pub mod antivirus;
pub mod arranque;
pub mod cifrado;
#[cfg(windows)]
mod com;
pub mod firewall;
#[cfg(windows)]
mod firma;
pub mod nombres;
pub mod programas_inicio;
#[cfg(windows)]
mod registro;
pub mod tpm;
pub mod uac;
pub mod vigilante;
pub mod windows_update;
