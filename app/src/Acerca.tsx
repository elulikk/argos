import logo from "../arte/argos.svg";
import { PanelDeActualizacion } from "./actualizacion";
import type { PropsDePantalla } from "./tipos";

/** Con qué está hecho Argos. Solo piezas que de verdad usa. */
const PIEZAS: { nombre: string; para: string }[] = [
  { nombre: "Rust", para: "el motor" },
  { nombre: "Tauri 2", para: "el puente entre el motor y la ventana" },
  { nombre: "React y TypeScript", para: "la ventana" },
];

/** Cómo se maneja Argos sin mouse. */
const TECLAS: { teclas: string; para: string }[] = [
  { teclas: "Tab", para: "pasa de una cosa a la siguiente; la primera vez ofrece saltar al contenido" },
  { teclas: "↑ ↓", para: "recorren el menú; Inicio y Fin van a la primera y a la última opción" },
  { teclas: "Enter", para: "abre la pantalla elegida y lleva el foco a su contenido" },
];

export function Acerca({ identidad, actualizacion }: PropsDePantalla) {
  return (
    <>
      <h1>Acerca de</h1>

      <section className="ficha" aria-label="Qué es Argos">
        <img src={logo} alt="" width={72} height={72} />
        <div>
          <p className="ficha-nombre">{identidad?.nombre ?? "Argos"}</p>
          <p className="suave">{identidad ? `Versión ${identidad.version}` : "Versión: preguntando al motor…"}</p>
          <p className="suave">Programa de seguridad para Windows 11.</p>
        </div>
      </section>

      <PanelDeActualizacion a={actualizacion} />

      <h2 className="subtitulo">Créditos</h2>
      <p className="suave">
        Hecho por <strong className="estudio">{identidad?.estudio ?? "Tiniebla Studio"}</strong>, en San Martín de los
        Andes, Argentina. Código abierto con licencia MIT.
      </p>
      <ul className="piezas">
        {PIEZAS.map(({ nombre, para }) => (
          <li key={nombre}>
            <strong>{nombre}</strong> <span className="suave">para {para}.</span>
          </li>
        ))}
      </ul>

      <h2 className="subtitulo">Con el teclado</h2>
      <ul className="piezas">
        {TECLAS.map(({ teclas, para }) => (
          <li key={teclas}>
            <kbd>{teclas}</kbd> <span className="suave">{para}.</span>
          </li>
        ))}
      </ul>

      <h2 className="subtitulo">Tu privacidad</h2>
      <p className="suave">
        Argos no manda datos de tu PC a ningún lado: sin telemetría y sin servicios de inteligencia artificial. Lo que
        revisa queda en tu PC.
      </p>
    </>
  );
}
