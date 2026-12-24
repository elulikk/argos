//! La memoria de Argos: guarda cada revisión en un archivo SQLite de la propia PC y la vuelve a leer.
//!
//! Lo que no se puede leer se dice con su motivo ([`Falla`]): nunca se devuelve una revisión a medias ni un
//! estado inventado. Un archivo dañado, de otra versión o de otro programa no se modifica: qué hacer con él lo
//! decide quien llama.

pub mod aviso;
pub mod cambios;
pub mod informe;

use std::fmt;
use std::path::Path;

use argos_nucleo::control::{Dato, Revision};
use argos_nucleo::Estado;
use rusqlite::{params, Connection, ErrorCode, OptionalExtension, Params, TransactionBehavior};

/// Marca del archivo, para no confundirlo con el SQLite de otro programa: «ARGS» en ASCII.
const MARCA: i32 = 0x4152_4753;

/// Versión de las tablas. Sube cuando cambian, junto con el paso que lleve lo guardado a la nueva.
const VERSION: i32 = 1;

/// Cuántas revisiones se guardan. Con la ventana abierta hay una cada 5 minutos, más las que dispara un aviso de
/// Windows: 2000 son alrededor de una semana sin cerrarla nunca. Se cuenta por cantidad y no por fecha para que un
/// reloj mal puesto no borre el historial.
const MAXIMO: u32 = 2000;

const TABLAS: &str = "
CREATE TABLE revisiones (id INTEGER PRIMARY KEY AUTOINCREMENT) STRICT;
CREATE TABLE controles (
    revision     INTEGER NOT NULL REFERENCES revisiones(id) ON DELETE CASCADE,
    orden        INTEGER NOT NULL,
    id           TEXT NOT NULL,
    nombre       TEXT NOT NULL,
    estado       TEXT NOT NULL,
    motivo       TEXT,
    explicacion  TEXT NOT NULL,
    detalle      TEXT NOT NULL,
    hora_unix_ms INTEGER,
    PRIMARY KEY (revision, orden)
) STRICT;
";

/// Por qué no se pudo usar la base.
#[derive(Debug)]
pub enum Falla {
    /// El archivo está roto, o lo que tiene adentro no se entiende.
    Daniada(String),
    /// La hizo otra versión de Argos, con otras tablas.
    OtraVersion { encontrada: i32 },
    /// Es una base SQLite, pero no de Argos.
    Ajena,
    /// No se pudo abrir, leer o escribir: permisos, disco lleno, archivo en uso.
    SinAcceso(rusqlite::Error),
}

impl fmt::Display for Falla {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Daniada(que) => write!(f, "El historial de Argos está dañado: {que}."),
            Self::OtraVersion { encontrada } => write!(
                f,
                "El historial es de otra versión de Argos (formato {encontrada}; esta usa el {VERSION})."
            ),
            Self::Ajena => write!(f, "El archivo del historial es de otro programa."),
            Self::SinAcceso(e) => write!(f, "No se pudo usar el historial de Argos: {e}."),
        }
    }
}

impl std::error::Error for Falla {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::SinAcceso(e) => Some(e),
            _ => None,
        }
    }
}

impl From<rusqlite::Error> for Falla {
    fn from(e: rusqlite::Error) -> Self {
        use rusqlite::Error::{
            FromSqlConversionFailure, IntegralValueOutOfRange, InvalidColumnType,
        };
        let rota = matches!(
            e.sqlite_error_code(),
            Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)
        ) || matches!(
            e,
            FromSqlConversionFailure(..) | IntegralValueOutOfRange(..) | InvalidColumnType(..)
        );
        if rota {
            Self::Daniada(e.to_string())
        } else {
            Self::SinAcceso(e)
        }
    }
}

/// Lo que se guardó de un control. Como [`Revision`], pero con textos propios: el control pudo cambiar de nombre
/// o dejar de existir desde entonces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guardado {
    pub id: String,
    pub nombre: String,
    pub estado: Estado,
    pub explicacion: String,
    pub detalle: Vec<Dato>,
    pub hora_unix_ms: Option<u64>,
}

