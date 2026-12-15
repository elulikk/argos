import type { ComponentType } from "react";
import { Acerca } from "./Acerca";
import { Inicio } from "./Inicio";
import { Novedades } from "./Novedades";
import type { PropsDePantalla } from "./tipos";

type Pantalla = {
  nombre: string;
  /** Trazo del ícono, en una grilla de 24 × 24. */
  icono: string;
  Contenido: ComponentType<PropsDePantalla>;
};

export type IdPantalla = "inicio" | "novedades" | "acerca";

/** Las pantallas de Argos, en el orden del menú. Sumar una es agregarla acá. */
export const PANTALLAS: Record<IdPantalla, Pantalla> = {
  inicio: { nombre: "Inicio", icono: "M4 11 12 4l8 7v8a1 1 0 0 1-1 1h-5v-6h-4v6H5a1 1 0 0 1-1-1Z", Contenido: Inicio },
  novedades: {
    nombre: "Novedades",
    icono: "M9 6h11M9 12h11M9 18h11M4.5 6h.01M4.5 12h.01M4.5 18h.01",
    Contenido: Novedades,
  },
  acerca: {
    nombre: "Acerca de",
    icono: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18ZM12 11v5M12 7.75v.5",
    Contenido: Acerca,
  },
};

export const ORDEN_DEL_MENU = Object.keys(PANTALLAS) as IdPantalla[];
