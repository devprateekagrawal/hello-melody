import * as THREE from 'three';
import { RoomEnvironment } from 'three/addons/environments/RoomEnvironment.js';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';

const COLORWAYS = {
  starry_black: {
    label: 'Starry Black',
    shell: 0x1c2233,
    lidInner: 0x0d1018,
    cradle: 0x0a0d14,
    budBody: 0x20273b,
    budTip: 0x11141d,
    logoColor: 'rgba(232, 238, 250, 0.90)',
    roughness: 0.36,
    metalness: 0.16,
    clearcoat: 0.36
  },
  soft_jade: {
    label: 'Soft Jade',
    shell: 0x8ea89c,
    lidInner: 0x4f635a,
    cradle: 0x45564e,
    budBody: 0x9bb5a8,
    budTip: 0xdbe5df,
    logoColor: 'rgba(24, 34, 30, 0.78)',
    roughness: 0.30,
    metalness: 0.12,
    clearcoat: 0.50
  },
  moonlight: {
    label: 'Moonlight Pearl',
    shell: 0xe6eaf2,
    lidInner: 0xc9d0de,
    cradle: 0xb7c0d1,
    budBody: 0xf1f4fa,
    budTip: 0xdbe2ee,
    logoColor: 'rgba(30, 38, 54, 0.72)',
    roughness: 0.24,
    metalness: 0.08,
    clearcoat: 0.65
  }
};

const STYLES = {
  liquid:   { stiffness: 155, damping: 14, floatAmp: 0.058, floatFreq: 1.15, spinAmp: 0.22, label: 'Liquid Apple' },
  popup:    { stiffness: 210, damping: 18, floatAmp: 0.045, floatFreq: 1.5,  spinAmp: 0.14, label: 'Classic Popup' },
  showcase: { stiffness: 145, damping: 16, floatAmp: 0.065, floatFreq: 1.2,  spinAmp: 0.55, label: '360° Showcase' },
  magnetic: { stiffness: 310, damping: 19, floatAmp: 0.038, floatFreq: 1.8,  spinAmp: 0.08, label: 'Magnetic Snap' },
  zerog:    { stiffness: 105, damping: 12, floatAmp: 0.095, floatFreq: 1.0,  spinAmp: 0.22, label: 'Zero-G Float' },
  bass:     { stiffness: 245, damping: 15, floatAmp: 0.060, floatFreq: 2.7,  spinAmp: 0.16, label: 'Acoustic Kinetic' }
};

function spow(v, e) {
  return Math.sign(v) * Math.pow(Math.abs(v), e);
}

function makeSpring(val = 0) {
  return { pos: val, vel: 0, target: val };
}

function stepSpring(s, k, d, dt) {
  const steps = Math.max(2, Math.min(32, Math.ceil(dt / 0.008)));
  const h = dt / steps;
  for (let i = 0; i < steps; i++) {
    const f = (s.target - s.pos) * k;
    s.vel = (s.vel + f * h) * Math.exp(-d * h);
    s.pos += s.vel * h;
  }
  return s.pos;
}

/**
 * Generates a superellipsoid dome/cup mesh split at phiStart..phiEnd.
 */
function createSuperellipsoidBand(rx, ry, rz, p, phiStart, phiEnd, uSegs = 64, vSegs = 32, flipNormals = false) {
  const e = 2.0 / p;
  const positions = [];
  const uvs = [];
  const indices = [];

  for (let iv = 0; iv <= vSegs; iv++) {
    const vFrac = iv / vSegs;
    const phi = phiStart + (phiEnd - phiStart) * vFrac;
    const sinP = Math.sin(phi);
    const cosP = Math.cos(phi);
    for (let iu = 0; iu <= uSegs; iu++) {
      const uFrac = iu / uSegs;
      const theta = uFrac * Math.PI * 2;
      const x = rx * spow(cosP * Math.cos(theta), e);
      const y = ry * spow(sinP, e);
      const z = rz * spow(cosP * Math.sin(theta), e);
      positions.push(x, y, z);
      uvs.push(uFrac, vFrac);
    }
  }

  for (let iv = 0; iv < vSegs; iv++) {
    for (let iu = 0; iu < uSegs; iu++) {
      const a = iv * (uSegs + 1) + iu;
      const b = a + 1;
      const c = (iv + 1) * (uSegs + 1) + iu;
      const d = c + 1;
      // Outward normal for (+theta, +phi): (a->c) x (a->b)
      if (!flipNormals) {
        indices.push(a, c, d, a, d, b);
      } else {
        indices.push(a, d, c, a, b, d);
      }
    }
  }

  const geo = new THREE.BufferGeometry();
  geo.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geo.setAttribute('uv', new THREE.Float32BufferAttribute(uvs, 2));
  geo.setIndex(indices);
  geo.computeVertexNormals();
  return geo;
}

/**
 * Connects two concentric superellipsoid rims at constant phi to give shells real wall thickness.
 */
function createRimRing(rxOut, rzOut, rxIn, rzIn, yLevel, p, phi, uSegs = 64, flip = false) {
  const e = 2.0 / p;
  const cosP = Math.cos(phi);
  const positions = [];
  const indices = [];

  for (let iu = 0; iu <= uSegs; iu++) {
    const theta = (iu / uSegs) * Math.PI * 2;
    const cx = spow(cosP * Math.cos(theta), e);
    const cz = spow(cosP * Math.sin(theta), e);
    positions.push(rxOut * cx, yLevel, rzOut * cz);
    positions.push(rxIn * cx, yLevel, rzIn * cz);
  }

  for (let iu = 0; iu < uSegs; iu++) {
    const a = iu * 2;
    const b = a + 1;
    const c = a + 2;
    const d = a + 3;
    // Out-to-in (a->b) x +theta (a->c) points +Y (up)
    if (!flip) {
      indices.push(a, b, d, a, d, c);
    } else {
      indices.push(a, d, b, a, c, d);
    }
  }

  const geo = new THREE.BufferGeometry();
  geo.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geo.setIndex(indices);
  geo.computeVertexNormals();
  return geo;
}

/**
 * Creates a recessed horizontal tray deck with twin elliptical cradle pockets for L/R earbuds.
 */
