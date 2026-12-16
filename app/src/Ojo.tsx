import type { Estado } from "./tipos";

/**
 * Cómo se dice y se dibuja cada estado. Siempre van juntos el ojo, la marca y el texto:
 * el estado nunca depende solo del color.
 */
const ESTADOS: Record<Estado, { texto: string; marca: string; parpado: string }> = {
  // Ojo abierto del todo.
  bien: { texto: "Bien", marca: "M5 12.5 10 17l9-10", parpado: "M2 12s3.6-6 10-6 10 6 10 6" },
  // Ojo entornado: el párpado baja hasta la mitad.
  atencion: { texto: "Atención", marca: "M12 6v7M12 17v.5", parpado: "M2 12s3.6-3 10-3 10 3 10 3" },
  // Ojo cerrado, con pestañas.
  mal: { texto: "Mal", marca: "M7 7l10 10M17 7 7 17", parpado: "" },
  // Ojo con la pupila en duda.
  desconocido: {
    texto: "No se pudo saber",
    marca: "M9.5 9a2.5 2.5 0 1 1 3.5 2.3c-.7.3-1 .9-1 1.7M12 17v.5",
    parpado: "M2 12s3.6-6 10-6 10 6 10 6",
  },
};

/** El dibujo del ojo según el estado. Es decorativo: el texto de al lado dice lo mismo. */
function Dibujo({ estado }: { estado: Estado }) {
  if (estado === "mal") {
    return (
      <svg className="ojo-dibujo" viewBox="0 0 24 24" width={22} height={22} aria-hidden="true">
        <path d="M2 11s3.6 5 10 5 10-5 10-5" />
        <path d="M5 14.2 3.5 16.5M9.2 15.7 8.6 18.4M14.8 15.7l.6 2.7M19 14.2l1.5 2.3" />
      </svg>
    );
  }
  const { parpado } = ESTADOS[estado];
  return (
    <svg className="ojo-dibujo" viewBox="0 0 24 24" width={22} height={22} aria-hidden="true">
      <path d={parpado} />
      <path d="M2 12s3.6 6 10 6 10-6 10-6" />
      {estado === "desconocido" ? (
        <circle cx={12} cy={12} r={3} strokeDasharray="2 2" />
      ) : (
        <circle cx={12} cy={estado === "atencion" ? 13 : 12} r={estado === "atencion" ? 2.5 : 3} />
      )}
    </svg>
  );
}

type Props = {
  estado: Estado;
  /** Por qué no se pudo saber. Solo tiene sentido con el estado «desconocido». */
  motivo?: string;
};

/**
 * El «ojo»: cómo está un control, con dibujo, marca y texto.
 * Si hay un motivo, el ojo se puede enfocar con Tab y el motivo aparece al enfocarlo o al pasar el mouse.
 */
export function Ojo({ estado, motivo }: Props) {
  const { texto, marca } = ESTADOS[estado];
  const aclaracion = estado === "desconocido" && motivo ? motivo : undefined;
  return (
    <span className={`ojo ${estado}`} tabIndex={aclaracion ? 0 : undefined}>
      <Dibujo estado={estado} />
      <svg className="ojo-marca" viewBox="0 0 24 24" width={14} height={14} aria-hidden="true">
        <path d={marca} />
      </svg>
      <span>{texto}</span>
      {aclaracion && (
        <span className="ojo-motivo">
          <span className="solo-lector">: </span>
          {aclaracion}
        </span>
      )}
    </span>
  );
}
