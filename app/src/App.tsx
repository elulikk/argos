import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import logo from "../arte/argos.svg";

type Identidad = { nombre: string; version: string; estudio: string };

export function App() {
  const [identidad, setIdentidad] = useState<Identidad | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    invoke<Identidad>("identidad")
      .then(setIdentidad)
      .catch((e: unknown) => setError(String(e)));
  }, []);

  return (
    <main className="portada">
      <img src={logo} alt="" width={168} height={168} />
      <h1>Argos</h1>
      {error ? (
        <p role="alert">No se pudo hablar con el motor: {error}</p>
      ) : (
        <p>{identidad ? `Versión ${identidad.version} · ${identidad.estudio}` : "Abriendo…"}</p>
      )}
    </main>
  );
}
