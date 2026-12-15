/** Lo que contesta el comando `identidad` del motor. */
export type Identidad = { nombre: string; version: string; estudio: string };

/** Lo que recibe cada pantalla. `null` mientras el motor no contestó. */
export type PropsDePantalla = { identidad: Identidad | null };
