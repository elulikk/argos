import logo from "../arte/argos.svg";
import { ORDEN_DEL_MENU, PANTALLAS, type IdPantalla } from "./pantallas";

type Props = { actual: IdPantalla; alElegir: (id: IdPantalla) => void };

export function Menu({ actual, alElegir }: Props) {
  return (
    <aside className="menu">
      <div className="marca">
        <img src={logo} alt="" width={36} height={36} />
        <span>Argos</span>
      </div>
      <nav aria-label="Menú principal">
        <ul>
          {ORDEN_DEL_MENU.map((id) => (
            <li key={id}>
              <button type="button" aria-current={id === actual ? "page" : undefined} onClick={() => alElegir(id)}>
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
