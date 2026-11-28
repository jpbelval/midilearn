# MidiLearn

MidiLearn is a Rust/GTK 4 app for learning piano with a MIDI keyboard on Linux. It runs offline and includes a sampled grand piano. You can also try it with a computer keyboard or a mouse.

## Learn and play

- **Learn:** Follow 26 weekly units with 156 exercises (48 Beginner, 54 Intermediate, and 54 Expert). Each unit includes right-hand, left-hand, and two-hand practice. Completing an exercise unlocks the next one, and completed exercises can always be replayed.
- **Practice views:** Follow notes down to the piano, or switch to sheet music for sight-reading. In Sheet view, a translucent red note briefly shows the pitch you played when you hit a wrong key.
- **Accuracy:** Finish an exercise to see your accuracy and mistakes. Wrong notes lower your score; play chord notes together. Beginner exercises wait for the right notes and unlock the next exercise regardless of accuracy. Intermediate and Expert exercises use a four-beat count-in, a metronome, and a fixed tempo; reach 80% accuracy to pass. The learning path shows your best accuracy for each completed exercise.
- **Free Play:** Play any MIDI note with velocity and sustain-pedal support. Choose the grand piano or a sine, triangle, square, or sawtooth wave. Adjust brightness and, for the waves, shape attack, decay, sustain, and release with a sound envelope preview that updates as you move the controls.
- **Settings:** Pick a MIDI input and audio output, adjust volume, or test your sound. Progress, device preferences, and display mode are saved locally.

Plug in a USB MIDI keyboard, then check **MIDI setup**. Automatic input uses the first available keyboard; select a specific port if several are attached. If the device is missing, plug it back in or choose **Refresh MIDI**. The on-screen keys show their computer shortcuts: the `Z` row plays lower notes and the `Q` row plays higher notes. Use MIDI for full range and two-hand studies.

For a suggested practice schedule and sources, see [the curriculum guide](docs/curriculum.md).

## Build and run on Linux

Requires Rust 1.88+, a C linker, `pkg-config`, GTK 4 and ALSA development headers. PulseAudio or PipeWire's PulseAudio service is recommended for selectable outputs; ALSA is a fallback.

```sh
# Fedora
sudo dnf install cargo gcc pkgconf-pkg-config gtk4-devel alsa-lib-devel
# Debian / Ubuntu (use rustup if the packaged Rust is older than 1.88)
sudo apt install build-essential pkg-config libgtk-4-dev libasound2-dev

cargo run --locked
cargo test --locked
```

To install the binary, desktop launcher, and icon locally: `make install PREFIX="$HOME/.local"`.

## Build a local Flatpak

With `flatpak` and `flatpak-builder` installed:

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak-builder --user --install-deps-from=flathub --install --force-clean \
  build-flatpak org.midilearn.MidiLearn.yml
flatpak run org.midilearn.MidiLearn
```

The manifest uses GNOME 49 and its Rust SDK extension. The builder downloads the checksummed crates, and Cargo builds with `--locked --offline`. After changing `Cargo.lock`, regenerate the source list with `python3 tools/flatpak_sources.py` (Python 3.11+).

The sandbox has no network access. It uses the PulseAudio socket for playback and needs Flatpak's device access (`--device=all`) because ALSA MIDI uses `/dev/snd/seq` and Flatpak does not expose the sequencer separately. Without access to that device, the app still works with the computer keyboard and mouse. The app stores progress under `$XDG_DATA_HOME/midilearn/practice-v1.json` (normally `~/.local/share` for a native build, and `~/.var/app/org.midilearn.MidiLearn/data` in Flatpak).

## Bundled assets

- **Grand piano:** The Yamaha Grand Piano preset from Frank Wen's [FluidR3 GM 3.1](https://deb.debian.org/debian/pool/main/f/fluid-soundfont/fluid-soundfont_3.1.orig.tar.gz), extracted without altering the samples. See [MIT license](assets/FluidR3-MIT.txt) and `tools/extract_grand.py` for reproduction.
- **Sheet music glyphs:** [Bravura 1.392](https://github.com/steinbergmedia/bravura/tree/bravura-1.392) by Steinberg Media Technologies, under the [SIL Open Font License](assets/Bravura-OFL.txt).
