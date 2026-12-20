# Novedades — Argos

Formato [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) en español. ✨ nuevo · 🔧 cambio · 🐛 arreglo · 🗑️ quitado

La app lee este archivo para mostrar la pantalla «Novedades».

## [Sin publicar]

## [0.6.1] — 2026-12-20 · Programas que arrancan con Windows

- ✨ Noveno control: Argos mira qué programas arrancan solos con Windows (el registro y las carpetas de Inicio) y si cada uno tiene una firma digital válida que diga quién lo hizo. Todo firmado es verde; un programa sin firma, o que arranca un script, es naranja; una firma rota (el archivo cambió después de firmarse) es rojo. Lo que apagaste en el Administrador de tareas no cuenta. En el detalle técnico está la lista completa, con quién firmó cada uno. No pide administrador ni va a internet.

## [0.6.0] — 2026-12-19 · Cifrado del disco

- ✨ Octavo control: Argos se fija si el disco donde está Windows está cifrado con BitLocker, para que quien se lleve la PC o saque el disco no pueda leer tus archivos. Cifrado es verde; sin cifrar, cifrándose, con la protección suspendida o con el cifrado sin activar es naranja, con qué hacer. No pide administrador.
- 🔧 Los números de versión ahora siguen al roadmap: esta es la primera de la etapa «0.6 — Más ojos».

## [0.5.3] — 2026-12-19 · TPM

- ✨ Séptimo control: Argos se fija si la PC tiene un TPM, el chip que guarda las claves de Windows Hello y del cifrado del disco para que no se puedan copiar. Un TPM 2.0 habilitado es verde; si Windows no encuentra ninguno (suele estar apagado en el firmware, como «PTT» o «fTPM»), si es un 1.2 viejo, si está deshabilitado o bloqueado por intentos fallidos, es naranja, con qué hacer.

## [0.5.2] — 2026-12-19 · En vivo

- ✨ En vivo: con la ventana abierta, los ojos se actualizan solos cuando Windows avisa un cambio (se apaga el firewall, cambia el antivirus, termina una actualización, se toca el Escritorio remoto). Lo que Windows no avisa se revisa igual cada 5 minutos y cada vez que volvés a la ventana. En Inicio ves si está andando y cuál fue el último aviso.

## [0.5.1] — 2026-12-19 · Cuatro ojos más

- ✨ Sexto control: Argos se fija si están prendidas la integridad de memoria (no deja entrar drivers malos o modificados al corazón de Windows) y el arranque seguro (que nada se cuele antes de que arranque Windows). Si alguna está apagada, o la PC arranca en modo BIOS heredado, lo marca en naranja con cómo prenderla.
- ✨ Quinto control: Argos se fija si Escritorio remoto acepta conexiones y si sigue instalado SMBv1, un protocolo viejo para compartir archivos. Escritorio remoto prendido, o el cliente de SMBv1 instalado, es naranja; Escritorio remoto sin pedir identificarse antes, o el servidor de SMBv1 prendido, es rojo.
- ✨ Cuarto control: Argos se fija si el Control de cuentas (UAC) está prendido y pregunta antes de dar permisos de administrador, y si tu usuario de todos los días es administrador. UAC apagado o que no pregunta es rojo; un usuario administrador, o el aviso sin oscurecer la pantalla, es naranja.
- ✨ Tercer control: Argos se fija cuándo instaló Windows actualizaciones por última vez y si falta reiniciar. Más de 45 días sin actualizar, o un reinicio pendiente, lo marca en naranja; más de 90 días, en rojo.

## [0.5.0] — 2026-12-17 · El segundo ojo: firewall

- 🔧 Los controles se revisan todos a la vez. Si uno se traba o falla, ese queda en «no se pudo saber» con el motivo y los demás se muestran igual; ninguno espera más de 15 segundos.
- ✨ Segundo control: Argos se fija si el firewall de Windows está prendido en las redes de dominio, privadas y públicas. Si está apagado en la red que estás usando lo marca en rojo; si es en otro tipo de red, en naranja.

## [0.4.1] — 2026-12-16 · Primera actualización

- 🔧 Primera versión que llega sola por el actualizador: comprueba que Argos pasa de la 0.4.0 a la 0.4.1 sin que hagas nada más que tocar «Actualizar Argos».

## [0.4.0] — 2026-12-16 · Actualizaciones propias

- 🐛 En un Windows sin Centro de seguridad (como Windows Server) Argos abre igual y el antivirus dice «no se pudo saber», en vez de no arrancar.
- ✨ Argos es código abierto con licencia MIT. Lo dice «Acerca de».
- ✨ Argos se actualiza solo: se fija al abrir y cada 3 horas, baja la versión nueva aparte mientras lo usás, verifica su firma y recién ahí aparece «Actualizar Argos», con las novedades. Si algo falla, queda la versión que tenías. En «Acerca de» ves cómo está y podés buscar en el momento.
- ✨ Instalador `Setup.exe` con la marca de Tiniebla Studio. Se instala para tu usuario, sin pedir administrador.
- ✨ Salida de emergencia `ACTUALIZAR_ARGOS.bat`, en la carpeta de Argos, por si un día no abre.

## [0.3.0] — 2026-12-15 · El primer ojo: antivirus

- ✨ Primer control real: Argos le pregunta al Centro de seguridad de Windows si tenés un antivirus activo y al día (vale cualquiera, no solo Defender). Lo revisa al abrir, y con «Revisar ahora» cuando quieras; muestra la hora de la última revisión y el detalle técnico a un clic.

## [0.2.0] — 2026-12-15 · Interfaz simple

- ✨ La ventana ahora tiene tres zonas: menú al costado, contenido y barra de estado.
- ✨ Inicio muestra cómo se van a ver los controles, con datos de muestra marcados como tales.
- ✨ Pantalla «Acerca de»: nombre, versión, créditos de Tiniebla Studio y qué hace Argos con tus datos.
- ✨ Pantalla «Novedades»: qué cambió en cada versión, sacado del registro de cambios del proyecto.
- ✨ Tema claro y oscuro: Argos sigue el que tengas elegido en Windows. Los avisos van en naranja, nunca en amarillo.
- ✨ El «ojo» de cada control: abierto si está bien, entornado si pide atención, cerrado si está mal y con la pupila en duda si no se pudo saber. Siempre con dibujo, marca y texto, no solo color.
- ✨ Argos se maneja con el teclado: «Saltar al contenido», flechas para recorrer el menú, el foco sigue a la pantalla que abrís y el motivo de «no se pudo saber» se lee al enfocar el ojo. Está explicado en «Acerca de», y en el modo de alto contraste de Windows la opción elegida se marca con un borde.

## [0.1.0] — 2026-12-14 · Una ventana que se abre

- ✨ Primera ventana de Argos, con su ícono, el nombre y la versión.
- ✨ Si ya está abierto, volver a abrirlo trae al frente la ventana que ya estaba.
- ✨ Acceso directo en el escritorio (`tools/crear-acceso.ps1`).
- ✨ Idea, roadmap, plan de mejoras, arquitectura y modelo de seguridad del proyecto.
