//! O fone, o estojo dele e o headphone em três dimensões, desenhados na hora: nada de imagem pronta. Cada ponto da tela lança um raio reto
//! para dentro da cena, que é descrita por distâncias (quanto falta, daqui, até a peça mais próxima).
//! A cena inteira depende de um número só, de 0 (guardado) a 1 (pronto para usar), e por isso vai e volta pelo mesmo caminho.
use crate::fisica::Mola;
use crate::fone::Fone;
use crate::pincel::{rgb, Pincel};
use crate::ui::suave;

type V = [f32; 3];
fn mais(a: V, b: V, k: f32) -> V { [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k] }
fn vezes(a: V, b: V) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn norma(a: V) -> f32 { vezes(a, a).sqrt() }
fn um(a: V) -> V { let n = norma(a).max(1e-6); [a[0] / n, a[1] / n, a[2] / n] }
fn gira(a: f32, b: f32, (s, c): (f32, f32)) -> (f32, f32) { (a * c - b * s, a * s + b * c) }
/// União com a emenda amaciada.
fn funde(a: f32, b: f32, k: f32) -> f32 { let h = (k - (a - b).abs()).max(0.0) / k; a.min(b) - h * h * k * 0.25 }
fn capsula(p: V, a: V, b: V, r: f32) -> f32 { let (pa, ba) = (mais(p, a, -1.0), mais(b, a, -1.0)); let h = (vezes(pa, ba) / vezes(ba, ba)).clamp(0.0, 1.0); norma(mais(pa, ba, -h)) - r }
/// Corte com a quina amaciada.
fn corta(a: f32, b: f32, k: f32) -> f32 { -funde(-a, -b, k) }
fn elipse(p: V, r: V) -> f32 { let q = [p[0] / r[0], p[1] / r[1], p[2] / r[2]]; let k = norma(q); let g = norma([q[0] / r[0], q[1] / r[1], q[2] / r[2]]); k * (k - 1.0) / g.max(1e-4) }

/// De que é feito cada pedaço.
#[derive(Clone, Copy, PartialEq)]
enum Feito { Branco, Vidro, Grade, Metal, Dentro, Almofada, Luz }

