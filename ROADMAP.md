# Roadmap — Argos

Se construye de a una cosa por vez. Una versión está terminada cuando cumple su «**Listo cuando**», está probada en una
PC real y tiene su entrada en `CHANGELOG.md`. No se empieza la siguiente con la anterior a medias.

Las ideas sin versión asignada viven en [MEJORAS.md](MEJORAS.md).

## Para el dueño

Lo que solo podés hacer vos. Lo demás sigue avanzando mientras tanto.

- [ ] **0.4 · Clave de firma:** guardar una copia de `argos.key` (está en la carpeta `.tauri` de tu usuario) fuera de
  la PC, en un pendrive o en tu nube. Si se pierde, los Argos instalados no pueden actualizarse más.
- [ ] **0.6 · Resumen general:** está a medio hacer en la carpeta del proyecto, sin subir. Terminarlo, o decir que lo
  termine la tarea diaria, que no toca cambios ajenos. Es lo único que falta para cerrar la 0.6, y también frena
  conectar la base local de la 0.7 y el botón para exportar el informe.

---

| Etapa | Versiones | ¿Cambia algo en la PC? | ¿Pide administrador? |
|---|---|---|---|
| 0 · Cimientos | 0.1 – 0.2 | No | No |
| 1 · Mirar | 0.3 – 0.7 | No | No |
| 2 · Avisar | 0.8 – 0.10 | Solo crea sus señuelos | Desde la 0.10 |
| 3 · Actuar | 0.11 – 0.13 | Sí, con vuelta atrás | Sí |
| 4 · Blindar | 0.14 – 0.16 | Sí, con vuelta atrás | Sí |
| 5 · Publicar | 1.0 | — | — |

**Números de versión:** cada versión publicada lleva el número de la etapa del roadmap en la que se trabaja. Los pasos
de «0.6 — Más ojos» salen 0.6.0, 0.6.1…, y el primero de la 0.7 sale 0.7.0. Hasta la 0.5.3 se numeró una etapa atrás:
la 0.5.1, la 0.5.2 y la 0.5.3 ya traían cosas de la 0.6.

---

## Etapa 0 · Cimientos

### 0.1 — Una ventana que se abre
- [x] Idea, roadmap y repo.
- [x] Instalar Rust (`rustup`, toolchain MSVC) y comprobar que compila.
- [x] Proyecto Tauri 2 + React + TypeScript con el workspace de Rust de `docs/arquitectura.md`.
- [x] Ventana con el nombre y la versión, sin nada más.
- [x] Ícono propio (`.ico`) y acceso directo en el escritorio.
- [x] Instancia única: abrirla de nuevo trae al frente la que ya está.
- [x] GitHub Actions: compilar, `cargo clippy`, `cargo test` y chequeo de tipos en cada push.

**Listo cuando:** doble clic en el ícono del escritorio y se abre Argos.

### 0.2 — Interfaz simple
- [x] Tres zonas: menú al costado, contenido y barra de estado.
- [x] Pantalla Inicio, vacía, con datos de muestra marcados como tales.
- [x] **Acerca de**: nombre, versión, créditos, Tiniebla Studio.
- [x] **Novedades**: sale de `CHANGELOG.md`, no se escribe dos veces.
- [x] Tema oscuro y claro. Sin amarillo: los avisos van en naranja.
- [x] Sumar `cargo audit` a los chequeos de GitHub.
- [x] El componente «ojo» con sus cuatro estados: bien, atención, mal, no se pudo saber.
- [x] Se maneja con teclado, y el estado nunca depende solo del color.

**Listo cuando:** se recorre toda la app sin que nada parezca a medio hacer.

---

## Etapa 1 · Mirar (solo lectura)

### 0.3 — El primer ojo: antivirus
Una sola cosa, de punta a punta. Esta versión define cómo se hacen todas las demás.
- [x] Preguntarle al Centro de seguridad de Windows si hay un antivirus activo y al día (vale cualquiera, no solo Defender).
- [x] Contrato común de un control: id, nombre, estado, explicación, detalle técnico y hora.
- [x] Botón «Revisar ahora» y hora de la última revisión.
- [x] Pruebas del motor con respuestas simuladas, incluido el caso «no se pudo leer».

