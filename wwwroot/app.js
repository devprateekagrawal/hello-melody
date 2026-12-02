import { createBuds3DStage } from '/buds3d.js?v=1.2.2';

(() => {
  const RING_CIRCUMFERENCE = 207.35;
  const DEFAULT_ORDER = ['stage', 'telemetry', 'anc', 'splitter', 'eq', 'gestures', 'features'];
  const WIDGET_LABELS = {
    stage: 'Earbuds Live Motion Stage (120fps)',
    telemetry: 'Power & Wear Telemetry',
    anc: 'Noise Control (ANC)',
    eq: 'Audio & Equalizer Studio',
    splitter: 'Per-App Ear Splitter (L / R)',
    gestures: 'Touch Controls',
    features: 'Features & Dual Connection'
  };

  const STUDIO_CURVES_6 = [
    { name: 'Flat Reference', gains: [0, 0, 0, 0, 0, 0] },
    { name: 'Work Focus', gains: [-2, 0, 2, 3, 1, -1] },
    { name: 'V-Shape Punch', gains: [4, 2, -1, 1, 3, 4] },
    { name: 'Vocal & Calls', gains: [-3, -1, 3, 4, 2, 0] },
    { name: 'Late Night Warm', gains: [2, 3, 1, -1, -2, -3] }
  ];

  const STUDIO_CURVES_10 = [
    { name: 'Flat Reference', gains: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0] },
    { name: 'Work Focus', gains: [-2, -1, 0, 1, 2, 3, 2, 1, 0, -1] },
    { name: 'V-Shape Punch', gains: [4, 3, 2, 1, -1, -1, 1, 2, 3, 4] },
    { name: 'Vocal & Calls', gains: [-3, -2, -1, 1, 3, 4, 3, 2, 1, 0] },
    { name: 'Late Night Warm', gains: [3, 3, 2, 2, 1, 0, -1, -2, -2, -3] }
  ];

  const DEFAULT_SCENES = [
    { id: 'focus', name: 'Deep Work', anc: 'anc_deep', eqRole: 'balanced', bassWave: 0, features: { gameMode: false, wearDetection: true } },
    { id: 'office', name: 'Calls / Awareness', anc: 'transparency', eqRole: 'vocals', bassWave: -2, features: { dualConnection: true } },
    { id: 'music', name: 'Bass Studio', anc: 'anc_smart', eqRole: 'bass', bassWave: 4, features: { bassWave: true, gameMode: false } },
    { id: 'gaming', name: 'Low Latency Gaming', anc: 'off', eqRole: 'balanced', bassWave: 2, features: { gameMode: true } }
  ];

  const prefs = loadPrefs();
  let state = null;
  let editorGains = [0, 0, 0, 0, 0, 0];
  let editingCustomId = 0; // 0 = creating/applying new
  let awaitingCreate = false;
  let pausedLog = false;
  let seenPacketIds = new Set();
  let eqUiSignature = '';
  const motionStage = createBuds3DStage(prefs);

  // DOM helpers
  const $ = (id) => document.getElementById(id);

  function defaultPrefs() {
    return {
      v: 4,
      theme: 'crimson',
      colorMode: 'dark',
      uiMode: 'full',
      customCursor: true,
      devMode: false,
      density: 'comfort',
      animStyle: 'liquid',
      animSpeed: 1,
      colorway: 'starry_black',
      stageBackdrop: 'studio',
      order: [...DEFAULT_ORDER],
      hidden: [],
      scenes: [...DEFAULT_SCENES]
    };
  }

  function loadPrefs() {
    const base = defaultPrefs();
    try {
      const raw = localStorage.getItem('oneMinusBudsPrefs_v1') || localStorage.getItem('nordBudsPrefs_v1');
      if (raw) {
        const parsed = JSON.parse(raw);
        let order = Array.isArray(parsed.order)
          ? parsed.order.filter(id => id !== 'lab')
          : [...DEFAULT_ORDER];
        let hidden = Array.isArray(parsed.hidden) ? [...parsed.hidden] : [];
        if (!order.includes('stage')) order.unshift('stage');
        if ((parsed.v || 0) < 4) {
          hidden = hidden.filter(id => id !== 'splitter');
          order = order.filter(id => id !== 'splitter');
          const ancIdx = order.indexOf('anc');
          order.splice(ancIdx >= 0 ? ancIdx + 1 : 2, 0, 'splitter');
        } else if (!order.includes('splitter')) {
          const ancIdx = order.indexOf('anc');
          order.splice(ancIdx >= 0 ? ancIdx + 1 : 2, 0, 'splitter');
        }
        const migratedStyle = parsed.animStyle === 'oneplus' ? 'liquid' : (parsed.animStyle || base.animStyle);
        const cursorPref = parsed.customCursor ?? parsed.oneplusCursor ?? true;
        return { ...base, ...parsed, v: 4, customCursor: cursorPref, animStyle: migratedStyle, order, hidden };
      }
    } catch { }
    return base;
  }

  function savePrefs() {
    localStorage.setItem('oneMinusBudsPrefs_v1', JSON.stringify(prefs));
  }

  function setColorMode(nextMode) {
    const modeVal = nextMode === 'light' ? 'light' : 'dark';
    prefs.colorMode = modeVal;
    if (modeVal === 'light' && (!prefs.stageBackdrop || prefs.stageBackdrop === 'studio')) {
      prefs.stageBackdrop = 'oxygen';
    } else if (modeVal === 'dark' && prefs.stageBackdrop === 'oxygen') {
      prefs.stageBackdrop = 'studio';
    }
    savePrefs();
    applyVisualPrefs();
  }

  function applyVisualPrefs() {
    const root = document.documentElement;
    const colorMode = prefs.colorMode === 'light' ? 'light' : 'dark';
    const uiMode = prefs.uiMode === 'clean' ? 'clean' : 'full';
    const customCursor = prefs.customCursor !== false;

    root.setAttribute('data-theme', prefs.theme || 'crimson');
    root.setAttribute('data-density', prefs.density || 'comfort');
    root.setAttribute('data-color-mode', colorMode);
    root.setAttribute('data-ui-mode', uiMode);
    root.setAttribute('data-cursor', customCursor ? 'oneminus' : 'native');

    document.querySelectorAll('[data-set-theme]').forEach(b => b.classList.toggle('active', b.dataset.setTheme === prefs.theme));
    document.querySelectorAll('[data-set-density]').forEach(b => b.classList.toggle('active', b.dataset.setDensity === prefs.density));
    document.querySelectorAll('[data-set-color-mode]').forEach(b => b.classList.toggle('active', b.dataset.setColorMode === colorMode));
    document.querySelectorAll('[data-set-ui-mode]').forEach(b => b.classList.toggle('active', b.dataset.setUiMode === uiMode));

    if ($('btnColorMode')) {
      $('btnColorMode').textContent = colorMode === 'light' ? 'Dark Mode' : 'Light Mode';
      $('btnColorMode').classList.toggle('active', colorMode === 'light');
    }
    if ($('btnCleanUi')) {
      $('btnCleanUi').textContent = uiMode === 'clean' ? 'Full Studio' : 'Clean UI';
      $('btnCleanUi').classList.toggle('active', uiMode === 'clean');
    }
    if ($('chkCustomCursor')) $('chkCustomCursor').checked = customCursor;

    if ($('devPanel') && $('btnToggleDevMode')) {
      const open = !!prefs.devMode;
      $('devPanel').classList.toggle('hidden', !open);
      $('btnToggleDevMode').textContent = open ? 'Close Developer Mode' : 'Open Developer Mode';
      $('btnToggleDevMode').setAttribute('aria-expanded', String(open));
      $('btnToggleDevMode').classList.toggle('active', open);
    }

    const grid = $('dashboardGrid');
    const cardsById = {};
    grid.querySelectorAll('.card[data-widget-id]').forEach(c => { cardsById[c.dataset.widgetId] = c; });
    prefs.order.forEach(id => {
      if (cardsById[id]) grid.appendChild(cardsById[id]);
    });
    Object.entries(cardsById).forEach(([id, el]) => {
      el.classList.toggle('hidden', prefs.hidden.includes(id));
    });

    renderWidgetToggles();
    renderScenes();

    if ($('stageStyleSelect')) $('stageStyleSelect').value = prefs.animStyle || 'liquid';
    if ($('stageSpeedSelect')) $('stageSpeedSelect').value = String(prefs.animSpeed || 1);
    if ($('stageColorSelect')) $('stageColorSelect').value = prefs.colorway || 'starry_black';
    if ($('stageBackdropSelect')) $('stageBackdropSelect').value = prefs.stageBackdrop || 'studio';
    motionStage?.setStyle(prefs.animStyle || 'liquid');
    motionStage?.setSpeed(prefs.animSpeed || 1);
    motionStage?.setColorway(prefs.colorway || 'starry_black');
    motionStage?.setColorMode(colorMode);
    motionStage?.setBackdrop(prefs.stageBackdrop || 'studio');
  }

  function renderWidgetToggles() {
    const host = $('widgetToggles');
    host.innerHTML = '';
    prefs.order.forEach(id => {
      const row = document.createElement('div');
      row.className = 'widget-toggle-item';
      const checked = !prefs.hidden.includes(id);
      row.innerHTML = `<span>${WIDGET_LABELS[id] || id}</span>`;
      const sw = document.createElement('label');
      sw.className = 'switch-sm';
      const inp = document.createElement('input');
      inp.type = 'checkbox';
      inp.checked = checked;
      inp.addEventListener('change', () => {
        if (inp.checked) prefs.hidden = prefs.hidden.filter(x => x !== id);
        else if (!prefs.hidden.includes(id)) prefs.hidden.push(id);
        savePrefs();
        applyVisualPrefs();
      });
      sw.appendChild(inp);
      sw.insertAdjacentHTML('beforeend', '<span class="slider"></span>');
      row.appendChild(sw);
      host.appendChild(row);
    });
  }

  function renderScenes() {
    const host = $('profilePills');
    host.innerHTML = '';
    (prefs.scenes || []).forEach(sc => {
      const btn = document.createElement('button');
      btn.className = 'scene-chip';
      btn.textContent = sc.name;
      btn.addEventListener('click', () => applyScene(sc));
      if (!DEFAULT_SCENES.some(d => d.id === sc.id)) {
        const del = document.createElement('span');
        del.className = 'scene-del';
        del.textContent = '×';
        del.title = 'Remove custom scene';
        del.addEventListener('click', (e) => {
          e.stopPropagation();
          prefs.scenes = prefs.scenes.filter(x => x.id !== sc.id);
          savePrefs();
          renderScenes();
        });
        btn.appendChild(del);
      }
      host.appendChild(btn);
    });
  }

  function currentEqFreqs() {
    const freqs = state?.profileMeta?.eqFreqs;
    return Array.isArray(freqs) && freqs.length ? freqs : [62, 250, 1000, 4000, 8000, 16000];
  }

  function formatFreqLabel(hz) {
    if (hz >= 1000) {
      const k = hz / 1000;
      return Number.isInteger(k) ? `${k}kHz` : `${k.toFixed(1)}kHz`;
    }
    return `${hz}Hz`;
  }

  function resolveEqId(sc) {
    const presets = state?.profileMeta?.builtInEqPresets || [];
    if (sc?.eqId !== undefined && presets.some(p => Number(p.id) === Number(sc.eqId))) {
      return Number(sc.eqId);
    }
    const role = String(sc?.eqRole || '').toLowerCase();
    if (role) {
      const exact = presets.find(p => String(p.name || '').toLowerCase() === role);
      if (exact) return Number(exact.id);
    }
    const match = presets.find(p => {
      const n = String(p.name || '').toLowerCase();
      if (role === 'balanced' || role.includes('balanced')) return n.includes('balanced');
      if (role === 'vocals' || /vocal|serenade|clear/.test(role)) return /vocal|serenade|clear/.test(n);
      if (role === 'bass' || role.includes('bass')) return n.includes('bass');
      return false;
    });
    return match ? Number(match.id) : (presets[0] ? Number(presets[0].id) : undefined);
  }

  function zeroGains(n) {
    return Array.from({ length: n }, () => 0);
  }

  async function applyScene(sc) {
    if (!state?.connected) return toast('Earbuds are not connected yet.', true);
    toast(`Applying scene "${sc.name}"...`);
    if (sc.anc) await apiPost('/api/anc', { mode: sc.anc });
    const eqId = resolveEqId(sc);
    if (eqId !== undefined) await apiPost('/api/eq/preset', { id: eqId });
    if (sc.bassWave !== undefined) await apiPost('/api/basswave', { level: sc.bassWave });
    if (sc.features) {
      const meta = state.profileMeta?.features || [];
      for (const [k, on] of Object.entries(sc.features)) {
        const f = meta.find(x => x.key === k);
        if (f) await apiPost('/api/feature', { id: f.idNum, on });
      }
    }
  }

  async function apiPost(url, body) {
    try {
      const res = await fetch(url, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(body || {})
      });
      const data = await res.json().catch(() => ({}));
      if (!res.ok) {
        toast(data.message || `Request failed (${res.status})`, true);
        return null;
      }
      if (data.message) toast(data.message, false);
      return data;
    } catch (err) {
      toast(err.message, true);
      return null;
    }
  }

  function toast(msg, isErr = false) {
    const stack = $('toastStack');
    const el = document.createElement('div');
    el.className = `toast ${isErr ? 'err' : 'ok'}`;
    el.textContent = msg;
    stack.appendChild(el);
    setTimeout(() => el.remove(), 3600);
  }

  function setRing(el, pct) {
    if (pct == null) {
      el.style.strokeDashoffset = RING_CIRCUMFERENCE;
      return;
    }
    const clamped = Math.max(0, Math.min(100, pct));
    el.style.strokeDashoffset = RING_CIRCUMFERENCE * (1 - clamped / 100);
  }

  function syncEqUiFromProfile(s) {
    const meta = s.profileMeta || {};
    const presets = meta.builtInEqPresets || [];
    const freqs = Array.isArray(meta.eqFreqs) && meta.eqFreqs.length ? meta.eqFreqs : [62, 250, 1000, 4000, 8000, 16000];
    const signature = `${meta.productId || ''}|${presets.map(p => `${p.id}:${p.name}`).join(',')}|${freqs.join(',')}`;
    if (signature === eqUiSignature) return;
    eqUiSignature = signature;

    const pills = $('builtInEqPills');
    pills.innerHTML = '';
    presets.forEach(p => {
      const btn = document.createElement('button');
      btn.className = 'pill-btn';
      btn.dataset.eqId = String(p.id);
      btn.textContent = p.name;
      btn.addEventListener('click', () => apiPost('/api/eq/preset', { id: Number(p.id) }));
      pills.appendChild(btn);
    });

    const bandCount = freqs.length;
    const eqSub = $('eqCardSub');
    if (eqSub) {
      const model = meta.shortLabel || meta.modelName || 'OPOv1 buds';
      eqSub.textContent = `${model}: built-in presets, BassWave (-10 to +10), and ${bandCount}-band custom EQ`;
    }

    if (editorGains.length !== bandCount) editorGains = zeroGains(bandCount);
    initEqEditor(freqs);
  }

  function renderState(s) {
    state = s;
    $('deviceNameHeading').textContent = s.deviceName || 'OneMinus + Buds';
    const pid = s.productId || s.profileMeta?.productId || '064414';
    const short = s.profileMeta?.shortLabel;
    $('modelBadge').textContent = short && s.profileMeta?.knownModel ? `${pid} · ${short}` : pid;
    $('connectionSubtitle').textContent = s.statusText || '';
    syncEqUiFromProfile(s);

    const pill = $('connPill');
    pill.classList.remove('connected', 'disconnected');
    if (s.connected) {
      pill.classList.add('connected');
      $('connPillText').textContent = 'Connected';
      $('btnConnectToggle').textContent = 'Disconnect';
    } else if (s.connecting) {
      $('connPillText').textContent = 'Connecting...';
      $('btnConnectToggle').textContent = 'Disconnect';
    } else {
      pill.classList.add('disconnected');
      $('connPillText').textContent = 'Offline';
      $('btnConnectToggle').textContent = 'Connect';
    }

    const banner = $('alertBanner');
    if (s.errorText) {
      $('alertText').textContent = s.errorText;
      banner.classList.remove('hidden');
    } else {
      banner.classList.add('hidden');
    }

    // Battery & Wear
    const bat = s.battery || {};
    const lPct = bat.left?.level ?? null;
    const rPct = bat.right?.level ?? null;
    const cPct = bat.case?.level ?? s.lastKnownCasePercent ?? null;

    $('batLeft').textContent = lPct != null ? `${lPct}%` : '--%';
    $('batRight').textContent = rPct != null ? `${rPct}%` : '--%';
    $('batCase').textContent = cPct != null ? `${cPct}%` : '--%';
    setRing($('ringLeft'), lPct);
    setRing($('ringRight'), rPct);
    setRing($('ringCase'), cPct);

    $('chgLeft').classList.toggle('hidden', !bat.left?.charging);
    $('chgRight').classList.toggle('hidden', !bat.right?.charging);
    $('chgCase').classList.toggle('hidden', !bat.case?.charging);

    $('wearLeft').textContent = s.leftWearLabel || 'Unknown';
    $('wearRight').textContent = s.rightWearLabel || 'Unknown';
    $('wearCase').textContent = s.caseWearLabel || 'Unknown';
    $('caseNote').textContent = bat.case ? 'Live case battery reading active' : 'Open case lid to read live case %';

    $('hwMac').textContent = s.deviceMac || '--';
    $('hwFw').textContent = s.firmware || '--';

    // Developer mode diagnostics
    if ($('devPid')) $('devPid').textContent = s.productId || '064414';
    if ($('devBitmap')) {
      const count = Array.isArray(s.supportedCommands) ? s.supportedCommands.length : 0;
      $('devBitmap').textContent = s.bitmapHex ? `${count} cmds (${s.bitmapHex.slice(0, 18)}${s.bitmapHex.length > 18 ? '...' : ''})` : `${count} cmds`;
    }
    if ($('devRawWear')) {
      const w = s.wear || {};
      $('devRawWear').textContent = `L:${w.left ?? '-'} R:${w.right ?? '-'} C:${w.case ?? '-'}`;
    }

    // Find buds button state
    const findBtn = $('btnFindBuds');
    findBtn.classList.toggle('ringing', !!s.findRingActive);
    findBtn.textContent = s.findRingActive ? 'Stop Ringing' : 'Find Buds';

    // ANC
    const ancLabels = {
      off: 'Off',
      transparency: 'Transparency',
      anc_smart: 'ANC Auto / Smart',
      anc_deep: 'ANC Deep',
      anc_medium: 'ANC Moderate',
      anc_light: 'ANC Mild'
    };
    const ancMode = s.ancMode || '';
    $('ancCurrentBadge').textContent = ancLabels[ancMode] || 'Unknown';
    const isAncGroup = ancMode.startsWith('anc_');
    $('ancTopBar').querySelectorAll('.seg-btn').forEach(b => {
      const target = b.dataset.anc;
      const active = (target === 'anc_deep' && isAncGroup) || target === ancMode;
      b.classList.toggle('active', active);
    });
    $('ancDepthPills').querySelectorAll('.pill-btn').forEach(b => {
      b.classList.toggle('active', b.dataset.anc === ancMode);
    });

    const holdModes = s.ancHoldModes || [];
    $('holdCycleChecks').querySelectorAll('input[type="checkbox"]').forEach(cb => {
      cb.checked = holdModes.includes(cb.value);
    });

    $('fitTestStatus').textContent = s.fitTestSummary || 'Checks acoustic seal while wearing both buds';

    // EQ & BassWave
    $('builtInEqPills').querySelectorAll('.pill-btn').forEach(b => {
      b.classList.toggle('active', Number(b.dataset.eqId) === s.activeEqId);
    });

    const bw = s.bassWave || { min: -10, max: 10, level: 0 };
    const slider = $('bassWaveSlider');
    slider.min = bw.min;
    slider.max = bw.max;
    slider.value = bw.level;
    $('bassWaveVal').textContent = bw.level > 0 ? `+${bw.level}` : `${bw.level}`;
    $('toggleBassWaveOn').checked = !!s.features?.bassWave;

    renderCustomEqs(s);
    renderGestures(s);
    renderFeatures(s);
    renderPairedDevices(s);
    renderPacketHistory(s.recentPackets || []);
    motionStage?.syncFromSnapshot(s);
  }

  function renderCustomEqs(s) {
    const list = s.customEqs || [];
    if (awaitingCreate) {
      const created = list.find(p => p.selected || p.id === s.activeEqId);
      if (created) {
        editingCustomId = created.id;
        awaitingCreate = false;
      }
    } else if (editingCustomId !== 0 && !list.some(p => p.id === editingCustomId)) {
      editingCustomId = 0;
    }

    const limit = s.profileMeta?.customEqLimit || 3;
    $('customEqCount').textContent = `(${list.length}/${limit})`;
    const host = $('hardwareCustomEqList');
    host.innerHTML = '';

    if (list.length === 0) {
      host.innerHTML = '<div class="micro-note">No custom presets saved on earbuds yet.</div>';
    } else {
      list.forEach(p => {
        const item = document.createElement('div');
        item.className = `custom-eq-item ${p.id === s.activeEqId || p.selected ? 'active' : ''}`;
        item.innerHTML = `<span>${escapeHtml(p.name)}</span><span class="micro-note">ID ${p.id}</span>`;
        item.addEventListener('click', () => {
          editingCustomId = p.id;
          $('eqEditName').value = p.name;
          const bandCount = currentEqFreqs().length;
          editorGains = (p.bands || []).map(b => b.gain);
          if (editorGains.length !== bandCount) editorGains = zeroGains(bandCount);
          $('btnDeleteCustomEq').classList.remove('hidden');
          renderEqEditor();
          apiPost('/api/eq/custom', { action: 'save', id: p.id, name: p.name, gains: editorGains });
        });
        host.appendChild(item);
      });
    }

    $('btnDeleteCustomEq').classList.toggle('hidden', editingCustomId === 0);
  }

  function initEqEditor(freqs = currentEqFreqs()) {
    const grid = $('eqSlidersGrid');
    grid.style.setProperty('--eq-band-count', String(freqs.length));
    grid.innerHTML = '';
    if (editorGains.length !== freqs.length) editorGains = zeroGains(freqs.length);

    freqs.forEach((hz, idx) => {
      const col = document.createElement('div');
      col.className = 'eq-band-col';
      const db = document.createElement('div');
      db.className = 'eq-band-db';
      db.id = `eqDb_${idx}`;
      db.textContent = '0 dB';

      const rng = document.createElement('input');
      rng.type = 'range';
      rng.min = '-6';
      rng.max = '6';
      rng.step = '1';
      rng.value = '0';
      rng.className = 'eq-band-slider';
      rng.id = `eqBand_${idx}`;
      rng.addEventListener('input', () => {
        editorGains[idx] = Number(rng.value);
        renderEqEditor();
      });

      const fq = document.createElement('div');
      fq.className = 'eq-band-freq';
      fq.textContent = formatFreqLabel(hz);

      col.append(db, rng, fq);
      grid.appendChild(col);
    });

    const curvesHost = $('studioCurvesList');
    curvesHost.innerHTML = '';
    const curves = freqs.length >= 10 ? STUDIO_CURVES_10 : STUDIO_CURVES_6;
    curves.forEach(c => {
      const btn = document.createElement('button');
      btn.className = 'pill-btn';
      btn.textContent = c.name;
      btn.addEventListener('click', () => {
        editorGains = [...c.gains];
        if (editingCustomId === 0) $('eqEditName').value = c.name;
        renderEqEditor();
      });
      curvesHost.appendChild(btn);
    });

    renderEqEditor();
  }

  function renderEqEditor() {
    editorGains.forEach((g, idx) => {
      const slider = $(`eqBand_${idx}`);
      const lbl = $(`eqDb_${idx}`);
      if (slider) slider.value = String(g);
      if (lbl) lbl.textContent = `${g > 0 ? '+' : ''}${g} dB`;
    });

    const svg = $('eqCurveSvg');
    const w = 480, h = 120, padX = 28, padY = 18;
    const span = Math.max(1, editorGains.length - 1);
    const xs = editorGains.map((_, i) => padX + (i * (w - padX * 2)) / span);
    const ys = editorGains.map(g => padY + ((6 - g) / 12) * (h - padY * 2));

    let path = `M ${xs[0]} ${ys[0]}`;
    for (let i = 0; i < xs.length - 1; i++) {
      const mx = (xs[i] + xs[i + 1]) / 2;
      path += ` C ${mx} ${ys[i]}, ${mx} ${ys[i + 1]}, ${xs[i + 1]} ${ys[i + 1]}`;
    }
    const area = `${path} L ${xs[xs.length - 1]} ${h} L ${xs[0]} ${h} Z`;
    const dots = xs.map((x, i) => `<circle cx="${x}" cy="${ys[i]}" r="4.5" fill="var(--accent)" stroke="#fff" stroke-width="1.5"/>`).join('');
    svg.innerHTML = `
      <line x1="0" y1="${h / 2}" x2="${w}" y2="${h / 2}" stroke="rgba(255,255,255,0.12)" stroke-dasharray="4 4"/>
      <path d="${area}" fill="var(--accent-soft)"/>
      <path d="${path}" fill="none" stroke="var(--accent)" stroke-width="2.6" stroke-linecap="round"/>
      ${dots}
    `;
  }

  function renderGestures(s) {
    const rows = s.profileMeta?.primaryGestures || [];
    const bindings = s.gestures || [];
    renderSideGestures($('gesturesLeft'), 1, rows, bindings);
    renderSideGestures($('gesturesRight'), 2, rows, bindings);
  }

  function renderSideGestures(host, dev, rows, bindings) {
    host.innerHTML = '';
    rows.forEach(r => {
      const current = bindings.find(b => b.dev === dev && b.act === r.act && b.button !== 6);
      const wrap = document.createElement('div');
      wrap.className = 'gesture-row';
      const lbl = document.createElement('label');
      lbl.textContent = r.label;
      const sel = document.createElement('select');
      sel.className = 'input-sm';
      (r.options || []).forEach(opt => {
        const o = document.createElement('option');
        o.value = opt.func;
        o.textContent = opt.label;
        if (current && current.func === opt.func) o.selected = true;
        sel.appendChild(o);
      });
      sel.disabled = !current;
      sel.addEventListener('change', () => {
        apiPost('/api/gestures', { dev, act: r.act, func: Number(sel.value) });
      });
      wrap.append(lbl, sel);
      host.appendChild(wrap);
    });
  }

  function renderFeatures(s) {
    const host = $('featureSwitchesList');
    host.innerHTML = '';
    const metas = s.profileMeta?.features || [];
    metas.forEach(m => {
      if (m.key === 'bassWave') return; // already in EQ studio
      const row = document.createElement('div');
      row.className = 'feature-row';
      const left = document.createElement('div');
      left.innerHTML = `<div class="feature-title">${escapeHtml(m.title)}${m.experimental ? ' <span class="badge-pill">Note</span>' : ''}</div>
                        <div class="feature-desc">${escapeHtml(m.description)}</div>`;
      const sw = document.createElement('label');
      sw.className = 'switch-sm';
      const inp = document.createElement('input');
      inp.type = 'checkbox';
      inp.checked = !!s.features?.[m.key];
      inp.addEventListener('change', () => {
        apiPost('/api/feature', { id: m.idNum, on: inp.checked });
      });
      sw.appendChild(inp);
      sw.insertAdjacentHTML('beforeend', '<span class="slider"></span>');
      row.append(left, sw);
      host.appendChild(row);
    });
  }

  function renderPairedDevices(s) {
    const host = $('pairedDevicesList');
    host.innerHTML = '';
    const devs = s.pairedDevices || [];
    const canSwitch = (s.supportedCommands || []).includes('0x0429');
    $('dualHint').textContent = canSwitch ? 'Click to connect/disconnect' : 'Live connection state stored on buds';

    if (devs.length === 0) {
      host.innerHTML = '<div class="micro-note">Waiting for paired host list...</div>';
      return;
    }

    devs.forEach(d => {
      const row = document.createElement('div');
      row.className = 'paired-row';
      row.innerHTML = `
        <div>
          <strong>${escapeHtml(d.name || d.mac)}</strong>${d.thisHost ? ' <span class="badge-pill">This PC</span>' : ''}
          <div class="micro-note mono">${escapeHtml(d.mac)}</div>
        </div>
      `;
      const right = document.createElement('div');
      right.className = 'inline-flex';
      const badge = document.createElement('span');
      badge.className = `paired-status ${d.connected ? 'on' : 'off'}`;
      badge.textContent = d.connected ? 'Connected' : 'Standby';
      right.appendChild(badge);
      if (canSwitch && !d.thisHost) {
        const btn = document.createElement('button');
        btn.className = 'btn btn-xs btn-ghost';
        btn.textContent = d.connected ? 'Disconnect' : 'Connect';
        btn.addEventListener('click', () => apiPost('/api/dual/connect', { mac: d.mac, connect: !d.connected }));
        right.appendChild(btn);
      }
      row.appendChild(right);
      host.appendChild(row);
    });
  }

  async function loadAudioSessions(quiet = true) {
    try {
      const res = await fetch('/api/audio/sessions');
      if (!res.ok) return;
      const data = await res.json();
      renderAudioSessions(data);
    } catch (err) {
      if (!quiet) toast(err.message, true);
    }
  }

  function renderAudioSessions(resp) {
    if (!resp) return;
    if ($('audioEndpointBadge')) $('audioEndpointBadge').textContent = resp.deviceName || 'Default Output';

    const leftLane = $('earLeftApps');
    const bothLane = $('earBothApps');
    const rightLane = $('earRightApps');
    const listHost = $('audioSessionsList');
    if (!leftLane || !bothLane || !rightLane || !listHost) return;

    const sessions = resp.sessions || [];
    const fillLane = (el, items, emptyText) => {
      el.innerHTML = '';
      if (items.length === 0) {
        el.innerHTML = `<span class="micro-note">${escapeHtml(emptyText)}</span>`;
        return;
      }
      items.forEach(s => {
        const chip = document.createElement('span');
        chip.className = 'ear-chip';
        chip.textContent = s.displayTitle;
        el.appendChild(chip);
      });
    };

    fillLane(leftLane, sessions.filter(s => s.channelMode === 'left'), 'None routed Left');
    fillLane(bothLane, sessions.filter(s => s.channelMode === 'both'), 'None in Stereo');
    fillLane(rightLane, sessions.filter(s => s.channelMode === 'right'), 'None routed Right');

    listHost.innerHTML = '';
    if (!resp.supported) {
      listHost.innerHTML = `<div class="micro-note">${escapeHtml(resp.error || 'Windows audio session mixer unavailable.')}</div>`;
      return;
    }
    if (sessions.length === 0) {
      listHost.innerHTML = '<div class="micro-note">No active audio apps detected yet. Start playing audio in Edge, Chrome, Spotify, VLC, or scrcpy, then click Refresh Apps.</div>';
      return;
    }

    sessions.forEach(s => {
      const row = document.createElement('div');
      row.className = 'splitter-row';

      const info = document.createElement('div');
      info.className = 'splitter-app-info';
      const stCls = s.state === 'Active' ? 'on' : 'off';
      info.innerHTML = `
        <div class="splitter-app-name">${escapeHtml(s.displayTitle)}</div>
        <div class="splitter-app-meta">
          <span class="paired-status ${stCls}">${escapeHtml(s.state)}</span>
          <span class="mono">${escapeHtml(s.processName)} &middot; L:${Math.round((s.leftVolume ?? 1) * 100)}% R:${Math.round((s.rightVolume ?? 1) * 100)}%</span>
        </div>
      `;

      const seg = document.createElement('div');
      seg.className = 'split-seg';
      [
        { mode: 'left', label: 'Left' },
        { mode: 'both', label: 'Both' },
        { mode: 'right', label: 'Right' }
      ].forEach(opt => {
        const btn = document.createElement('button');
        btn.className = 'split-btn';
        if (s.channelMode === opt.mode) {
          btn.classList.add(opt.mode === 'left' ? 'active-left' : opt.mode === 'right' ? 'active-right' : 'active-both');
        }
        btn.textContent = opt.label;
        btn.dataset.splitApp = s.key;
        btn.dataset.splitMode = opt.mode;
        btn.addEventListener('click', async () => {
          const r = await apiPost('/api/audio/split', {
            key: s.key,
            pid: s.processId,
            processName: s.processName,
            mode: opt.mode
          });
          if (r?.data) renderAudioSessions(r.data);
          else loadAudioSessions(true);
        });
        seg.appendChild(btn);
      });

      row.append(info, seg);
      listHost.appendChild(row);
    });
  }

  function renderPacketHistory(packets) {
    if (pausedLog) return;
    const host = $('packetLogStream');
    packets.forEach(p => {
      if (seenPacketIds.has(p.id)) return;
      seenPacketIds.add(p.id);
      appendPacketLine(host, p);
    });
    while (host.children.length > 100) host.removeChild(host.firstChild);
    host.scrollTop = host.scrollHeight;
  }

  function appendPacketLine(host, p) {
    const line = document.createElement('div');
    line.className = 'pkt-line';
    line.innerHTML = `
      <span>${escapeHtml(p.timestamp)}</span>
      <span class="${p.dir === 'TX' ? 'pkt-tx' : 'pkt-rx'}">${escapeHtml(p.dir)}</span>
      <span>${escapeHtml(p.command)}</span>
      <span class="pkt-sum">${escapeHtml(p.summary)}</span>
      <span class="pkt-hex">${escapeHtml(p.hex)}</span>
    `;
    host.appendChild(line);
  }

  function initDragAndDrop() {
    let draggedId = null;
    document.querySelectorAll('.card[data-widget-id]').forEach(card => {
      card.addEventListener('dragstart', () => {
        draggedId = card.dataset.widgetId;
        card.classList.add('dragging');
      });
      card.addEventListener('dragend', () => {
        card.classList.remove('dragging');
        document.querySelectorAll('.card.drag-over').forEach(c => c.classList.remove('drag-over'));
      });
      card.addEventListener('dragover', (e) => {
        e.preventDefault();
        if (draggedId && draggedId !== card.dataset.widgetId) card.classList.add('drag-over');
      });
      card.addEventListener('dragleave', () => card.classList.remove('drag-over'));
      card.addEventListener('drop', (e) => {
        e.preventDefault();
        card.classList.remove('drag-over');
        const targetId = card.dataset.widgetId;
        if (!draggedId || !targetId || draggedId === targetId) return;
        const from = prefs.order.indexOf(draggedId);
        const to = prefs.order.indexOf(targetId);
        if (from >= 0 && to >= 0) {
          prefs.order.splice(from, 1);
          prefs.order.splice(to, 0, draggedId);
          savePrefs();
          applyVisualPrefs();
        }
      });
    });
  }

  async function loadWindowsBluetoothDevices() {
    try {
      const res = await fetch('/api/devices');
      const devs = await res.json();
      const sel = $('btDeviceSelect');
      sel.innerHTML = '';
      devs.forEach(d => {
        const o = document.createElement('option');
        o.value = d.mac;
        o.textContent = `${d.name} (${d.mac})${d.connected ? ' • Connected' : ''}`;
        if (state?.deviceMac === d.mac || d.hasVendorService) o.selected = true;
        sel.appendChild(o);
      });
    } catch { }
  }

  function wireEvents() {
    $('btnRefresh').addEventListener('click', () => apiPost('/api/refresh'));
    $('btnConnectToggle').addEventListener('click', () => {
      apiPost(state?.connected || state?.connecting ? '/api/disconnect' : '/api/connect');
    });
    $('btnDismissAlert').addEventListener('click', () => $('alertBanner').classList.add('hidden'));

    $('btnFindBuds').addEventListener('click', () => {
      const next = !state?.findRingActive;
      if (next && (state?.leftWearLabel === 'In Ear' || state?.rightWearLabel === 'In Ear')) {
        if (!confirm('An earbud appears to be in your ear! Ringing is loud. Continue?')) return;
      }
      apiPost('/api/find', { on: next });
    });

    $('btnFitTest').addEventListener('click', () => apiPost('/api/fit-test', { on: true }));

    // ANC buttons
    document.querySelectorAll('[data-anc]').forEach(btn => {
      btn.addEventListener('click', () => apiPost('/api/anc', { mode: btn.dataset.anc }));
    });

    // Hold cycle
    $('holdCycleChecks').addEventListener('change', () => {
      const checked = Array.from($('holdCycleChecks').querySelectorAll('input:checked')).map(i => i.value);
      if (checked.length < 2) {
        toast('Select at least 2 modes for Touch & Hold.', true);
        renderState(state);
        return;
      }
      apiPost('/api/anc-hold', { modes: checked });
    });

    // Built-in EQ pills are bound in syncEqUiFromProfile()

    // BassWave
    const bwSlider = $('bassWaveSlider');
    bwSlider.addEventListener('input', () => {
      const v = Number(bwSlider.value);
      $('bassWaveVal').textContent = v > 0 ? `+${v}` : `${v}`;
    });
    bwSlider.addEventListener('change', () => apiPost('/api/basswave', { level: Number(bwSlider.value) }));
    $('toggleBassWaveOn').addEventListener('change', (e) => apiPost('/api/feature', { id: 0x1D, on: e.target.checked }));

    // Custom EQ buttons
    $('btnNewCustomEq').addEventListener('click', () => {
      editingCustomId = 0;
      $('eqEditName').value = `Studio ${(state?.customEqs?.length || 0) + 1}`;
      editorGains = zeroGains(currentEqFreqs().length);
      $('btnDeleteCustomEq').classList.add('hidden');
      renderEqEditor();
    });
    $('btnResetEqFlat').addEventListener('click', () => {
      editorGains = zeroGains(currentEqFreqs().length);
      renderEqEditor();
    });
    $('btnApplyCustomEq').addEventListener('click', () => {
      const name = $('eqEditName').value.trim() || 'Custom';
      const action = editingCustomId === 0 ? 'create' : 'save';
      if (action === 'create') awaitingCreate = true;
      apiPost('/api/eq/custom', { action, id: editingCustomId, name, gains: editorGains });
    });
    $('btnDeleteCustomEq').addEventListener('click', () => {
      if (editingCustomId === 0) return;
      apiPost('/api/eq/custom', { action: 'delete', id: editingCustomId, name: $('eqEditName').value.trim() || 'Custom', gains: editorGains });
      editingCustomId = 0;
    });

    // Scenes
    $('btnSaveScene').addEventListener('click', () => {
      if (!state) return;
      const name = prompt('Scene name (e.g., Focus Coding, Calls, Late Night):');
      if (!name || !name.trim()) return;
      const activePreset = (state.profileMeta?.builtInEqPresets || [])
        .find(p => Number(p.id) === Number(state.activeEqId));
      prefs.scenes.push({
        id: 'custom_' + Date.now(),
        name: name.trim(),
        anc: state.ancMode || 'off',
        eqId: state.activeEqId,
        eqRole: activePreset?.name || 'balanced',
        bassWave: state.bassWave?.level ?? 0,
        features: {
          gameMode: !!state.features?.gameMode,
          wearDetection: !!state.features?.wearDetection,
          bassWave: !!state.features?.bassWave
        }
      });
      savePrefs();
      renderScenes();
      toast(`Saved scene "${name.trim()}"`);
    });

    // Appearance, Clean UI, Cursor & Developer Mode toggles
    $('btnColorMode')?.addEventListener('click', () => {
      setColorMode(prefs.colorMode === 'light' ? 'dark' : 'light');
    });
    $('btnCleanUi')?.addEventListener('click', () => {
      prefs.uiMode = prefs.uiMode === 'clean' ? 'full' : 'clean';
      savePrefs();
      applyVisualPrefs();
    });
    $('btnToggleDevMode')?.addEventListener('click', () => {
      prefs.devMode = !prefs.devMode;
      savePrefs();
      applyVisualPrefs();
      if (prefs.devMode) {
        $('devDock')?.scrollIntoView({ behavior: 'smooth', block: 'end' });
      }
    });

    // Customize drawer
    $('btnCustomize').addEventListener('click', () => {
      $('customizeDrawer').classList.remove('hidden');
      loadWindowsBluetoothDevices();
    });
    $('btnCloseDrawer').addEventListener('click', () => $('customizeDrawer').classList.add('hidden'));
    $('drawerBackdrop').addEventListener('click', () => $('customizeDrawer').classList.add('hidden'));

    document.querySelectorAll('[data-set-color-mode]').forEach(b => {
      b.addEventListener('click', () => setColorMode(b.dataset.setColorMode));
    });
    document.querySelectorAll('[data-set-ui-mode]').forEach(b => {
      b.addEventListener('click', () => {
        prefs.uiMode = b.dataset.setUiMode === 'clean' ? 'clean' : 'full';
        savePrefs();
        applyVisualPrefs();
      });
    });
    $('chkCustomCursor')?.addEventListener('change', (e) => {
      prefs.customCursor = !!e.target.checked;
      savePrefs();
      applyVisualPrefs();
    });

    $('btnCheckUpdates')?.addEventListener('click', async () => {
      if ($('drawerUpdateText')) $('drawerUpdateText').textContent = 'Checking GitHub Releases...';
      try {
        const res = await fetch('/api/update/check', { method: 'POST' });
        const up = await res.json();
        renderUpdateStatus(up, true);
      } catch (err) {
        if ($('drawerUpdateText')) $('drawerUpdateText').textContent = 'Update check unavailable offline.';
        toast(err.message, true);
      }
    });

    $('btnInstallUpdate')?.addEventListener('click', async () => {
      $('btnInstallUpdate').disabled = true;
      $('btnInstallUpdate').textContent = 'Downloading...';
      const data = await apiPost('/api/update/install');
      if (!data?.ok) {
        $('btnInstallUpdate').disabled = false;
        $('btnInstallUpdate').textContent = 'Update Now';
      }
    });
    $('btnDismissUpdate')?.addEventListener('click', () => {
      $('updateBanner')?.classList.add('hidden');
    });

    document.querySelectorAll('[data-set-theme]').forEach(b => {
      b.addEventListener('click', () => {
        prefs.theme = b.dataset.setTheme;
        savePrefs();
        applyVisualPrefs();
      });
    });
    document.querySelectorAll('[data-set-density]').forEach(b => {
      b.addEventListener('click', () => {
        prefs.density = b.dataset.setDensity;
        savePrefs();
        applyVisualPrefs();
      });
    });
    $('btnSwitchTarget').addEventListener('click', () => {
      const mac = $('btDeviceSelect').value;
      if (mac) apiPost('/api/connect', { mac });
    });
    $('btnResetLayout').addEventListener('click', () => {
      const def = defaultPrefs();
      Object.assign(prefs, def, { scenes: prefs.scenes });
      savePrefs();
      applyVisualPrefs();
      toast('Dashboard layout reset to defaults.');
    });

    // 3D Studio Stage Controls
    $('stageColorSelect')?.addEventListener('change', (e) => {
      prefs.colorway = e.target.value;
      savePrefs();
      motionStage?.setColorway(prefs.colorway);
    });
    $('stageBackdropSelect')?.addEventListener('change', (e) => {
      prefs.stageBackdrop = e.target.value;
      savePrefs();
      motionStage?.setBackdrop(prefs.stageBackdrop);
    });
    $('stageStyleSelect')?.addEventListener('change', (e) => {
      prefs.animStyle = e.target.value;
      savePrefs();
      motionStage?.setStyle(prefs.animStyle);
    });
    $('stageSpeedSelect')?.addEventListener('change', (e) => {
      prefs.animSpeed = Number(e.target.value) || 1;
      savePrefs();
      motionStage?.setSpeed(prefs.animSpeed);
    });
    document.querySelectorAll('[data-stage-mode]').forEach(btn => {
      btn.addEventListener('click', () => motionStage?.setMode(btn.dataset.stageMode));
    });
    $('btnReplayAnim')?.addEventListener('click', () => motionStage?.replay());
    $('fpActionBtn')?.addEventListener('click', () => {
      if (state?.connected) apiPost('/api/refresh');
      else apiPost('/api/connect');
    });

    // Per-App Ear Splitter
    $('btnJumpSplitter')?.addEventListener('click', () => {
      if (prefs.hidden.includes('splitter')) {
        prefs.hidden = prefs.hidden.filter(x => x !== 'splitter');
        savePrefs();
        applyVisualPrefs();
      }
      const card = document.querySelector('.card[data-widget-id="splitter"]');
      if (card) {
        card.scrollIntoView({ behavior: 'smooth', block: 'center' });
        card.classList.add('card-flash');
        setTimeout(() => card.classList.remove('card-flash'), 1200);
      }
      loadAudioSessions(false);
    });
    $('btnRefreshAudio')?.addEventListener('click', () => loadAudioSessions(false));
    $('btnResetAudioSplit')?.addEventListener('click', async () => {
      const r = await apiPost('/api/audio/reset', {});
      if (r?.data) renderAudioSessions(r.data);
      else loadAudioSessions(true);
    });

    // Protocol Lab
    $('chkPauseLog').addEventListener('change', (e) => { pausedLog = e.target.checked; });
    $('btnClearLog').addEventListener('click', () => {
      $('packetLogStream').innerHTML = '';
    });
    document.querySelectorAll('[data-raw-cmd]').forEach(btn => {
      btn.addEventListener('click', () => apiPost('/api/raw', { cmd: btn.dataset.rawCmd, payloadHex: btn.dataset.rawPay }));
    });
    $('rawSendForm').addEventListener('submit', (e) => {
      e.preventDefault();
      apiPost('/api/raw', { cmd: $('rawCmdInput').value, payloadHex: $('rawPayloadInput').value });
    });

    // Keyboard shortcuts (ignore when typing in inputs)
    document.addEventListener('keydown', (e) => {
      if (['INPUT', 'SELECT', 'TEXTAREA'].includes(document.activeElement?.tagName)) return;
      if (e.key === '1') apiPost('/api/anc', { mode: 'anc_deep' });
      else if (e.key === '2') apiPost('/api/anc', { mode: 'transparency' });
      else if (e.key === '3') apiPost('/api/anc', { mode: 'off' });
      else if (e.key.toLowerCase() === 'g' && state) apiPost('/api/feature', { id: 0x06, on: !state.features?.gameMode });
      else if (e.key.toLowerCase() === 'r') apiPost('/api/refresh');
    });
  }

  function renderUpdateStatus(up, fromManual = false) {
    if (!up) return;
    if ($('drawerVersionTitle')) $('drawerVersionTitle').textContent = `OneMinus + Buds v${up.currentVersion || '1.2.2'}`;
    if (up.updateAvailable && up.latestVersion) {
      if ($('updateBanner')) {
        $('updateBanner').classList.remove('hidden');
        $('updateBannerText').textContent = `OneMinus + Buds v${up.latestVersion} is available (currently v${up.currentVersion}).`;
        if ($('btnReleaseNotes') && up.releaseUrl) $('btnReleaseNotes').href = up.releaseUrl;
      }
      if ($('drawerUpdateText')) $('drawerUpdateText').textContent = `Update ready: v${up.latestVersion} available!`;
      if (fromManual) toast(`Update available: v${up.latestVersion}`);
    } else if (up.error) {
      if ($('drawerUpdateText')) $('drawerUpdateText').textContent = up.error;
      if (fromManual) toast(up.error, false);
    } else if (up.latestVersion) {
      const msg = `You are running the latest version (v${up.currentVersion}).`;
      if ($('drawerUpdateText')) $('drawerUpdateText').textContent = msg;
      if (fromManual) toast(msg);
    }
  }

  function connectWebSocket() {
    const proto = location.protocol === 'https:' ? 'wss:' : 'ws:';
    const ws = new WebSocket(`${proto}//${location.host}/ws`);
    ws.onmessage = (ev) => {
      try {
        const msg = JSON.parse(ev.data);
        if (msg.type === 'state') renderState(msg.data);
        else if (msg.type === 'update') renderUpdateStatus(msg.data, false);
        else if (msg.type === 'packet' && !pausedLog) {
          if (!seenPacketIds.has(msg.data.id)) {
            seenPacketIds.add(msg.data.id);
            const host = $('packetLogStream');
            appendPacketLine(host, msg.data);
            while (host.children.length > 100) host.removeChild(host.firstChild);
            host.scrollTop = host.scrollHeight;
          }
        }
      } catch { }
    };
    ws.onclose = () => setTimeout(connectWebSocket, 1500);
  }

  function escapeHtml(str) {
    return String(str ?? '').replace(/[&<>"']/g, ch => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[ch]));
  }

  function initLightPhysics() {
    let targetX = window.innerWidth * 0.5;
    let targetY = window.innerHeight * 0.25;
    let curX = targetX;
    let curY = targetY;
    let rafId = null;
    const surfaces = Array.from(document.querySelectorAll('.card, .topbar'));

    const step = () => {
      const dx = targetX - curX;
      const dy = targetY - curY;
      curX += dx * 0.18;
      curY += dy * 0.18;

      const root = document.documentElement;
      root.style.setProperty('--mx', `${curX.toFixed(1)}px`);
      root.style.setProperty('--my', `${curY.toFixed(1)}px`);

      const nx = (curX / Math.max(1, window.innerWidth)) * 2 - 1;
      const ny = (curY / Math.max(1, window.innerHeight)) * 2 - 1;
      motionStage?.setPointer(nx, ny);

      for (const el of surfaces) {
        if (el.classList.contains('hidden')) continue;
        const rect = el.getBoundingClientRect();
        if (rect.width <= 0 || rect.height <= 0) continue;
        el.style.setProperty('--cx', `${(curX - rect.left).toFixed(1)}px`);
        el.style.setProperty('--cy', `${(curY - rect.top).toFixed(1)}px`);
      }

      if (Math.abs(dx) > 0.35 || Math.abs(dy) > 0.35) {
        rafId = requestAnimationFrame(step);
      } else {
        rafId = null;
      }
    };

    window.addEventListener('pointermove', (e) => {
      targetX = e.clientX;
      targetY = e.clientY;
      if (!rafId) rafId = requestAnimationFrame(step);
    }, { passive: true });
  }

  initEqEditor();
  applyVisualPrefs();
  initDragAndDrop();
  wireEvents();
  initLightPhysics();
  connectWebSocket();
  loadAudioSessions(true);
  setInterval(() => {
    if (!document.hidden && !prefs.hidden.includes('splitter')) {
      loadAudioSessions(true);
    }
  }, 5000);
})();