/// Os eixos da cabeça do fone: para onde sai o som (para dentro, para a frente e um pouco para baixo), o comprido da saída e o estreito.
const SOM: V = [0.7234, -0.2894, 0.6269];
const ALTO: V = [0.2187, 0.9572, 0.1895];
const LADO: V = [-0.6549, 0.0, 0.7557];
/// Centro da cabeça e eixo da haste, que fica atrás dela.
const CABECA: V = [0.02, 0.80, 0.0];
const HASTE: (f32, f32) = (-0.52, -0.45);
/// Um ponto visto da cabeça: quanto anda para a saída de som, para o alto e para o lado.
fn na_cabeca(p: V) -> V { let q = mais(p, CABECA, -1.0); [vezes(q, SOM), vezes(q, ALTO), vezes(q, LADO)] }
/// O fone esquerdo, em centímetros; o direito é o mesmo no espelho. A cabeça é um ovo que afina até a saída, sem borracha.
fn fone(p: V) -> f32 {
    let [a, u, w] = na_cabeca(p); let s = suave(-0.45, 1.0, a); let ovo = elipse([a, u, w], [1.06, 0.87 * (1.0 - 0.22 * s), 0.84 * (1.0 - 0.55 * s)]);
    let cabeca = corta(ovo, a - 0.80, 0.10).max(-(((u / 0.40).hypot(w / 0.20) - 1.0) * 0.20).max(0.73 - a));
    let (x, z) = (p[0] - HASTE.0, p[2] - HASTE.1); let y = (p[1] - 0.92).max(0.0); let haste = corta((x * x + z * z + y * y).sqrt() - (0.322 + 0.018 * p[1]), -1.78 - p[1], 0.10); funde(cabeca, haste, 0.22) * 0.94
}
fn feito_fone(p: V) -> Feito {
    let [a, u, w] = na_cabeca(p); if a > 0.62 && (u / 0.40).hypot(w / 0.20) < 1.04 { return Feito::Grade; } if p[1] < -1.68 { return Feito::Metal; }
    // a pastilha escura fica do lado de fora da haste, de costas para a saída de som
    let (x, z) = (p[0] - HASTE.0, p[2] - HASTE.1); if z * 0.655 + x * 0.756 < -0.12 && (x * 0.655 - z * 0.756).hypot(((p[1] - 0.58).abs() - 0.29).max(0.0)) < 0.180 { return Feito::Vidro; }
    if p[2] > 0.3 && (p[0] + 0.10).hypot(p[1] - 1.22) < 0.050 { return Feito::Grade; } Feito::Branco
}
/// O estojo: placa de lados retos, com os cantos de baixo maiores, cortada em base e tampa.
const CORTE: f32 = 1.20;
fn casca(p: V) -> f32 { let r = if p[1] > 0.0 { 1.45 } else { 1.90 }; let (a, b) = (p[0].abs() - 3.0 + r, p[1].abs() - 2.25 + r); let (i, j) = (a.max(0.0).powi(2), b.max(0.0).powi(2)); let q = ((i + j).sqrt() + (i * i + j * j).sqrt().sqrt()) * 0.5; let d = q + a.max(b).min(0.0) - r; let m = 0.82; let (u, v) = (d + m, p[2].abs() - 1.08 + m); u.max(0.0).hypot(v.max(0.0)) + u.max(v).min(0.0) - m }
fn dobradica(p: V) -> f32 { let q = [p[0].abs() - 1.25, (p[1] - CORTE - 0.06).abs() - 0.15, (p[2] + 0.80).abs() - 0.07]; norma(q.map(|v| v.max(0.0))) + q[0].max(q[1]).max(q[2]).min(0.0) - 0.03 }
fn base(p: V) -> f32 { let d = casca(p).max(p[1] - CORTE + 0.015); let poco = capsula([p[0].abs(), p[1], p[2]], [1.32, 2.2, 0.0], [1.34, -0.9, 0.0], 0.95); d.max(-poco).min(dobradica(p)) }
fn tampa(p: V, g: (f32, f32)) -> f32 { let (y, z) = gira(p[1] - CORTE, p[2] + 0.92, g); let q = [p[0], y + CORTE, z - 0.92]; let d = casca(q); d.max(CORTE + 0.015 - q[1]).max(-(d + 0.20)) }

/// O headphone: duas conchas ovais com almofada, hastes de metal e o arco. `g` é o giro das conchas, que deitam para guardar.
fn concha(p: V, g: (f32, f32)) -> V { let (x, z) = gira(p[0].abs() - 2.12, p[2], g); [x, p[1] + 1.25, z] }
fn oval(c: V) -> f32 { (c[1] / 1.30).hypot(c[2] / 1.04) }
/// Placa oval de cantos macios: `r` é a distância até a beira, `x` até a face e `m` o arredondado.
fn placa(r: f32, x: f32, m: f32) -> f32 { let (u, v) = (r + m, x + m); u.max(0.0).hypot(v.max(0.0)) + u.max(v).min(0.0) - m }
fn almofada(c: V) -> f32 { let o = oval(c); placa(((o - 0.95) * 1.04).max((0.50 - o) * 1.04), (c[0] + 0.33).abs() - 0.29, 0.25) }
fn haste(p: V) -> f32 { capsula([p[0].abs(), p[1], p[2]], [2.12, -0.45, 0.0], [2.12, 0.80, 0.0], 0.09) }
fn faixa(p: V) -> f32 { let y = p[1] - 0.62; let q = if y > 0.0 { p[0].hypot(y) } else { p[0].abs() } - 2.12; let z = 0.17 + 0.27 * suave(0.0, 1.7, y); placa(p[2].abs() - z, q.abs() - 0.115, 0.11).max(-y - 0.25) }
fn headphone(p: V, g: (f32, f32)) -> f32 { let c = concha(p, g); placa((oval(c) - 1.0) * 1.04, (c[0] - 0.27).abs() - 0.36, 0.33).min(almofada(c)).min(haste(p)).min(faixa(p)) }
fn feito_headphone(p: V, g: (f32, f32)) -> Feito {
    let c = concha(p, g); if almofada(c) < 0.02 { return Feito::Almofada; } if faixa(p) < 0.02 { return if p[1] < 0.80 { Feito::Metal } else { Feito::Branco }; } if haste(p) < 0.02 { return Feito::Metal; }
    if c[0] > 0.45 && c[1].hypot(c[2]) > 0.70 && (c[1] + 0.80).hypot(c[2]) < 0.10 && p[0] > 0.0 { return Feito::Luz; } if c[0] < -0.02 && oval(c) < 0.6 { return Feito::Grade; } Feito::Branco
}

