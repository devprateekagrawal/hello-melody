/*
  Hello Melody bridge client, shared by both UI designs (Calm: index.html, Studio EQ: studio.html).

  The UI is plain HTML/CSS/JS. Rust is only the backend: the localhost Axum server in src/server
  (HTTP /api/* + WebSocket /ws). This file is the one place that talks to it.

  Modes
    live : the page is served by the Rust bridge (GET /api/state answers). State comes from the
           WebSocket, actions POST to /api/*.
    demo : no bridge (opened from file://, a static host, or the bridge is down at load). The page
           keeps running its own built-in mock data so the design can still be viewed.

  Public API (window.HMBridge)
    start({ onState, onPacket, onMode }) -> Promise<'live'|'demo'>
    post(path, body)  -> Promise<{ ok, message, missing }>   missing = endpoint not in the bridge yet
    get(path)         -> Promise<json|null>
    devices()         -> Promise<Array<{ address, mac, name, connected, hasVendorService }>>
    normalize(snap)   -> UI-friendly view of a BudsSnapshot (see bottom of file)
    ANC               -> mapping between UI noise-control choices and bridge ANC mode keys
    mode              -> 'live' | 'demo' | 'pending'
*/
(function () {
  "use strict";

  const B = { mode: "pending", snapshot: null };
  let handlers = {};
  let ws = null;
  let wsRetry = 0;

  // UI noise control <-> bridge ANC mode keys (src/session set_anc, models.rs resolve_anc_mode_key)
  const ANC = {
    toBridge(mode, depth) {
      if (mode === "off") return "off";
      if (mode === "transparency") return "transparency";
      return { deep: "anc_deep", moderate: "anc_medium", mild: "anc_light", auto: "anc_smart", smart: "anc_smart" }[depth] || "anc_deep";
    },
    fromBridge(key) {
      switch (key) {
        case "off": return { mode: "off", depth: null };
        case "transparency": return { mode: "transparency", depth: null };
        case "anc_deep": return { mode: "nc", depth: "deep" };
        case "anc_medium": return { mode: "nc", depth: "moderate" };
        case "anc_light": return { mode: "nc", depth: "mild" };
        case "anc_smart": return { mode: "nc", depth: "auto" };
        default: return { mode: null, depth: null };
      }
    },
  };

  async function get(path) {
    try {
      const r = await fetch(path, { cache: "no-store" });
      if (!r.ok) return null;
      return await r.json();
    } catch { return null; }
  }

  async function post(path, body) {
    if (B.mode !== "live") return { ok: true, message: "", demo: true };
    try {
      const r = await fetch(path, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(body || {}),
      });
      if (r.status === 404 || r.status === 405) {
        return { ok: false, missing: true, message: "Not in the Rust bridge yet" };
      }
      const data = await r.json().catch(() => ({}));
      if (!r.ok) return { ok: false, message: data.message || `Request failed (${r.status})` };
      return { ok: data.ok !== false, message: data.message || "" };
    } catch (e) {
      return { ok: false, message: e.message || "Bridge unreachable" };
    }
  }

  function connectWs() {
    const proto = location.protocol === "https:" ? "wss:" : "ws:";
    try { ws = new WebSocket(`${proto}//${location.host}/ws`); } catch { return retryWs(); }
    ws.onopen = () => { wsRetry = 0; };
    ws.onmessage = ev => {
      let msg; try { msg = JSON.parse(ev.data); } catch { return; }
      if (msg.type === "state" && msg.data) {
        B.snapshot = msg.data;
        handlers.onState && handlers.onState(normalize(msg.data), msg.data);
      } else if (msg.type === "packet" && msg.data) {
        handlers.onPacket && handlers.onPacket(msg.data);
      }
    };
    ws.onclose = retryWs;
  }
  function retryWs() {
    ws = null;
    // tell the page the link to the bridge itself dropped
    handlers.onState && B.snapshot && handlers.onState(Object.assign(normalize(B.snapshot), { link: "reconnecting", bridgeDown: true }), B.snapshot);
    setTimeout(connectWs, Math.min(8000, 1000 * Math.pow(1.6, wsRetry++)));
  }

  async function start(h) {
    handlers = h || {};
    const live = /^https?:$/.test(location.protocol) && !new URLSearchParams(location.search).has("demo");
    const snap = live ? await get("/api/state") : null;
    B.mode = snap && typeof snap === "object" && "connected" in snap ? "live" : "demo";
    handlers.onMode && handlers.onMode(B.mode);
    if (B.mode === "live") {
      B.snapshot = snap;
      handlers.onState && handlers.onState(normalize(snap), snap);
      connectWs();
    }
    return B.mode;
  }

  function maskMac(mac) {
    if (!mac) return "";
    const p = String(mac).toUpperCase().replace(/-/g, ":").split(":");
    return p.length === 6 ? `XX:XX:XX:${p.slice(3).join(":")}` : mac;
  }

  function wearLabel(l) {
    const s = String(l || "").toLowerCase();
    if (s.includes("in ear")) return "In ear";
    if (s.includes("out of case")) return "Out of case";
    if (s.includes("in case")) return "In case";
    return "Unknown";
  }

  /*
    normalize(BudsSnapshot) ->
    {
      live: true, link: 'connected'|'reconnecting'|'disconnected', statusText, errorText,
      name, pid (confirmed or guessed from the name), pidConfirmed, model: 'pro4'|'pro3'|null, mac (masked), firmware, bitmapHex,
      battery: { left, right, case } each { level, charging } or null,
      wear: { left, right, case } each 'In ear'|'Out of case'|'In case'|'Unknown',
      lidClosed: bool|null,
      anc: { mode: 'nc'|'off'|'transparency'|null, depth: 'deep'|'moderate'|'mild'|'auto'|null, key },
      ancHoldModes: string[],
      eq: { activeId, presets:[{id,name}], freqs:number[], min, max, limit, custom:[{id,name,selected,gains:number[]}] },
      bassWave: { level, min, max },
      features: object (raw map from the bridge), gestures: raw array,
      hosts: [{ mac, name, connected, thisHost, canConnect, canDisconnect }],
      fitTest: string|null, findRing: bool, packets: PacketLogEntry[]
    }
  */
  function normalize(s) {
    s = s || {};
    const meta = s.profileMeta || {};
    // The bridge sends a default profile (profileMeta) even before the buds answer, so only trust it
    // once productId is known. Until then, guess the model from the paired device name.
    const devName = String(s.deviceName || "").replace(/^OnePlus\s+/i, "");
    const guess = /4\s*Pro/i.test(devName) ? "066814" : /3\s*Pro/i.test(devName) ? "064414" : null;
    const pid = s.productId || null;
    const modelPid = pid || guess;
    const metaOk = !!pid || (meta.productId && meta.productId === guess);
    const bat = s.battery || {};
    const cell = c => (c ? { level: c.level, charging: !!c.charging } : null);
    const caseCell = cell(bat.case) || (s.lastKnownCasePercent != null ? { level: s.lastKnownCasePercent, charging: false, stale: true } : null);
    const freqs = metaOk ? meta.eqFreqs || [] : [];
    return {
      live: true,
      link: s.connected ? "connected" : s.connecting ? "reconnecting" : "disconnected",
      statusText: s.statusText || "",
      errorText: s.errorText || null,
      // show the short model label, never OEM branding
      name: (metaOk && meta.shortLabel) || devName || "Hello Melody",
      pid: pid || guess,
      pidConfirmed: !!pid,
      model: modelPid === "066814" ? "pro4" : modelPid === "064414" ? "pro3" : null,
      mac: maskMac(s.deviceMac),
      firmware: s.firmware || null,
      bitmapHex: s.bitmapHex || null,
      battery: { left: cell(bat.left), right: cell(bat.right), case: caseCell },
      wear: { left: wearLabel(s.leftWearLabel), right: wearLabel(s.rightWearLabel), case: wearLabel(s.caseWearLabel) },
      lidClosed: /closed/i.test(s.caseWearLabel || "") ? true : s.caseWearLabel ? false : null,
      anc: Object.assign(ANC.fromBridge(s.ancMode), { key: s.ancMode || null }),
      ancHoldModes: s.ancHoldModes || [],
      eq: {
        activeId: s.activeEqId ?? null,
        presets: metaOk ? meta.builtInEqPresets || [] : [],
        freqs,
        min: meta.customEqMin ?? -6,
        max: meta.customEqMax ?? 6,
        limit: meta.customEqLimit ?? 3,
        custom: (s.customEqs || []).map(c => ({
          id: c.id, name: c.name, selected: !!c.selected,
          gains: freqs.length ? freqs.map(f => ((c.bands || []).find(b => b.freq === f) || { gain: 0 }).gain) : (c.bands || []).map(b => b.gain),
        })),
      },
      bassWave: s.bassWave || { level: 0, min: -10, max: 10 },
      features: s.features || {},
      gestures: s.gestures || [],
      hosts: (s.pairedDevices || []).map(d => ({
        mac: maskMac(d.mac), rawMac: d.mac, name: d.name, connected: !!d.connected,
        thisHost: !!d.thisHost, canConnect: !!d.canConnect, canDisconnect: !!d.canDisconnect,
      })),
      fitTest: s.fitTestSummary || null,
      findRing: !!s.findRingActive,
      packets: s.recentPackets || [],
    };
  }

  B.start = start;
  B.post = post;
  B.get = get;
  B.devices = () => get("/api/devices").then(d => d || []);
  B.normalize = normalize;
  B.ANC = ANC;
  B.maskMac = maskMac;
  window.HMBridge = B;
})();
