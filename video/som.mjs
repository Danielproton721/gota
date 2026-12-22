// Sintetiza a trilha e os efeitos do vídeo. Uso: node som.mjs saida.wav
import { readFileSync, writeFileSync } from "node:fs";
const SR = 48000, DUR = 42, N = SR * DUR, TAU = Math.PI * 2;
const seco = [new Float32Array(N), new Float32Array(N)], molhado = [new Float32Array(N), new Float32Array(N)];
let sem = 7; const rnd = () => ((sem = (sem * 1664525 + 1013904223) >>> 0) / 2 ** 31) - 1;
const poe = (t, dur, pan, eco, f) => { const a = Math.round(t * SR), n = Math.min(Math.round(dur * SR), N - a), e = Math.cos((pan + 1) * Math.PI / 4), d = Math.sin((pan + 1) * Math.PI / 4);
  for (let i = Math.max(0, -a); i < n; i++) { const v = f(i / SR, i); seco[0][a + i] += v * e; seco[1][a + i] += v * d; molhado[0][a + i] += v * e * eco; molhado[1][a + i] += v * d * eco; } };
const nota = (m) => 440 * 2 ** ((m - 69) / 12);

// gota d'água: o tom sobe enquanto a bolha fecha
const gota = (t, f0, vol, pan = 0, eco = 0.7) => { let fase = 0; poe(t, 0.35, pan, eco, (s) => { const f = f0 * (1 + 1.9 * (1 - Math.exp(-s * 26))); fase += TAU * f / SR; return Math.sin(fase) * Math.exp(-s * 21) * Math.min(1, s * 700) * vol; }); };
const vidro = (t, m, vol, pan = 0, eco = 0.55) => { const f = nota(m); poe(t, 1.6, pan, eco, (s) => (Math.sin(TAU * f * s + 1.1 * Math.exp(-s * 9) * Math.sin(TAU * f * 3.01 * s)) * Math.exp(-s * 4.2) + 0.25 * Math.sin(TAU * f * 5.4 * s) * Math.exp(-s * 17)) * Math.min(1, s * 900) * vol); };
const clique = (t, vol) => { let y = 0; poe(t, 0.045, 0.1, 0.12, (s) => { const x = rnd(); y += 0.5 * (x - y); return ((x - y) * Math.exp(-s * 420) * 0.7 + Math.sin(TAU * 1500 * s) * Math.exp(-s * 230) * 0.5) * vol; }); };
const vento = (t, dur, vol, de, para) => { let a = 0, b = 0; const f = (s, i) => { const u = s / dur, c = 260 + 2600 * Math.sin(Math.PI * u) ** 2, k = 1 - Math.exp(-TAU * c / SR), x = rnd(); a += k * (x - a); b += k * 0.3 * (a - b); return (a - b) * Math.sin(Math.PI * u) ** 1.7 * vol; };
  const n = Math.round(dur * SR), i0 = Math.round(t * SR); for (let i = 0; i < n; i++) { const v = f(i / SR, i), p = de + (para - de) * i / n, e = Math.cos((p + 1) * Math.PI / 4), d = Math.sin((p + 1) * Math.PI / 4), k = i0 + i; if (k < 0 || k >= N) continue; seco[0][k] += v * e; seco[1][k] += v * d; molhado[0][k] += v * e * 0.3; molhado[1][k] += v * d * 0.3; } };
const bumbo = (t, vol) => { let fase = 0; poe(t, 0.32, 0, 0.03, (s) => { fase += TAU * (46 + 95 * Math.exp(-s * 34)) / SR; return Math.sin(fase) * Math.exp(-s * 11) * Math.min(1, s * 500) * vol; }); };
const chiado = (t, vol, pan) => { let y = 0; poe(t, 0.06, pan, 0.1, (s) => { const x = rnd(); y += 0.75 * (x - y); return (x - y) * Math.exp(-s * 90) * vol; }); };
const cama = (t, dur, ms, vol) => ms.forEach((m, j) => { const f = nota(m); let y1 = 0, y2 = 0; const fa = [rnd(), rnd(), rnd()].map((x) => (x + 1) * Math.PI);
  poe(t, dur, (j % 2 ? 1 : -1) * 0.45, 0.5, (s) => { let x = 0; [-0.0035, 0, 0.0041].forEach((d, k) => { const p = (f * (1 + d) * s + fa[k] / TAU) % 1; x += 2 * p - 1; }); const c = 1 - Math.exp(-TAU * (520 + 420 * Math.sin(TAU * 0.09 * (t + s))) / SR); y1 += c * (x - y1); y2 += c * (y1 - y2); return y2 * Math.min(1, s / 0.9) * Math.min(1, (dur - s) / 0.9) * vol; }); });