/// Onde está cada coisa num instante.
struct Pose { /** O headphone: lugar, tamanho, para onde olha e o giro das conchas. */ arco: Option<(V, f32, (f32, f32), (f32, f32))>, estojo: Option<(V, f32, f32)>, abre: (f32, f32), fones: Option<[(V, f32, (f32, f32), (f32, f32)); 2]>, luz: V }
/// `t`: de 0, estojo fechado, a 1, fones para fora. O headphone acorda: as conchas viram para a orelha enquanto ele dá uma volta e chega perto.
fn pose(t: f32, luz: V, arco: bool) -> Pose {
    let t = t.clamp(0.0, 1.0); if arco { let (vira, volta) = (suave(0.06, 0.62, t), suave(0.10, 1.0, t)); let g = (vira - 1.0) * std::f32::consts::FRAC_PI_2; return Pose { arco: Some(([0.0, -0.12 - 0.10 * (1.0 - volta), 0.0], 0.90 + 0.12 * volta, (volta * (std::f32::consts::TAU - 0.66)).sin_cos(), g.sin_cos())), estojo: None, abre: (0.0, 1.0), fones: None, luz }; } let (sobe, voa) = (suave(0.20, 0.56, t), suave(0.42, 1.0, t)); let some = suave(0.52, 0.80, t); let g = suave(0.03, 0.34, t) * 1.75;
    let y = -1.10 * suave(0.03, 0.40, t) - 1.5 * voa; let estojo = (some < 0.999).then_some(([0.0, y, -3.4 * voa], 1.0, 1.0 - some));
    let fones = (t > 0.12).then(|| [-1.0f32, 1.0].map(|l| {
        let (x0, y0) = (1.32, 0.10 + y + 2.55 * sobe); let (x, y) = (x0 + (1.40 - x0) * voa + 0.30 * (std::f32::consts::PI * voa).sin(), y0 + (0.18 - y0) * voa); let k = 1.0 + 0.60 * voa;
        let gy = -0.35 + voa * (std::f32::consts::TAU + 0.10); ([l * x, y, 0.4 * sobe + 1.6 * voa], k, (gy * -l).sin_cos(), (0.13 * voa * l).sin_cos())
    }));
    Pose { arco: None, estojo, abre: g.sin_cos(), fones, luz }
}
impl Pose {
    fn no_arco(&self, p: V) -> (V, f32, (f32, f32)) { let (o, k, y, g) = self.arco.unwrap(); let q = mais(p, o, -1.0); let (x, z) = gira(q[0], q[2], y); ([x / k, q[1] / k, z / k], k, g) }
    /// Distância até a peça mais próxima, e qual é ela: 0 base, 1 tampa, 2 e 3 os fones, 4 o headphone.
    fn mapa(&self, p: V, so: u8) -> (f32, u8) {
        if so & 8 != 0 { let (q, k, g) = self.no_arco(p); return (headphone(q, g) * k * 0.92, 4); }
        let mut m = (9.0, 9);
        if so & 1 != 0 { if let Some((o, k, _)) = self.estojo { let q = mais(p, o, -1.0); let q = [q[0] / k, q[1] / k, q[2] / k]; for (d, i) in [(base(q) * k, 0), (tampa(q, self.abre) * k, 1)] { if d < m.0 { m = (d, i); } } } }
        if let Some(f) = &self.fones { for i in 0..2 { if so & (2 << i) != 0 { let d = fone(self.no_fone(p, i, f)) * f[i].1 * 0.9; if d < m.0 { m = (d, 2 + i as u8); } } } }
        m
    }
    fn no_fone(&self, p: V, i: usize, f: &[(V, f32, (f32, f32), (f32, f32)); 2]) -> V {
        let (o, k, gy, gz) = f[i]; let q = mais(p, o, -1.0); let (x, y) = gira(q[0], q[1], gz); let (x, z) = gira(x, q[2], gy); let l = if i == 0 { 1.0 } else { -1.0 }; [x * l / k, y / k, z / k]
    }
    /// Quais peças podem aparecer neste ponto da tela.
    fn perto(&self, x: f32, y: f32) -> u8 {
        if let Some((o, k, ..)) = self.arco { return if (x - o[0]).abs() < 3.4 * k && (y - o[1]).abs() < 3.2 * k { 8 } else { 0 }; }
        let mut s = 0; if let Some((o, k, _)) = self.estojo { if (x - o[0]).abs() < 3.1 * k && (y - o[1]).abs() < 3.4 * k { s |= 1; } }
        if let Some(f) = &self.fones { for i in 0..2 { let (o, k, ..) = f[i]; if (x - o[0]).hypot(y - o[1]) < 2.1 * k { s |= 2 << i; } } } s
    }
    fn cor(&self, p: V, n: V, qual: u8, fecha: f32) -> [f32; 4] {
        let (feito, alfa) = match qual {
            0 | 1 => { let (o, k, a) = self.estojo.unwrap(); let q = mais(p, o, -1.0); let q = [q[0] / k, q[1] / k, q[2] / k]; let dentro = if qual == 0 { casca(q) < -0.06 && q[1] < CORTE - 0.05 } else { let (y, z) = gira(q[1] - CORTE, q[2] + 0.92, self.abre); casca([q[0], y + CORTE, z - 0.92]) < -0.1 };
                (if qual == 0 && q[2] > 0.5 && q[0].hypot(((q[1] - 0.28).abs() - 0.13).max(0.0)) < 0.052 { Feito::Luz } else if qual == 0 && dobradica(q) < 0.02 { Feito::Metal } else if dentro { Feito::Dentro } else { Feito::Branco }, a) }
            4 => { let (q, _, g) = self.no_arco(p); (feito_headphone(q, g), 1.0) }
            _ => (self.fones.as_ref().map_or(Feito::Branco, |f| feito_fone(self.no_fone(p, qual as usize - 2, f))), 1.0),
        };
        const L: V = [-0.46, 0.70, 0.55]; const L2: V = [0.80, 0.10, 0.59]; let d = vezes(n, L).max(0.0); let d2 = vezes(n, L2).max(0.0); let h = um([L[0], L[1], L[2] + 1.0]); let brilho = vezes(n, h).max(0.0); let borda = (1.0 - n[2].max(0.0)).powi(3);
        let luz = 0.60 + 0.38 * d + 0.12 * d2 + 0.10 * n[1]; let (tom, esp, pow): (V, f32, i32) = match feito { Feito::Branco => ([1.0, 1.0, 1.0], 0.32, 60), Feito::Vidro => ([0.07, 0.07, 0.075], 0.55, 50), Feito::Grade => ([0.20, 0.20, 0.21], 0.18, 20), Feito::Metal => ([0.66, 0.66, 0.67], 0.55, 30), Feito::Dentro => ([0.80, 0.80, 0.81], 0.05, 10), Feito::Almofada => ([0.46, 0.46, 0.47], 0.05, 8), Feito::Luz => return [self.luz[0], self.luz[1], self.luz[2], alfa] };
        let s = brilho.powi(pow) * esp; let k = luz * (0.50 + 0.50 * fecha) * (1.0 - 0.34 * borda); [(tom[0] * k * 1.06 + s).min(1.0), (tom[1] * k * 1.06 + s).min(1.0), (tom[2] * k * 1.07 + s).min(1.0), alfa]
    }
    /// Um raio reto, da frente para o fundo. `px` é o tamanho de um ponto da tela em centímetros: a borda sai dele, já macia.
    fn raio(&self, x: f32, y: f32, px: f32) -> [f32; 4] {
        let so = self.perto(x, y); if so == 0 { return [0.0; 4]; }
        // a câmera olha um pouco de cima
        const CAM: (f32, f32) = (0.1987, 0.9801); let em = |z: f32| { let (b, c) = gira(y, z, (-CAM.0, CAM.1)); [x, b, c] }; let em = |z: f32| em(z);
        let mut z = 6.0; let mut menor = (9.0f32, 6.0f32); let mut fim = None;
        for _ in 0..64 { let (d, q) = self.mapa(em(z), so); if d < 0.004 { fim = Some((z, q)); break; } if d < menor.0 { menor = (d, z); } z -= d; if z < -7.0 { break; } }
        let (z, q, cob) = match fim { Some((z, q)) => (z, q, 1.0), None => { let c = 0.5 - menor.0 / px; if c <= 0.0 { return [0.0; 4]; } (menor.1, self.mapa(em(menor.1), so).1, c * 2.0) } };
        let p = em(z); let e = 0.012; let g = |a: V| self.mapa(mais(p, a, e), so).0; let (a, b, c, d) = ([1.0, -1.0, -1.0], [-1.0, -1.0, 1.0], [-1.0, 1.0, -1.0], [1.0, 1.0, 1.0]); let (ga, gb, gc, gd) = (g(a), g(b), g(c), g(d));
        let n = um([ga - gb - gc + gd, -ga - gb + gc + gd, -ga + gb - gc + gd]); let fecha = (0.5 * (self.mapa(mais(p, n, 0.14), so).0 / 0.14) + 0.5 * (self.mapa(mais(p, n, 0.42), so).0 / 0.42)).clamp(0.0, 1.0);
        // a normal volta para a frente da câmera
        let (ny, nz) = gira(n[1], n[2], CAM); let mut c = self.cor(p, [n[0], ny, nz], q, fecha); c[3] *= cob.min(1.0); c
    }
}

