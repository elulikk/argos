import type { Actualizacion } from "./actualizacion";

/** Lo que contesta el comando `identidad` del motor. */
export type Identidad = { nombre: string; version: string; estudio: string };

/** Cómo está un control. «desconocido» es «no se pudo saber»: nunca se muestra como «bien». */
export type Estado = "bien" | "atencion" | "mal" | "desconocido";

/** Un dato técnico: «Salud general» → «Buena». */
export type Dato = { nombre: string; valor: string };

/** Una revisión de un control, ya traducida para la ventana. */
export type Revision = {
  id: string;
  nombre: string;
  estado: Estado;
  /** Por qué no se pudo saber. Solo con el estado «desconocido». */
  motivo?: string;
  explicacion: string;
  detalle: Dato[];
  /** Milisegundos desde 1970, o `null` si el reloj de la PC no da una hora creíble. */
  hora: number | null;
};

/** Cómo llega `Estado` desde Rust. */
type EstadoDelMotor = "Bien" | "Atencion" | "Mal" | { Desconocido: { motivo: string } };

/** Cómo llega una revisión desde Rust. */
export type RevisionDelMotor = {
  id: string;
  nombre: string;
  estado: EstadoDelMotor;
  explicacion: string;
  detalle: Dato[];
  hora_unix_ms: number | null;
};

/** Pasa la revisión del motor a la forma de la ventana. Lo que no se reconoce queda como «no se pudo saber». */
export function traducir(r: RevisionDelMotor): Revision {
  const base = { id: r.id, nombre: r.nombre, explicacion: r.explicacion, detalle: r.detalle, hora: r.hora_unix_ms };
  switch (r.estado) {
    case "Bien":
      return { ...base, estado: "bien" };
    case "Atencion":
      return { ...base, estado: "atencion" };
    case "Mal":
      return { ...base, estado: "mal" };
    default:
      if (typeof r.estado === "object" && "Desconocido" in r.estado) {
        return { ...base, estado: "desconocido", motivo: r.estado.Desconocido.motivo };
      }
      return { ...base, estado: "desconocido", motivo: "La ventana no reconoce lo que contestó el motor." };
  }
}

/** Cómo va la revisión de la PC. */
export type Revisado = {
  revisiones: Revision[] | null;
  revisando: boolean;
  /** Si la revisión entera falló (no un control suelto). */
  error: string | null;
  /** Cuándo terminó la última revisión, en milisegundos desde 1970. */
  ultima: number | null;
  revisar: () => void;
  /** Si Argos escucha los avisos de Windows. `null` mientras el motor no contestó. */
  enVivo: EstadoEnVivo | null;
  /** El último aviso de Windows que hizo revisar. */
  ultimoAviso: AvisoEnVivo | null;
};

/** Lo que contesta el motor sobre «en vivo». */
export type EstadoEnVivo = { activo: boolean; ojos: string[]; fallas: string[] };

/** Qué ojos avisó Windows que cambiaron, y cuándo. */
export type AvisoEnVivo = { ojos: string[]; hora: number };

/** Lo que recibe cada pantalla. `identidad` es `null` mientras el motor no contestó. */
export type PropsDePantalla = { identidad: Identidad | null; revisado: Revisado; actualizacion: Actualizacion };

/** «23:41», o «hora desconocida» si no hay. */
export function horaCorta(ms: number | null): string {
  if (ms === null) return "hora desconocida";
  return new Date(ms).toLocaleTimeString("es-AR", { hour: "2-digit", minute: "2-digit", hourCycle: "h23" });
}
