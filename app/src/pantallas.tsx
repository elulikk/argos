import type { ComponentType } from "react";
import { Inicio } from "./Inicio";

type Pantalla = {
  nombre: string;
  /** Trazo del ícono, en una grilla de 24 × 24. */
  icono: string;
  Contenido: ComponentType;
};

export type IdPantalla = "inicio";

/** Las pantallas de Argos, en el orden del menú. Sumar una es agregarla acá. */
export const PANTALLAS: Record<IdPantalla, Pantalla> = {
  inicio: { nombre: "Inicio", icono: "M4 11 12 4l8 7v8a1 1 0 0 1-1 1h-5v-6h-4v6H5a1 1 0 0 1-1-1Z", Contenido: Inicio },
};

export const ORDEN_DEL_MENU = Object.keys(PANTALLAS) as IdPantalla[];
