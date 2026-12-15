/** Lo que contesta el comando `identidad` del motor. */
export type Identidad = { nombre: string; version: string; estudio: string };

/** Lo que recibe cada pantalla. `null` mientras el motor no contestó. */
export type PropsDePantalla = { identidad: Identidad | null };

/** Cómo está un control. «desconocido» es «no se pudo saber»: nunca se muestra como «bien». */
export type Estado = "bien" | "atencion" | "mal" | "desconocido";