**Listo cuando:** apagar la protección en tiempo real cambia el ojo, y volver a prenderla lo abre.

### 0.4 — Actualizaciones propias
**Prioridad:** va apenas se cierra la 0.3. Desde acá, cada versión nueva llega sola.
- [x] Instalador `Setup.exe` con NSIS, con el diseño de Argos y Tiniebla Studio a la vista. Se instala para el usuario,
  sin pedir administrador, y el acceso directo del escritorio pasa a abrir la app instalada.
- [x] Buscar versión nueva al abrir y cada 3 horas, sin molestar.
- [x] Bajarla en segundo plano y verificar su firma antes de ofrecerla.
- [x] Botón «Actualizar Argos» con progreso y las novedades de esa versión.
- [x] Si algo falla, queda la versión que estaba andando.
- [x] Salida de emergencia `ACTUALIZAR_ARGOS.bat` por si la app no abre.
- [x] Releases en GitHub generados por Actions (`.github/workflows/publicar.yml`). La clave de firma nunca entra al repo;
  la copia fuera de la PC queda en «Para el dueño».

**Listo cuando:** una PC con la 0.4.0 pasa sola a la 0.4.1, y rechaza un instalador alterado. ✔ Probado el 2026-12-16:
la 0.4.0 instalada encontró, bajó, verificó e instaló la 0.4.1; una copia de prueba rechazó el mismo instalador con un
byte cambiado.

### 0.5 — El segundo ojo: firewall
- [x] Estado del firewall en los tres perfiles (dominio, privado, público).
- [x] Revisión en paralelo: si un control falla o tarda, los demás siguen.

**Listo cuando:** sumar este control no obligó a tocar el código del primero. ✔ El ojo del antivirus y el contrato
común quedaron igual; solo se sacó a un archivo compartido el arranque de COM que usan los dos lectores de Windows.

### 0.5.2 — En vivo (adelantada a pedido del dueño)
- [x] Con la ventana abierta, los ojos se actualizan solos cuando Windows avisa un cambio: registro del firewall,
  Windows Update, UAC, Escritorio remoto y SMBv1, arranque; Centro de seguridad para el antivirus. Sin administrador.
- [x] Respaldo para lo que Windows no avisa: revisión cada 5 minutos y al volver a la ventana.
- [x] La ventana dice si «en vivo» está andando, qué escucha y el último aviso.

**Listo cuando:** prender o apagar el firewall con Argos abierto cambia el ojo sin tocar «Revisar ahora». La prueba
automática hace lo mismo con una clave propia y descartable del usuario; la del firewall queda para la PC del dueño.

### 0.6 — Más ojos
Uno por vez, cada uno con su commit y sus pruebas.
- [x] Windows Update: última actualización instalada y si falta reiniciar.
- [x] Control de cuentas (UAC) y si el usuario diario es administrador.
- [x] Escritorio remoto y protocolos viejos (SMBv1).
- [x] Integridad de memoria y arranque seguro.
- [x] TPM: si hay uno, de qué versión y si está listo para usar. Probado en una PC sin TPM; el caso 2.0 queda
  cubierto por pruebas con respuestas simuladas hasta probarlo en una PC que lo tenga prendido.
- [x] Cifrado del disco (BitLocker del disco de Windows), sin administrador: se lee la misma propiedad que usa el
  Explorador para el candado. Los otros discos y los pendrives quedan para más adelante.
- [x] Programas que arrancan con Windows, con su firma digital (también la de catálogo de Windows). Las tareas
  programadas y los servicios quedan para más adelante.
- [ ] Resumen general: cuántos ojos abiertos hay y **qué conviene arreglar primero**.

**Listo cuando:** la pantalla de Inicio contesta «¿cómo está mi PC?» en cinco segundos.

