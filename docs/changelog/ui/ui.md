## <a id="calm-studio-ui"></a>Calm + Studio EQ localhost UI

**Summary:** Replaces the upstream-adapted `wwwroot` UI (app.js, styles.css, three.js stage) with two Hello Melody designs, Calm (`index.html`) and Studio EQ (`studio.html`), wired to the Rust bridge through one shared client, `wwwroot/bridge.js`.

**Behavior:**
- Both pages are plain HTML/CSS/JS with no build step. Each links to the other as a Design switch (header link, Customize drawer, footer).
- Live mode: when the page is served by the bridge (`GET /api/state` answers), state comes from the `/ws` WebSocket and actions POST to `/api/*` (connect, disconnect, refresh, ANC, EQ preset, find, raw frames).
- Controls whose endpoint the Rust bridge does not have yet (BassWave level, feature toggles, custom EQ save/delete, gestures, dual-connection switching, fit test, touch-and-hold cycle, Ear Splitter audio sessions, app update check) still call the old endpoint shapes and show "not in the Rust bridge yet" on 404/405.
- Demo mode: opened from `file://`, with `?demo`, or with no bridge, the pages run their built-in demo data and show a "Demo data" marker.
- Model profile (Nord Buds 4 Pro `066814` / 3 Pro `064414`) drives EQ bands and presets; the UI shows the short model label only. Raw `03xx` (firmware/OTA) commands stay blocked in the UI and in the bridge. No case/buds stage animation.
- Credit footer: "Started by XYRDO / OneMinus + Buds · Hello Melody Rust rewrite UI".

**Files:** `wwwroot/index.html`, `wwwroot/studio.html`, `wwwroot/bridge.js`; removed `wwwroot/app.js`, `wwwroot/styles.css`, `wwwroot/buds3d.js`, `wwwroot/vendor/`, `wwwroot/assets/`

**Code:**
```js
const mode = await HMBridge.start({ onState, onPacket, onMode }); // 'live' | 'demo'
const r = await HMBridge.post("/api/anc", { mode: HMBridge.ANC.toBridge("nc", "deep") });
if (r.missing) toast("Not in the Rust bridge yet");
```

**Source:** none (Hello Melody UI designs)

**PR:** [#1](https://github.com/devprateekagrawal/hello-melody/pull/1)
