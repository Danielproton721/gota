//! Desenho do conteúdo dos widgets (texto, anéis, ícones) na CPU, só quando algo muda.
//! O texto usa GDI com superamostragem de 3x: dispensa Direct2D/DirectWrite e poupa dezenas de MB.
use windows::core::HSTRING;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;

pub type Cor = [f32; 4];
pub const fn rgb(h: u32, a: f32) -> Cor { [((h >> 16) & 255) as f32 / 255.0, ((h >> 8) & 255) as f32 / 255.0, (h & 255) as f32 / 255.0, a] }

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Peso { Normal, Semi, Forte }
#[derive(Clone, Copy, PartialEq)]
pub enum Lado { Esq, Meio, Dir }

/// `ox`/`oy` deslocam tudo (em pixels). `memoria` reaproveita textos já desenhados: bom para janelas que se redesenham a cada quadro.
#[derive(Clone)]
pub struct Pincel { pub w: usize, pub h: usize, pub px: Vec<u8>, pub e: f32, pub ox: i32, pub oy: i32, pub memoria: bool,
    /// Sem suavização, com a letra do Windows 98.
    pub dura: bool,
    /// Com a letra de placa de trânsito do painel de carro (Bahnschrift, que já vem no Windows).
    pub placa: bool }

const SS: i32 = 3;

/// A Segoe UI Variable só existe no Windows 11; no 10 cai para a Segoe UI.
fn tem_variavel() -> bool {
    static T: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *T.get_or_init(|| unsafe {
        let dc = CreateCompatibleDC(None); let f = CreateFontW(-20, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_TT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, windows::core::w!("Segoe UI Variable Text"));
        let a = SelectObject(dc, f.into()); let mut n = [0u16; 64]; let k = GetTextFaceW(dc, Some(&mut n)); SelectObject(dc, a); let _ = DeleteObject(f.into()); let _ = DeleteDC(dc);
        String::from_utf16_lossy(&n[..k.max(0) as usize]).contains("Variable")
    })
}

pub struct Mascara { pub w: i32, pub h: i32, pub x: i32, pub y: i32, pub a: Vec<u8> }

