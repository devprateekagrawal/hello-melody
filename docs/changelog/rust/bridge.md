## <a id="rfcomm-connect"></a>RFCOMM connect works on Nord Buds 4 Pro

**Summary:** The bridge now connects to the Nord Buds 4 Pro and stays responsive. `SOCKADDR_BTH` was padded to 40 bytes instead of Winsock's packed 30, so the address was read from the wrong offset; and a receive timeout plus a self-joining reader thread froze the bridge right after connect.

**Behavior:**
- Connect tries the vendor UUIDs first (0000079A, 00001107, 00001101), then common RFCOMM channels (15, 12, 13, ...). Status shows what worked, e.g. "Connected to OnePlus Nord Buds 4 Pro via UUID 0000079a-...".
- Connect runs on a blocking thread, so HTTP and WebSocket stay live during Winsock timeouts.
- Idle links no longer look closed: `WSAETIMEDOUT` on receive is ignored.
- A disconnect seen on the reader thread no longer joins that same thread, which had held the client lock forever and hung every request.
- Errors include the WSA error code. Status text says "close the earbuds app on your phone" (no third-party app name).

**Files:** `src/bluetooth/rfcomm.rs`, `src/session/mod.rs`

**Code:**
```rust
#[repr(C, packed)]
struct SockAddrBth { address_family: u16, bt_addr: u64, service_class_id: GUID, port: u32 }
if h.thread().id() != thread::current().id() { let _ = h.join(); }
```

**Source:** XYRDO OneMinus + Buds connect strategy (UUID list, .NET `SocketAddress` layout) as reference

**PR:** [#3](https://github.com/devprateekagrawal/hello-melody/pull/3)

## <a id="bridge-endpoints"></a>Bridge endpoints for every UI control

**Summary:** Adds the bridge endpoints the Calm and Studio EQ pages were still missing, so no control reports "not in the Rust bridge yet". Earbud commands and reply parsing follow the C# `BudsSessionService`/`OpoCodec`; Ear Splitter and the app update check are new Rust modules.

**Behavior:**
- Earbuds: `POST /api/basswave`, `/api/feature`, `/api/eq/custom` (create/save/delete), `/api/gestures`, `/api/anc-hold`, `/api/fit-test`, `/api/dual/connect`. Each sends its OPO command and re-queries the matching state.
- Reply parsing now fills feature toggles, custom EQ slots, paired devices (primary, playing, can connect/disconnect), touch-and-hold modes, command bitmap, and `0x0204` events. The status query carries its count prefix.
- Writes return `400 {ok:false, message}` when not connected or the input is wrong (for example "Not connected", "Earbuds require at least 2 modes in the Touch & Hold cycle."). `/api/anc` and `/api/eq/preset` return 400 on failure too.
- Ear Splitter (WASAPI, MTA thread): `GET /api/audio/sessions` lists app sessions on the default output, `POST /api/audio/split {key,pid,processName,mode}` sets left/both/right, `POST /api/audio/reset` restores stereo.
- App update: `GET /api/update`, `POST /api/update/check` reads the latest GitHub release of `devprateekagrawal/hello-melody`; `POST /api/update/install` never downloads and points to the release page.
- Studio EQ dual connect sends the paired device's raw MAC.
- Not ported: auto-answers to buds-side requests `0x050C`/`0x051C`/`0x051D`; clearing the command bitmap on connect (left to the connect rework).

**Files:** `src/server/mod.rs`, `src/session/mod.rs`, `src/protocol/codec.rs`, `src/protocol/models.rs`, `src/audio/mod.rs`, `src/audio/wasapi.rs`, `src/update/mod.rs`, `src/lib.rs`, `Cargo.toml`, `wwwroot/studio.html`

**Code:**
```rust
.route("/api/anc-hold", post(anc_hold))
.route("/api/audio/split", post(audio_split))
.route("/api/update/check", post(update_check))
```

**Source:** XYRDO OneMinus + Buds `Services/BudsSessionService.cs`, `Protocol/OpoCodec.cs`, `Audio/PerAppAudioSplitter.cs`, `Services/UpdateService.cs` (behavior reference, Rust rewrite)

**PR:** [#2](https://github.com/devprateekagrawal/hello-melody/pull/2)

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