// 96 batidas por minuto; o tempo forte cai na entrada da tela (2,9 s)
const B = 60 / 96, T0 = 2.9, ACORDES = [[50, 57, 61, 64, 69], [47, 54, 57, 62, 66], [43, 55, 59, 62, 66], [45, 52, 57, 59, 64]];
cama(0.62, 2.9, [50, 57, 64], 0.02);
for (let c = 0; c < 8; c++) { const t = T0 + c * 8 * B, a = ACORDES[c % 4], fim = c === 7; if (t > 37.5) break; cama(t - 0.3, 8 * B + 1.1, a.slice(1), 0.026);
  for (let q = 0; q < 8; q++) { const s = t + q * B; if (s > 36.4) break; if (c > 0 || q > 3) { bumbo(s, q % 2 ? 0.2 : 0.3); chiado(s + B / 2, 0.055, 0.3); if (q % 2) chiado(s, 0.04, -0.3); }
    let f = 0; poe(s, B * 0.95, 0, 0, (x) => { f += TAU * nota(a[0] - 12) / SR; return (Math.sin(f) + 0.22 * Math.sin(2 * f)) * Math.min(1, x * 60) * Math.min(1, (B * 0.95 - x) * 30) * 0.13; }); }
  const des = [0, 2, 4, 1, 3, 4, 2, 3, 0, 3, 4, 2, 1, 4, 3, 2]; for (let q = 0; q < 16; q++) { const s = t + q * B / 2; if (s > 36.2) break; if (q % 16 === 7 || (c === 0 && q < 4)) continue; vidro(s, a[des[q]] + 24, q % 4 ? 0.028 : 0.045, Math.sin(q * 1.7) * 0.6); } }
// final: acorde aberto e uma última gota
cama(36.9, 5, [50, 57, 62, 66, 69], 0.03); [74, 78, 81, 86].forEach((m, i) => vidro(37.4 + i * 0.09, m, 0.07, i * 0.3 - 0.45, 0.9)); gota(39.6, 620, 0.2, 0, 1);

// abertura
gota(0.62, 330, 0.55, 0, 1); gota(0.78, 760, 0.16, -0.4, 1); gota(0.93, 990, 0.12, 0.5, 1); [74, 81, 86].forEach((m, i) => vidro(0.75 + i * 0.07, m, 0.05, i * 0.4 - 0.4, 0.9)); vento(2.35, 1.4, 0.5, 0, 0);
// viradas de tela
vento(11.6, 1.2, 0.55, -0.7, 0.7); vento(19.3, 1.2, 0.55, 0.8, -0.8); vento(27.3, 1.2, 0.55, 0, 0); vento(36.2, 1.5, 0.35, 0, 0);
// cada clique do vídeo, tirado do próprio roteiro filmado
const tr = JSON.parse(readFileSync(new URL("src/trilhas.json", import.meta.url))), ini = { mesa: 2.9, estilos: 12.0, vidro: 19.45, vista: 27.75 };
for (const [n, p] of Object.entries(tr)) p.forEach((q, i) => { if (i && q[2] && !p[i - 1][2]) clique(ini[n] + i / 60, 0.5); if (i && !q[2] && p[i - 1][2]) clique(ini[n] + i / 60, 0.2); });
[[5.55, 520, -0.3], [5.72, 700, -0.1], [6.45, 600, -0.3], [8.5, 560, 0.2], [9.55, 640, 0.3], [9.68, 850, 0.4], [10.45, 700, -0.1], [10.58, 980, 0.1], [10.95, 760, 0.2], [11.07, 1050, 0]].forEach(([t, f, p]) => gota(t, f, 0.17, p, 0.9));

// reverberação (pentes + passa-tudo)
const revoa = (x, d) => { const y = new Float32Array(N); for (const c of [1557, 1617, 1491, 1422, 1277, 1356]) { const L = c + d, b = new Float32Array(L); let k = 0, g = 0; for (let i = 0; i < N; i++) { const o = b[k]; g = o * 0.72 + g * 0.28; b[k] = x[i] + g * 0.86; if (++k === L) k = 0; y[i] += o / 6; } }
  for (const c of [225, 556, 441]) { const L = c + d, b = new Float32Array(L); let k = 0; for (let i = 0; i < N; i++) { const o = b[k], v = y[i] - 0.5 * o; b[k] = y[i] + 0.5 * o; y[i] = o + v * 0 - 0.5 * y[i]; if (++k === L) k = 0; } } return y; };
const r = [revoa(molhado[0], 0), revoa(molhado[1], 23)];
let pico = 0; const s = [0, 1].map((c) => seco[c].map((v, i) => { const t = i / SR, g = Math.min(1, (DUR - t) / 1.6); const x = Math.tanh((v + r[c][i] * 0.9) * 1.5) * g; pico = Math.max(pico, Math.abs(x)); return x; }));
const b = Buffer.alloc(44 + N * 4); b.write("RIFF", 0); b.writeUInt32LE(36 + N * 4, 4); b.write("WAVEfmt ", 8); b.writeUInt32LE(16, 16); b.writeUInt16LE(1, 20); b.writeUInt16LE(2, 22); b.writeUInt32LE(SR, 24); b.writeUInt32LE(SR * 4, 28); b.writeUInt16LE(4, 32); b.writeUInt16LE(16, 34); b.write("data", 36); b.writeUInt32LE(N * 4, 40);
for (let i = 0; i < N; i++) for (const c of [0, 1]) b.writeInt16LE(Math.round(s[c][i] / pico * 0.89 * 32767), 44 + i * 4 + c * 2);
writeFileSync(process.argv[2], b); console.log("pico", pico.toFixed(3));
