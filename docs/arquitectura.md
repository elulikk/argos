# Arquitectura

Es el plan. Lo que esté marcado «a validar» se prueba en la versión que lo usa, y este documento se corrige si la
realidad dice otra cosa.

## Lenguajes y por qué

| Pieza | Tecnología | Motivo |
|---|---|---|
| Motor y servicio | **Rust** | Nativo y rápido, y evita de raíz la mayoría de los errores de memoria, que en un programa con privilegios serían fallas de seguridad. |
| Ventana | **Tauri 2 + React + TypeScript** | Interfaz linda y liviana: usa el WebView2 que ya trae Windows 11. Tiene actualizaciones firmadas incluidas. |
| Windows | Crate **`windows`** de Microsoft | Acceso directo a las API del sistema, sin depender de leer la salida de PowerShell. |
| Datos | **SQLite** | Historial local en un solo archivo. |

El costo: se escribe más código que en Python y Rust tarda en aprenderse. Se acepta a cambio de robustez.

## Las piezas

```
┌──────────────────────────┐    canal local     ┌───────────────────────────┐
│  argos-app (la ventana)  │ ─────────────────► │  argos-servicio           │
│  usuario común           │  órdenes de una    │  privilegios altos        │
│  Tauri + React           │ ◄───────────────── │  sin ventana, sin internet│
└────────────┬─────────────┘    lista cerrada   └─────────────┬─────────────┘
             │                                                │
             └──────────────►  argos-nucleo  ◄────────────────┘
                        tipos, controles y reglas
```

**El servicio recién aparece en la 0.10.** Hasta ahí, Argos es un solo programa sin privilegios.

```
Argos/
  Cargo.toml               workspace de Rust
  crates/
    argos-nucleo/          contrato de los controles, estados, resumen. Sin Windows: se prueba en cualquier lado
    argos-datos/           la memoria: guarda las revisiones en SQLite y las vuelve a leer. Sin Windows
    argos-windows/         lectura y cambios reales con las API de Windows. Único lugar con `unsafe`
    argos-protocolo/       mensajes entre la ventana y el servicio (0.10)
    argos-servicio/        servicio de Windows (0.10)
  app/
    src/                   React + TypeScript
    src-tauri/             puente entre la ventana y el motor
  docs/
```

## Contrato de un control

Cada ojo implementa lo mismo, así sumar uno no toca a los demás. Vive en `argos-nucleo/src/control.rs`:

```rust
pub enum Estado {
    Bien,
    Atencion,
    Mal,
    /// No se pudo leer. Nunca se muestra como «Bien».
    Desconocido { motivo: String },
}

pub struct Resultado {
    pub estado: Estado,
    pub explicacion: String, // «Microsoft Defender está activo y al día.»
    pub detalle: Vec<Dato>,  // datos técnicos (nombre y valor), para quien los quiera
}

pub trait Control: Send + Sync {
    fn id(&self) -> &'static str;     // "antivirus"
    fn nombre(&self) -> &'static str; // "Antivirus"
    fn revisar(&self) -> Resultado;
}

/// Le pone id, nombre y hora a lo que contestó el control: así queda una `Revision`.
pub fn revisar(control: &dyn Control, ahora: SystemTime) -> Revision;
```

La lectura real de Windows se le pasa al control desde afuera (`Antivirus::new(argos_windows::antivirus::leer)`), así
el núcleo se prueba con respuestas simuladas.
Los errores de lectura se convierten en `Desconocido` con su motivo. Cada control tiene un tiempo máximo.

## De dónde sale cada dato

| Función | Fuente prevista | ¿Administrador? |
|---|---|---|
| Antivirus | Centro de seguridad de Windows (`WscGetSecurityProviderHealth`) | No |
| Firewall | `INetFwPolicy2` | No |
| En vivo (avisos de cambio) | `RegNotifyChangeKeyValue` y `WscRegisterForChanges` | No |
| Cifrado de disco | `Win32_EncryptableVolume` | Sí |
| Señuelo modificado o borrado | `ReadDirectoryChangesW` | No |
| Señuelo **abierto** | Auditoría de archivos, evento de seguridad 4663 | Sí |
| Intento con el usuario inventado | Evento de seguridad 4625 | Sí |
| Conexiones por programa | `GetExtendedTcpTable` / `GetExtendedUdpTable` | No |
| Cortar o filtrar la red | Plataforma de filtrado de Windows (WFP), sin driver | Sí |
| Solo lo permitido | App Control for Business, primero en modo auditoría | Sí |

**A validar**
- 0.8: `ReadDirectoryChangesW` no avisa lecturas ni dice qué programa fue. Por eso la trampa completa espera al servicio.
- 0.10: la auditoría de archivos puede generar mucho ruido; se limita solo a los señuelos.
- 0.13: los filtros WFP de una sesión dinámica desaparecen al cerrarse la sesión. Es lo que garantiza que la red vuelva.
- 0.15: sin driver no se puede dejar una conexión «en espera». Se bloquea el primer intento y el programa reintenta.

## Actualizaciones

1. Al abrir y cada 3 horas se consulta el último release de GitHub.
2. Si hay versión nueva, se baja aparte mientras Argos sigue andando.
3. Se verifica la firma con la clave pública incluida en la app. Si no coincide, se descarta y se registra.
4. Aparece el botón «Actualizar Argos», con progreso y novedades.
5. Se instala y reabre. Si falla, queda la versión anterior.

Con el servicio instalado (0.10), es **el servicio** el que vuelve a verificar la firma antes de reemplazar sus propios
archivos: la ventana no tiene privilegios y no se le cree. Tampoco se acepta volver a una versión más vieja.
