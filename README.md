# Argos

**La PC con cien ojos y unas cuantas trampas.** Programa de seguridad para Windows 11, hecho por **Tiniebla Studio**.

Argos revisa que las protecciones de tu PC estén puestas, te explica en criollo qué falta, lo arregla con un botón
(y lo deshace con otro) y planta señuelos que delatan a quien ande tocando lo que no debe.

> **Estado: idea y plan.** Todavía no hay nada para instalar. El primer paso es la versión 0.1 del [roadmap](ROADMAP.md).

## Qué va a hacer

- **Mirar:** antivirus, firewall, actualizaciones, cifrado de disco, programas de inicio y más. Cada control es un «ojo».
- **Avisar:** señuelos, historial de cambios y alertas cuando pasa algo raro.
- **Actuar:** poner capas de seguridad y sacarlas, siempre con vuelta atrás.
- **Blindar:** control de conexiones por programa, botón de pánico y lista de programas permitidos.

Todo corre en tu PC. No usa inteligencia artificial, no pide cuenta y no manda tus datos a ningún lado.

## Qué no es

- No es un antivirus ni reemplaza a Microsoft Defender: lo complementa.
- No promete que nadie pueda entrar. Hace que entrar sea más difícil y que sea más probable enterarse.

## Documentos

| Archivo | Para qué |
|---|---|
| [docs/idea.md](docs/idea.md) | Qué es, para quién y qué lo distingue |
| [ROADMAP.md](ROADMAP.md) | Versiones, una por una, con lo que tiene que andar en cada una |
| [MEJORAS.md](MEJORAS.md) | Ideas sueltas que todavía no tienen versión |
| [docs/arquitectura.md](docs/arquitectura.md) | Lenguajes, piezas y cómo se hablan |
| [docs/seguridad.md](docs/seguridad.md) | De qué protege, de qué no, y cómo se protege Argos a sí mismo |
| [CHANGELOG.md](CHANGELOG.md) | Novedades |

## Tecnología

Rust para el motor y el servicio · Tauri 2 + TypeScript + React para la ventana · Windows 11.

---
Tiniebla Studio · San Martín de los Andes, Argentina
