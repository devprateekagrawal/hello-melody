# Credits

## Started by XYRDO — OneMinus + Buds

Huge credit to **[XYRDO](https://github.com/XYRDO)** for starting **[OneMinus + Buds](https://github.com/XYRDO/oneminus-buds)** — the original clean-room Windows OPOv1 RFCOMM control studio that made community desktop control of these earbuds practical.

Hello Melody builds on that foundation. We are **not** a drop-in copy of the C# app.

## What Hello Melody is doing differently

**Hello Melody** (`hello-melody`) is a **Rust rewrite** with its own roadmap:

- Native **Rust** protocol / RFCOMM bridge (instead of .NET)
- **Axum** localhost HTTP + WebSocket API
- Continued model work (e.g. Nord Buds 3 Pro + Nord Buds 4 Pro profiles)
- Additional features and architecture choices made in this fork

Upstream remains the place that **started** the open studio idea. This repo is where we rewrite and extend that idea in Rust.

## Legal

- Upstream license: MIT — [OneMinus + Buds](https://github.com/XYRDO/oneminus-buds)
- This fork: MIT (see `LICENSE` and `NOTICE`)
- Not affiliated with XYRDO, OnePlus, OPPO, realme, or HeyMelody

If Hello Melody helps you, please also star / thank the original project.
