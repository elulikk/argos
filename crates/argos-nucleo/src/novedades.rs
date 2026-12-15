//! Novedades: salen de `CHANGELOG.md`, que viaja dentro del programa. No se escriben dos veces.

use serde::Serialize;

/// El changelog del repo, tal como estaba al compilar.
const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");

/// Qué clase de cambio es, según el ícono con que empieza la línea.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tipo {
    Nuevo,
    Cambio,
    Arreglo,
    Quitado,
    /// La línea no empieza con ninguno de los íconos conocidos.
    Otro,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Cambio {
    pub tipo: Tipo,
    pub texto: String,
}

/// Una versión del changelog. `version` es `None` en «Sin publicar».
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Version {
    pub version: Option<String>,
    pub fecha: Option<String>,
    pub titulo: Option<String>,
    pub cambios: Vec<Cambio>,
}

/// Las novedades de esta compilación, de la más nueva a la más vieja.
pub fn novedades() -> Vec<Version> {
    leer(CHANGELOG)
}

/// Lee un changelog con el formato de `CHANGELOG.md`. Lo que no entiende lo deja afuera.
pub fn leer(texto: &str) -> Vec<Version> {
    let mut versiones: Vec<Version> = Vec::new();
    for linea in texto.lines() {
        if let Some(encabezado) = linea.strip_prefix("## ") {
            versiones.push(leer_encabezado(encabezado));
            continue;
        }
        let Some(version) = versiones.last_mut() else {
            continue;
        };
        if let Some(item) = linea.strip_prefix("- ") {
            version.cambios.push(leer_cambio(item));
        } else if linea.starts_with("  ") && !linea.trim().is_empty() {
            // Una línea que sigue la anterior
            if let Some(cambio) = version.cambios.last_mut() {
                cambio.texto.push(' ');
                cambio.texto.push_str(linea.trim());
            }
        }
    }
    versiones.retain(|v| !v.cambios.is_empty());
    versiones
}

/// `[0.1.0] — 2026-12-14 · Título` o `[Sin publicar]`.
fn leer_encabezado(encabezado: &str) -> Version {
    let (entre_corchetes, resto) = encabezado
        .trim()
        .strip_prefix('[')
        .and_then(|s| s.split_once(']'))
        .unwrap_or(("", encabezado));
    let version = match entre_corchetes.trim() {
        "" | "Sin publicar" => None,
        v => Some(v.to_owned()),
    };
    let resto = resto.trim().trim_start_matches('—').trim();
    let (fecha, titulo) = match resto.split_once('·') {
        Some((f, t)) => (f.trim(), t.trim()),
        None => (resto, ""),
    };
    let no_vacio = |s: &str| (!s.is_empty()).then(|| s.to_owned());
    Version {
        version,
        fecha: no_vacio(fecha),
        titulo: no_vacio(titulo),
        cambios: Vec::new(),
    }
}

fn leer_cambio(item: &str) -> Cambio {
    const ICONOS: [(&str, Tipo); 4] = [
        ("✨", Tipo::Nuevo),
        ("🔧", Tipo::Cambio),
        ("🐛", Tipo::Arreglo),
        ("🗑", Tipo::Quitado),
    ];
    let item = item.trim();
    for (icono, tipo) in ICONOS {
        if let Some(texto) = item.strip_prefix(icono) {
            // El 🗑️ puede venir con su selector de variación
            let texto = texto.trim_start_matches('\u{FE0F}').trim();
            return Cambio {
                tipo,
                texto: texto.to_owned(),
            };
        }
    }
    Cambio {
        tipo: Tipo::Otro,
        texto: item.to_owned(),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const EJEMPLO: &str =
        "# Novedades\n\nIntro que no es una versión.\n\n- suelta, antes de cualquier versión\n\n\
## [Sin publicar]\n\n- ✨ Algo nuevo.\n- 🔧 Algo que cambia\n  en dos renglones.\n\n\
## [0.2.0] — 2026-12-20 · Interfaz simple\n\n- 🐛 Un arreglo.\n- 🗑️ Algo quitado.\n- Sin ícono.\n\n\
## [0.1.0] — 2026-12-14\n\n## [0.0.1]\n\n- ✨ Primera.\n";

    #[test]
    fn lee_versiones_en_orden() {
        let v = leer(EJEMPLO);
        let nombres: Vec<_> = v.iter().map(|v| v.version.as_deref()).collect();
        // La 0.1.0 no tiene cambios: queda afuera
        assert_eq!(nombres, [None, Some("0.2.0"), Some("0.0.1")]);
        assert_eq!(v[1].fecha.as_deref(), Some("2026-12-20"));
        assert_eq!(v[1].titulo.as_deref(), Some("Interfaz simple"));
        assert_eq!(v[2].fecha, None);
        assert_eq!(v[2].titulo, None);
    }

    #[test]
    fn reconoce_cada_icono_y_une_renglones() {
        let v = leer(EJEMPLO);
        assert_eq!(
            v[0].cambios[1],
            Cambio {
                tipo: Tipo::Cambio,
                texto: "Algo que cambia en dos renglones.".into()
            }
        );
        let tipos: Vec<_> = v[1].cambios.iter().map(|c| c.tipo).collect();
        assert_eq!(tipos, [Tipo::Arreglo, Tipo::Quitado, Tipo::Otro]);
        assert_eq!(v[1].cambios[1].texto, "Algo quitado.");
    }

    #[test]
    fn un_texto_sin_versiones_no_inventa_nada() {
        assert!(leer("").is_empty());
        assert!(leer("cualquier cosa\n- sin encabezado").is_empty());
    }

    #[test]
    fn el_changelog_del_repo_se_puede_leer() {
        let v = novedades();
        assert!(!v.is_empty());
        assert!(v.iter().any(|v| v.version.as_deref() == Some("0.1.0")));
        assert!(v
            .iter()
            .flat_map(|v| &v.cambios)
            .all(|c| !c.texto.is_empty()));
    }
}
