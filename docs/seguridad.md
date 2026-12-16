# Seguridad

## De qué protege

| Amenaza | Cómo ayuda Argos | Versión |
|---|---|---|
| Protecciones apagadas sin que nadie lo note | Los ojos y el aviso de cambios | 0.3 – 0.7 |
| Ransomware | Carpeta trampa, acceso controlado a carpetas | 0.9, 0.12 |
| Alguien husmeando en la PC | Archivos señuelo, usuario inventado | 0.8 – 0.10 |
| Un archivo malicioso que te mandan | Scripts desarmados, reglas de ataque, solo lo permitido | 0.12, 0.16 |
| Un programa que manda datos afuera | Ver y bloquear conexiones por programa | 0.14 – 0.15 |

## De qué no protege

- **Robo de contraseñas con páginas falsas.** Para eso: verificación en dos pasos, passkeys y gestor de contraseñas.
- **Un atacante que ya es administrador.** Puede apagar Argos, como puede apagar casi cualquier cosa.
- **Malware dentro de un programa permitido**, como el navegador.
- **Los primeros archivos de un ransomware.** La trampa avisa rápido, pero algo puede perderse antes. Las copias de seguridad no se reemplazan.

La app dice esto mismo, con estas palabras. Un programa de seguridad que exagera es peligroso.

## Cómo se protege Argos a sí mismo

**La parte con privilegios**
- Lista cerrada de órdenes con parámetros validados. Nunca rutas, comandos ni claves de registro libres.
- El canal solo acepta conexiones locales y del usuario autorizado, y el servicio no confía en lo que dice la ventana.
- El servicio no escucha en la red y sus archivos quedan en una carpeta que un usuario común no puede modificar.
- Los cambios peligrosos piden confirmación de administrador de Windows, no solo un botón en la ventana.

**El código**
- `unsafe` solo en `argos-windows`, con un comentario que justifique cada uso.
- Pocas dependencias, versiones fijadas y `cargo audit` + `npm audit` en cada push.
- La ventana no carga nada de internet: contenido local y política de contenido estricta.

**La entrega**
- Actualizaciones firmadas y verificadas. Sin firma válida no se instala nada.
- La firma tiene que decir la misma versión que anuncia el release: no se puede hacer pasar un instalador viejo por uno
  nuevo, ni volver a una versión anterior.
- La clave de firma no toca el repo. Si se pierde, las PC instaladas no pueden actualizarse; si se filtra, alguien
  podría firmar una versión falsa. Vive en la carpeta del usuario del dueño y en los secretos de GitHub, con una copia
  fuera de la PC. No tiene contraseña: es una decisión del dueño, y la protege no estar en ningún otro lado.
- La salida de emergencia (`ACTUALIZAR_ARGOS.bat`) solo baja de los releases del repo, por HTTPS, y pregunta antes de
  instalar. No verifica la firma como la app: es para cuando Argos no abre.

## El repo es público

El código lo puede leer cualquiera, también un atacante. Por eso:
- La seguridad no puede depender de que algo sea secreto.
- Los nombres y lugares de los señuelos **no están en el código**: se eligen en cada PC y solo el dueño los conoce.
- Nunca se suben claves, registros, informes reales ni capturas con datos personales.

## Reglas de prueba

- Nada de malware real: se usa el simulador propio de la 0.9 y el archivo de prueba estándar EICAR.
- Lo que cambia el sistema se prueba primero en una máquina virtual con instantánea.
- Argos se prueba solo en equipos propios o con autorización del dueño.

## Avisar de una falla

Mientras no haya una versión publicada, alcanza con abrir un *issue*. Antes de la 0.4 se activa el aviso privado de
vulnerabilidades de GitHub.
