import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useRef, useState } from "react";
import { useActualizacion } from "./actualizacion";
import { BarraDeEstado } from "./BarraDeEstado";
import { Menu } from "./Menu";
import { PANTALLAS, type IdPantalla } from "./pantallas";
import {
  traducir,
  type AvisoEnVivo,
  type EstadoEnVivo,
  type Identidad,
  type Revisado,
  type Revision,
  type RevisionDelMotor,
} from "./tipos";

/** Por si algún cambio no llega como aviso de Windows: con la ventana abierta, se revisa igual cada tanto. */
const REVISION_DE_RESPALDO_MS = 5 * 60 * 1000;

export function App() {
  const [actual, setActual] = useState<IdPantalla>("inicio");
  const [identidad, setIdentidad] = useState<Identidad | null>(null);
  const [error, setError] = useState<string | null>(null);
  const contenido = useRef<HTMLElement>(null);

  const [revisiones, setRevisiones] = useState<Revision[] | null>(null);
  const [revisando, setRevisando] = useState(false);
  const [errorRevision, setErrorRevision] = useState<string | null>(null);
  const [ultima, setUltima] = useState<number | null>(null);

  const [enVivo, setEnVivo] = useState<EstadoEnVivo | null>(null);
  const [ultimoAviso, setUltimoAviso] = useState<AvisoEnVivo | null>(null);
  // Si llega un aviso mientras se revisa, se revisa una vez más al terminar, para no perder el cambio.
  const enCurso = useRef(false);
  const otraVez = useRef(false);

  /** `silenciosa`: la pide «en vivo» o el respaldo, no la persona; no muestra «Revisando…». */
  const revisarCon = useCallback((silenciosa: boolean) => {
    if (enCurso.current) {
      otraVez.current = true;
      return;
    }
    enCurso.current = true;
    if (!silenciosa) setRevisando(true);
    invoke<RevisionDelMotor[]>("revisar")
      .then((r) => {
        setRevisiones(r.map(traducir));
        setErrorRevision(null);
        setUltima(Date.now());
      })
      .catch((e: unknown) => setErrorRevision(String(e)))
      .finally(() => {
        enCurso.current = false;
        setRevisando(false);
        if (otraVez.current) {
          otraVez.current = false;
          revisarCon(true);
        }
      });
  }, []);
  const revisar = useCallback(() => revisarCon(false), [revisarCon]);

  useEffect(() => {
    invoke<Identidad>("identidad")
      .then(setIdentidad)
      .catch((e: unknown) => setError(String(e)));
    invoke<EstadoEnVivo>("estado_en_vivo")
      .then(setEnVivo)
      .catch((e: unknown) => setEnVivo({ activo: false, ojos: [], fallas: [String(e)] }));
    revisar();
  }, [revisar]);

  useEffect(() => {
    const dejar = listen<string[]>("cambio-en-windows", (evento) => {
      setUltimoAviso({ ojos: evento.payload, hora: Date.now() });
      revisarCon(true);
    });
    const respaldo = window.setInterval(() => revisarCon(true), REVISION_DE_RESPALDO_MS);
    const alVolver = () => {
      if (document.visibilityState === "visible") revisarCon(true);
    };
    document.addEventListener("visibilitychange", alVolver);
    return () => {
      dejar.then((f) => f()).catch((e: unknown) => console.warn("No se pudo dejar de escuchar «en vivo»", e));
      window.clearInterval(respaldo);
      document.removeEventListener("visibilitychange", alVolver);
    };
  }, [revisarCon]);

  const actualizacion = useActualizacion();
  const revisado: Revisado = { revisiones, revisando, error: errorRevision, ultima, revisar, enVivo, ultimoAviso };

  function elegir(id: IdPantalla) {
    setActual(id);
    // Quien usa el teclado sigue leyendo en la pantalla nueva, sin volver a recorrer el menú.
    contenido.current?.focus();
    contenido.current?.scrollTo({ top: 0 });
  }

  const { Contenido } = PANTALLAS[actual];

  return (
    <>
      <a className="saltar" href="#contenido">
        Saltar al contenido
      </a>
      <div className="marco">
        <Menu actual={actual} alElegir={elegir} />
        <main id="contenido" className="contenido" ref={contenido} tabIndex={-1} aria-label={PANTALLAS[actual].nombre}>
          <Contenido identidad={identidad} revisado={revisado} actualizacion={actualizacion} />
        </main>
        <BarraDeEstado identidad={identidad} error={error} revisado={revisado} actualizacion={actualizacion} />
      </div>
    </>
  );
}