function createCradleDeck(rx, rz, p, phiSplit, uSegs = 64, rSegs = 14) {
  const e = 2.0 / p;
  const cosP = Math.cos(phiSplit);
  const yBase = 1.0 * spow(Math.sin(phiSplit), e);
  const positions = [];
  const indices = [];

  for (let ir = 0; ir <= rSegs; ir++) {
    const frac = ir / rSegs;
    for (let iu = 0; iu <= uSegs; iu++) {
      const theta = (iu / uSegs) * Math.PI * 2;
      const x = rx * frac * spow(cosP * Math.cos(theta), e);
      const z = rz * frac * spow(cosP * Math.sin(theta), e);

      // Twin sculpted pocket depressions at x = ±0.46, z = 0.02
      const dL = Math.hypot((x + 0.46) / 0.34, (z - 0.02) / 0.25);
      const dR = Math.hypot((x - 0.46) / 0.34, (z - 0.02) / 0.25);
      const dipL = dL < 1 ? 0.32 * Math.pow(1 - dL * dL, 1.4) : 0;
      const dipR = dR < 1 ? 0.32 * Math.pow(1 - dR * dR, 1.4) : 0;
      const rimDip = (1 - Math.pow(frac, 4)) * 0.04;
      const y = yBase - rimDip - Math.max(dipL, dipR);
      positions.push(x, y, z);
    }
  }

  for (let ir = 0; ir < rSegs; ir++) {
    for (let iu = 0; iu < uSegs; iu++) {
      const a = ir * (uSegs + 1) + iu;
      const b = a + 1;
      const c = (ir + 1) * (uSegs + 1) + iu;
      const d = c + 1;
      // +theta (a->b) x +radius (a->c) points +Y (up)
      indices.push(a, b, d, a, d, c);
    }
  }

  const geo = new THREE.BufferGeometry();
  geo.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geo.setIndex(indices);
  geo.computeVertexNormals();
  return geo;
}

function createContactShadowTexture() {
  const canvas = document.createElement('canvas');
  canvas.width = 256;
  canvas.height = 256;
  const ctx = canvas.getContext('2d');
  const grad = ctx.createRadialGradient(128, 128, 18, 128, 128, 120);
  grad.addColorStop(0, 'rgba(0, 0, 0, 0.55)');
  grad.addColorStop(0.55, 'rgba(0, 0, 0, 0.22)');
  grad.addColorStop(1, 'rgba(0, 0, 0, 0.0)');
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, 256, 256);
  const tex = new THREE.CanvasTexture(canvas);
  return tex;
}

function createLogoTexture(textColor) {
  const canvas = document.createElement('canvas');
  canvas.width = 512;
  canvas.height = 128;
  const ctx = canvas.getContext('2d');
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  ctx.fillStyle = textColor;
  ctx.font = '600 44px "Segoe UI", system-ui, sans-serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  // Clean letter-spaced ONEMINUS wordmark
  const chars = 'ONEMINUS'.split('');
  const spacing = 42;
  const startX = canvas.width / 2 - ((chars.length - 1) * spacing) / 2;
  chars.forEach((ch, idx) => ctx.fillText(ch, startX + idx * spacing, canvas.height / 2));
  const tex = new THREE.CanvasTexture(canvas);
  tex.anisotropy = 8;
  tex.colorSpace = THREE.SRGBColorSpace;
  return tex;
}

/**
 * Builds a sculpted 3D pebble-style earbud (acoustic dome + tapered stem + nozzle + silicone tip).
 */
function buildEarbudGroup(side, mats) {
  const group = new THREE.Group();

  // Main rounded acoustic dome
  const headGeo = new THREE.SphereGeometry(0.24, 36, 28);
  headGeo.scale(1.06, 0.96, 1.18);
  const head = new THREE.Mesh(headGeo, mats.budBody);
  head.position.set(0, 0.28, 0.02);
  head.castShadow = true;
  group.add(head);

  // Tapered stem going downward from back-bottom of dome
  const stemGeo = new THREE.CylinderGeometry(0.088, 0.066, 0.56, 28);
  const stem = new THREE.Mesh(stemGeo, mats.budBody);
  stem.position.set(side * 0.06, -0.04, 0.05);
  stem.rotation.z = side * -0.06;
  stem.rotation.x = 0.08;
  stem.castShadow = true;
  group.add(stem);

  // Rounded stem bottom cap with subtle chrome contact ring
  const capGeo = new THREE.SphereGeometry(0.066, 20, 14);
  const cap = new THREE.Mesh(capGeo, mats.metalTrim);
  cap.position.set(side * 0.04, -0.32, 0.07);
  group.add(cap);

  // Outer touch sensor glossy accent strip
  const padGeo = new THREE.CapsuleGeometry(0.036, 0.18, 8, 16);
  const pad = new THREE.Mesh(padGeo, mats.touchPad);
  pad.position.set(side * 0.115, 0.07, 0.07);
  pad.rotation.z = side * -0.06;
  group.add(pad);

  // Angled acoustic nozzle facing inward (toward ear canal)
  const nozzleGeo = new THREE.CylinderGeometry(0.082, 0.095, 0.16, 24);
  const nozzle = new THREE.Mesh(nozzleGeo, mats.budBody);
  nozzle.position.set(side * -0.17, 0.25, -0.03);
  nozzle.rotation.z = side * 1.12;
  nozzle.rotation.y = side * -0.22;
  group.add(nozzle);

  // Soft matte silicone ear tip dome
  const tipGeo = new THREE.SphereGeometry(0.135, 28, 20);
  tipGeo.scale(1.0, 0.88, 1.0);
  const tip = new THREE.Mesh(tipGeo, mats.budTip);
  tip.position.set(side * -0.25, 0.23, -0.04);
  tip.rotation.z = side * 1.12;
  group.add(tip);

  return group;
}