/// Desenha `s` e devolve a cobertura (0..255). (x, y) é o deslocamento até o ponto de origem na linha de base.
pub fn mascara(s: &str, tam: f32, peso: Peso, max: f32, dura: bool, placa: bool) -> (Mascara, f32) { unsafe {
    let ss = if dura { 1 } else { SS };
    let dc = CreateCompatibleDC(None);
    let (fam, w) = if dura { ("Microsoft Sans Serif", if peso == Peso::Forte { 700 } else { 400 }) } else if placa { ("Bahnschrift", match peso { Peso::Normal => 400, Peso::Semi => 600, Peso::Forte => 700 }) } else if !tem_variavel() { match peso { Peso::Normal => ("Segoe UI", 400), Peso::Semi => ("Segoe UI Semibold", 600), Peso::Forte => ("Segoe UI", 700) } } else { match (peso, tam > 18.0) {
        (Peso::Normal, false) => ("Segoe UI Variable Text", 400), (Peso::Normal, true) => ("Segoe UI Variable Display", 400),
        (Peso::Semi, false) => ("Segoe UI Variable Text Semibold", 600), (Peso::Semi, true) => ("Segoe UI Variable Display Semib", 600),
        (Peso::Forte, _) => ("Segoe UI Variable Display", 700),
    } };
    let f = CreateFontW(-(tam * ss as f32).round() as i32, 0, 0, 0, w, 0, 0, 0, DEFAULT_CHARSET, OUT_TT_PRECIS, CLIP_DEFAULT_PRECIS, if dura { NONANTIALIASED_QUALITY } else { ANTIALIASED_QUALITY }, 0, &HSTRING::from(fam));
    let fa = SelectObject(dc, f.into());
    // espaçamento depende do tamanho: aperta no grande, abre um pouco no pequeno
    let track = if dura || placa { 0.0 } else if tam > 60.0 { -0.02 } else if tam > 18.0 { -0.01 } else if tam < 12.5 { 0.012 } else { 0.0 };
    SetTextCharacterExtra(dc, (tam * ss as f32 * track).round() as i32);
    let mede = |t: &[u16]| { let mut z = SIZE::default(); let _ = GetTextExtentPoint32W(dc, t, &mut z); z.cx as f32 / ss as f32 };
    let mut t: Vec<u16> = s.encode_utf16().collect();
    if max > 0.0 && mede(&t) > max {
        while t.len() > 1 { t.pop(); while t.last() == Some(&32) { t.pop(); } let mut c = t.clone(); c.push(0x2026); if mede(&c) <= max { t = c; break; } }
    }
    let larg = mede(&t);
    let mut tm = TEXTMETRICW::default(); let _ = GetTextMetricsW(dc, &mut tm);
    let (w, h) = (larg.ceil() as i32 + 8, tm.tmHeight / ss + 4);
    let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w * ss, biHeight: -h * ss, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut bits = std::ptr::null_mut();
    let bmp = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
    let ba = SelectObject(dc, bmp.into());
    SetTextColor(dc, COLORREF(0xffffff)); SetBkMode(dc, TRANSPARENT); SetTextAlign(dc, TA_BASELINE | TA_LEFT);
    let base = tm.tmAscent + 2 * ss;
    let _ = TextOutW(dc, 4 * ss, base, &t); if dura && (peso == Peso::Semi || peso == Peso::Forte && (14.5..17.5).contains(&tam)) { let _ = TextOutW(dc, 4 * ss + 1, base, &t); } let _ = GdiFlush();
    let src = std::slice::from_raw_parts(bits as *const u8, (w * h * ss * ss * 4) as usize);
    let mut a = vec![0u8; (w * h) as usize];
    for y in 0..h { for x in 0..w {
        let mut s = 0u32;
        for j in 0..ss { for i in 0..ss { s += src[(((y * ss + j) * w * ss + x * ss + i) * 4 + 1) as usize] as u32; } }
        a[(y * w + x) as usize] = (s / (ss * ss) as u32) as u8;
    } }
    SelectObject(dc, ba); SelectObject(dc, fa); let _ = DeleteObject(bmp.into()); let _ = DeleteObject(f.into()); let _ = DeleteDC(dc);
    (Mascara { w, h, x: -4, y: -(base / ss), a }, larg)
} }

fn lembrada(s: &str, tam: f32, peso: Peso, max: f32, dura: bool, placa: bool) -> std::rc::Rc<(Mascara, f32)> {
    use std::{cell::RefCell, collections::HashMap, rc::Rc};
    thread_local!(static M: RefCell<HashMap<(String, u32, Peso, u32, bool, bool), Rc<(Mascara, f32)>>> = RefCell::new(HashMap::new()));
    M.with(|m| { let mut m = m.borrow_mut(); if m.len() > 160 { m.clear(); } m.entry((s.into(), tam.to_bits(), peso, max.to_bits(), dura, placa)).or_insert_with(|| Rc::new(mascara(s, tam, peso, max, dura, placa))).clone() })
}

