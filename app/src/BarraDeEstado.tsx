import type { Identidad } from "./tipos";

type Props = { identidad: Identidad | null; error: string | null };

export function BarraDeEstado({ identidad, error }: Props) {
  return (
    <footer className="estado">
      {error ? (
        <span role="alert">No se pudo hablar con el motor: {error}</span>
      ) : (
        <>
          <span>Todavía no se revisó nada</span>
          <span>{identidad ? `Versión ${identidad.version} · ${identidad.estudio}` : "Abriendo…"}</span>
        </>
      )}
    </footer>
  );
}