/// A cena desenhada em `l` por `a` pontos, com `s` pontos por centímetro, já multiplicada pela transparência (BGRA).
pub fn desenha(t: f32, luz: V, arco: bool, l: usize, a: usize, s: f32, fino: bool) -> Vec<u8> {
    let c = pose(t, luz, arco); let mut px = vec![0u8; l * a * 4]; let n = std::thread::available_parallelism().map_or(1, |n| n.get()).min(6); let lote = a.div_ceil(n * 3); let fila = std::sync::Mutex::new(px.chunks_mut(lote * l * 4).enumerate().collect::<Vec<_>>());
    let faz = || loop { let Some((k, b)) = fila.lock().unwrap().pop() else { return }; for (j, linha) in b.chunks_mut(l * 4).enumerate() { for (i, o) in linha.chunks_mut(4).enumerate() {
        let em = |u: f32, v: f32| c.raio((i as f32 + u - l as f32 / 2.0) / s, -((k * lote + j) as f32 + v - a as f32 / 2.0) / s, 1.0 / s);
        let mut m = [0.0f32; 4]; let v: &[(f32, f32)] = if fino { &[(0.125, 0.375), (0.625, 0.125), (0.375, 0.875), (0.875, 0.625)] } else { &[(0.5, 0.5)] }; for (u, w) in v { let q = em(*u, *w); for z in 0..3 { m[z] += q[z] * q[3]; } m[3] += q[3]; }
        for (z, w) in [2, 1, 0, 3].into_iter().enumerate() { o[z] = (m[w] / v.len() as f32 * 255.0 + 0.5) as u8; }
    } } };
    std::thread::scope(|e| for _ in 0..n { e.spawn(faz); }); px
}
/// Põe a cena no desenho de um widget, com o centro em (x, y) e o tamanho em unidades lógicas. Parada, ela é guardada e reaproveitada.
pub fn poe(p: &mut Pincel, [x, y, l, a]: [f32; 4], s: f32, n: &Cena) {
    let (t, luz, parado) = (n.t, n.luz(), n.parada()); type Guardada = ((u32, u32, usize, usize, [u32; 3], bool, bool), std::rc::Rc<Vec<u8>>); thread_local!(static FEITAS: std::cell::RefCell<Vec<Guardada>> = const { std::cell::RefCell::new(vec![]) });
    let (w, h) = ((l * p.e).round() as usize, (a * p.e).round() as usize); let fim = t <= 0.0 || t >= 1.0; let s = s * p.e; let k = (t.to_bits(), s.to_bits(), w, h, luz.map(f32::to_bits), parado, n.arco);
    let d = FEITAS.with(|f| { let mut f = f.borrow_mut(); if let Some(v) = f.iter().find(|v| v.0 == k) { return v.1.clone(); }
        // andando, um desenho muito grande sai em menos pontos e é esticado: ninguém vê, e o PC não sofre
        let d = if parado || s <= 23.0 { desenha(t, luz, n.arco, w, h, s, parado) } else { let q = 22.0 / s; let (m, o) = ((w as f32 * q).round() as usize, (h as f32 * q).round() as usize); estica(&desenha(t, luz, n.arco, m, o, s * m as f32 / w as f32, false), m, o, w, h) };
        let d = std::rc::Rc::new(d); if fim { if f.len() >= 8 { f.remove(0); } f.push((k, d.clone())); } d });
    let (x0, y0) = ((x * p.e - w as f32 / 2.0).round() as i32 + p.ox, (y * p.e - h as f32 / 2.0).round() as i32 + p.oy); crate::carro::sobrepoe(p, &d, w, x0, y0, n.forca());
}
fn estica(d: &[u8], m: usize, n: usize, w: usize, h: usize) -> Vec<u8> {
    let mut o = vec![0u8; w * h * 4]; let eixo = |i: usize, de: usize, ate: usize| { let v = ((i as f32 + 0.5) * de as f32 / ate as f32 - 0.5).clamp(0.0, de as f32 - 1.001); (v as usize, (v.fract() * 256.0) as u32) }; let xs: Vec<_> = (0..w).map(|i| eixo(i, m, w)).collect();
    for (j, l) in o.chunks_mut(w * 4).enumerate() { let (v, fv) = eixo(j, n, h); for (c, (u, fu)) in l.chunks_mut(4).zip(&xs) { let k = (v * m + u) * 4; for z in 0..4 { let q = |i: usize| d[i + z] as u32; c[z] = (((q(k) * (256 - fu) + q(k + 4) * fu) * (256 - fv) + (q(k + m * 4) * (256 - fu) + q(k + m * 4 + 4) * fu) * fv) >> 16) as u8; } } } o
}