### 0.7 — Memoria y bandeja
- [x] Base local, motor: guardar una revisión y volver a leerla, con pruebas (archivo que falta, dañado o de otra versión).
  Todavía no la usa la ventana.
- [x] Base local, límite: se guardan las últimas 2000 revisiones y las más viejas se van solas, para que no crezca sin
  fin.
- [ ] Base local, conectada: cada revisión de la ventana queda guardada. Toca los mismos archivos que el resumen general
  de la 0.6: espera a que ese avance se suba (ver «Para el dueño»).
- [x] Qué cambió, motor: comparar dos revisiones (protección que empeoró o mejoró, programa de inicio nuevo), sin
  afirmar nada sobre lo que no se pudo leer. Todavía no lo usa la ventana.
- [x] Qué cambió, motor: sacar de la base la revisión de ayer para compararla con la de ahora. Todavía no lo usa la
  ventana.
- [ ] «Qué cambió desde ayer» en la pantalla. Necesita la base conectada.
- [ ] Ícono en la bandeja: cerrar la ventana deja Argos ahí, y desde el ícono se abre o se cierra del todo.
- [ ] Revisión periódica con la ventana cerrada.
- [ ] Opción de arrancar con Windows, apagada de fábrica, y que al apagarla no deje rastro.
- [x] Aviso, motor: armar el texto de la notificación solo cuando una protección empeoró. Lo que no se pudo leer no
  cuenta como empeorado. Todavía no lo usa la ventana.
- [x] Aviso, motor: sacar de la base el último estado **conocido** de cada ojo, para que «bien → no se pudo leer →
  mal» también avise. Todavía no lo usa la ventana.
- [ ] Notificación solo cuando algo empeora, comparando contra ese último estado conocido y pidiéndolo antes de guardar
  la revisión nueva. Necesita la base conectada y la bandeja.
- [x] Informe, motor: armar el texto de una revisión, con opción de ocultar nombre de usuario y de PC (si no se pudo
  leer alguno, no se arma como oculto). Todavía no lo usa la ventana.
- [x] Informe, nombres: preguntarle a Windows el nombre de usuario y los de la PC (el completo y el corto de red), para
  poder ocultarlos. Todavía no lo usa la ventana.
- [x] Informe, archivo: guardar el texto en una carpeta sin pisar otro archivo y sin dejar uno cortado si falla. Todavía
  no lo usa la ventana.
- [ ] Exportar el informe desde la ventana: elegir si se ocultan los nombres y guardar el archivo. Toca los mismos
  archivos que el resumen general de la 0.6 (ver «Para el dueño»).

**Listo cuando:** se apaga el firewall con la ventana cerrada y Argos avisa.

---

## Etapa 2 · Avisar (las trampas)

### 0.8 — La primera trampa
- [ ] Plantar un archivo señuelo, con nombre elegido por el usuario o sugerido al azar.
- [ ] Alarma si alguien lo **modifica, renombra o borra** (esto no necesita administrador).
- [ ] Registro de cada alarma y botón para quitar todos los señuelos sin dejar restos.

**Listo cuando:** borrar el señuelo hace sonar la alarma en menos de dos segundos.

### 0.9 — Carpeta contra ransomware
- [ ] Señuelos en varias carpetas y de varios tipos de archivo.
- [ ] Distinguir un toque suelto de muchos cambios seguidos, y subir el nivel de alarma.
- [ ] Simulador propio e inofensivo que solo cifra los señuelos, para probarla.

**Listo cuando:** el simulador dispara la alarma crítica, y un día de uso normal no dispara ninguna.

### 0.10 — El servicio
El cambio más delicado del proyecto: aparece la parte con privilegios.
- [ ] Servicio de Windows en Rust, separado de la ventana, que habla por un canal local con permisos restringidos.
- [ ] Lista cerrada de órdenes. No existe «ejecutá este comando».
- [ ] Instalarlo y sacarlo limpio. Sin el servicio, Argos sigue andando en modo lectura.
- [ ] Trampa completa: avisa también si alguien **abre** el señuelo, y con qué programa.
- [ ] Lista de programas que pueden tocarlo: antivirus, indexador, copias de seguridad y nube.
- [ ] Usuario inventado: alarma si alguien intenta iniciar sesión con él.
- [ ] Revisión de seguridad completa del servicio antes de publicar.

