import { Ojo } from "./Ojo";
import { horaCorta, type Estado, type PropsDePantalla, type Revisado, type Revision } from "./tipos";

type Muestra = { nombre: string; estado: Estado; resumen: string; motivo?: string };

/** Datos inventados para ver cómo van a quedar los controles que todavía no existen. No salen de esta PC. */
const MUESTRAS: Muestra[] = [
  { nombre: "Windows Update", estado: "mal", resumen: "Hace 60 días que no se actualiza." },
  {
    nombre: "Cifrado del disco",
    estado: "desconocido",
    resumen: "Para leerlo hace falta el servicio de Argos.",
    motivo: "Leer el cifrado pide permisos de administrador.",
  },
];

function Control({ r }: { r: Revision }) {
  return (
    <li className={`control ${r.estado}`}>
      <Ojo estado={r.estado} motivo={r.motivo} />
      <span className="nombre-control">{r.nombre}</span>
      <span>{r.explicacion}</span>
      <details className="detalle">
        <summary>Detalle técnico</summary>
        <dl>
          {r.detalle.map((d) => (
            <div key={d.nombre}>
              <dt>{d.nombre}</dt>
              <dd>{d.valor}</dd>
            </div>
          ))}
          <div>
            <dt>Revisado</dt>
            <dd>{horaCorta(r.hora)}</dd>
          </div>
        </dl>
      </details>
    </li>
  );
}

/** El nombre del ojo para mostrar, o su id si todavía no se revisó. */
function nombreDe(id: string, revisiones: Revision[] | null): string {
  return revisiones?.find((r) => r.id === id)?.nombre ?? id;
}

/** Dice si Argos está escuchando los avisos de Windows y cuál fue el último. */
function EnVivo({ revisado }: { revisado: Revisado }) {
  const { enVivo, ultimoAviso, revisiones } = revisado;
  if (enVivo === null) return null;
  if (!enVivo.activo) {
    return (
      <p className="en-vivo apagado">
        <span aria-hidden="true">○</span> En vivo apagado: {enVivo.fallas.join(" ")} Igual se revisa sola cada 5 minutos
        mientras la ventana está abierta.
      </p>
    );
  }
  const aviso = ultimoAviso
    ? ` Último aviso: ${ultimoAviso.ojos.map((o) => nombreDe(o, revisiones)).join(", ")}, a las ${horaCorta(ultimoAviso.hora)}.`
    : "";
  return (
    <div className="en-vivo">
      <p>
        <span aria-hidden="true">●</span> En vivo: los ojos se actualizan solos cuando Windows avisa un cambio.{aviso}
      </p>
      <details className="detalle">
        <summary>Qué escucha</summary>
        <p className="suave">
          Avisos del registro de Windows y del Centro de seguridad para: {enVivo.ojos.map((o) => nombreDe(o, revisiones)).join(", ")}.
          Lo que no avisa Windows (por ejemplo, si cambian los administradores) se revisa igual cada 5 minutos y cada
          vez que volvés a la ventana.
        </p>
        {enVivo.fallas.length > 0 && <p className="suave">No se pudo escuchar: {enVivo.fallas.join("; ")}.</p>}
      </details>
    </div>
  );
}

export function Inicio({ revisado }: PropsDePantalla) {
  const { revisiones, revisando, error, ultima, revisar } = revisado;
  return (
    <>
      <h1>Inicio</h1>
      <p className="suave">Por ahora Argos mira el antivirus, el firewall, Windows Update, el Control de cuentas, el acceso remoto (Escritorio remoto y SMBv1), la integridad de memoria, el arranque seguro, el TPM, el cifrado del disco y los programas que arrancan con Windows. Los demás controles se van a ir sumando de a uno.</p>

      <section aria-labelledby="titulo-pc">
        <div className="encabezado-revision">
          <h2 id="titulo-pc">Tu PC</h2>
          <button type="button" className="boton" onClick={revisar} disabled={revisando}>
            {revisando ? "Revisando…" : "Revisar ahora"}
          </button>
        </div>
        <p className="suave" aria-live="polite">
          {revisando
            ? "Revisando tu PC…"
            : ultima === null
              ? "Todavía no se revisó."
              : `Última revisión: ${horaCorta(ultima)}.`}
        </p>
        <EnVivo revisado={revisado} />
        {error && (
          <p role="alert">
            No se pudo terminar la revisión: {error}. Probá de nuevo con «Revisar ahora».
          </p>
        )}
        {revisiones && (
          <ul className="controles">
            {revisiones.map((r) => (
              <Control key={r.id} r={r} />
            ))}
          </ul>
        )}
      </section>

      <section className="muestra" aria-labelledby="titulo-muestra">
        <h2 id="titulo-muestra">
          <span className="etiqueta-muestra">Muestra</span> Lo que viene
        </h2>
        <p className="suave">Estos datos son inventados: no salen de tu PC.</p>
        <ul className="controles">
          {MUESTRAS.map(({ nombre, estado, resumen, motivo }) => (
            <li key={nombre} className={`control ${estado}`}>
              <Ojo estado={estado} motivo={motivo} />
              <span className="nombre-control">{nombre}</span>
              <span className="suave">{resumen}</span>
            </li>
          ))}
        </ul>
      </section>
    </>
  );
}
