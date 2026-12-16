"""Arma las imágenes del instalador NSIS de Argos con la marca de Tiniebla Studio.

Uso (desde la raíz del repo):  python tools/imagenes-instalador.py
Deja `app/src-tauri/instalador/costado.bmp` (164 × 314) y `encabezado.bmp` (150 × 57).
"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

RAIZ = Path(__file__).resolve().parent.parent
LOGO = RAIZ / "app" / "src-tauri" / "icons" / "icon.png"
SALIDA = RAIZ / "app" / "src-tauri" / "instalador"
FUENTES = Path("C:/Windows/Fonts")

FONDO = (13, 17, 23)
TEXTO = (232, 237, 242)
SUAVE = (154, 167, 180)
ACENTO = (47, 212, 181)


def fuente(nombre: str, tamano: int) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(str(FUENTES / nombre), tamano)


def centrado(dibujo: ImageDraw.ImageDraw, ancho: int, y: int, texto: str, letra, color) -> None:
    caja = dibujo.textbbox((0, 0), texto, font=letra)
    dibujo.text(((ancho - (caja[2] - caja[0])) / 2, y), texto, font=letra, fill=color)


def costado() -> Image.Image:
    ancho, alto = 164, 314
    imagen = Image.new("RGB", (ancho, alto), FONDO)
    logo = Image.open(LOGO).convert("RGBA").resize((88, 88), Image.LANCZOS)
    imagen.paste(logo, ((ancho - 88) // 2, 56), logo)
    d = ImageDraw.Draw(imagen)
    centrado(d, ancho, 156, "Argos", fuente("segoeuib.ttf", 24), TEXTO)
    centrado(d, ancho, 188, "Seguridad para Windows", fuente("segoeui.ttf", 11), SUAVE)
    d.line((40, 244, ancho - 40, 244), fill=ACENTO, width=1)
    centrado(d, ancho, 254, "Tiniebla Studio", fuente("segoeuib.ttf", 13), TEXTO)
    centrado(d, ancho, 274, "San Martín de los Andes", fuente("segoeui.ttf", 10), SUAVE)
    centrado(d, ancho, 288, "Argentina", fuente("segoeui.ttf", 10), SUAVE)
    return imagen


def encabezado() -> Image.Image:
    ancho, alto = 150, 57
    imagen = Image.new("RGB", (ancho, alto), FONDO)
    logo = Image.open(LOGO).convert("RGBA").resize((40, 40), Image.LANCZOS)
    imagen.paste(logo, (8, (alto - 40) // 2), logo)
    d = ImageDraw.Draw(imagen)
    d.text((56, 9), "Argos", font=fuente("segoeuib.ttf", 17), fill=TEXTO)
    d.text((57, 33), "Tiniebla Studio", font=fuente("segoeui.ttf", 10), fill=SUAVE)
    return imagen


def main() -> None:
    SALIDA.mkdir(exist_ok=True)
    costado().save(SALIDA / "costado.bmp")
    encabezado().save(SALIDA / "encabezado.bmp")
    print(f"Imágenes en {SALIDA.relative_to(RAIZ)}")


if __name__ == "__main__":
    main()