**Listo cuando:** abrir el señuelo con el Bloc de notas dice «lo abrió notepad.exe a las 15:42».

---

## Etapa 3 · Actuar

### 0.11 — Arreglar con un botón
- [ ] Motor de cambios: guardar cómo estaba → aplicar → comprobar → si falla, volver atrás.
- [ ] Antes de aplicar se muestra qué cambia y qué puede molestar.
- [ ] Primeros arreglos: firewall prendido, bloqueo de apps no deseadas y protección de red de Defender.
- [ ] Pantalla «Cambios de Argos» con deshacer uno por uno o todos.
- [ ] Respetar lo administrado por una empresa: se informa y no se toca.

**Listo cuando:** «Deshacer todo» deja la PC exactamente como antes de instalar Argos.

### 0.12 — Capas más fuertes
- [ ] Acceso controlado a carpetas.
- [ ] Reglas de reducción de ataques, primero en modo de prueba, con informe de lo que se habría bloqueado.
- [ ] Scripts desarmados: `.js`, `.vbs` y `.hta` no se ejecutan con doble clic.
- [ ] Perfiles: Tranquilo, Equilibrado y Estricto.

**Listo cuando:** una semana en Equilibrado sin romper ningún programa de uso diario.

### 0.13 — Botón de pánico
- [ ] Cortar toda la red desde la ventana, la bandeja o un atajo de teclado.
- [ ] El corte es temporal por diseño: si Argos se cierra o la PC reinicia, la red vuelve.
- [ ] Opción de que una trampa crítica lo active sola (apagada de fábrica).
- [ ] Aviso al celular. Tiene que salir **antes** del corte o por una excepción propia.

**Listo cuando:** se corta en menos de un segundo y no hay forma de quedarse sin internet para siempre.

---

## Etapa 4 · Blindar

### 0.14 — Ver las conexiones
- [ ] Qué programa se conecta, adónde y desde cuándo, en vivo. Solo mirar.
- [ ] Firma digital de cada programa e historial.

### 0.15 — Firewall por programa
- [ ] Bloquear o permitir un programa con un clic.
- [ ] Modo «preguntar»: el primer intento de un programa nuevo se frena y aparece el aviso.
- [ ] Perfiles casa y wifi pública.
- [ ] Reglas propias separadas de las de Windows, para poder sacarlas todas juntas.

### 0.16 — Solo lo permitido
- [ ] Aprender durante unos días qué programas usás, sin bloquear nada.
- [ ] Mostrar qué se habría bloqueado y recién ahí ofrecer activarlo.
- [ ] Autorizar un programa nuevo desde el mismo aviso.
- [ ] Recuperación probada desde el arranque de Windows, **antes** de ofrecer esta función.

**Listo cuando** (toda la etapa)**:** un `.exe` nuevo bajado de internet no arranca hasta que el dueño lo autoriza.

---

## Etapa 5 · Versión 1.0
- [ ] Un mes de uso real sin falsas alarmas sin resolver.
- [ ] Revisión de seguridad externa, o al menos de alguien que no escribió el código.
- [ ] Instalador con firma digital, para que Windows no lo marque como desconocido.
- [ ] Desinstalar deja la PC como estaba, y ofrece conservar los arreglos.
- [ ] Manual corto y página en el sitio de Tiniebla Studio, con `San Martín de los Andes, Argentina` al pie.

---

## Decisiones pendientes

| Decisión | Para cuándo | Notas |
|---|---|---|
| Firma digital del instalador | Antes de la 1.0 | Cuesta plata o exige requisitos. Es distinta de la firma de actualizaciones de la 0.4, que es gratis. |
| Canal de avisos al celular | 0.13 | WhatsApp por [advanced-whatsapp](https://github.com/elulikk/advanced-whatsapp), Telegram o correo. |
