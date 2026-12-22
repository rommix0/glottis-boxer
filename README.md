![The Glottis Boxer plugin window: a column for each of the ten sounds, with a pad to play it, lit on the kick, over its knobs, and along the top the one mouth switch, humanize, output level and colors](images/boxer.png)

# <img src="images/logo.svg" alt="Glottis Boxer">

A beatboxer to play from a keyboard: a VST3 and CLAP instrument for 64-bit Windows and Linux. Every sound is synthesized: breath and voice through a moving mouth filter, with no samples.

**[Listen to the demo](demos/demo.mp3?raw=true)** (32 seconds, MP3): every sound in one beat, straight from the synth with nothing added.

| Key | Sound |
|---|---|
| 33 | Lip roll "brrr", as long as the key is held |
| 34 | Tongue roll "trrr", as long as the key is held |
| 36 (and 35) | Kick |
| 37, 39 | Lip pop, low and high |
| 38 | "Kh" snare |
| 40 | "Pff" snare |
| 42, 44 | Closed hat |
| 46 | Open hat |
| 41, 43, 45, 47 | Tom, low to high |
| 48 to 96 | Throat bass "byah", held as long as the key, an octave under it; the pitch wheel bends it 2 semitones |

- With "One mouth" on, only one sound plays at a time: each hit cuts off the one before it, and of keys struck within 10 ms of each other only the lowest plays, so a kick wins over a hat on the same step. Pick "Overlap" to hear both.
- "Humanize" sets how much hits differ in level, length and pitch. At 0 only the noise itself differs.
- The rolls have a speed knob in place of a decay. A short press still plays three taps.
- A knob takes effect at the next hit. Double-click a knob to put it back, hold shift to turn it finely.
- Drag the window's edge or corner to resize it: everything in it scales along, and the size is saved with the project.
- The button at the top right picks dark or light and the color of the controls. The choice is yours and not the project's: it is kept in `%APPDATA%\Glottis Boxer\look.json`, on Linux in `~/.config/Glottis Boxer/look.json`.
- The recipes behind the sounds are in `src/kit.rs`, and the mouth's shapes in `src/mouth.rs`. After a change to the shapes, `cargo test --lib store_movements -- --ignored` stores them for the plugin.

## Build

- `cargo test` runs the tests.
- `python tools/build.py` builds the plugin for the system it runs on into `dist/`, as a folder and an archive of it.
- `python tools/check_plugin.py [out.wav]` loads the built plugin as a DAW would and checks what it plays (needs NumPy).
- `python tools/check_window.py [folder]` opens the built plugin's window at the scales DAWs use and checks that it is filled (needs NumPy and Pillow, and on Linux Xvfb).
- `cargo run --example render -- out.wav "B.t.K.t." 96` renders a pattern without a DAW. The demo is `demos/demo.txt` at 100.

## Install

- On Windows, copy `Glottis Boxer.vst3` to `C:\Program Files\Common Files\VST3`, or `Glottis Boxer.clap` to `C:\Program Files\Common Files\CLAP`.
- On Linux, copy them to `~/.vst3` or `~/.clap`. The plugin needs glibc 2.35 or later (Ubuntu 22.04, Debian 12), X11 or XWayland, OpenGL, and `fc-match` from `fontconfig`.

Licensed under MIT or Apache-2.0. The crates inside are listed in `Glottis Boxer licences.txt`, next to the plugin.