export function createBuds3DStage(initialPrefs = {}) {
  const canvas = document.getElementById('buds3dCanvas');
  const viewport = document.getElementById('motionViewport');
  if (!canvas || !viewport) return null;

  const ui = {
    fpsBadge: document.getElementById('stageFpsBadge'),
    stateBadge: document.getElementById('stageStateBadge'),
    caption: document.getElementById('stageCaption'),
    hostLabel: document.getElementById('stageHostLabel'),
    linkTether: document.getElementById('linkTether'),
    tetherPulse: document.getElementById('tetherPulse'),
    fastPairSheet: document.getElementById('fastPairSheet'),
    fpTitle: document.getElementById('fpTitle'),
    fpSubtitle: document.getElementById('fpSubtitle'),
    fpStatusPill: document.getElementById('fpStatusPill'),
    fpActionBtn: document.getElementById('fpActionBtn'),
    fpBatText: document.getElementById('fpBatText')
  };

  // WebGL Renderer with high-DPI AA & ACES Filmic tone mapping (no expensive shadow map pass)
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true, powerPreference: 'high-performance' });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 1.5));
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.22;
  renderer.shadowMap.enabled = false;

  const scene = new THREE.Scene();

  // Studio environment reflections for realistic matte-satin plastic & metallic hinge
  const pmrem = new THREE.PMREMGenerator(renderer);
  const envTex = pmrem.fromScene(new RoomEnvironment(), 0.04).texture;
  scene.environment = envTex;

  const camera = new THREE.PerspectiveCamera(30, 16 / 9, 0.1, 40);
  camera.position.set(0, 0.72, 5.15);

  const controls = new OrbitControls(camera, canvas);
  controls.enableDamping = true;
  controls.dampingFactor = 0.08;
  controls.enablePan = false;
  controls.enableZoom = true;
  controls.minDistance = 3.2;
  controls.maxDistance = 8.0;
  controls.target.set(0, 0.16, 0);

  // Studio 3-point lighting + subtle interior cavity light when lid opens
  const keyLight = new THREE.DirectionalLight(0xffffff, 2.2);
  keyLight.position.set(2.4, 4.2, 4.2);
  scene.add(keyLight);

  const rimLight = new THREE.DirectionalLight(0x9bc4ff, 1.3);
  rimLight.position.set(-3.4, 2.4, -2.8);
  scene.add(rimLight);

  const fillLight = new THREE.DirectionalLight(0xffe6e0, 0.75);
  fillLight.position.set(0, -1.6, 3.2);
  scene.add(fillLight);

  const cavityLight = new THREE.PointLight(0xeef6ff, 0, 3.4, 2);
  cavityLight.position.set(0, 0.88, 0.75);
  scene.add(cavityLight);

  // Interactive cursor-following specular light source for whole light physics
  const pointerLight = new THREE.PointLight(0xffffff, 1.4, 11.5, 1.5);
  pointerLight.position.set(0.6, 1.4, 3.8);
  scene.add(pointerLight);

  // Soft radial contact shadow decal under the case (zero GPU shadow-map overhead)
  const shadowGeo = new THREE.PlaneGeometry(3.4, 2.1);
  const shadowMat = new THREE.MeshBasicMaterial({ map: createContactShadowTexture(), transparent: true, opacity: 0.85, depthWrite: false });
  const shadowFloor = new THREE.Mesh(shadowGeo, shadowMat);
  shadowFloor.rotation.x = -Math.PI / 2;
  shadowFloor.position.y = -1.12;
  scene.add(shadowFloor);

  // Hardware materials
  let colorKey = COLORWAYS[initialPrefs.colorway] ? initialPrefs.colorway : 'starry_black';
  const cw = COLORWAYS[colorKey];

  const mats = {
    shell: new THREE.MeshPhysicalMaterial({
      color: cw.shell,
      roughness: cw.roughness,
      metalness: cw.metalness,
      clearcoat: cw.clearcoat,
      clearcoatRoughness: 0.22,
      envMapIntensity: 1.25
    }),
    lidInner: new THREE.MeshStandardMaterial({
      color: cw.lidInner,
      roughness: 0.52,
      metalness: 0.1,
      envMapIntensity: 0.7
    }),
    cradle: new THREE.MeshStandardMaterial({
      color: cw.cradle,
      roughness: 0.38,
      metalness: 0.15,
      envMapIntensity: 0.9
    }),
    budBody: new THREE.MeshPhysicalMaterial({
      color: cw.budBody,
      roughness: 0.24,
      metalness: 0.16,
      clearcoat: 0.55,
      clearcoatRoughness: 0.16,
      envMapIntensity: 1.35
    }),
    budTip: new THREE.MeshStandardMaterial({
      color: cw.budTip,
      roughness: 0.72,
      metalness: 0.02
    }),
    touchPad: new THREE.MeshPhysicalMaterial({
      color: 0x2c364d,
      roughness: 0.14,
      metalness: 0.45,
      clearcoat: 0.8
    }),
    metalTrim: new THREE.MeshStandardMaterial({
      color: 0xb7c2d6,
      roughness: 0.22,
      metalness: 0.88
    }),
    logo: new THREE.MeshBasicMaterial({
      map: createLogoTexture(cw.logoColor),
      transparent: true,
      depthWrite: false,
      polygonOffset: true,
      polygonOffsetFactor: -2
    }),
    led: new THREE.MeshStandardMaterial({
      color: 0xffffff,
      emissive: 0x10b981,
      emissiveIntensity: 1.4,
      roughness: 0.2
    })
  };

  // Root hardware group (moves for showcase rotation & spring bounce)
  const heroGroup = new THREE.Group();
  scene.add(heroGroup);

  // Superellipsoid geometry constants matching 66.6 x 51.2 x 24.8 mm proportions
  const RX = 1.32, RY = 1.00, RZ = 0.50, P = 2.55, PHI_SPLIT = 0.20;
  const ySplit = RY * spow(Math.sin(PHI_SPLIT), 2.0 / P);

  const caseGroup = new THREE.Group();
  heroGroup.add(caseGroup);

  // Lower case body + inner wall + rim + sculpted cradle deck
  const lowerOuter = new THREE.Mesh(createSuperellipsoidBand(RX, RY, RZ, P, -Math.PI / 2, PHI_SPLIT, 48, 18, false), mats.shell);
  caseGroup.add(lowerOuter);

  const lowerRim = new THREE.Mesh(createRimRing(RX, RZ, RX * 0.91, RZ * 0.88, ySplit, P, PHI_SPLIT, 48, false), mats.lidInner);
  caseGroup.add(lowerRim);

  const cradleDeck = new THREE.Mesh(createCradleDeck(RX * 0.91, RZ * 0.88, P, PHI_SPLIT, 48, 12), mats.cradle);
  caseGroup.add(cradleDeck);

  // Subtle recessed metallic hinge on back
  const hingeMesh = new THREE.Mesh(new THREE.CapsuleGeometry(0.032, 0.62, 6, 12), mats.metalTrim);
  hingeMesh.rotation.z = Math.PI / 2;
  hingeMesh.position.set(0, ySplit, -RZ * 0.93);
  caseGroup.add(hingeMesh);

  // Curved front ONEMINUS wordmark patch
  const logoGeo = new THREE.PlaneGeometry(0.95, 0.24, 16, 4);
  const lPos = logoGeo.attributes.position;
  for (let i = 0; i < lPos.count; i++) {
    const x = lPos.getX(i);
    const y = lPos.getY(i);
    const nx = Math.min(0.95, Math.abs(x / RX));
    const ny = Math.min(0.95, Math.abs(y / RY));
    const zSurf = RZ * Math.pow(Math.max(0.02, 1 - Math.pow(nx, P) - Math.pow(ny, P)), 1.0 / P);
    lPos.setZ(i, zSurf + 0.012);
  }
  logoGeo.computeVertexNormals();
  const logoMesh = new THREE.Mesh(logoGeo, mats.logo);
  logoMesh.position.set(0, -0.05, 0);
  caseGroup.add(logoMesh);

  // Front LED pinhole
  const ledMesh = new THREE.Mesh(new THREE.SphereGeometry(0.032, 16, 12), mats.led);
  ledMesh.scale.set(1, 1, 0.55);
  ledMesh.position.set(0, -0.44, RZ * 0.93);
  caseGroup.add(ledMesh);

  const ledGlow = new THREE.PointLight(0x10b981, 0.4, 1.4);
  ledGlow.position.set(0, -0.44, RZ * 1.15);
  caseGroup.add(ledGlow);

  // Hinged Upper Lid (pivoted at rear seam ySplit, -RZ * 0.86)
  const lidPivot = new THREE.Group();
  lidPivot.position.set(0, ySplit, -RZ * 0.86);
  caseGroup.add(lidPivot);

  const lidOffsetGroup = new THREE.Group();
  lidOffsetGroup.position.set(0, -ySplit, RZ * 0.86);
  lidPivot.add(lidOffsetGroup);

  const lidOuter = new THREE.Mesh(createSuperellipsoidBand(RX, RY, RZ, P, PHI_SPLIT, Math.PI / 2, 48, 16, false), mats.shell);
  lidOffsetGroup.add(lidOuter);

  const lidInner = new THREE.Mesh(createSuperellipsoidBand(RX * 0.91, RY * 0.91, RZ * 0.88, P, PHI_SPLIT, Math.PI / 2, 48, 14, true), mats.lidInner);
  lidOffsetGroup.add(lidInner);

  const lidRim = new THREE.Mesh(createRimRing(RX, RZ, RX * 0.91, RZ * 0.88, ySplit, P, PHI_SPLIT, 48, true), mats.lidInner);
  lidOffsetGroup.add(lidRim);

  // Twin Sculpted 3D Earbuds (positioned in cradle space inside heroGroup)
  const budL = buildEarbudGroup(-1, mats);
  const budR = buildEarbudGroup(1, mats);
  heroGroup.add(budL);
  heroGroup.add(budR);

  // Volumetric 3D Rings (Pairing / Connecting / ANC / BassWave)
  const ringGroup = new THREE.Group();
  ringGroup.position.y = -0.35;
  scene.add(ringGroup);

  const rings = [];
  for (let i = 0; i < 3; i++) {
    const rGeo = new THREE.TorusGeometry(1.45, 0.013, 12, 96);
    const rMat = new THREE.MeshBasicMaterial({ color: 0x38bdf8, transparent: true, opacity: 0 });
    const mesh = new THREE.Mesh(rGeo, rMat);
    mesh.rotation.x = Math.PI / 2;
    ringGroup.add(mesh);
    rings.push({ mesh, mat: rMat });
  }

  // Halo rings around floating earbuds (ANC / BassWave)
  const haloRings = [];
  for (let i = 0; i < 2; i++) {
    const hGeo = new THREE.RingGeometry(0.45, 0.485, 64);
    const hMat = new THREE.MeshBasicMaterial({ color: 0xff3b5c, side: THREE.DoubleSide, transparent: true, opacity: 0 });
    const mesh = new THREE.Mesh(hGeo, hMat);
    scene.add(mesh);
    haloRings.push({ mesh, mat: hMat });
  }

  // Animation state & timeline choreography
  let styleKey = STYLES[initialPrefs.animStyle] ? initialPrefs.animStyle : 'liquid';
  let speed = Number(initialPrefs.animSpeed) || 1.0;
  let mode = 'live';
  let liveSnap = null;
  let seqTime = 0;
  let lastDerivedKind = '';
  let simTime = 0;
  let lastTs = performance.now();
  let fpsFrames = 0;
  let fpsLastTs = lastTs;
  let userDragging = false;
  let prevLidClosed = true;
  let latchBounce = 0;
  const pointerTarget = { x: 0, y: 0 };
  const pointerCur = { x: 0, y: 0 };

  controls.addEventListener('start', () => { userDragging = true; });
  controls.addEventListener('end', () => { userDragging = false; });

  canvas.addEventListener('dblclick', () => {
    camera.position.set(0, 0.95, 5.25);
    controls.target.set(0, 0.18, 0);
    controls.update();
  });

  const springs = {
    lid: makeSpring(0),       // 0 closed .. 1 open (-104 deg)
    extractL: makeSpring(0),  // 0 seated in left cradle .. 1 floating out
    extractR: makeSpring(0),  // 0 seated in right cradle .. 1 floating out
    spreadL: makeSpring(0),   // 0 cradle width .. 1 hero width
    spreadR: makeSpring(0),   // 0 cradle width .. 1 hero width
    caseYaw: makeSpring(0),   // showcase rotation
    casePitch: makeSpring(0),
    caseScale: makeSpring(1),
    caseY: makeSpring(0),
    radar: makeSpring(0),
    halo: makeSpring(0),
    link: makeSpring(0)
  };

  function setPointer(nx, ny) {
    pointerTarget.x = Math.max(-1, Math.min(1, Number(nx) || 0));
    pointerTarget.y = Math.max(-1, Math.min(1, Number(ny) || 0));
  }

  function setColorMode(colorMode) {
    const isLight = colorMode === 'light';
    renderer.toneMappingExposure = isLight ? 1.32 : 1.22;
    keyLight.intensity = isLight ? 2.45 : 2.2;
    rimLight.intensity = isLight ? 1.45 : 1.3;
    shadowMat.opacity = isLight ? 0.42 : 0.85;
  }

  function setColorway(nextColor) {
    if (!COLORWAYS[nextColor]) return;
    colorKey = nextColor;
    const c = COLORWAYS[nextColor];
    mats.shell.color.setHex(c.shell);
    mats.shell.roughness = c.roughness;
    mats.shell.metalness = c.metalness;
    mats.shell.clearcoat = c.clearcoat;
    mats.lidInner.color.setHex(c.lidInner);
    mats.cradle.color.setHex(c.cradle);
    mats.budBody.color.setHex(c.budBody);
    mats.budTip.color.setHex(c.budTip);
    mats.logo.map?.dispose();
    mats.logo.map = createLogoTexture(c.logoColor);
    mats.logo.needsUpdate = true;
  }

  function setStyle(nextStyle) {
    if (!STYLES[nextStyle]) return;
    styleKey = nextStyle;
    latchBounce = 0.05;
  }

  function setSpeed(nextSpeed) {
    speed = Math.max(0.4, Math.min(2.0, Number(nextSpeed) || 1.0));
  }

  function setBackdrop(mood) {
    viewport.setAttribute('data-backdrop', mood || 'studio');
  }

  function setMode(nextMode) {
    mode = nextMode || 'live';
    seqTime = 0;
    document.querySelectorAll('[data-stage-mode]').forEach(btn => {
      btn.classList.toggle('active', btn.dataset.stageMode === mode);
    });

    // Prime starting pose so opening/closing/left_out/right_out/fastpair sequences visibly play from start!
    if (mode === 'fastpair') {
      springs.lid.pos = 0; springs.lid.vel = 0;
      springs.extractL.pos = 0; springs.extractL.vel = 0;
      springs.extractR.pos = 0; springs.extractR.vel = 0;
      springs.spreadL.pos = 0; springs.spreadR.pos = 0;
      springs.caseYaw.pos = -Math.PI * 1.15; springs.caseYaw.vel = 0;
      springs.caseScale.pos = 0.72; springs.caseScale.vel = 0;
      springs.caseY.pos = -0.35; springs.caseY.vel = 0;
    } else if (mode === 'open_case') {
      springs.lid.pos = 0; springs.lid.vel = 0;
      springs.extractL.pos = 0; springs.extractL.vel = 0;
      springs.extractR.pos = 0; springs.extractR.vel = 0;
      springs.spreadL.pos = 0; springs.spreadR.pos = 0;
    } else if (mode === 'left_out') {
      if (springs.lid.pos < 0.2) { springs.lid.pos = 0; springs.lid.vel = 0; }
      if (springs.extractL.pos < 0.15) { springs.extractL.pos = 0; springs.extractL.vel = 0; }
    } else if (mode === 'right_out') {
      if (springs.lid.pos < 0.2) { springs.lid.pos = 0; springs.lid.vel = 0; }
      if (springs.extractR.pos < 0.15) { springs.extractR.pos = 0; springs.extractR.vel = 0; }
    } else if (mode === 'close_case') {
      if (springs.lid.pos < 0.35 && springs.extractL.pos < 0.25 && springs.extractR.pos < 0.25) {
        springs.lid.pos = 1.0;
        springs.extractL.pos = 0.75;
        springs.extractR.pos = 0.75;
        springs.spreadL.pos = 0.75;
        springs.spreadR.pos = 0.75;
      }
    } else if (mode === 'in_ear') {
      if (springs.extractL.pos < 0.2 && springs.extractR.pos < 0.2) {
        springs.lid.pos = 0.0;
        springs.extractL.pos = 0.0;
        springs.extractR.pos = 0.0;
      }
    }
    updateLiveOrPreviewState();
  }

  function replay() {
    setMode(mode);
  }

  function syncFromSnapshot(snap) {
    liveSnap = snap;
    if (!snap) return;
    const derived = deriveLiveState();
    if (mode === 'live' && derived.kind !== lastDerivedKind) {
      lastDerivedKind = derived.kind;
      seqTime = 0;
    }
    const lPct = snap.battery?.left?.level;
    const rPct = snap.battery?.right?.level;
    const cPct = snap.battery?.case?.level ?? snap.lastKnownCasePercent;
    if (ui.fpBatText) {
      ui.fpBatText.textContent = `L ${lPct ?? '--'}% · R ${rPct ?? '--'}%${cPct != null ? ` · Case ${cPct}%` : ''}`;
    }
    const thisHost = (snap.pairedDevices || []).find(d => d.thisHost);
    if (ui.hostLabel) {
      ui.hostLabel.textContent = thisHost?.name ? `${thisHost.name} · RFCOMM` : 'LAPTOP · RFCOMM';
    }
    updateLiveOrPreviewState();
  }

  function isBudOutCode(code) {
    return code === 1 || code === 3 || code === 5 || code === 7;
  }

  function deriveLiveState() {
    if (!liveSnap) return { kind: 'connecting', lidOpen: true, leftOut: false, rightOut: false };
    if (liveSnap.connecting) return { kind: 'connecting', lidOpen: true, leftOut: false, rightOut: false };
    if (!liveSnap.connected) return { kind: 'disconnected', lidOpen: false, leftOut: false, rightOut: false };
    if (liveSnap.findRingActive) return { kind: 'find', lidOpen: false, leftOut: true, rightOut: true };

    const w = liveSnap.wear || {};
    const leftOut = isBudOutCode(w.left);
    const rightOut = isBudOutCode(w.right);
    const lidOpen = liveSnap.battery?.case != null || (((w.case ?? 0) & 2) !== 0);

    if (!leftOut && !rightOut) {
      return { kind: lidOpen ? 'open_case' : 'close_case', lidOpen, leftOut: false, rightOut: false };
    }
    if (leftOut && !rightOut) {
      return { kind: 'left_out', lidOpen, leftOut: true, rightOut: false };
    }
    if (!leftOut && rightOut) {
      return { kind: 'right_out', lidOpen, leftOut: false, rightOut: true };
    }
    return { kind: 'in_ear', lidOpen, leftOut: true, rightOut: true };
  }

  function deriveLiveKind() {
    return deriveLiveState().kind;
  }

  function setLedColor(hex, intensity) {
    mats.led.emissive.setHex(hex);
    mats.led.emissiveIntensity = intensity;
    ledGlow.color.setHex(hex);
    ledGlow.intensity = intensity * 0.42;
  }

  function updateLiveOrPreviewState() {
    const activeKind = mode === 'live' ? deriveLiveKind() : mode;
    const showFpSheet = mode === 'fastpair' || mode === 'pairing' || mode === 'connecting';
    ui.fastPairSheet?.classList.toggle('visible', showFpSheet);

    if (mode === 'live') {
      const labels = {
        connecting: ['Connecting...', 'Establishing RFCOMM 0x079A session'],
        disconnected: ['Standby', 'Waiting for earbuds over Windows Bluetooth'],
        find: ['Find Ringing', 'Locator chime active on both earbuds'],
        open_case: ['Case Open', 'Lid open · Both earbuds seated in charging cradles'],
        left_out: ['Left Bud Out', 'Only Left bud active · Right bud seated in case'],
        right_out: ['Right Bud Out', 'Only Right bud active · Left bud seated in case'],
        close_case: ['Docked in Case', 'Both earbuds seated inside closed charging case'],
        in_ear: [
          `Both Out${liveSnap?.ancMode && liveSnap.ancMode !== 'off' ? ' · ' + liveSnap.ancMode.replace('anc_', 'ANC ').toUpperCase() : ''}`,
          'Both earbuds active · Live 3D telemetry sync'
        ]
      };
      const [badge, cap] = labels[activeKind] || labels.in_ear;
      if (ui.stateBadge) ui.stateBadge.textContent = badge;
      if (ui.caption) ui.caption.textContent = cap;
    } else {
      const labels = {
        fastpair: ['Fast Pair Popup', 'OneMinus + Buds discovery & 3D reveal'],
        open_case: ['Case Open Only', 'Lid swings open while both earbuds stay seated inside'],
        left_out: ['Left Bud Out Only', 'Only Left earbud lifts out · Right bud stays in cradle'],
        right_out: ['Right Bud Out Only', 'Only Right earbud lifts out · Left bud stays in cradle'],
        close_case: ['Case Closing', 'Earbuds dock into twin cradles & lid magnetically snaps'],
        connecting: ['Connecting', 'RFCOMM handshake & host link synchronization'],
        pairing: ['Pairing Mode', 'Discovery broadcast with pulsing white LED & radar'],
        in_ear: ['Both Buds Out', 'Both earbuds extracted with live ANC / BassWave halo']
      };
      const [badge, cap] = labels[activeKind] || ['Preview', ''];
      if (ui.stateBadge) ui.stateBadge.textContent = badge;
      if (ui.caption) ui.caption.textContent = cap;
    }

    if (ui.fpTitle && ui.fpSubtitle && ui.fpStatusPill) {
      ui.fpTitle.textContent = liveSnap?.deviceName || 'OneMinus + Buds';
      if (activeKind === 'pairing') {
        ui.fpSubtitle.textContent = 'Ready to pair — open lid held near your laptop';
        ui.fpStatusPill.textContent = 'Pairing';
      } else if (activeKind === 'connecting') {
        ui.fpSubtitle.textContent = 'Handshaking Bluetooth Classic RFCOMM 0x079A...';
        ui.fpStatusPill.textContent = 'Connecting';
      } else {
        ui.fpSubtitle.textContent = liveSnap?.connected
          ? 'Connected to your laptop · Live ANC, EQ & Gestures ready'
          : 'Tap Connect to pair and synchronize earbuds';
        ui.fpStatusPill.textContent = liveSnap?.connected ? 'Connected' : 'Ready';
      }
    }
  }

  function computeTimelineTargets(kind, t, liveState) {
    const ancActive = liveSnap?.ancMode && liveSnap.ancMode !== 'off';
    const isShowcase = styleKey === 'showcase';
    const px = pointerCur.x * 0.14;
    const py = pointerCur.y * 0.08;

    switch (kind) {
      case 'fastpair': {
        const lidOpen = t > 0.08 ? 1.0 : 0.0;
        const yaw = (isShowcase ? t * 0.65 : Math.sin(Math.max(0, t - 0.7) * 0.9) * 0.24) + px;
        springs.lid.target = lidOpen;
        springs.extractL.target = 0.0;
        springs.extractR.target = 0.0;
        springs.spreadL.target = 0.0;
        springs.spreadR.target = 0.0;
        springs.caseYaw.target = yaw;
        springs.casePitch.target = 0.24 + py;
        springs.caseScale.target = 1.05;
        springs.caseY.target = 0.06;
        springs.radar.target = t < 2.2 ? 0.65 : 0.25;
        springs.halo.target = 0.0;
        springs.link.target = 0.0;
        setLedColor(0xf8fafc, 1.3 + Math.sin(t * 5.2) * 0.5);
        break;
      }

      case 'open_case': {
        // STRICT: Only the case lid opens; both earbuds stay seated inside cradles
        springs.lid.target = 1.0;
        springs.extractL.target = 0.0;
        springs.extractR.target = 0.0;
        springs.spreadL.target = 0.0;
        springs.spreadR.target = 0.0;
        springs.caseYaw.target = (isShowcase ? t * 0.6 : Math.sin(t * 0.7) * 0.16) + px;
        springs.casePitch.target = 0.25 + py;
        springs.caseScale.target = 1.05;
        springs.caseY.target = 0.05;
        springs.radar.target = 0.0;
        springs.halo.target = 0.0;
        springs.link.target = liveSnap?.connected ? 0.55 : 0.0;
        setLedColor(0x10b981, 1.4);
        break;
      }

      case 'left_out': {
        // ONLY Left bud comes out; Right bud stays docked inside its cradle!
        const keepOpen = mode === 'left_out' || !!liveState?.lidOpen;
        const briefOpen = t < 0.72 && springs.extractL.pos < 0.55;
        springs.lid.target = keepOpen ? 0.96 : (briefOpen ? 0.92 : 0.0);
        springs.extractL.target = 1.0;
        springs.spreadL.target = 1.0;
        springs.extractR.target = 0.0;
        springs.spreadR.target = 0.0;
        springs.caseYaw.target = (isShowcase ? t * 0.55 : -0.14 + Math.sin(t * 0.55) * 0.1) + px;
        springs.casePitch.target = (keepOpen ? 0.22 : 0.14) + py;
        springs.caseScale.target = 0.96;
        springs.caseY.target = -0.16;
        springs.radar.target = 0.0;
        springs.halo.target = ancActive || mode === 'left_out' ? 0.85 : 0.35;
        springs.link.target = liveSnap?.connected ? 0.8 : 0.0;
        setLedColor(0x10b981, 1.25);
        break;
      }

      case 'right_out': {
        // ONLY Right bud comes out; Left bud stays docked inside its cradle!
        const keepOpen = mode === 'right_out' || !!liveState?.lidOpen;
        const briefOpen = t < 0.72 && springs.extractR.pos < 0.55;
        springs.lid.target = keepOpen ? 0.96 : (briefOpen ? 0.92 : 0.0);
        springs.extractL.target = 0.0;
        springs.spreadL.target = 0.0;
        springs.extractR.target = 1.0;
        springs.spreadR.target = 1.0;
        springs.caseYaw.target = (isShowcase ? t * 0.55 : 0.14 + Math.sin(t * 0.55) * 0.1) + px;
        springs.casePitch.target = (keepOpen ? 0.22 : 0.14) + py;
        springs.caseScale.target = 0.96;
        springs.caseY.target = -0.16;
        springs.radar.target = 0.0;
        springs.halo.target = ancActive || mode === 'right_out' ? 0.85 : 0.35;
        springs.link.target = liveSnap?.connected ? 0.8 : 0.0;
        setLedColor(0x10b981, 1.25);
        break;
      }

      case 'close_case': {
        // Multi-phase: 0..0.55 any floating bud docks into its cradle; 0.55.. lid closes!
        const stillFloating = springs.extractL.pos > 0.16 || springs.extractR.pos > 0.16;
        springs.extractL.target = 0.0;
        springs.extractR.target = 0.0;
        springs.spreadL.target = 0.0;
        springs.spreadR.target = 0.0;
        springs.lid.target = (t < 0.50 && stillFloating) ? 0.95 : 0.0;
        springs.caseYaw.target = (isShowcase ? t * 0.55 : -0.18) + px;
        springs.casePitch.target = 0.14 + py;
        springs.caseScale.target = 0.98;
        springs.caseY.target = 0.0;
        springs.radar.target = 0.0;
        springs.halo.target = 0.0;
        springs.link.target = 0.0;
        setLedColor(0xf59e0b, Math.max(0.2, 1.3 - t * 0.4));
        break;
      }

      case 'connecting': {
        springs.lid.target = 0.88;
        springs.extractL.target = t > 0.85 ? 0.42 : 0.0;
        springs.extractR.target = t > 0.85 ? 0.42 : 0.0;
        springs.spreadL.target = t > 0.85 ? 0.42 : 0.0;
        springs.spreadR.target = t > 0.85 ? 0.42 : 0.0;
        springs.caseYaw.target = (isShowcase ? t * 0.75 : Math.sin(t * 1.1) * 0.35) + px;
        springs.casePitch.target = 0.22 + py;
        springs.caseScale.target = 1.0;
        springs.caseY.target = 0.04;
        springs.radar.target = 0.85;
        springs.halo.target = 0.2;
        springs.link.target = 1.0;
        setLedColor(0x38bdf8, 1.4 + Math.sin(t * 7.0) * 0.6);
        break;
      }

      case 'pairing': {
        springs.lid.target = 1.0;
        springs.extractL.target = 0.12;
        springs.extractR.target = 0.12;
        springs.spreadL.target = 0.10;
        springs.spreadR.target = 0.10;
        springs.caseYaw.target = (isShowcase ? t * 0.8 : Math.sin(t * 0.95) * 0.45) + px;
        springs.casePitch.target = 0.26 + py;
        springs.caseScale.target = 1.04;
        springs.caseY.target = 0.12;
        springs.radar.target = 1.0;
        springs.halo.target = 0.0;
        springs.link.target = 0.45;
        setLedColor(0xffffff, 1.2 + 0.9 * (0.5 + 0.5 * Math.sin(t * 6.0)));
        break;
      }

      case 'find': {
        springs.lid.target = 0.0;
        springs.extractL.target = 1.0;
        springs.extractR.target = 1.0;
        springs.spreadL.target = 1.0;
        springs.spreadR.target = 1.0;
        springs.caseYaw.target = Math.sin(t * 1.5) * 0.25 + px;
        springs.casePitch.target = 0.12 + py;
        springs.caseScale.target = 0.95;
        springs.caseY.target = -0.12;
        springs.radar.target = 1.0;
        springs.halo.target = 1.0;
        springs.link.target = 1.0;
        setLedColor(0xef4444, 1.5 + Math.sin(t * 10.0) * 0.8);
        break;
      }

      case 'disconnected': {
        springs.lid.target = 0.0;
        springs.extractL.target = 0.0;
        springs.extractR.target = 0.0;
        springs.spreadL.target = 0.0;
        springs.spreadR.target = 0.0;
        springs.caseYaw.target = (isShowcase ? t * 0.4 : -0.15) + px;
        springs.casePitch.target = 0.12 + py;
        springs.caseScale.target = 0.95;
        springs.caseY.target = 0.0;
        springs.radar.target = 0.0;
        springs.halo.target = 0.0;
        springs.link.target = 0.0;
        setLedColor(0x475569, 0.25);
        break;
      }

      default: { // in_ear: both buds out! Lid stays open if case lid sensor is open, else briefly opens & closes
        const stayOpen = mode === 'live' && !!liveState?.lidOpen;
        const extractingPhase = t < 0.75 && (springs.extractL.pos < 0.55 || springs.extractR.pos < 0.55);
        springs.lid.target = stayOpen ? 0.96 : (extractingPhase ? 0.92 : 0.0);
        springs.extractL.target = 1.0;
        springs.extractR.target = 1.0;
        springs.spreadL.target = 1.0;
        springs.spreadR.target = 1.0;
        springs.caseYaw.target = (isShowcase ? t * 0.55 : Math.sin(t * 0.55) * 0.14) + px;
        springs.casePitch.target = (stayOpen ? 0.20 : 0.14) + py;
        springs.caseScale.target = 0.90;
        springs.caseY.target = -0.30;
        springs.radar.target = 0.0;
        springs.halo.target = ancActive || mode === 'in_ear' ? 0.85 : 0.35;
        springs.link.target = liveSnap?.connected ? 0.8 : 0.0;
        setLedColor(0x10b981, 1.15);
        break;
      }
    }
  }

  function resizeIfNeeded() {
    const w = viewport.clientWidth;
    const h = viewport.clientHeight;
    if (w > 0 && h > 0) {
      const targetW = Math.floor(w);
      const targetH = Math.floor(h);
      if (canvas.width !== Math.floor(targetW * renderer.getPixelRatio()) ||
          canvas.height !== Math.floor(targetH * renderer.getPixelRatio())) {
        renderer.setSize(targetW, targetH, false);
        camera.aspect = targetW / targetH;
        camera.updateProjectionMatrix();
      }
    }
  }

  function tick(now) {
    const rawDt = Math.min(0.25, Math.max(0.001, (now - lastTs) / 1000));
    lastTs = now;
    const dt = rawDt * speed;
    simTime += dt;
    seqTime += dt;

    fpsFrames++;
    if (now - fpsLastTs >= 500) {
      const fps = Math.round((fpsFrames * 1000) / (now - fpsLastTs));
      if (ui.fpsBadge) ui.fpsBadge.textContent = `${fps} FPS`;
      fpsFrames = 0;
      fpsLastTs = now;
    }

    resizeIfNeeded();

    // Smooth pointer light damping for whole-scene interactive light physics
    const pSmooth = 1 - Math.exp(-9.0 * rawDt);
    pointerCur.x += (pointerTarget.x - pointerCur.x) * pSmooth;
    pointerCur.y += (pointerTarget.y - pointerCur.y) * pSmooth;
    pointerLight.position.set(pointerCur.x * 2.8, 1.25 - pointerCur.y * 1.9, 3.8);

    const liveState = mode === 'live' ? deriveLiveState() : null;
    const kind = liveState ? liveState.kind : mode;
    computeTimelineTargets(kind, seqTime, liveState);

    const st = STYLES[styleKey];
    const bassBoost = styleKey === 'bass' ? (1.0 + Math.abs(liveSnap?.bassWave?.level ?? 3) * 0.12) : 1.0;

    const lid = stepSpring(springs.lid, st.stiffness, st.damping, dt);
    const extractL = stepSpring(springs.extractL, st.stiffness * 0.88, st.damping, dt);
    const extractR = stepSpring(springs.extractR, st.stiffness * 0.88, st.damping, dt);
    const spreadL = stepSpring(springs.spreadL, st.stiffness * 0.85, st.damping, dt);
    const spreadR = stepSpring(springs.spreadR, st.stiffness * 0.85, st.damping, dt);
    const caseYaw = stepSpring(springs.caseYaw, 95, 15, dt);
    const casePitch = stepSpring(springs.casePitch, 110, 16, dt);
    const caseScale = stepSpring(springs.caseScale, st.stiffness * 0.75, st.damping, dt);
    const caseY = stepSpring(springs.caseY, 120, 16, dt);
    const radar = stepSpring(springs.radar, 130, 18, dt);
    const halo = stepSpring(springs.halo, 130, 18, dt);
    const link = stepSpring(springs.link, 140, 18, dt);

    // Magnetic lid closure bounce
    const isClosedNow = lid < 0.05 && springs.lid.target === 0;
    if (isClosedNow && !prevLidClosed) latchBounce = 0.08;
    prevLidClosed = isClosedNow;
    latchBounce *= Math.exp(-10.0 * dt);

    // Subtle harmonic float independently per earbud
    const bassBounce = styleKey === 'bass' ? Math.sin(simTime * 7.5) * 0.025 * Math.max(0.25, halo) : 0;
    const floatL = Math.sin(simTime * st.floatFreq * Math.PI) * st.floatAmp * extractL * bassBoost;
    const floatR = Math.sin(simTime * st.floatFreq * Math.PI + 0.9) * st.floatAmp * extractR * bassBoost;

    // Hero & Lid transforms
    heroGroup.position.set(0, caseY - latchBounce + bassBounce * 0.4, 0);
    if (!userDragging) {
      heroGroup.rotation.y = caseYaw;
      heroGroup.rotation.x = casePitch;
    }
    heroGroup.scale.setScalar(caseScale);

    // Hinge rotation backward (-103 degrees when fully open)
    lidPivot.rotation.x = -Math.max(-0.04, lid * 1.80);

    // Illuminate inside of open case cavity smoothly
    cavityLight.intensity = Math.max(0, lid) * 2.2;

    // Interpolate L and R earbuds independently from seated cradle pose -> floating studio pose
    const seatedX = 0.46, seatedY = 0.25, seatedZ = 0.02;
    const floatX = 1.05, floatY = 1.18, floatZ = 0.32;

    const curXL = THREE.MathUtils.lerp(seatedX, floatX, spreadL);
    const curYL = THREE.MathUtils.lerp(seatedY, floatY, extractL);
    const curZL = THREE.MathUtils.lerp(seatedZ, floatZ, extractL);

    const curXR = THREE.MathUtils.lerp(seatedX, floatX, spreadR);
    const curYR = THREE.MathUtils.lerp(seatedY, floatY, extractR);
    const curZR = THREE.MathUtils.lerp(seatedZ, floatZ, extractR);

    budL.position.set(-curXL, curYL + floatL, curZL);
    budR.position.set(curXR, curYR + floatR, curZR);

    // Rotate each earbud independently from cradle seat to showcase angle
    budL.rotation.set(
      THREE.MathUtils.lerp(0.14, 0.08, extractL),
      THREE.MathUtils.lerp(-0.24, 0.42 + Math.sin(simTime * 1.1) * st.spinAmp * extractL, extractL),
      THREE.MathUtils.lerp(0.16, -0.08, extractL)
    );
    budR.rotation.set(
      THREE.MathUtils.lerp(0.14, 0.08, extractR),
      THREE.MathUtils.lerp(0.24, -0.42 - Math.sin(simTime * 1.1) * st.spinAmp * extractR, extractR),
      THREE.MathUtils.lerp(-0.16, 0.08, extractR)
    );

    budL.scale.setScalar(THREE.MathUtils.lerp(0.95, 1.38, extractL));
    budR.scale.setScalar(THREE.MathUtils.lerp(0.95, 1.38, extractR));

    // 3D Radar / Pairing Rings
    const ringHex = kind === 'pairing' ? 0xf8fafc : kind === 'find' ? 0xef4444 : 0x38bdf8;
    for (let i = 0; i < rings.length; i++) {
      const phase = (simTime * 0.55 + i / rings.length) % 1;
      const sc = 0.72 + phase * 1.35;
      rings[i].mesh.scale.setScalar(sc);
      rings[i].mat.color.setHex(ringHex);
      rings[i].mat.opacity = radar * Math.sin(phase * Math.PI) * 0.62;
    }

    // Floating Earbud ANC / BassWave Halos (scaled per extracted bud)
    const ancKey = liveSnap?.ancMode || '';
    const haloHex = ancKey === 'transparency' ? 0x22d3ee : 0xff3b5c;
    const budExtracts = [extractL, extractR];
    for (let i = 0; i < haloRings.length; i++) {
      const phase = (simTime * 0.65 + i * 0.5) % 1;
      const sideBud = i === 0 ? budL : budR;
      const worldPos = new THREE.Vector3();
      sideBud.getWorldPosition(worldPos);
      haloRings[i].mesh.position.copy(worldPos);
      haloRings[i].mesh.lookAt(camera.position);
      haloRings[i].mesh.scale.setScalar(0.8 + phase * (0.8 * bassBoost));
      haloRings[i].mat.color.setHex(haloHex);
      haloRings[i].mat.opacity = halo * budExtracts[i] * (1 - phase) * 0.55;
    }

    // Link Tether Overlay
    if (ui.linkTether && ui.tetherPulse) {
      ui.linkTether.style.opacity = link.toFixed(3);
      const pulseX = ((simTime * 1.4) % 1) * 44;
      ui.tetherPulse.style.transform = `translate3d(${pulseX.toFixed(1)}px, 0, 0)`;
      ui.tetherPulse.style.opacity = (link * (1 - pulseX / 48)).toFixed(3);
    }

    controls.update();
    renderer.render(scene, camera);
    requestAnimationFrame(tick);
  }

  setStyle(styleKey);
  setSpeed(speed);
  setColorway(colorKey);
  setColorMode(initialPrefs.colorMode || 'dark');
  setBackdrop(initialPrefs.stageBackdrop || 'studio');
  updateLiveOrPreviewState();
  renderer.compile(scene, camera);
  requestAnimationFrame(tick);

  return { setStyle, setSpeed, setColorway, setBackdrop, setColorMode, setPointer, setMode, replay, syncFromSnapshot };
}
