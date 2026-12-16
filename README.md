<div align="center">

<img src="./assets/linux/lemon.svg" alt="" width="96" height="96">

<h1>Lemon</h1>

A music player for Linux phones, based on [Sonora](https://github.com/sonorahq/sonora).

[Español](README.es.md)

</div>

Lemon is a fork of Sonora 0.53.0, a native music client written in Rust with gpui. It is made for and tried on
one phone, a RedMagic 9S Pro running [Arch Linux ARM and Hyprland](https://github.com/idrode/9SproARCH). It is
unofficial: not affiliated with Sonora's team, YouTube or Google. **Please report problems with Lemon here, not to
Sonora.**

## What changes from Sonora

- **Phone layout** in narrow windows: bottom navigation, a mini player that opens the full-screen one, library
  tabs, and the sidebar as a drawer.
- **Touch on Wayland**: tap, scroll and drag with a finger; a long press is a right click. This needs a patched
  gpui, see [`patches/README.md`](patches/README.md).
- **Search first**: it opens on the search page, and there is no recommendations page.
- **Library without an account**: a heart on each search result saves it on the device.

Like Sonora, Lemon is not a tool for downloading music or getting around subscriptions.

## Build

There are no packages yet. Create the patched gpui first, as [`patches/README.md`](patches/README.md) explains, then:

```sh
cargo build --profile phone --package sonora   # quick to rebuild
cargo build --release --package sonora         # fully optimised, slower to build
```

The program is `target/phone/sonora` or `target/release/sonora`; install it as `lemon`. The menu entry and the icon
are `assets/linux/lemon.desktop` and `assets/linux/lemon.svg`.

### Missing letters on Adreno (freedreno)

On the RedMagic, Lemon runs over OpenGL with one extension turned off; without that, some letters and buttons are
not drawn. Start it with:

```sh
#!/bin/sh
# With no Vulkan driver in sight, the app uses OpenGL.
export VK_DRIVER_FILES=/dev/null VK_ICD_FILENAMES=/dev/null
export MESA_EXTENSION_OVERRIDE=-GL_ARB_shader_draw_parameters
exec lemon "$@"
```

## Branches

`redmagic` is Lemon. `main` follows Sonora without changes.

## Credits and license

Lemon exists thanks to the [Sonora contributors](https://github.com/sonorahq/sonora/graphs/contributors); nearly all
of the code is theirs. If you are not on a phone, use [Sonora](https://github.com/sonorahq/sonora).

Copyright (C) 2026 Sonora Contributors, and Lemon's changes by their author. Free software under the
[GNU General Public License version 3 or later](COPYING), like Sonora. Bundled fonts, icons and dependencies keep
their own licenses: see [`docs/THIRD-PARTY.md`](docs/THIRD-PARTY.md).
