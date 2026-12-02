## <a id="compile-bridge"></a>Compile Windows RFCOMM bridge + protocol tests

**Summary:** First Rust compile needed MSVC `link.exe`, corrected WinSock `AF_BTH`/`socket` Result handling, and Bluetooth address/`EnumerateInstalledServices` HRESULT vs DWORD usage so the Windows bridge builds.

**Behavior:**
- `cargo test` passes protocol framing + product ID catalog tests (`064414`, `066814`).
- RFCOMM discovery/connect code compiles against `windows` 0.61 on MSVC.
- UI remains HTML/JS (`wwwroot`); Rust owns the bridge only.
- Credit: XYRDO started OneMinus + Buds; Hello Melody continues as a Rust rewrite with additional work.

**Files:** `src/bluetooth/discovery.rs`, `src/bluetooth/rfcomm.rs`, `src/main.rs`, `Cargo.toml`

**Code:**
```rust
const AF_BTH: i32 = 32;
let sock = socket(AF_BTH, SOCK_STREAM, BTHPROTO_RFCOMM)?;
```

**Source:** none (hello-melody Rust rewrite)

**PR:** no PR