/// O que anima num widget (ou cartão) do fone: a cena e as cargas, que só enchem depois que os fones saem do estojo.
#[derive(Clone)]
pub struct Cena { pub t: f32, alvo: f32, /** Headphone na tela, e o que deve estar: a troca espera a peça ser guardada. */ pub arco: bool, quer: bool, /** O fone inteiro, os dois lados e o estojo, de 0 a 1. */ pub nivel: [Mola; 4], cheio: [f32; 4], /** Como o fone estava enquanto ligado: é o que se vê sumindo quando ele cai. */ visto: Fone, /** Voltando ao estojo só para sair de novo. */ bis: bool }
impl Cena {
    pub fn nova() -> Self { Self { t: 0.0, alvo: 0.0, arco: false, quer: false, nivel: [0.55, 0.55, 0.60, 0.65].map(|r| Mola::nova(0.0, r, 1.0)), cheio: [0.0; 4], visto: Fone::default(), bis: false } }
    /// Segue o estado do fone. A cena e as cargas correm até lá em `passo`.
    pub fn mira(&mut self, f: &Fone) { self.alvo = f.conectado as u8 as f32; self.quer = f.arco; if self.t == 0.0 { self.arco = f.arco; } else if self.arco != self.quer { self.bis = f.conectado; } if !f.conectado { self.bis = false; self.enche(); return; } self.visto = f.clone(); let v = |x: Option<u8>| x.unwrap_or(0) as f32 / 100.0; self.cheio = [v(f.geral), v(f.partes[0]), v(f.partes[1]), v(f.partes[2])]; self.enche(); }
    /// Enche quando os fones já saíram e esvazia, sem ninguém ver, quando o texto já sumiu.
    fn enche(&mut self) { if self.alvo > 0.5 && !self.bis && self.t > 0.70 { for (m, v) in self.nivel.iter_mut().zip(self.cheio) { m.alvo = v; } } else if self.t < 0.58 { for m in &mut self.nivel { m.fixa(0.0); } } }
    /// Direto ao fim, sem animação.
    pub fn pula(&mut self) { self.bis = false; self.arco = self.quer; self.t = self.alvo; self.enche(); for m in &mut self.nivel { let a = m.alvo; m.fixa(a); } }
    /// De novo: os fones voltam ao estojo e saem outra vez.
    pub fn repete(&mut self) { self.bis = self.alvo > 0.5; }
    pub fn parada(&self) -> bool { self.t == self.alvo && !self.bis && self.nivel.iter().all(Mola::parada) }
    pub fn passo(&mut self, dt: f32) {
        let d = dt / 1.55; if self.bis { self.t = (self.t - d * 1.9).max(0.0); self.bis = self.t > 0.0; } else { self.t = if self.alvo > self.t { (self.t + d).min(self.alvo) } else { (self.t - d * 1.15).max(self.alvo) }; } if self.t == 0.0 { self.arco = self.quer; }
        self.enche(); for m in &mut self.nivel { m.passo(dt); }
    }
    /// Um número que só muda quando o desenho muda, para os temas que andam aos pulos (`n` quadros por animação).
    pub fn degrau(&self, n: f32) -> [i32; 5] { let v = |i: usize| (self.nivel[i].x * 100.0).round() as i32; [(self.t * n).round() as i32 * 2 + self.parada() as i32, v(0), v(1), v(2), v(3)] }
    /// De quem é a carga que está na tela.
    pub fn carga<'a>(&'a self, f: &'a Fone) -> &'a Fone { if f.conectado { f } else { &self.visto } }
    /// Quanto do texto de "conectado" já entrou, e quanto das cargas.
    pub fn entra(&self) -> (f32, f32) { (suave(0.34, 0.60, self.t), suave(0.58, 0.80, self.t)) }
    /// A luzinha do estojo: acende ao abrir, verde ou âmbar.
    pub fn luz(&self) -> V { let k = suave(0.0, 0.08, self.t); let c = if self.visto.baixa() { [1.0, 0.70, 0.25] } else { [0.19, 0.82, 0.35] }; std::array::from_fn(|i| 0.52 + (c[i] - 0.52) * k) }
    /// Dorme meio apagado quando não há fone nenhum ligado.
    pub fn forca(&self) -> f32 { 0.72 + 0.28 * suave(0.0, 0.10, self.t) }
}
/// `--fotos-fone pasta`: os quadros da animação de cada tipo de fone, para conferir.
pub fn fotos(pasta: &str) { for (arco, nome) in [(false, "estojo"), (true, "headphone")] {
    let (l, a, s) = (320, 280, 46.0); let mut p = Pincel::novo((l * 6) as f32, (a * 2) as f32, 1.0); p.barra(0.0, 0.0, (l * 6) as f32, (a * 2) as f32, 0.0, rgb(0x4a4d50, 1.0));
    for i in 0..12 { let t = [0.0, 0.12, 0.24, 0.34, 0.42, 0.50, 0.58, 0.66, 0.74, 0.84, 0.92, 1.0][i]; let d = desenha(t, [0.25, 0.85, 0.40], arco, l, a, s, t == 0.0 || t == 1.0); crate::carro::sobrepoe(&mut p, &d, l, (i % 6 * l) as i32, (i / 6 * a) as i32, 1.0); }
    let q = std::time::Instant::now(); for i in 0..20 { desenha(i as f32 / 20.0, [0.0; 3], arco, 150, 130, 21.0, false); } println!("{nome}, tamanho real: {:.1} ms por quadro", q.elapsed().as_secs_f32() * 50.0); let _ = std::fs::write(format!("{pasta}/{nome}.bmp"), crate::ui::bmp(&p));
} }
