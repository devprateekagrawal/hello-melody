# Changelog index

### Bridge ([rust/bridge.md](rust/bridge.md))
- [RFCOMM connect works on Nord Buds 4 Pro](rust/bridge.md#rfcomm-connect): packed SOCKADDR_BTH, UUID then channel fallback, fix hang after connect (PR #3).
- [Bridge endpoints for every UI control](rust/bridge.md#bridge-endpoints): BassWave, features, custom EQ, gestures, touch-and-hold, fit test, dual connect, Ear Splitter, app update check (PR #2).
- [Compile Windows RFCOMM bridge + protocol tests](rust/bridge.md#compile-bridge): MSVC Build Tools + WinSock/Bluetooth API fixes; 5 protocol tests green (PR #1).

### UI ([ui/ui.md](ui/ui.md))
- [Calm + Studio EQ localhost UI](ui/ui.md#calm-studio-ui): two designs replace the upstream-adapted wwwroot, wired to the Rust bridge with a demo fallback (PR #1).
