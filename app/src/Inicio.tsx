type Estado = "bien" | "atencion" | "mal" | "desconocido";

type Muestra = { nombre: string; estado: Estado; resumen: string };

/** Cómo se dice y se dibuja cada estado: siempre ícono y texto, nunca solo color. */
const ESTADOS: Record<Estado, { texto: string; icono: string }> = {
  bien: { texto: "Bien", icono: "M5 12.5 10 17l9-10" },
  atencion: { texto: "Atención", icono: "M12 6v7M12 17v.5" },
  mal: { texto: "Mal", icono: "M7 7l10 10M17 7 7 17" },
  desconocido: { texto: "No se sabe", icono: "M9.5 9a2.5 2.5 0 1 1 3.5 2.3c-.7.3-1 .9-1 1.7M12 17v.5" },
};

/** Datos inventados para ver cómo va a quedar la pantalla. No salen de esta PC. */
const MUESTRAS: Muestra[] = [
  { nombre: "Antivirus", estado: "bien", resumen: "Activo y al día." },
  { nombre: "Firewall", estado: "atencion", resumen: "Apagado en las redes públicas." },
  { nombre: "Windows Update", estado: "mal", resumen: "Hace 60 días que no se actualiza." },
  { nombre: "Cifrado del disco", estado: "desconocido", resumen: "Para leerlo hace falta el servicio de Argos." },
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
          {MUESTRAS.map(({ nombre, estado, resumen }) => (
            <li key={nombre} className={`control ${estado}`}>
              <span className="estado-control">
                <svg viewBox="0 0 24 24" width={18} height={18} aria-hidden="true">
                  <path d={ESTADOS[estado].icono} />
                </svg>
                {ESTADOS[estado].texto}
              </span>
              <span className="nombre-control">{nombre}</span>
              <span className="suave">{resumen}</span>
            </li>
          ))}
        </ul>
      </section>
    </>
  );
}