/// La base abierta.
#[derive(Debug)]
pub struct Base {
    conexion: Connection,
}

impl Base {
    /// Abre la base. Si el archivo no existe (o está vacío), la crea; la carpeta tiene que existir.
    pub fn abrir(ruta: &Path) -> Result<Self, Falla> {
        let mut conexion = Connection::open(ruta)?;
        conexion.pragma_update(None, "foreign_keys", true)?;
        preparar(&mut conexion)?;
        Ok(Self { conexion })
    }

    /// Guarda una revisión completa, con sus controles en orden. O queda entera, o no queda nada.
    ///
    /// Si ya hay [`MAXIMO`], se van las más viejas. El archivo reusa ese lugar, así que deja de crecer.
    pub fn guardar(&mut self, revisiones: &[Revision]) -> Result<(), Falla> {
        self.guardar_hasta(revisiones, MAXIMO)
    }

    fn guardar_hasta(&mut self, revisiones: &[Revision], maximo: u32) -> Result<(), Falla> {
        let tx = self
            .conexion
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute("INSERT INTO revisiones DEFAULT VALUES", [])?;
        let revision = tx.last_insert_rowid();
        {
            let mut insertar = tx.prepare(
                "INSERT INTO controles
                 (revision, orden, id, nombre, estado, motivo, explicacion, detalle, hora_unix_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )?;
            for (orden, r) in (0_i64..).zip(revisiones) {
                let (estado, motivo) = estado_a_texto(&r.estado);
                // Una hora que no entra en el archivo no es una hora real: queda como «no se sabe».
                let hora = r.hora_unix_ms.and_then(|h| i64::try_from(h).ok());
                insertar.execute(params![
                    revision,
                    orden,
                    r.id,
                    r.nombre,
                    estado,
                    motivo,
                    r.explicacion,
                    detalle_a_texto(&r.detalle),
                    hora
                ])?;
            }
        }
        // Los controles de cada revisión borrada se van con ella (ON DELETE CASCADE).
        tx.execute(
            "DELETE FROM revisiones
             WHERE id <= (SELECT id FROM revisiones ORDER BY id DESC LIMIT 1 OFFSET ?1)",
            [maximo],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// La última revisión guardada, con sus controles en el orden original. `None` si todavía no hay ninguna.
    pub fn ultima(&self) -> Result<Option<Vec<Guardado>>, Falla> {
        let revision: Option<i64> = self
            .conexion
            .query_row(
                "SELECT id FROM revisiones ORDER BY id DESC LIMIT 1",
                [],
                |fila| fila.get(0),
            )
            .optional()?;
        revision.map(|r| self.leer(r)).transpose()
    }

    /// La revisión más nueva hecha antes de `limite_unix_ms`: con el comienzo del día de hoy, la última de ayer (o de
    /// la última vez que se miró, si ayer no se abrió Argos). `None` si no hay ninguna tan vieja.
    ///
    /// Se ordena por la hora en que se hizo y no por cuándo se guardó: es la del control más nuevo. Una revisión sin
    /// ninguna hora no se sabe de cuándo es, así que no se usa. Quien muestre la comparación tiene que decir de
    /// cuándo es la revisión que volvió, porque puede ser de varios días atrás.
    pub fn ultima_antes_de(&self, limite_unix_ms: u64) -> Result<Option<Vec<Guardado>>, Falla> {
        // Un límite que no entra en el archivo es posterior a todo lo guardado.
        let limite = i64::try_from(limite_unix_ms).unwrap_or(i64::MAX);
        let revision: Option<i64> = self
            .conexion
            .query_row(
                "SELECT revision FROM controles GROUP BY revision HAVING max(hora_unix_ms) < ?1
                 ORDER BY max(hora_unix_ms) DESC, revision DESC LIMIT 1",
                [limite],
                |fila| fila.get(0),
            )
            .optional()?;
        revision.map(|r| self.leer(r)).transpose()
    }

    /// Cómo estaba cada ojo la última vez que se pudo leer, aunque haya sido en revisiones distintas. Para avisar
    /// sin perderse nada: comparando solo con la anterior, «bien → no se pudo leer → mal» no parecería empeorar.
    ///
    /// Se pide **antes** de guardar la revisión nueva. Manda el orden en que se guardó, no el reloj. Un ojo que nunca
    /// se pudo leer (o no desde las últimas [`MAXIMO`] revisiones) no aparece: de él no se puede afirmar nada.
    pub fn ultimo_conocido(&self) -> Result<Vec<Guardado>, Falla> {
        self.consultar(
            "SELECT c.id, c.nombre, c.estado, c.motivo, c.explicacion, c.detalle, c.hora_unix_ms
             FROM controles c
             JOIN (SELECT id AS ojo, max(revision) AS ultima FROM controles
                   WHERE estado <> 'desconocido' GROUP BY id)
               ON c.id = ojo AND c.revision = ultima
             ORDER BY c.revision DESC, c.orden",
            [],
        )
    }

    /// Los controles de una revisión, en el orden original.
    fn leer(&self, revision: i64) -> Result<Vec<Guardado>, Falla> {
        self.consultar(
            "SELECT id, nombre, estado, motivo, explicacion, detalle, hora_unix_ms
             FROM controles WHERE revision = ?1 ORDER BY orden",
            [revision],
        )
    }

    /// Lee controles guardados. La consulta pide las columnas en el orden de las de [`Base::leer`].
    fn consultar(&self, sql: &str, datos: impl Params) -> Result<Vec<Guardado>, Falla> {
        let mut consulta = self.conexion.prepare(sql)?;
        let mut filas = consulta.query(datos)?;
        let mut guardados = Vec::new();
        while let Some(fila) = filas.next()? {
            let estado: String = fila.get(2)?;
            let detalle: String = fila.get(5)?;
            let hora: Option<i64> = fila.get(6)?;
            guardados.push(Guardado {
                id: fila.get(0)?,
                nombre: fila.get(1)?,
                estado: texto_a_estado(&estado, fila.get(3)?)?,
                explicacion: fila.get(4)?,
                detalle: texto_a_detalle(&detalle)?,
                hora_unix_ms: hora
                    .map(u64::try_from)
                    .transpose()
                    .map_err(|_| Falla::Daniada("hay una hora imposible".to_owned()))?,
            });
        }
        Ok(guardados)
    }
}

/// Reconoce el archivo y crea las tablas si está vacío. Todo en una transacción: nunca queda a medio crear.
fn preparar(conexion: &mut Connection) -> Result<(), Falla> {
    let tx = conexion.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let marca: i32 = tx.pragma_query_value(None, "application_id", |f| f.get(0))?;
    let version: i32 = tx.pragma_query_value(None, "user_version", |f| f.get(0))?;
    let cosas: i64 = tx.query_row("SELECT count(*) FROM sqlite_schema", [], |f| f.get(0))?;

    if marca == 0 && version == 0 && cosas == 0 {
        tx.execute_batch(TABLAS)?;
        tx.pragma_update(None, "application_id", MARCA)?;
        tx.pragma_update(None, "user_version", VERSION)?;
        tx.commit()?;
        return Ok(());
    }
    if marca != MARCA {
        return Err(Falla::Ajena);
    }
    if version != VERSION {
        return Err(Falla::OtraVersion {
            encontrada: version,
        });
    }
    let salud: String = tx.query_row("PRAGMA quick_check(1)", [], |f| f.get(0))?;
    if salud != "ok" {
        return Err(Falla::Daniada(salud));
    }
    Ok(())
}

fn estado_a_texto(estado: &Estado) -> (&'static str, Option<&str>) {
    match estado {
        Estado::Bien => ("bien", None),
        Estado::Atencion => ("atencion", None),
        Estado::Mal => ("mal", None),
        Estado::Desconocido { motivo } => ("desconocido", Some(motivo)),
    }
}

fn texto_a_estado(texto: &str, motivo: Option<String>) -> Result<Estado, Falla> {
    match (texto, motivo) {
        ("bien", None) => Ok(Estado::Bien),
        ("atencion", None) => Ok(Estado::Atencion),
        ("mal", None) => Ok(Estado::Mal),
        ("desconocido", Some(motivo)) => Ok(Estado::Desconocido { motivo }),
        _ => Err(Falla::Daniada(format!(
            "hay un estado que no se entiende («{texto}»)"
        ))),
    }
}

/// Los datos técnicos van como una lista JSON de pares `["nombre", "valor"]`.
fn detalle_a_texto(detalle: &[Dato]) -> String {
    let pares: Vec<serde_json::Value> = detalle
        .iter()
        .map(|d| serde_json::Value::from(vec![d.nombre.as_str(), d.valor.as_str()]))
        .collect();
    serde_json::Value::Array(pares).to_string()
}

fn texto_a_detalle(texto: &str) -> Result<Vec<Dato>, Falla> {
    let pares: Vec<(String, String)> = serde_json::from_str(texto)
        .map_err(|e| Falla::Daniada(format!("un detalle no se entiende ({e})")))?;
    Ok(pares.into_iter().map(|(n, v)| Dato::new(n, v)).collect())
}

#[cfg(test)]
mod pruebas {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    /// Una carpeta temporal propia, que se borra sola, y la ruta de una base adentro.
    fn lugar() -> (tempfile::TempDir, PathBuf) {
        let carpeta = tempfile::tempdir().unwrap();
        let ruta = carpeta.path().join("historial.db");
        (carpeta, ruta)
    }

    fn r(id: &'static str, estado: Estado) -> Revision {
        Revision {
            id,
            nombre: "Un «ojo»",
            estado,
            explicacion: "Explicación con ñ y 'comillas'.".to_owned(),
            detalle: vec![Dato::new("Dato \"raro\"", "a\nb"), Dato::new("Vacío", "")],
            hora_unix_ms: Some(1_700_000_000_123),
        }
    }

    fn no_se() -> Estado {
        Estado::Desconocido {
            motivo: "Windows no contestó.".to_owned(),
        }
    }

    fn igual(g: &Guardado, r: &Revision) -> bool {
        g.id == r.id
            && g.nombre == r.nombre
            && g.estado == r.estado
            && g.explicacion == r.explicacion
            && g.detalle == r.detalle
            && g.hora_unix_ms == r.hora_unix_ms
    }

    /// Cambia el archivo por afuera de Argos.
    fn tocar(ruta: &Path, sql: &str) {
        Connection::open(ruta).unwrap().execute_batch(sql).unwrap();
    }

    #[test]
    fn si_falta_el_archivo_se_crea_y_no_hay_nada_guardado() {
        let (_carpeta, ruta) = lugar();
        assert!(!ruta.exists());
        assert!(Base::abrir(&ruta).unwrap().ultima().unwrap().is_none());
        assert!(ruta.exists());
        assert!(Base::abrir(&ruta).unwrap().ultima().unwrap().is_none());
    }

    #[test]
    fn lo_guardado_vuelve_igual_despues_de_cerrar() {
        let (_carpeta, ruta) = lugar();
        let mut sin_hora = r("tpm", Estado::Mal);
        sin_hora.hora_unix_ms = None;
        sin_hora.detalle.clear();
        let revision = [
            r("firewall", Estado::Bien),
            r("antivirus", Estado::Atencion),
            sin_hora,
            r("cifrado", no_se()),
        ];
        Base::abrir(&ruta).unwrap().guardar(&revision).unwrap();

        let leida = Base::abrir(&ruta).unwrap().ultima().unwrap().unwrap();
        assert_eq!(leida.len(), revision.len());
        for (g, r) in leida.iter().zip(&revision) {
            assert!(igual(g, r), "{g:?} no es {r:?}");
        }
    }

    #[test]
    fn la_ultima_es_la_ultima_que_se_guardo() {
        let (_carpeta, ruta) = lugar();
        let mut base = Base::abrir(&ruta).unwrap();
        base.guardar(&[r("tpm", Estado::Bien), r("uac", Estado::Bien)])
            .unwrap();
        base.guardar(&[r("tpm", Estado::Mal)]).unwrap();
        let leida = base.ultima().unwrap().unwrap();
        assert_eq!(leida.len(), 1);
        assert_eq!(leida[0].estado, Estado::Mal);
    }

    fn a_las(id: &'static str, hora: Option<u64>) -> Revision {
        Revision {
            hora_unix_ms: hora,
            ..r(id, Estado::Bien)
        }
    }

    /// El id del primer control de la revisión que devuelve [`Base::ultima_antes_de`].
    fn antes_de(base: &Base, limite: u64) -> Option<String> {
        let revision = base.ultima_antes_de(limite).unwrap();
        revision.map(|r| r[0].id.clone())
    }

    #[test]
    fn la_de_ayer_es_la_ultima_anterior_al_comienzo_de_hoy() {
        let (_carpeta, ruta) = lugar();
        let mut base = Base::abrir(&ruta).unwrap();
        for (id, hora) in [("anteayer", 100), ("ayer", 200), ("hoy", 300)] {
            base.guardar(&[a_las(id, Some(hora))]).unwrap();
        }
        assert_eq!(antes_de(&base, 250).as_deref(), Some("ayer"));
        // La del límite justo ya es de hoy.
        assert_eq!(antes_de(&base, 200).as_deref(), Some("anteayer"));
        assert_eq!(antes_de(&base, u64::MAX).as_deref(), Some("hoy"));
    }

    #[test]
    fn si_no_hay_ninguna_tan_vieja_no_se_inventa() {
        let (_carpeta, ruta) = lugar();
        let mut base = Base::abrir(&ruta).unwrap();
        assert_eq!(antes_de(&base, 1000), None);
        base.guardar(&[a_las("hoy", Some(300))]).unwrap();
        base.guardar(&[a_las("sin-hora", None)]).unwrap();
        assert_eq!(antes_de(&base, 300), None);
    }

    #[test]
    fn la_hora_de_una_revision_es_la_de_su_control_mas_nuevo() {
        let (_carpeta, ruta) = lugar();
        let mut base = Base::abrir(&ruta).unwrap();
        // Empezó antes del límite y terminó después: no es de ayer.
        base.guardar(&[a_las("a", Some(90)), a_las("b", Some(110))])
            .unwrap();
        assert_eq!(antes_de(&base, 100), None);
        // Un control sin hora no impide saber de cuándo es el resto.
        base.guardar(&[a_las("c", None), a_las("d", Some(50))])
            .unwrap();
        assert_eq!(antes_de(&base, 100).as_deref(), Some("c"));
    }

    #[test]
    fn manda_la_hora_y_no_el_orden_en_que_se_guardo() {
        let (_carpeta, ruta) = lugar();
        let mut base = Base::abrir(&ruta).unwrap();
        base.guardar(&[a_las("mas-nueva", Some(200))]).unwrap();
        base.guardar(&[a_las("reloj-atrasado", Some(100))]).unwrap();
        assert_eq!(antes_de(&base, 1000).as_deref(), Some("mas-nueva"));
    }

    #[test]
    fn si_la_de_ayer_no_se_entiende_se_dice() {
        let (_carpeta, ruta) = lugar();
        let mut base = Base::abrir(&ruta).unwrap();
        base.guardar(&[a_las("ayer", Some(100))]).unwrap();
        tocar(&ruta, "UPDATE controles SET estado = 'joya';");
        assert!(matches!(base.ultima_antes_de(200), Err(Falla::Daniada(_))));
    }

    /// Id y estado de cada ojo de [`Base::ultimo_conocido`], ordenados por id.
    fn conocidos(base: &Base) -> Vec<(String, Estado)> {
        let mut ojos: Vec<_> = base
            .ultimo_conocido()
            .unwrap()
            .into_iter()
            .map(|g| (g.id, g.estado))
            .collect();
        ojos.sort_by(|a, b| a.0.cmp(&b.0));
        ojos
    }

    #[test]
    fn el_ultimo_estado_conocido_sale_de_la_revision_que_corresponde_a_cada_ojo() {
        let (_carpeta, ruta) = lugar();
        let mut base = Base::abrir(&ruta).unwrap();
        assert!(base.ultimo_conocido().unwrap().is_empty());

        base.guardar(&[r("firewall", Estado::Mal), r("uac", Estado::Bien)])
            .unwrap();
        base.guardar(&[r("firewall", Estado::Bien), r("tpm", no_se())])
            .unwrap();
        base.guardar(&[r("firewall", no_se()), r("tpm", no_se())])
            .unwrap();

        // El firewall es el de la segunda, UAC (que después no se revisó) el de la primera, y del TPM no se sabe nada.
        assert_eq!(
            conocidos(&base),
            [
                ("firewall".to_owned(), Estado::Bien),
                ("uac".to_owned(), Estado::Bien)
            ]
        );
    }

    #[test]
    fn si_el_ultimo_conocido_no_se_entiende_se_dice() {
        let (_carpeta, ruta) = lugar();
        let mut base = Base::abrir(&ruta).unwrap();
        base.guardar(&[r("tpm", Estado::Bien)]).unwrap();
        tocar(&ruta, "UPDATE controles SET estado = 'joya';");
        assert!(matches!(base.ultimo_conocido(), Err(Falla::Daniada(_))));
    }

    #[test]
    fn si_guardar_falla_no_queda_nada_a_medias() {
        let (_carpeta, ruta) = lugar();
        let mut base = Base::abrir(&ruta).unwrap();
        base.guardar(&[r("uac", Estado::Bien)]).unwrap();
        tocar(
            &ruta,
            "CREATE TRIGGER corta BEFORE INSERT ON controles WHEN NEW.orden = 1
             BEGIN SELECT RAISE(ABORT, 'prueba'); END;",
        );
        let nueva = [r("tpm", Estado::Mal), r("firewall", Estado::Mal)];
        assert!(matches!(base.guardar(&nueva), Err(Falla::SinAcceso(_))));
        let leida = base.ultima().unwrap().unwrap();
        assert_eq!(leida.len(), 1);
        assert_eq!(leida[0].id, "uac");
    }

    fn contar(base: &Base, tabla: &str) -> i64 {
        base.conexion
            .query_row(&format!("SELECT count(*) FROM {tabla}"), [], |f| f.get(0))
            .unwrap()
    }

    #[test]
    fn pasado_el_limite_se_van_las_mas_viejas_con_sus_controles() {
        let (_carpeta, ruta) = lugar();
        let mut base = Base::abrir(&ruta).unwrap();
        let revision = [r("tpm", Estado::Bien), r("uac", Estado::Bien)];
        for _ in 0..3 {
            base.guardar_hasta(&revision, 3).unwrap();
        }
        assert_eq!(contar(&base, "revisiones"), 3);

        base.guardar_hasta(&[r("firewall", Estado::Mal)], 3)
            .unwrap();
        assert_eq!(contar(&base, "revisiones"), 3);
        assert_eq!(contar(&base, "controles"), 2 + 2 + 1);
        let primera: i64 = base
            .conexion
            .query_row("SELECT min(id) FROM revisiones", [], |f| f.get(0))
            .unwrap();
        assert_eq!(primera, 2);
        assert_eq!(base.ultima().unwrap().unwrap()[0].id, "firewall");
    }

    #[test]
    fn con_el_limite_el_archivo_deja_de_crecer() {
        let (_carpeta, ruta) = lugar();
        let mut base = Base::abrir(&ruta).unwrap();
        let revision = [r("tpm", Estado::Bien), r("uac", no_se())];
        for _ in 0..50 {
            base.guardar_hasta(&revision, 20).unwrap();
        }
        let antes = fs::metadata(&ruta).unwrap().len();
        for _ in 0..200 {
            base.guardar_hasta(&revision, 20).unwrap();
        }
        let despues = fs::metadata(&ruta).unwrap().len();
        // Una página de margen por cómo se acomodan las filas; sin límite sería varias veces más grande.
        assert!(despues <= antes + 4096, "{antes} -> {despues}");
    }

    #[test]
    fn si_no_se_puede_borrar_lo_viejo_no_se_pierde_nada() {
        let (_carpeta, ruta) = lugar();
        let mut base = Base::abrir(&ruta).unwrap();
        base.guardar_hasta(&[r("uac", Estado::Bien)], 1).unwrap();
        tocar(
            &ruta,
            "CREATE TRIGGER corta BEFORE DELETE ON revisiones
             BEGIN SELECT RAISE(ABORT, 'prueba'); END;",
        );
        assert!(base.guardar_hasta(&[r("tpm", Estado::Mal)], 1).is_err());
        assert_eq!(contar(&base, "revisiones"), 1);
        assert_eq!(base.ultima().unwrap().unwrap()[0].id, "uac");
    }

    #[test]
    fn un_archivo_que_no_es_una_base_se_informa_y_no_se_toca() {
        let (_carpeta, ruta) = lugar();
        let basura = "esto no es una base de datos. ".repeat(100);
        fs::write(&ruta, &basura).unwrap();
        assert!(matches!(Base::abrir(&ruta), Err(Falla::Daniada(_))));
        assert_eq!(fs::read_to_string(&ruta).unwrap(), basura);
    }

    #[test]
    fn una_base_con_paginas_rotas_se_informa() {
        let (_carpeta, ruta) = lugar();
        let mut base = Base::abrir(&ruta).unwrap();
        for _ in 0..50 {
            base.guardar(&[r("tpm", Estado::Bien)]).unwrap();
        }
        drop(base);
        // La primera página (encabezado y tablas) queda sana; se rompe todo lo demás.
        let mut bytes = fs::read(&ruta).unwrap();
        assert!(bytes.len() > 4096);
        bytes[4096..].fill(0xAA);
        fs::write(&ruta, &bytes).unwrap();
        assert!(matches!(Base::abrir(&ruta), Err(Falla::Daniada(_))));
        assert_eq!(fs::read(&ruta).unwrap(), bytes);
    }

    #[test]
    fn una_base_de_otra_version_se_informa_y_no_se_toca() {
        let (_carpeta, ruta) = lugar();
        drop(Base::abrir(&ruta).unwrap());
        tocar(&ruta, "PRAGMA user_version = 99;");
        let antes = fs::read(&ruta).unwrap();
        assert!(matches!(
            Base::abrir(&ruta),
            Err(Falla::OtraVersion { encontrada: 99 })
        ));
        assert_eq!(fs::read(&ruta).unwrap(), antes);
    }

    #[test]
    fn la_base_de_otro_programa_no_se_toca() {
        let (_carpeta, ruta) = lugar();
        tocar(&ruta, "CREATE TABLE notas (texto TEXT);");
        let antes = fs::read(&ruta).unwrap();
        assert!(matches!(Base::abrir(&ruta), Err(Falla::Ajena)));
        assert_eq!(fs::read(&ruta).unwrap(), antes);
    }

    #[test]
    fn si_no_se_puede_abrir_se_dice() {
        let (carpeta, _) = lugar();
        let ruta = carpeta.path().join("no-existe").join("historial.db");
        assert!(matches!(Base::abrir(&ruta), Err(Falla::SinAcceso(_))));
    }

    #[test]
    fn un_dato_que_no_se_entiende_nunca_pasa_por_bien() {
        for cambio in [
            "estado = 'joya'",
            "estado = 'desconocido'",
            "detalle = '{'",
            "hora_unix_ms = -5",
        ] {
            let (_carpeta, ruta) = lugar();
            let mut base = Base::abrir(&ruta).unwrap();
            base.guardar(&[r("tpm", Estado::Bien)]).unwrap();
            tocar(&ruta, &format!("UPDATE controles SET {cambio};"));
            assert!(matches!(base.ultima(), Err(Falla::Daniada(_))), "{cambio}");
        }
    }
}
