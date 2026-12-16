import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef, useState } from "react";
import { useActualizacion } from "./actualizacion";
import { BarraDeEstado } from "./BarraDeEstado";
import { Menu } from "./Menu";
import { PANTALLAS, type IdPantalla } from "./pantallas";
import { traducir, type Identidad, type Revisado, type Revision, type RevisionDelMotor } from "./tipos";

export function App() {
  const [actual, setActual] = useState<IdPantalla>("inicio");
  const [identidad, setIdentidad] = useState<Identidad | null>(null);
  const [error, setError] = useState<string | null>(null);
  const contenido = useRef<HTMLElement>(null);

  const [revisiones, setRevisiones] = useState<Revision[] | null>(null);
  const [revisando, setRevisando] = useState(false);
  const [errorRevision, setErrorRevision] = useState<string | null>(null);
  const [ultima, setUltima] = useState<number | null>(null);

  const revisar = useCallback(() => {
    setRevisando(true);
    invoke<RevisionDelMotor[]>("revisar")
      .then((r) => {
        setRevisiones(r.map(traducir));
        setErrorRevision(null);
        setUltima(Date.now());
      })
      .catch((e: unknown) => setErrorRevision(String(e)))
      .finally(() => setRevisando(false));
  }, []);

  useEffect(() => {
    invoke<Identidad>("identidad")
      .then(setIdentidad)
      .catch((e: unknown) => setError(String(e)));
    revisar();
  }, [revisar]);

  const actualizacion = useActualizacion();
  const revisado: Revisado = { revisiones, revisando, error: errorRevision, ultima, revisar };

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
