import { horaCorta, type Identidad, type Revisado } from "./tipos";

type Props = { identidad: Identidad | null; error: string | null; revisado: Revisado };

function textoDeRevision({ revisando, ultima }: Revisado): string {
  if (revisando) return "Revisando…";
  if (ultima === null) return "Todavía no se revisó nada";
  return `Última revisión: ${horaCorta(ultima)}`;
}

export function BarraDeEstado({ identidad, error, revisado }: Props) {
  return (
    <footer className="estado">
      {error ? (
        <span role="alert">No se pudo hablar con el motor: {error}</span>
      ) : (
        <>
          <span>{textoDeRevision(revisado)}</span>
          <span>{identidad ? `Versión ${identidad.version} · ${identidad.estudio}` : "Abriendo…"}</span>
        </>
      )}
    </footer>
  );
}
