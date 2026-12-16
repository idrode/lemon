<div align="center">

<img src="./assets/linux/lemon.svg" alt="" width="96" height="96">

<h1>Lemon</h1>

Un reproductor de música para móviles con Linux, basado en [Sonora](https://github.com/sonorahq/sonora).

[English](README.md)

</div>

Lemon es un fork de Sonora 0.53.0, un cliente de música nativo escrito en Rust con gpui. Está hecho para un solo
teléfono y probado en él: un RedMagic 9S Pro con [Arch Linux ARM y Hyprland](https://github.com/idrode/9SproARCH).
No es oficial ni tiene relación con el equipo de Sonora, YouTube o Google. **Los fallos de Lemon se avisan aquí, no
a Sonora.**

## Qué cambia respecto a Sonora

- **Interfaz de móvil** en ventanas estrechas: navegación abajo, un minirreproductor que abre el de pantalla
  completa, pestañas en la biblioteca y la barra lateral como cajón.
- **Táctil en Wayland**: tocar, desplazar y arrastrar con el dedo; una pulsación larga es un clic derecho. Necesita
  un gpui parcheado, ver [`patches/README.md`](patches/README.md).
- **Primero el buscador**: se abre en la búsqueda y no hay página de recomendaciones.
- **Biblioteca sin cuenta**: el corazón de cada resultado lo guarda en el teléfono.

Igual que Sonora, Lemon no sirve para descargar música ni para saltarse suscripciones.

## Compilar

Todavía no hay paquetes. Primero se crea el gpui parcheado, como explica [`patches/README.md`](patches/README.md), y
luego:

```sh
cargo build --profile phone --package sonora   # rápida de recompilar
cargo build --release --package sonora         # optimizada del todo, tarda más
```

El programa es `target/phone/sonora` o `target/release/sonora`; se instala como `lemon`. La entrada del menú y el
icono son `assets/linux/lemon.desktop` y `assets/linux/lemon.svg`.

### Faltan letras en Adreno (freedreno)

En el RedMagic, Lemon funciona por OpenGL con una extensión desactivada; sin eso, algunas letras y botones no se
dibujan. Se lanza así:

```sh
#!/bin/sh
# Sin controladores Vulkan a la vista, la app usa OpenGL.
export VK_DRIVER_FILES=/dev/null VK_ICD_FILENAMES=/dev/null
export MESA_EXTENSION_OVERRIDE=-GL_ARB_shader_draw_parameters
exec lemon "$@"
```

## Ramas

`redmagic` es Lemon. `main` sigue a Sonora sin cambios.

## Créditos y licencia

Lemon existe gracias a [quienes hacen Sonora](https://github.com/sonorahq/sonora/graphs/contributors): casi todo el
código es suyo. Fuera del móvil, usa [Sonora](https://github.com/sonorahq/sonora).

Copyright (C) 2026 Sonora Contributors, y los cambios de Lemon, de su autor. Software libre con la
[GNU General Public License versión 3 o posterior](COPYING), como Sonora. Las fuentes, iconos y dependencias
incluidas conservan sus licencias: ver [`docs/THIRD-PARTY.md`](docs/THIRD-PARTY.md).
