# Lemon for the phone

**EN.** Lemon rewritten for a Linux phone: Rust + QML (cxx-qt), on Sonora's own
crates for YouTube Music, sound, queue and lyrics; nothing of its gpui
interface. Three ways to run it:

- `lemon`: the window (search, library, player with words and queue).
- `lemon --daemon`: the service that plays, on the session bus as
  `org.nx769j.Lemon`, with MPRIS. Started by D-Bus, it ends alone after ten
  minutes of silence. The window can be closed with the music going on.
- `lemon --do ORDER [A [B]]`: `play`, `pause`, `next`, `heart`...

It writes `~/.local/state/lemon-now.json` for the shell's island and widget
([9SproARCH](https://github.com/idrode/9SproARCH)), holds the suspend only
while it plays and pauses for a call. The guest library is the same file as
Sonora's: do not run both at once.

Build: `cargo build --release`. Install: `dist/`. Tests: `cargo test`,
`tests/service.sh` (the real YouTube Music, in silence, folders of its own)
and, on the phone, `tests/screens.sh DIR tall|wide`.

**ES.** Lemon reescrita para un teléfono con Linux: Rust + QML sobre los
crates de Sonora (YouTube Music, sonido, cola y letras), sin su interfaz gpui.
Un servicio pone la música y la ventana se puede cerrar; la isla y el widget
del escritorio lo usan también. Se pausa con una llamada y solo impide dormir
al móvil mientras suena. La biblioteca de invitado es la misma que la de
Sonora: no usar las dos a la vez.
