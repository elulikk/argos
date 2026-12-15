import { Ojo } from "./Ojo";
import type { Estado } from "./tipos";

type Muestra = { nombre: string; estado: Estado; resumen: string; motivo?: string };

/** Datos inventados para ver cómo va a quedar la pantalla. No salen de esta PC. */
const MUESTRAS: Muestra[] = [
  { nombre: "Antivirus", estado: "bien", resumen: "Activo y al día." },
  { nombre: "Firewall", estado: "atencion", resumen: "Apagado en las redes públicas." },
  { nombre: "Windows Update", estado: "mal", resumen: "Hace 60 días que no se actualiza." },
  {
    nombre: "Cifrado del disco",
    estado: "desconocido",
    resumen: "Para leerlo hace falta el servicio de Argos.",
    motivo: "Leer el cifrado pide permisos de administrador.",
  },
];

export function Inicio() {
  return (
    <>
      <h1>Inicio</h1>
      <p className="suave">
        Argos todavía no revisa tu PC. Por ahora es solo la ventana: los controles se van a ir sumando de a uno.
      </p>

      <section className="muestra" aria-labelledby="titulo-muestra">
        <h2 id="titulo-muestra">
          <span className="etiqueta-muestra">Muestra</span> Así se va a ver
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
