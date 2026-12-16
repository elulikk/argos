import { useRef, type KeyboardEvent } from "react";
import logo from "../arte/argos.svg";
import { ORDEN_DEL_MENU, PANTALLAS, type IdPantalla } from "./pantallas";

type Props = { actual: IdPantalla; alElegir: (id: IdPantalla) => void };

/** Adónde lleva cada tecla dentro del menú, a partir de la posición actual. */
function destino(tecla: string, desde: number, total: number): number | null {
  switch (tecla) {
    case "ArrowDown":
      return (desde + 1) % total;
    case "ArrowUp":
      return (desde - 1 + total) % total;
    case "Home":
      return 0;
    case "End":
      return total - 1;
    default:
      return null;
  }
}

export function Menu({ actual, alElegir }: Props) {
  const botones = useRef<(HTMLButtonElement | null)[]>([]);

  /** Las flechas, Inicio y Fin mueven el foco entre las opciones; Enter o Espacio la abren. */
  function alTeclear(evento: KeyboardEvent<HTMLUListElement>) {
    const desde = botones.current.findIndex((b) => b === document.activeElement);
    if (desde < 0) return;
    const hacia = destino(evento.key, desde, ORDEN_DEL_MENU.length);
    if (hacia === null) return;
    evento.preventDefault();
    botones.current[hacia]?.focus();
  }

  return (
    <aside className="menu">
      <div className="marca">
        <img src={logo} alt="" width={36} height={36} />
        <span>Argos</span>
      </div>
      <nav aria-label="Menú principal">
        <ul onKeyDown={alTeclear}>
          {ORDEN_DEL_MENU.map((id, i) => (
            <li key={id}>
              <button
                type="button"
                ref={(b) => {
                  botones.current[i] = b;
                }}
                aria-current={id === actual ? "page" : undefined}
                onClick={() => alElegir(id)}
              >
                <svg viewBox="0 0 24 24" width={20} height={20} aria-hidden="true">
                  <path d={PANTALLAS[id].icono} />
                </svg>
                {PANTALLAS[id].nombre}
              </button>
            </li>
          ))}
        </ul>
      </nav>
    </aside>
  );
}
