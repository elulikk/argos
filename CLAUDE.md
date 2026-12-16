# Argos — reglas del proyecto

Programa de seguridad para Windows 11, de Tiniebla Studio. Rust (motor y servicio) + Tauri 2 / React / TypeScript (ventana).
Prioridades, en orden: **no dañar la PC, decir la verdad, que se entienda, que sea linda**.

## Antes de empezar
- Leer la versión en curso en `ROADMAP.md` y hacer **solo esa**. Una capacidad por versión.
- Arquitectura en `docs/arquitectura.md`; reglas de seguridad en `docs/seguridad.md`.
- No explorar todo el repo: leer lo necesario para la tarea.

## Comandos
- `cargo` vive en `%USERPROFILE%\.cargo\bin`; si no está en el PATH, agregarlo.
- Dependencias de la ventana: `npm ci` en `app/`. Desarrollo: `npm run tauri dev` en `app/`.
- Compilar: `npm run tauri build -- --no-bundle` en `app/` → `target/release/argos.exe`, para probar. El acceso directo
  del escritorio abre el Argos **instalado**, que se actualiza solo desde los releases.
- Publicar una versión: pasos en `README.md` («Publicar una versión»). La clave de firma vive fuera del repo.
- Chequeos, los mismos que en GitHub: `npm run build` en `app/` (va primero), `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- Ver la ventana: `tools/capturar.ps1 -Destino <png fuera del repo>` abre Argos, saca la captura y lo cierra.
- La versión va solo en `Cargo.toml` de la raíz.

## Reglas que no se negocian
- Un control que no se pudo leer devuelve `Desconocido` con su motivo. Nunca «Bien» por defecto.
- Ningún cambio en el sistema sin guardar el estado anterior y sin una forma probada de deshacerlo.
- La ventana nunca corre como administrador. El servicio solo acepta órdenes de una lista cerrada.
- `unsafe` solo en `crates/argos-windows`, con comentario `// SAFETY:`.
- Sin `unwrap()` ni `expect()` fuera de las pruebas. Ningún error se traga en silencio: se registra.
- Para datos de Windows se usan sus API, no la salida de PowerShell ni de otros comandos.
- Nada de drivers, telemetría ni llamadas a servicios de IA.
- Lo que cambia el sistema se prueba primero en una máquina virtual, no en la PC de trabajo.

## El repo es público
- No subir claves, registros, informes, nombres de usuario o de PC, rutas personales ni capturas con datos reales.
- No nombrar ni describir proyectos privados en código, documentos o commits.

## Interfaz
- Todo en **español rioplatense** (vos, «elegí», «revisá»). Primero la explicación simple; lo técnico, a un clic.
- Nada de amarillo. Bien: verde; atención: naranja; mal: rojo; no se sabe: gris. Siempre con ícono y texto, no solo color.
- Sin frases alarmistas: decir qué pasa, qué riesgo hay y qué se puede hacer.
- Siempre presentes: «Acerca de» con Tiniebla Studio, «Novedades» y «Actualizar Argos».

## Forma de trabajo
- Cada cambio visible suma su línea en `CHANGELOG.md`, en el mismo commit, y tilda lo que corresponda en `ROADMAP.md`.
- Commits en español, rama `main`.
- Las ideas nuevas van a `MEJORAS.md`, no directo al código.
