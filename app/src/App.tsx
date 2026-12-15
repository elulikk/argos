import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { BarraDeEstado } from "./BarraDeEstado";
import { Menu } from "./Menu";
import { PANTALLAS, type IdPantalla } from "./pantallas";
import type { Identidad } from "./tipos";

export function App() {
  const [actual, setActual] = useState<IdPantalla>("inicio");
  const [identidad, setIdentidad] = useState<Identidad | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    invoke<Identidad>("identidad")
      .then(setIdentidad)
      .catch((e: unknown) => setError(String(e)));
  }, []);

  const { Contenido } = PANTALLAS[actual];

  return (
    <div className="marco">
      <Menu actual={actual} alElegir={setActual} />
      <main className="contenido">
        <Contenido identidad={identidad} />
      </main>
      <BarraDeEstado identidad={identidad} error={error} />
    </div>
  );
}
