# Hello Melody

Rust rewrite of a clean-room Windows control studio for OPOv1 Bluetooth Classic RFCOMM earbuds (ANC, EQ, gestures, live telemetry).

## Credit

**Started by [XYRDO](https://github.com/XYRDO)** — original project: **[OneMinus + Buds](https://github.com/XYRDO/oneminus-buds)**.

Hello Melody exists because that project opened the path. We give full credit for the start.

**What we are doing here:** a **Rust rewrite** with our own bridge, Axum HTTP/WebSocket API, model profiles (Nord Buds 3 Pro `064414`, Nord Buds 4 Pro `066814`), and further features — not a line-for-line C# port.

See [CREDITS.md](CREDITS.md).

## Status

Early Rust rewrite (`v0.1.0`):

- OPOv1 framing + product-ID catalog in Rust
- Localhost control UI in two designs, Calm (`/`) and Studio EQ (`/studio.html`), plain HTML/CSS/JS over the bridge API
- Bridge API for every UI control, including per-app Ear Splitter (WASAPI) and app update check
- Windows RFCOMM session bridge (in progress)

## Build

Requires **Rust stable** and **Visual Studio 2022 Build Tools** (MSVC C++ workload / `link.exe`).

```powershell
# From an MSVC developer prompt, or after:
#   & "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"

cargo test
cargo run -- --headless
# UI: http://127.0.0.1:5188
```

## License

MIT — see [LICENSE](LICENSE) and [NOTICE](NOTICE).
