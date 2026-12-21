# Mejoras — Argos

Ideas sueltas, todavía sin versión. Lo que se decide hacer pasa a [ROADMAP.md](ROADMAP.md) y se borra de acá.

**Filtro para que una idea pase al roadmap:** protege de algo que pasa de verdad, se puede explicar en dos renglones,
se puede deshacer y no agranda de más la parte con privilegios.

## Revisión semanal
**Fecha:** 2026-12-21.

**Avance de la semana**
- De la 0.1 a la 0.6.1 en siete días: 10 pasos de la tarea diaria y el resto fuera de ella. Hay nueve ojos andando,
  actualizaciones propias y revisión en vivo. Los últimos chequeos de GitHub y todas las publicaciones salieron bien.
- En curso: **0.6 — Más ojos**, 7 de 8 casillas. Falta el resumen general.

**Trabas**
- El resumen general está empezado en la copia de trabajo, sin subir: el motor está escrito, pero la pantalla de Inicio
  todavía no lo muestra. No salió de la tarea diaria, que no toca cambios ajenos, así que puede quedar frenado.
- Espera al dueño: la copia de la clave de firma fuera de la PC, y probar en su PC que apagar el firewall cambia el ojo
  en vivo (0.5.2).

**Prioridades para esta semana**
1. Cerrar la 0.6 con el resumen general. Si el avance local sigue sin subir, no pisarlo ni hacer otro paralelo: elegir
   un paso que no toque esos archivos.
2. Con la 0.6 cerrada, empezar la 0.7 por el motor de la base local y después conectarla. Las casillas ya están partidas.
3. Seguir con «Qué cambió desde ayer», que necesita la base.
4. La bandeja va después, de a una casilla. No adelantar trampas (0.8).

**Propuestas para el dueño**
- **Windows con soporte vigente** (en «Más ojos»): sin soporte no llegan parches aunque todo lo demás esté en verde, y
  la 24H2 de Home y Pro lo perdió el 13/10/2026. Es solo lectura y completa el ojo de Windows Update.
- **Certificados de arranque seguro al día** (en «Más ojos»): los de 2011 vencieron durante 2026, y hoy el ojo solo dice
  si el arranque seguro está prendido.
- **Exclusiones raras en Defender** (ya estaba): encaja con «Qué cambió desde ayer». Antes hay que comprobar si se
  pueden leer sin administrador.

## Trampas
- **USB desconfiado:** un teclado nuevo queda frenado hasta aprobarlo, contra pendrives que escriben comandos solos.
  Cuidado: puede dejar a alguien sin teclado, y las primeras teclas podrían pasar antes del freno.
- **Claves falsas** en un archivo, que avisen si alguien intenta usarlas.
- **Carpeta compartida señuelo** para detectar a alguien husmeando en la red de casa.
- **Señuelos que envejecen bien:** que cambien de fecha cada tanto para que no parezcan abandonados.

## Más ojos
- Extensiones del navegador con permisos excesivos.
- Tareas programadas y servicios nuevos, o sin firma.
- Exclusiones raras en Defender: es de lo primero que agrega un malware.
- Archivo `hosts` y DNS cambiados.
- Certificados raíz agregados a mano.
- Programas desactualizados con fallas conocidas.
- Copias de seguridad: cuándo fue la última y si alguna queda desconectada.
- Wifi: si la red actual es abierta o usa un cifrado viejo.
- Windows con soporte vigente: avisa si tu versión ya no recibe parches, y cuándo se termina (encajaría en la 0.7).
- Certificados de arranque seguro: si ya se pasaron a los de 2023, para que el arranque siga recibiendo arreglos (0.7).
- Protección de LSA: si Windows cuida el proceso que guarda tus contraseñas, para que un programa no las robe (0.7).
- SmartScreen: si está prendido el aviso antes de abrir un programa desconocido bajado de internet (0.7).
- Inicio de sesión automático: si la PC entra sola sin pedir clave, cualquiera que la prenda ve tus archivos (0.7).

## Interfaz
- **El gigante:** una figura con muchos ojos que se van abriendo a medida que la PC queda protegida.
- Modo técnico: ver la fuente exacta de cada dato.
- Buscador Ctrl+K.
- Modo revisión rápida para quien arregla PC ajenas: un informe en un minuto, sin instalar nada.
- Temas visuales.

## Avisos
- Horario de silencio, salvo alarmas críticas.
- Resumen semanal: «esta semana no pasó nada» también es información.
- Ver varias PC de la familia desde una sola.

## Motor
- Pruebas en máquina virtual con instantáneas, para verificar el «deshacer todo».
- Compilaciones reproducibles, para que cualquiera compruebe que el instalador sale de este código.
- Inglés como segundo idioma.
