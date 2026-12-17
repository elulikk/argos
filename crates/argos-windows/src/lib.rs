//! Lecturas reales de Windows, con sus API. Es el único lugar de Argos donde se permite `unsafe`,
//! y cada uso lleva su comentario `// SAFETY:`.
//!
//! Todo es solo lectura: nada de acá cambia el sistema.

#![allow(unsafe_code)]

pub mod antivirus;
#[cfg(windows)]
mod com;
pub mod firewall;
pub mod uac;
pub mod windows_update;
