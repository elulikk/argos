import { invoke } from "@tauri-apps/api/core";
import { Fragment, useEffect, useState } from "react";

type Tipo = "nuevo" | "cambio" | "arreglo" | "quitado" | "otro";
type Cambio = { tipo: Tipo; texto: string };
type Version = { version: string | null; fecha: string | null; titulo: string | null; cambios: Cambio[] };

/** Cómo se nombra y se dibuja cada clase de cambio: siempre con texto, no solo con el ícono. */
const TIPOS: Record<Tipo, { texto: string; icono: string }> = {
  nuevo: { texto: "Nuevo", icono: "M12 5v14M5 12h14" },
  cambio: { texto: "Cambio", icono: "M4 12h15M13 6l6 6-6 6" },
  arreglo: { texto: "Arreglo", icono: "M5 12.5 10 17l9-10" },
  quitado: { texto: "Quitado", icono: "M5 12h14" },
  otro: { texto: "Otro", icono: "M12 12h.01" },
};

/** Muestra el `código` del changelog como código y el resto como texto. */
function Texto({ texto }: { texto: string }) {
  return (
    <>
      {texto.split("`").map((parte, i) => (
        <Fragment key={i}>{i % 2 === 1 ? <code>{parte}</code> : parte}</Fragment>
      ))}
    </>
  );
}

export function Novedades() {
  const [versiones, setVersiones] = useState<Version[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    invoke<Version[]>("novedades")
      .then(setVersiones)
      .catch((e: unknown) => setError(String(e)));
  }, []);

  return (
    <>
      <h1>Novedades</h1>
      <p className="suave">Qué cambió en cada versión de Argos, de la más nueva a la más vieja.</p>

      {error && <p className="suave">No se pudieron leer las novedades: {error}</p>}
      {!error && !versiones && <p className="suave">Leyendo las novedades…</p>}
      {versiones?.length === 0 && <p className="suave">Todavía no hay novedades para mostrar.</p>}

      {versiones?.map(({ version, fecha, titulo, cambios }) => (
        <section key={version ?? "sin-publicar"} className="version" aria-label={version ?? "Sin publicar"}>
          <h2>
            {version ? `Versión ${version}` : "Todavía sin publicar"}
            {titulo && <span className="suave"> · {titulo}</span>}
          </h2>
          <p className="fecha">{fecha ?? (version ? "Sin fecha" : "Ya está en esta copia de Argos.")}</p>
          <ul className="cambios">
            {cambios.map(({ tipo, texto }, i) => (
              <li key={i}>
                <span className={`tipo-cambio ${tipo}`}>
                  <svg viewBox="0 0 24 24" width={14} height={14} aria-hidden="true">
                    <path d={TIPOS[tipo].icono} />
                  </svg>
                  {TIPOS[tipo].texto}
                </span>
                <span>
                  <Texto texto={texto} />
                </span>
              </li>
            ))}
          </ul>
        </section>
      ))}
    </>
  );
}