impl Pincel {
    pub fn novo(w: f32, h: f32, e: f32) -> Self {
        let (w, h) = ((w * e).round() as usize, (h * e).round() as usize);
        Self { w, h, px: vec![0; w * h * 4], e, ox: 0, oy: 0, memoria: false, dura: false, placa: false }
    }
    #[inline] pub fn poe(&mut self, x: i32, y: i32, c: Cor, cob: f32) {
        let (x, y) = (x + self.ox, y + self.oy);
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { return; }
        let i = (y as usize * self.w + x as usize) * 4; let a = c[3] * cob; let p = &mut self.px[i..i + 4];
        for (k, v) in [c[2], c[1], c[0], 1.0].into_iter().enumerate() { p[k] = (v * a * 255.0 + p[k] as f32 * (1.0 - a) + 0.5) as u8; }
    }
    pub fn texto(&mut self, s: &str, x: f32, y: f32, tam: f32, peso: Peso, lado: Lado, cor: Cor, max: f32) -> f32 {
        if s.is_empty() { return 0.0; }
        let e = self.e; let feita = if self.memoria { lembrada(s, tam * e, peso, max * e, self.dura, self.placa) } else { std::rc::Rc::new(mascara(s, tam * e, peso, max * e, self.dura, self.placa)) }; let (m, larg) = (&feita.0, feita.1);
        let x0 = match lado { Lado::Esq => x * e, Lado::Meio => x * e - larg / 2.0, Lado::Dir => x * e - larg }.round() as i32 + m.x;
        let y0 = (y * e).round() as i32 + m.y;
        for j in 0..m.h { for i in 0..m.w { let c = m.a[(j * m.w + i) as usize]; if c > 0 { self.poe(x0 + i, y0 + j, cor, c as f32 / 255.0); } } }
        larg / e
    }
    /// Preenche uma forma dada pela distância (em unidades lógicas), com serrilhado suavizado.
    pub fn forma(&mut self, cx: f32, cy: f32, hx: f32, hy: f32, cor: Cor, d: impl Fn(f32, f32) -> f32) {
        let e = self.e;
        let (x0, x1) = (((cx - hx) * e - 2.0) as i32, ((cx + hx) * e + 2.0) as i32);
        let (y0, y1) = (((cy - hy) * e - 2.0) as i32, ((cy + hy) * e + 2.0) as i32);
        for y in y0..=y1 { for x in x0..=x1 {
            let c = (0.5 - d((x as f32 + 0.5) / e - cx, (y as f32 + 0.5) / e - cy) * e).clamp(0.0, 1.0); let c = if self.dura { c.round() } else { c };
            if c > 0.0 { self.poe(x, y, cor, c); }
        } }
    }
    /// Como `forma`, mas a cor também varia por pixel (degradês, vidro). Áreas grandes são divididas entre os núcleos.
    pub fn forma_cor(&mut self, cx: f32, cy: f32, hx: f32, hy: f32, f: impl Fn(f32, f32) -> (f32, Cor) + Sync) {
        let (e, w, ox, oy) = (self.e, self.w, self.ox, self.oy);
        let (y0, y1) = ((((cy - hy) * e - 2.0) as i32 + oy).clamp(0, self.h as i32) as usize, (((cy + hy) * e + 3.0) as i32 + oy).clamp(0, self.h as i32) as usize);
        let (x0, x1) = ((((cx - hx) * e - 2.0) as i32 + ox).clamp(0, w as i32) as usize, (((cx + hx) * e + 3.0) as i32 + ox).clamp(0, w as i32) as usize);
        if y1 <= y0 || x1 <= x0 { return; }
        let faz = |px: &mut [u8], topo: usize| for (j, l) in px.chunks_mut(w * 4).enumerate() { for x in x0..x1 {
            let (d, c) = f(((x as i32 - ox) as f32 + 0.5) / e - cx, (((topo + j) as i32 - oy) as f32 + 0.5) / e - cy); let a = c[3] * (0.5 - d * e).clamp(0.0, 1.0);
            if a > 0.0 { let p = &mut l[x * 4..x * 4 + 4]; for (k, v) in [c[2], c[1], c[0], 1.0].into_iter().enumerate() { p[k] = (v * a * 255.0 + p[k] as f32 * (1.0 - a) + 0.5) as u8; } }
        } };
        let area = &mut self.px[y0 * w * 4..y1 * w * 4]; let n = if (y1 - y0) * (x1 - x0) < 12_000 { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get()).min(6) };
        if n == 1 { faz(area, y0); return; }
        let lote = (y1 - y0).div_ceil(n);
        std::thread::scope(|s| for (i, p) in area.chunks_mut(lote * w * 4).enumerate() { let faz = &faz; s.spawn(move || faz(p, y0 + i * lote)); });
    }
    pub fn circulo(&mut self, x: f32, y: f32, r: f32, cor: Cor) { self.forma(x, y, r, r, cor, |a, b| a.hypot(b) - r); }
    pub fn barra(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, cor: Cor) {
        self.forma(x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0, cor, move |a, b| ret(a, b, w / 2.0, h / 2.0, r));
    }
    pub fn risco(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, cor: Cor) {
        let (cx, cy, dx, dy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, x1 - x0, y1 - y0);
        self.forma(cx, cy, dx.abs() / 2.0 + r, dy.abs() / 2.0 + r, cor, move |a, b| {
            let (px, py) = (a + dx / 2.0, b + dy / 2.0); let t = ((px * dx + py * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
            (px - dx * t).hypot(py - dy * t) - r
        });
    }
    /// Anel com pontas arredondadas, começando no topo em sentido horário.
    pub fn anel(&mut self, x: f32, y: f32, r: f32, esp: f32, frac: f32, trilho: Cor, cor: Cor) {
        let k = esp / 2.0;
        self.forma(x, y, r + k, r + k, trilho, |a, b| (a.hypot(b) - r).abs() - k);
        if frac <= 0.004 { return; }
        let fim = frac.min(1.0) * std::f32::consts::TAU;
        self.forma(x, y, r + k, r + k, cor, |a, b| {
            let mut t = a.atan2(-b); if t < 0.0 { t += std::f32::consts::TAU; }
            if t <= fim { (a.hypot(b) - r).abs() - k } else {
                let p = |g: f32| (a - g.sin() * r).hypot(b + g.cos() * r) - k; p(0.0).min(p(fim))
            }
        });
    }
    /// Triângulo de pontas arredondadas apontando para `dir` (+1 direita, -1 esquerda); `t` é a altura.
    pub fn triangulo(&mut self, x: f32, y: f32, t: f32, dir: f32, cor: Cor) {
        let r = t * 0.13; let (h, l) = (t / 2.0 - r * 1.2, t * 0.42 - r);
        let v = [(-l, -h), (l, 0.0), (-l, h)];
        self.forma(x, y, t, t, cor, move |a, b| {
            let a = a * dir; let (mut d, mut s) = (f32::MAX, 1.0);
            for i in 0..3 {
                let (p, q) = (v[i], v[(i + 2) % 3]); let (ex, ey, wx, wy) = (q.0 - p.0, q.1 - p.1, a - p.0, b - p.1);
                let k = ((wx * ex + wy * ey) / (ex * ex + ey * ey)).clamp(0.0, 1.0); d = d.min((wx - ex * k).hypot(wy - ey * k));
                let c = [b >= p.1, b < q.1, ex * wy > ey * wx]; if c == [true; 3] || c == [false; 3] { s = -s; }
            }
            s * d - r
        });
    }
    pub fn imagem(&mut self, img: &[u8], lado_img: usize, x: f32, y: f32, l: f32, r: f32) {
        let e = self.e;
        for j in 0..(l * e) as i32 { for i in 0..(l * e) as i32 {
            let (u, v) = ((i as f32 + 0.5) / (l * e), (j as f32 + 0.5) / (l * e));
            let c = (0.5 - ret((u - 0.5) * l, (v - 0.5) * l, l / 2.0, l / 2.0, r) * e).clamp(0.0, 1.0);
            if c <= 0.0 { continue; }
            let mut m = [0f32; 3];              // média de 9 pontos: a capa encolhe sem serrilhar
            for q in 0..9 {
                let (du, dv) = ((q % 3) as f32 / 3.0 - 1.0 / 3.0, (q / 3) as f32 / 3.0 - 1.0 / 3.0); let f = |t: f32, d: f32| (((t + d / (l * e)) * lado_img as f32) as usize).min(lado_img - 1);
                let k = (f(v, dv) * lado_img + f(u, du)) * 4; for (z, x) in m.iter_mut().enumerate() { *x += img[k + 2 - z] as f32 / (255.0 * 9.0); }
            }
            self.poe((x * e) as i32 + i, (y * e) as i32 + j, [m[0], m[1], m[2], 1.0], c);
        } }
    }
}
pub fn ret(a: f32, b: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let (qx, qy) = (a.abs() - hx + r, b.abs() - hy + r);
    qx.max(qy).min(0.0) + qx.max(0.0).hypot(qy.max(0.0)) - r
}

/// Campo de distância de "HH:MM" para o relógio de vidro. `macio` é quantas vezes as quinas são arredondadas.
/// Cada dígito tem célula fixa: só o que muda se deforma.
pub fn sdf_hora(s: &str, w: usize, h: usize, tam: f32, peso: Peso, macio: u32) -> Vec<f32> {
    let mut cob = vec![0f32; w * h];
    let cel = mascara("0", tam, peso, 0.0, false, false).1; let dois = cel * 0.52;
    let total: f32 = s.chars().map(|c| if c == ':' { dois } else { cel }).sum();
    let mut x = (w as f32 - total) / 2.0; let base = h as f32 * 0.5 + tam * 0.355;
    for c in s.chars() {
        let l = if c == ':' { dois } else { cel };
        let (m, larg) = mascara(&c.to_string(), tam, peso, 0.0, false, false);
        let (x0, y0) = ((x + (l - larg) / 2.0).round() as i32 + m.x, (base - if c == ':' { tam * 0.06 } else { 0.0 }).round() as i32 + m.y);
        for j in 0..m.h { for i in 0..m.w {
            let (a, b) = (x0 + i, y0 + j);
            if a >= 0 && b >= 0 && (a as usize) < w && (b as usize) < h { let k = b as usize * w + a as usize; cob[k] = cob[k].max(m.a[(j * m.w + i) as usize] as f32 / 255.0); }
        } }
        x += l;
    }
    // transformada de distância exata (Felzenszwalb), nos dois sentidos, com correção subpixel
    let inf = 1e12f32;
    let mut f: Vec<f32> = cob.iter().map(|&c| if c >= 1.0 { 0.0 } else if c <= 0.0 { inf } else { (0.5 - c).max(0.0).powi(2) }).collect();
    let mut d: Vec<f32> = cob.iter().map(|&c| if c <= 0.0 { 0.0 } else if c >= 1.0 { inf } else { (c - 0.5).max(0.0).powi(2) }).collect();
    edt(&mut f, w, h); edt(&mut d, w, h);
    let bruto: Vec<f32> = f.iter().zip(&d).map(|(a, b)| a.sqrt() - b.sqrt()).collect();
    // suaviza de leve para arredondar as quinas, como vidro derretido
    let mut s1 = bruto; let mut s2 = vec![0f32; w * h];
    for _ in 0..macio {
        for y in 0..h { for x in 0..w { let g = |i: usize| s1[y * w + i]; s2[y * w + x] = (g(x.saturating_sub(1)) + 2.0 * g(x) + g((x + 1).min(w - 1))) / 4.0; } }
        for y in 0..h { for x in 0..w { let g = |j: usize| s2[j * w + x]; s1[y * w + x] = (g(y.saturating_sub(1)) + 2.0 * g(y) + g((y + 1).min(h - 1))) / 4.0; } }
    }
    s1
}
fn edt(g: &mut [f32], w: usize, h: usize) {
    let n = w.max(h); let (mut v, mut z, mut l, mut o) = (vec![0usize; n], vec![0f32; n + 1], vec![0f32; n], vec![0f32; n]);
    let mut um = |l: &mut [f32], o: &mut [f32], n: usize| {
        let mut k = 0; v[0] = 0; z[0] = -1e20; z[1] = 1e20;
        for q in 1..n {
            loop {
                let p = v[k]; let s = ((l[q] + (q * q) as f32) - (l[p] + (p * p) as f32)) / (2.0 * (q - p) as f32);
                if s <= z[k] && k > 0 { k -= 1; continue; }
                k += 1; v[k] = q; z[k] = s; z[k + 1] = 1e20; break;
            }
        }
        k = 0; for q in 0..n { while z[k + 1] < q as f32 { k += 1; } let p = v[k]; o[q] = (q as f32 - p as f32).powi(2) + l[p]; }
    };
    for x in 0..w { for y in 0..h { l[y] = g[y * w + x]; } um(&mut l, &mut o, h); for y in 0..h { g[y * w + x] = o[y]; } }
    for y in 0..h { l[..w].copy_from_slice(&g[y * w..][..w]); um(&mut l, &mut o, w); g[y * w..][..w].copy_from_slice(&o[..w]); }
}
