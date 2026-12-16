import { AvisoDeActualizacion, type Actualizacion } from "./actualizacion";
import { horaCorta, type Identidad, type Revisado } from "./tipos";

type Props = { identidad: Identidad | null; error: string | null; revisado: Revisado; actualizacion: Actualizacion };

function textoDeRevision({ revisando, ultima }: Revisado): string {
  if (revisando) return "Revisando…";
  if (ultima === null) return "Todavía no se revisó nada";
  return `Última revisión: ${horaCorta(ultima)}`;
}

export function BarraDeEstado({ identidad, error, revisado, actualizacion }: Props) {
  return (
    <footer className="estado">
      {error ? (
        <span role="alert">No se pudo hablar con el motor: {error}</span>
      ) : (
        <>
          <span>{textoDeRevision(revisado)}</span>
          <span className="estado-derecha">
            <AvisoDeActualizacion a={actualizacion} />
            <span>{identidad ? `Versión ${identidad.version} · ${identidad.estudio}` : "Abriendo…"}</span>
          </span>
        </>
      )}
    </footer>
  );
}
