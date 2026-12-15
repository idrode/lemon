# Patches

Lemon builds against a patched copy of [gpui](https://github.com/sonorahq/gpui), kept in
`vendor/gpui`, which git ignores. The patch here makes the Wayland backend read `wl_touch`, so a
finger can tap, scroll and drag, and turns a long press that nothing claims into a right click.

Create the copy before the first build, at the revision the workspace `Cargo.toml` pins:

```sh
git clone https://github.com/sonorahq/gpui vendor/gpui
git -C vendor/gpui checkout -b lemon 027d9dbe0f27eb0508e833b09f446667a9c797f6
git -C vendor/gpui am "$PWD"/patches/*.patch
```

When the pinned revision moves, rebase the `lemon` branch onto it and export the patch again:

```sh
git -C vendor/gpui format-patch -1 -o "$PWD/patches"
```
