# Deskmate for Edifier

Set up your Edifier speakers from your PC: pick a Preset, shape the Custom EQ, switch the input and
the light, without reaching for your phone. Windows first, then macOS and Linux.

Not affiliated with Edifier. Work in progress: start with `CONTEXT.md` and `docs/adr/`.

License: GPL-3.0.

## Probe

The window is not built yet. The probe reads your Speaker and records what it says, without changing
anything. Close ConneX on your phone, play something to the Speaker over Bluetooth, then:

```sh
cargo run --release --bin deskmate-probe            # or run deskmate-probe.exe from CI
```

While it listens, turn the volume knob and press the Speaker's buttons. It writes
`deskmate-recording.jsonl`; that file, from a real M60, replaces the community frames in
`crates/core/tests/fixtures/`. It may contain the Speaker's name, so look before you share it.

## The app

Needs Rust and Node 22. On Linux also `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`,
`librsvg2-dev`, `libxdo-dev` and `libdbus-1-dev`.

```
cd crates/app/ui && npm ci && npm run build && cd ../../..
cargo run -p deskmate --features custom-protocol -- --demo   # a pretend Speaker
cargo run -p deskmate --features custom-protocol             # your Speaker
```

`npm run dev` in `crates/app/ui` shows the window in a browser with a pretend backend. Text lives in
`crates/app/src/i18n.rs`; after changing it, run `UPDATE_STRINGS=1 cargo test -p deskmate`.
