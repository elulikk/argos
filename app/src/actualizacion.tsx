import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useRef, useState } from "react";
import { horaCorta } from "./tipos";

/** Lo que manda el motor (ver `actualizador.rs`). */
export type EstadoActualizacion =
  | { estado: "sinBuscar" }
  | { estado: "buscando" }
  | { estado: "alDia"; revisadoMs: number | null }
  | { estado: "bajando"; version: string; bajado: number; total: number | null }
  | { estado: "lista"; version: string; novedades: string }
  | { estado: "instalando"; version: string }
  | { estado: "fallo"; motivo: string; detalle: string; revisadoMs: number | null };

export type Actualizacion = {
  estado: EstadoActualizacion;
  buscar: () => void;
  instalar: () => void;
  /** Si «Actualizar Argos» no pudo lanzar el instalador. */
  error: string | null;
};

/** Sigue el estado del actualizador del motor. */
export function useActualizacion(): Actualizacion {
  const [estado, setEstado] = useState<EstadoActualizacion>({ estado: "sinBuscar" });
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let vivo = true;
    const dejar = listen<EstadoActualizacion>("actualizacion", (e) => setEstado(e.payload));
    invoke<EstadoActualizacion>("estado_actualizacion")
      .then((e) => vivo && setEstado(e))
      .catch((e: unknown) => setError(String(e)));
    return () => {
      vivo = false;
      void dejar.then((f) => f());
    };
  }, []);

  const buscar = useCallback(() => {
    setError(null);
    invoke("buscar_actualizacion").catch((e: unknown) => setError(String(e)));
  }, []);

  const instalar = useCallback(() => {
    setError(null);
    invoke("instalar_actualizacion").catch((e: unknown) => setError(String(e)));
  }, []);

  return { estado, buscar, instalar, error };
}

function porcentaje(bajado: number, total: number | null): number | null {
  if (!total) return null;
  return Math.min(100, Math.round((bajado / total) * 100));
}

/** Una línea que dice en qué anda el actualizador. */
export function textoDeActualizacion(e: EstadoActualizacion): string {
  switch (e.estado) {
    case "sinBuscar":
      return "Todavía no se buscaron actualizaciones.";
    case "buscando":
      return "Buscando si hay una versión nueva…";
    case "alDia":
      return `Argos está al día. Se fijó a las ${horaCorta(e.revisadoMs)} y vuelve a fijarse cada 3 horas.`;
    case "bajando": {
      const p = porcentaje(e.bajado, e.total);
      return `Preparando la versión ${e.version}${p === null ? "" : ` (${p} %)`}. Podés seguir usando Argos.`;
    }
    case "lista":
      return `La versión ${e.version} está lista para instalar. Su firma se verificó.`;
    case "instalando":
      return `Instalando la versión ${e.version}. Argos se cierra y se vuelve a abrir solo.`;
    case "fallo":
      return `${e.motivo} Argos sigue funcionando igual.`;
  }
}

/** Las novedades de la versión, como vienen del changelog: un renglón por cambio. */
function NovedadesDeVersion({ texto }: { texto: string }) {
  const renglones = texto
    .split("\n")
    .map((r) => r.replace(/^[-*]\s*/, "").trim())
    .filter((r) => r && !r.startsWith("#"));
  if (renglones.length === 0) return <p className="suave">Esta versión no trae notas.</p>;
  return (
    <ul className="novedades-version">
      {renglones.map((r, i) => (
        <li key={i}>{r}</li>
      ))}
    </ul>
  );
}

/** El cuadro de «Actualizar Argos», con las novedades y el botón que instala. */
function Dialogo({ a, abierto, cerrar }: { a: Actualizacion; abierto: boolean; cerrar: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (abierto && !d.open) d.showModal();
    if (!abierto && d.open) d.close();
  }, [abierto]);

  const e = a.estado;
  return (
    <dialog ref={ref} className="dialogo" onClose={cerrar} aria-labelledby="titulo-actualizar">
      <h2 id="titulo-actualizar">Actualizar Argos</h2>
      {e.estado === "lista" && (
        <>
          <p>
            Ya está bajada la versión <strong>{e.version}</strong> y su firma se verificó. Al actualizar, Argos se
            cierra, se instala la versión nueva y se vuelve a abrir. Si algo falla, queda la que tenés ahora.
          </p>
          <h3>Qué trae</h3>
          <NovedadesDeVersion texto={e.novedades} />
        </>
      )}
      {e.estado === "instalando" && (
        <>
          <p aria-live="polite">{textoDeActualizacion(e)}</p>
          <progress aria-label="Instalando" />
        </>
      )}
      {e.estado !== "lista" && e.estado !== "instalando" && <p>{textoDeActualizacion(e)}</p>}
      {a.error && <p role="alert">{a.error}</p>}
      <div className="botones">
        <button type="button" className="boton secundario" onClick={cerrar}>
          Más tarde
        </button>
        {e.estado === "lista" && (
          <button type="button" className="boton" onClick={a.instalar}>
            Actualizar ahora
          </button>
        )}
      </div>
    </dialog>
  );
}

/** En la barra de estado: el progreso mientras se prepara, y «Actualizar Argos» cuando está lista. */
export function AvisoDeActualizacion({ a }: { a: Actualizacion }) {
  const [abierto, setAbierto] = useState(false);
  const e = a.estado;
  return (
    <>
      {e.estado === "bajando" && (
        <span className="aviso-actualizacion">
          Preparando Argos {e.version}
          <progress
            max={100}
            value={porcentaje(e.bajado, e.total) ?? undefined}
            aria-label={`Preparando la versión ${e.version}`}
          />
        </span>
      )}
      {(e.estado === "lista" || e.estado === "instalando") && (
        <button type="button" className="boton chico" onClick={() => setAbierto(true)}>
          {e.estado === "lista" ? `Actualizar Argos a la ${e.version}` : "Instalando…"}
        </button>
      )}
      <Dialogo a={a} abierto={abierto} cerrar={() => setAbierto(false)} />
    </>
  );
}

/** En «Acerca de»: cómo están las actualizaciones, siempre a mano. */
export function PanelDeActualizacion({ a }: { a: Actualizacion }) {
  const [abierto, setAbierto] = useState(false);
  const e = a.estado;
  const ocupado = e.estado === "buscando" || e.estado === "bajando" || e.estado === "instalando";
  return (
    <section aria-labelledby="titulo-actualizaciones">
      <h2 id="titulo-actualizaciones" className="subtitulo">
        Actualizaciones
      </h2>
      <p className="suave" aria-live="polite">
        {textoDeActualizacion(e)}
      </p>
      {e.estado === "fallo" && (
        <details className="detalle">
          <summary>Detalle técnico</summary>
          <p>
            {e.detalle} ({horaCorta(e.revisadoMs)})
          </p>
        </details>
      )}
      {a.error && <p role="alert">{a.error}</p>}
      {e.estado === "lista" ? (
        <button type="button" className="boton" onClick={() => setAbierto(true)}>
          Actualizar Argos
        </button>
      ) : (
        <button type="button" className="boton secundario" onClick={a.buscar} disabled={ocupado}>
          {e.estado === "buscando" ? "Buscando…" : e.estado === "bajando" ? "Preparando…" : e.estado === "instalando" ? "Instalando…" : "Buscar ahora"}
        </button>
      )}
      <Dialogo a={a} abierto={abierto} cerrar={() => setAbierto(false)} />
    </section>
  );
}
