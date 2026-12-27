//! Tema Painel: a estética do automobilismo dos anos 2000. Mostradores redondos com luz por trás, telas de cristal líquido
//! de segmentos, tanque para os limites de IA e som de carro. O que se mexe (ponteiros, barras, vidro) é da placa de vídeo.
use crate::config::*;
use crate::{estojo::Cena, fone::Fone};
use crate::ia::{self, Ia, Leitura, Modo, DEEPSEEK, NIA, NOMES_IA};
use crate::musica::{Tocando, CAPA};
use crate::pincel::{ret, rgb, Lado::{self, *}, Peso::{self, *}, Pincel};
use crate::retro::apertado;
use crate::widgets::*;
use std::sync::Mutex;
use std::time::Instant;
use windows::Win32::Foundation::SYSTEMTIME;

/// Cor da luz: o traço e o brilho em volta dele.
type Tom = [u32; 2];
pub const AMBAR: Tom = [0xffb04a, 0xff7a12];
pub const VERMELHO: Tom = [0xff5a45, 0xf01c10];
pub const VERDE: Tom = [0x6dffa0, 0x12c653];
pub const BRANCO: Tom = [0xfff6e6, 0xd8c9ae];
/// Na ordem que o shader conhece.
pub const TONS: [Tom; 4] = [VERMELHO, BRANCO, AMBAR, VERDE];
/// Fundo de cima, fundo de baixo e tinta de cada tela.
pub const TELAS: [[u32; 3]; 3] = [[0xa3ae92, 0x828e73, 0x1b2017], [0xffb450, 0xea8018, 0x2b1404], [0xa5e47f, 0x62b84c, 0x0d2109]];
const APAGADO: u32 = 0x3a3630;
const CREME: u32 = 0xcfc8b8;
const FRACO: u32 = 0x8f897c;

/// As escolhas da pessoa, já em cores. `lig`: com a luz acesa ou, na partida, apagada.
#[derive(Clone, Copy)]
pub struct Luzes { proc: Tom, memo: Tom, video: Tom, disco: Tom, ponta: usize, pub tela: usize, pub forca: f32, pub reflexo: f32, pub lig: bool }
pub fn luzes(c: &Config, lig: bool) -> Luzes {
    let e = |i: usize| c.est[PAINEL as usize][i]; let um = [AMBAR, AMBAR, VERMELHO, VERDE, BRANCO][e(LUZES) as usize]; let misto = e(LUZES) == 0;
    Luzes { proc: um, memo: if misto { VERDE } else { um }, video: if misto { VERMELHO } else { um }, disco: um, ponta: [0, 1, 2][e(AGULHA) as usize], tela: e(TELA) as usize, forca: e(BRILHO) as f32 / 80.0, reflexo: e(REFLEXO) as f32 / 40.0, lig }
}
impl Luzes {
    /// O ponteiro nunca some na própria luz: se as cores forem a mesma, ele troca.
    fn agulha(&self, cor: Tom) -> usize { if TONS[self.ponta] != cor { self.ponta } else if self.ponta == 1 { 0 } else { 1 } }
    /// Cor escurecida pelo ajuste de brilho.
    fn tom(&self, c: u32) -> u32 { let k = 0.42 + 0.58 * self.forca.min(1.0); let f = |s: u32| ((((c >> s) & 255) as f32 * k) as u32) << s; f(16) | f(8) | f(0) }
}

// ---------- peças ----------
/// Desenha com outra origem e outra escala.
fn em(p: &mut Pincel, x: f32, y: f32, k: f32, f: impl FnOnce(&mut Pincel)) { let (e, ox, oy) = (p.e, p.ox, p.oy); p.ox += (x * e).round() as i32; p.oy += (y * e).round() as i32; p.e = e * k; f(p); (p.e, p.ox, p.oy) = (e, ox, oy); }
/// Desfoque: três médias seguidas em cada sentido, que juntas ficam iguais a uma curva de sino.
fn borra(px: &[u8], w: usize, h: usize, sigma: f32) -> Vec<u8> {
    let r = (((4.0 * sigma * sigma + 1.0).sqrt() - 1.0) / 2.0).round().max(1.0) as usize; let n = (2 * r + 1) as u32;
    let mut a: Vec<u16> = px.iter().map(|v| *v as u16 * 256).collect(); let mut b = vec![0u16; a.len()];
    for _ in 0..3 {
        for (l, o) in a.chunks(w * 4).zip(b.chunks_mut(w * 4)) {
            let mut s = [0u32; 4]; for x in 0..r.min(w) { for z in 0..4 { s[z] += l[x * 4 + z] as u32; } }
            for x in 0..w { for z in 0..4 { if x + r < w { s[z] += l[(x + r) * 4 + z] as u32; } o[x * 4 + z] = (s[z] / n) as u16; if x >= r { s[z] -= l[(x - r) * 4 + z] as u32; } } }
        }
        std::mem::swap(&mut a, &mut b); let m = w * 4; let mut s = vec![0u32; m]; for y in 0..r.min(h) { for (s, v) in s.iter_mut().zip(&a[y * m..]) { *s += *v as u32; } }
        for y in 0..h {
            if y + r < h { for (s, v) in s.iter_mut().zip(&a[(y + r) * m..(y + r + 1) * m]) { *s += *v as u32; } } for (o, s) in b[y * m..(y + 1) * m].iter_mut().zip(&s) { *o = (*s / n) as u16; }
            if y >= r { for (s, v) in s.iter_mut().zip(&a[(y - r) * m..(y - r + 1) * m]) { *s -= *v as u32; } }
        }
        std::mem::swap(&mut a, &mut b);
    }
    a.iter().map(|v| (v / 256) as u8).collect()
}
/// Põe uma camada (pré-multiplicada) por cima, com o canto em (x, y) do bitmap.
pub fn sobrepoe(p: &mut Pincel, px: &[u8], w: usize, x: i32, y: i32, forca: f32) {
    let k = (forca * 256.0) as u32;
    for (j, l) in px.chunks(w * 4).enumerate() {
        let y = y + j as i32; if y < 0 || y >= p.h as i32 { continue; }
        for (i, c) in l.chunks(4).enumerate() { let x = x + i as i32; if c[3] == 0 || x < 0 || x >= p.w as i32 { continue; }
            let a = 255 - (c[3] as u32 * k >> 8).min(255); let o = (y as usize * p.w + x as usize) * 4; for (v, c) in p.px[o..o + 4].iter_mut().zip(c) { *v = ((*c as u32 * k >> 8) + (*v as u32 * a + 127) / 255).min(255) as u8; } }
    }
}
/// Desenha `f` numa camada à parte e põe em volta um halo da própria cor. `area`: x, y, largura e altura do desenho.
fn luz(p: &mut Pincel, area: [f32; 4], sigma: f32, forca: f32, f: impl FnOnce(&mut Pincel)) {
    let e = p.e; let m = (sigma * e * 3.0).ceil() as i32 + 2; let (ax, ay) = ((area[0] * e).floor() as i32 + p.ox - m, (area[1] * e).floor() as i32 + p.oy - m);
    let (bx, by) = ((((area[0] + area[2]) * e).ceil() as i32 + p.ox + m).min(p.w as i32), (((area[1] + area[3]) * e).ceil() as i32 + p.oy + m).min(p.h as i32)); let (ax, ay) = (ax.max(0), ay.max(0)); if bx <= ax || by <= ay { return; }
    let (w, h) = ((bx - ax) as usize, (by - ay) as usize); let mut q = Pincel { w, h, px: vec![0; w * h * 4], e, ox: p.ox - ax, oy: p.oy - ay, memoria: p.memoria, dura: false, placa: p.placa };
    f(&mut q); if forca > 0.02 { let b = borra(&q.px, w, h, sigma * e); sobrepoe(p, &b, w, ax, ay, forca); } sobrepoe(p, &q.px, w, ax, ay, 1.0);
}
fn letra(p: &mut Pincel, s: &str, x: f32, y: f32, t: f32, peso: Peso, lado: Lado, cor: u32, a: f32, max: f32) -> f32 { p.texto(s, x, y, t, peso, lado, rgb(cor, a), max) }
/// Texto com as letras afastadas, como a marca impressa na peça.
fn marca(p: &mut Pincel, s: &str, mut x: f32, y: f32, t: f32, peso: Peso, cor: u32, esp: f32) -> f32 { let x0 = x; for c in s.chars() { x += if c == ' ' { t * 0.28 } else { letra(p, c.encode_utf8(&mut [0; 4]), x, y, t, peso, Esq, cor, 0.9, 0.0) } + esp; } x - x0 }
/// Letra acesa.
fn aceso(p: &mut Pincel, s: &str, x: f32, y: f32, t: f32, peso: Peso, cor: u32, halo: f32, max: f32) { let m = if max > 0.0 { max } else { t * 0.62 * s.chars().count() as f32 } / 2.0 + 2.0; luz(p, [x - m, y - t, 2.0 * m, t * 1.3], t * 0.13, halo, |q| { letra(q, s, x, y, t, peso, Meio, cor, 1.0, max); }); }
/// Degradê de cima para baixo.
fn mescla(a: u32, b: u32, t: f32) -> [f32; 3] { let (a, b) = (rgb(a, 1.0), rgb(b, 1.0)); let t = t.clamp(0.0, 1.0); std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) }
fn chapa(p: &mut Pincel, x: f32, y: f32, l: f32, a: f32, r: f32, de: u32, ate: u32) { p.forma_cor(x + l / 2.0, y + a / 2.0, l / 2.0, a / 2.0, |u, v| { let c = mescla(de, ate, v / a + 0.5); (ret(u, v, l / 2.0, a / 2.0, r), [c[0], c[1], c[2], 1.0]) }); }
/// Peça de plástico preto: clara no alto, com um fio de luz na borda.
pub fn corpo(p: &mut Pincel, x: f32, y: f32, l: f32, a: f32, r: f32) {
    p.forma_cor(x + l / 2.0, y + a / 2.0, l / 2.0, a / 2.0, |u, v| {
        let d = ret(u, v, l / 2.0, a / 2.0, r); let t = v / a + 0.5; let mut c = if t < 0.05 { mescla(0x2e2c2a, 0x1b1a19, t / 0.05) } else { mescla(0x1b1a19, 0x0d0d0c, (t - 0.05) / 0.95) };
        let fio = (1.0 - (d + 1.0).abs() / 0.9).clamp(0.0, 1.0) * 0.16 * (1.25 - 0.5 * t); for (c, k) in c.iter_mut().zip([1.0, 0.96, 0.88]) { *c += (k - *c) * fio; } (d, [c[0], c[1], c[2], 1.0]) });
}
/// Tecla de borracha com a luz atravessando o desenho. Devolve o centro, já afundado se estiver apertada.
pub fn tecla(p: &mut Pincel, q: [f32; 4], baixa: bool) -> (f32, f32) {
    let [x, y, l, a] = q; for (d, k) in [(3.0, 0.22), (1.6, 0.34)] { p.barra(x - d * 0.4, y + d * 0.5, l + d * 0.8, a + d * 0.6, 5.0 + d * 0.5, rgb(0, k)); }
    let (de, ate) = if baixa { (0x0e0d0d, 0x1d1c1a) } else { (0x302e2b, 0x151413) }; chapa(p, x, y, l, a, 4.0, de, ate);
    p.forma(x + l / 2.0, y + a / 2.0, l / 2.0, a / 2.0, rgb(0xfff5e1, 0.13), |u, v| (ret(u, v, l / 2.0, a / 2.0, 4.0) + 0.5).abs() - 0.5); let s = if baixa { 1.0 } else { 0.0 }; (x + l / 2.0, y + a / 2.0 + s)
}
/// Desenho das teclas de música: voltar (-1), avançar (1), tocar (0) e pausar (2).
fn sinal(p: &mut Pincel, x: f32, y: f32, k: f32, qual: i32, cor: Tom, forca: f32) {
    luz(p, [x - 14.0 * k, y - 9.0 * k, 28.0 * k, 18.0 * k], 2.2 * k, 0.8 * forca, |p| { let c = rgb(cor[0], 1.0); match qual {
        2 => { p.barra(x - 6.5 * k, y - 7.0 * k, 4.6 * k, 14.0 * k, 0.6, c); p.barra(x + 1.9 * k, y - 7.0 * k, 4.6 * k, 14.0 * k, 0.6, c); }
        0 => p.triangulo(x + 1.2 * k, y, 16.0 * k, 1.0, c),
        d => { let d = d as f32; p.triangulo(x - 5.2 * k, y, 14.0 * k, d, c); p.triangulo(x + 5.8 * k, y, 14.0 * k, d, c); } } });
}

// ---------- cristal líquido ----------
/// Quais segmentos cada letra acende: sete nos números grandes, catorze nas letras.
fn sete(c: char) -> &'static str { match c { '0' => "abcdef", '1' => "bc", '2' => "abged", '3' => "abgcd", '4' => "fgbc", '5' => "afgcd", '6' => "afgedc", '7' => "abc", '8' => "abcdefg", '9' => "abcdfg", '-' => "g", _ => "" } }
fn catorze(c: char) -> Option<&'static str> { Some(match c {
    '0' => "abcdef", '1' => "bc", '2' => "abgGed", '3' => "abgGcd", '4' => "fgGbc", '5' => "afgGcd", '6' => "afgGedc", '7' => "abc", '8' => "abcdefgG", '9' => "abcdfgG",
    'A' => "abcefgG", 'B' => "abcdGil", 'C' => "adef", 'D' => "abcdil", 'E' => "adefgG", 'F' => "aefgG", 'G' => "acdefG", 'H' => "bcefgG", 'I' => "adil", 'J' => "bcde", 'K' => "efgjm", 'L' => "def", 'M' => "bcefhj", 'N' => "bcefhm",
    'O' => "abcdef", 'P' => "abefgG", 'Q' => "abcdefm", 'R' => "abefgGm", 'S' => "acdfgG", 'T' => "ail", 'U' => "bcdef", 'V' => "efkj", 'W' => "bcefkm", 'X' => "hjkm", 'Y' => "hjl", 'Z' => "adjk",
    '-' | '–' | '—' => "gG", '/' => "jk", ' ' | ';' => "", '(' | '[' | '<' => "jm", ')' | ']' | '>' => "hk", '+' => "gGil", '*' => "gGhijklm", '\'' | '’' | '‘' | '"' | '“' | '”' => "j", '?' => "abGl", '!' => "il", '&' => "adeghjm", '_' => "d", '=' => "dgG", '|' => "il", '$' => "acdfgGil", '#' => "bcdgGil", ':' | '.' | ',' | '%' => "", _ => return None }) }
/// Sem acento e em maiúscula, como num visor de verdade. `None` se houver letra que ele não sabe formar.
pub fn visor_de(s: &str) -> Option<String> {
    s.chars().flat_map(char::to_uppercase).map(|c| { let c = match c { 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'A', 'É' | 'È' | 'Ê' | 'Ë' => 'E', 'Í' | 'Ì' | 'Î' | 'Ï' => 'I', 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' | 'Ø' => 'O', 'Ú' | 'Ù' | 'Û' | 'Ü' => 'U', 'Ç' => 'C', 'Ñ' => 'N', 'Ý' => 'Y', '·' | '•' => '-', '{' => '(', '}' => ')', ';' => ':', '\u{a0}' | '\t' => ' ', c => c }; catorze(c).map(|_| c) }).collect()
}
#[derive(Clone, Copy)]
pub struct Seg { pub tinta: u32, /** Catorze segmentos, para letras. */ pub letras: bool, /** Quanto aparecem os segmentos apagados. */ pub fundo: f32, pub sombra: bool, pub peso: f32, pub ar: f32, pub inclina: bool, /** Aceso (verde do som do carro) em vez de cristal: cor e força do halo. */ pub halo: Option<(u32, f32)> }
impl Seg {
    pub const fn num(tinta: u32) -> Self { Self { tinta, letras: false, fundo: 0.07, sombra: true, peso: 0.125, ar: 0.20, inclina: true, halo: None } }
    pub const fn let14(tinta: u32) -> Self { Self { letras: true, peso: 0.105, ..Self::num(tinta) } }
    const fn verde(tinta: u32, letras: bool, forca: f32) -> Self { Self { tinta, letras, fundo: 0.055, sombra: false, peso: if letras { 0.11 } else { 0.125 }, ar: 0.20, inclina: false, halo: Some((0x12c653, forca)) } }
    fn cel(&self, h: f32) -> f32 { h * if self.letras { 0.58 } else { 0.54 } }
    fn larg(&self, c: char, h: f32) -> f32 { match c { ':' | ';' => h * 0.26, '.' | ',' => h * 0.16, _ => self.cel(h) + h * self.ar } }
    pub fn mede(&self, s: &str, h: f32) -> f32 { s.chars().map(|c| self.larg(c, h)).sum::<f32>() - h * self.ar }
}
/// O mesmo espaço, sem nada aceso.
fn apagado(s: &str) -> String { s.chars().map(|c| if c == ':' { ';' } else { ' ' }).collect() }
/// Escreve em segmentos, com o canto de cima à esquerda (ou o meio, ou a direita) em (x, y) e altura `h`. Devolve a largura.
pub fn seg(p: &mut Pincel, s: &str, x: f32, y: f32, h: f32, lado: Lado, o: &Seg) -> f32 {
    let tot = o.mede(s, h); let mut x = match lado { Esq => x, Meio => x - tot / 2.0, Dir => x - tot }; let x0 = x; let (w, e) = (o.cel(h), h * o.peso);
    let (mut acesos, mut apagados): (Vec<[f32; 4]>, Vec<[f32; 4]>) = (vec![], vec![]); let mut pontos: Vec<[f32; 4]> = vec![];
    for c in s.chars() {
        if c == ';' { x += o.larg(c, h); continue; }      // os dois-pontos, apagados
        if c == ':' { for k in [0.3, 0.7] { pontos.push([x - h * 0.01, y + h * k - e * 0.6, e * 1.15, e * 1.2]); } x += o.larg(c, h); continue; } if c == '.' || c == ',' { pontos.push([x - h * 0.1, y + h - e * 1.15, e * 1.15, e * 1.2]); x += o.larg(c, h); continue; }
        let (l, r, t, b, m, z) = (x + e / 2.0, x + w - e / 2.0, y + e / 2.0, y + h - e / 2.0, y + h / 2.0, x + w / 2.0);
        if c == '%' { pontos.push([x, y + h * 0.08, e * 1.9, e * 1.9]); pontos.push([x + w - e * 1.9, y + h * 0.92 - e * 1.9, e * 1.9, e * 1.9]); acesos.push([r, t, l, b]); x += o.larg(c, h); continue; }
        let on = if o.letras { catorze(c).unwrap_or("") } else { sete(c) };
        let mut v = vec![('a', [l, t, r, t]), ('b', [r, t, r, m]), ('c', [r, m, r, b]), ('d', [l, b, r, b]), ('e', [l, m, l, b]), ('f', [l, t, l, m])];
        if o.letras { v.extend([('g', [l, m, z, m]), ('G', [z, m, r, m]), ('i', [z, t + e * 0.6, z, m]), ('l', [z, m, z, b - e * 0.6]), ('h', [l + e * 0.8, t + e * 0.9, z - e * 0.7, m - e * 0.7]), ('j', [r - e * 0.8, t + e * 0.9, z + e * 0.7, m - e * 0.7]), ('k', [l + e * 0.8, b - e * 0.9, z - e * 0.7, m + e * 0.7]), ('m', [r - e * 0.8, b - e * 0.9, z + e * 0.7, m + e * 0.7])]); } else { v.push(('g', [l, m, r, m])); }
        for (k, q) in v { if on.contains(k) { acesos.push(q); } else { apagados.push(q); } } x += o.larg(c, h);
    }
    let torto = if o.inclina { 0.07 } else { 0.0 }; let pe = y + h;
    // hexágono comprido, com as pontas em bico: os segmentos se encontram sem se tocar
    let traco = |p: &mut Pincel, q: [f32; 4], dx: f32, dy: f32, cor: crate::pincel::Cor| {
        let [a, b, c, d] = q; let n = (c - a).hypot(d - b); let (u, v) = ((c - a) / n, (d - b) / n); let (f, k) = (e * 0.12, e / 2.0); let (a, b, n) = (a + u * f, b + v * f, n - 2.0 * f); let (cx, cy) = ((q[0] + q[2]) / 2.0, (q[1] + q[3]) / 2.0); let desce = torto * (pe - cy);
        p.forma(cx + dx + desce, cy + dy, (q[2] - q[0]).abs() / 2.0 + e + torto * h * 0.5, (q[3] - q[1]).abs() / 2.0 + e, cor, |i, j| { let (y1, x1) = (j + cy, i + cx + desce); let x1 = x1 - torto * (pe - y1); let (i, j) = (x1 - a, y1 - b); let (s, t) = (i * u + j * v, (i * v - j * u).abs()); (t - k).max((t - s) * 0.7071).max((t - (n - s)) * 0.7071) });
    };
    let ponto = |p: &mut Pincel, q: [f32; 4], dx: f32, dy: f32, cor| { let cy = q[1] + q[3] / 2.0; p.barra(q[0] + dx + torto * (pe - cy), q[1] + dy, q[2], q[3], 0.0, cor); };
    if o.fundo > 0.0 { for q in &apagados { traco(p, *q, 0.0, 0.0, rgb(o.tinta, o.fundo)); } }
    if o.sombra { let (dx, dy) = (h * 0.03 + 0.6, h * 0.045 + 0.8); for q in &acesos { traco(p, *q, dx, dy, rgb(o.tinta, 0.20)); } for q in &pontos { ponto(p, *q, dx, dy, rgb(o.tinta, 0.20)); } }
    let pinta = |p: &mut Pincel, a: f32| { for q in &acesos { traco(p, *q, 0.0, 0.0, rgb(o.tinta, a)); } for q in &pontos { ponto(p, *q, 0.0, 0.0, rgb(o.tinta, a)); } };
    if let Some((_, forca)) = o.halo { if !acesos.is_empty() || !pontos.is_empty() { luz(p, [x0 - e, y - e, tot + 2.0 * e, h + 2.0 * e], h * 0.13, 0.9 * forca, |q| pinta(q, 1.0)); } } else { pinta(p, 0.93); }
    tot
}
/// A tela: moldura preta, fundo em degradê e a sombra da moldura por cima dele. Devolve a cor da tinta.
pub fn lcd(p: &mut Pincel, x: f32, y: f32, l: f32, a: f32, z: &Luzes) -> u32 {
    let t = TELAS[z.tela]; let apaga = if z.lig || z.tela == 0 { 1.0 } else { 0.16 }; let k = if z.tela == 0 { 1.0 } else { apaga * (0.5 + 0.5 * z.forca.min(1.0)) }; let m = (5.0 * a / 134.0).clamp(3.0, 5.0);
    p.barra(x - m, y - m, l + 2.0 * m, a + 2.0 * m, m + 3.0, rgb(0x030303, 1.0)); p.barra(x - m, y + a + m, l + 2.0 * m, 0.8, 0.4, rgb(0xfff5e1, 0.10));
    if z.tela > 0 && z.lig { luz(p, [x, y, l, a], 7.0, 0.55 * z.forca, |p| p.barra(x, y, l, a, 4.0, rgb(t[1], 1.0))); }
    p.forma_cor(x + l / 2.0, y + a / 2.0, l / 2.0, a / 2.0, |u, v| {
        let (i, j) = (u + l / 2.0, v + a / 2.0); let f = (i * l * 0.25 + j * a) / (l * l * 0.0625 + a * a); let c = mescla(t[0], t[1], f); let s = (1.0 - 0.42 * (1.0 - j / 14.0).clamp(0.0, 1.0)) * (1.0 - 0.26 * (1.0 - i / 11.0).clamp(0.0, 1.0)) * k; (ret(u, v, l / 2.0, a / 2.0, 4.0), [c[0] * s, c[1] * s, c[2] * s, 1.0]) }); t[2]
}
/// O reflexo na capa de acrílico: uma faixa em diagonal.
pub fn brilho(p: &mut Pincel, x: f32, y: f32, l: f32, a: f32, forca: f32) {
    if forca < 0.02 { return; } p.forma_cor(x + l / 2.0, y + a / 2.0, l / 2.0, a / 2.0, |u, v| { let (i, j) = (u + l / 2.0, v + a / 2.0); let q = i + j * 0.8; let d = (l * 0.52 - q).max(q - l * 0.74) / 1.28; let t = (i * l * 0.5 + j * a) / (l * l * 0.25 + a * a); (ret(u, v, l / 2.0, a / 2.0, 4.0).max(d), [1.0, 1.0, 0.96, ((0.20 - 0.17 * t.clamp(0.0, 1.0)) * forca).min(0.5)]) });
}

// ---------- mostradores ----------
/// Um mostrador: onde fica, a escala em graus, quantas divisões e a partir de qual delas fica vermelho.
struct Face<'a> { x: f32, y: f32, r: f32, cor: Tom, de: f32, ate: f32, n: u32, sub: u32, nums: &'a [&'a str], alerta: f32 }
const GIRO: (f32, f32) = (135.0, 405.0);
const TANQUE_G: (f32, f32) = (202.0, 338.0);
fn arco(p: &mut Pincel, x: f32, y: f32, r: f32, esp: f32, de: f32, ate: f32, cor: crate::pincel::Cor) {
    let (de, ate) = (de.to_radians(), ate.to_radians()); let meio = (de + ate) / 2.0; let abre = (ate - de) / 2.0; let (sm, cm) = meio.sin_cos();
    p.forma(x, y, r + esp, r + esp, cor, |a, b| { let q = a.hypot(b); let g = (b * cm - a * sm).atan2(a * cm + b * sm).abs(); ((q - r).abs() - esp / 2.0).max((g - abre) * q) });
}
fn risca(p: &mut Pincel, x: f32, y: f32, g: f32, d0: f32, d1: f32, esp: f32, cor: crate::pincel::Cor) {
    let (s, c) = g.to_radians().sin_cos(); let m = (d0 + d1) / 2.0; let (hx, hy) = ((d1 - d0) / 2.0, esp / 2.0); p.forma(x + c * m, y + s * m, c.abs() * hx + s.abs() * hy + 1.0, s.abs() * hx + c.abs() * hy + 1.0, cor, |a, b| ret(a * c + b * s, b * c - a * s, hx, hy, 0.0));
}
impl Face<'_> {
    /// O aro, o fundo, os riscos e os números; não muda enquanto o tamanho e a luz forem os mesmos.
    fn desenha(&self, e: f32, z: &Luzes) -> Pincel {
        let r = self.r; let m = r * 1.05 + 1.0; let mut p = Pincel::novo(2.0 * m, 2.0 * m, e); p.placa = true; let (x, y) = (p.w as f32 / e / 2.0, p.h as f32 / e / 2.0); let k = 1.0 / e;
        const ARO: [(f32, u32); 8] = [(0.0, 0x8d8982), (0.10, 0x2a2927), (0.28, 0x0f0f0e), (0.46, 0x4a4742), (0.55, 0x75716a), (0.66, 0x1a1918), (0.85, 0x141413), (1.0, 0x8d8982)]; let brilho = rgb(self.cor[1], 1.0);
        p.forma_cor(x, y, r * 1.05, r * 1.05, |a, b| {
            let q = a.hypot(b); let f = ((q - r * 1.01) / k + 0.5).clamp(0.0, 1.0); let mut c = [0.02f32; 3];
            if f < 1.0 && q < r * 0.99 + k { let t = q / r; let base = if t < 0.7 { mescla(0x15110d, 0x0b0a09, (t - 0.1) / 0.6) } else { mescla(0x0b0a09, 0x030303, (t - 0.7) / 0.3) }; let l = if z.lig { ((t - 0.5) / 0.5).clamp(0.0, 1.0) * 0.172 * z.forca.min(1.25) } else { 0.0 }; let v = ((r * 0.99 - q) / k + 0.5).clamp(0.0, 1.0); for i in 0..3 { c[i] += (base[i] + (brilho[i] - base[i]) * l - c[i]) * v; } }
            if f > 0.0 { let g = ((b.atan2(a) + 2.2) / std::f32::consts::TAU).rem_euclid(1.0); let i = ARO.iter().rposition(|s| s.0 <= g).unwrap_or(0).min(6); let m = mescla(ARO[i].1, ARO[i + 1].1, (g - ARO[i].0) / (ARO[i + 1].0 - ARO[i].0)); for i in 0..3 { c[i] += (m[i] - c[i]) * f; } }
            (q - r * 1.05, [c[0], c[1], c[2], 1.0])
        });
        let t = self.n * self.sub; let gira = |i: f32| self.de + (self.ate - self.de) * i; let cor = |v: f32| z.tom(if !z.lig { APAGADO } else if v >= self.alerta { VERMELHO[0] } else { self.cor[0] }); let halo = if z.lig { 0.85 * z.forca } else { 0.0 };
        luz(&mut p, [x - r, y - r, 2.0 * r, 2.0 * r], r * 0.036, halo, |p| {
            if self.alerta <= self.n as f32 { arco(p, x, y, r * 0.95, r * 0.035, gira(self.alerta / self.n as f32), self.ate, rgb(if z.lig { z.tom(0xe8220f) } else { 0x3a1712 }, 1.0)); }
            for i in 0..=t { let grande = i % self.sub == 0; risca(p, x, y, gira(i as f32 / t as f32), r * if grande { 0.785 } else { 0.855 }, r * 0.92, r * if grande { 0.026 } else if r < 90.0 { 0.015 } else { 0.011 }, rgb(cor(i as f32 / self.sub as f32), 1.0)); }
            let l = self.nums.len(); let tam = r * if r < 100.0 { 0.19 } else if l > 8 { 0.165 } else { 0.17 };
            for (i, s) in self.nums.iter().enumerate() { let v = i as f32 / (l - 1) as f32; let g = gira(v).to_radians(); let d = r * if r < 100.0 { 0.655 } else { 0.63 }; letra(p, s, x + g.cos() * d, y + g.sin() * d + tam * 0.36, tam, Normal, Meio, cor(v * self.n as f32), 1.0, 0.0); }
        }); p
    }
    /// Põe a face no lugar, reaproveitando o último desenho igual.
    fn poe(&self, p: &mut Pincel, z: &Luzes) {
        type Guardada = (u64, std::rc::Rc<Pincel>); thread_local!(static FACES: std::cell::RefCell<Vec<Guardada>> = const { std::cell::RefCell::new(vec![]) });
        use std::hash::{Hash, Hasher}; let mut h = std::hash::DefaultHasher::new(); for v in [self.r * p.e, p.e, self.de, self.ate, self.alerta, z.forca] { v.to_bits().hash(&mut h); } (self.cor, self.n, self.sub, self.nums, z.lig).hash(&mut h); let k = h.finish();
        let f = FACES.with(|f| { let mut f = f.borrow_mut(); if let Some(i) = f.iter().position(|v| v.0 == k) { let v = f.remove(i); f.push(v); } else { if f.len() >= 12 { f.remove(0); } f.push((k, std::rc::Rc::new(self.desenha(p.e, z)))); } f.last().unwrap().1.clone() });
        let (cx, cy) = (self.x * p.e + p.ox as f32, self.y * p.e + p.oy as f32); let (x0, y0) = ((cx - f.w as f32 / 2.0).round() as i32, (cy - f.h as f32 / 2.0).round() as i32); let r = self.r * p.e;
        // a sombra deste mostrador em quem está atrás dele; a que cai na área de trabalho é do shader
        for j in (cy - r * 1.4).max(0.0) as usize..((cy + r * 1.5) as usize).min(p.h) { for i in (cx - r * 1.4).max(0.0) as usize..((cx + r * 1.4) as usize).min(p.w) { let o = (j * p.w + i) * 4; if p.px[o + 3] == 0 { continue; } let d = ((i as f32 - cx).hypot(j as f32 - cy - r * 0.09) - r * 1.05) / (r * 0.125); let s = 0.85 * (0.5 - d / 3.2).clamp(0.0, 1.0); for v in &mut p.px[o..o + 3] { *v = (*v as f32 * (1.0 - s)) as u8; } } }
        sobrepoe(p, &f.px, f.w, x0, y0, 1.0);
    }
    /// Valor, nome e unidade, embaixo do eixo do ponteiro.
    fn escreve(&self, p: &mut Pincel, z: &Luzes, val: &str, nome: &str, uni: &str) {
        let r = self.r; let peq = r < 100.0; let mini = r < 56.0; let h = if z.lig { z.forca } else { 0.0 }; let (a, b) = if z.lig { (z.tom(0xfff1d8), z.tom(self.cor[0])) } else { (APAGADO, APAGADO) }; let (x, y) = (self.x, self.y);
        let (tv, tn, tu) = if mini { (0.32, 0.25, 0.0) } else if peq { (if val.chars().count() > 4 { 0.215 } else { 0.255 }, 0.155, 0.128) } else { (0.225, 0.105, 0.088) };
        aceso(p, val, x, y + r * if mini { 0.45 } else { 0.42 }, r * tv, Semi, a, 0.45 * h, r * 1.05); aceso(p, nome, x, y + r * if mini { 0.72 } else { 0.585 }, r * tn, Semi, b, 0.55 * h, r * 0.95); if tu > 0.0 { aceso(p, uni, x, y + r * if peq { 0.75 } else { 0.71 }, r * tu, Normal, b, 0.45 * h, r * 1.1); }
    }
}

/// Um ponteiro para o shader: centro, raio, de 0 a 1 na escala, comprimento, largura e cor. `fim`: é o último daquele mostrador, e o vidro vem por cima.
#[derive(Clone, Copy, Debug)]
pub struct Ponteiro { pub x: f32, pub y: f32, pub r: f32, pub v: f32, pub de: f32, pub ate: f32, pub comp: f32, pub larg: f32, pub cor: usize, pub fim: bool, pub tanque: bool, /** A partir daqui ele treme. */ pub alerta: f32 }
impl Ponteiro { pub fn volta(&self) -> bool { self.ate - self.de > 359.0 } }

// ---------- tamanhos ----------
const K: f32 = 380.0 / 440.0;      // o desenho original tem 440 de largura
pub fn tam(i: usize, c: &Config) -> (f32, f32) {
    match i { RELOGIO => [(380.0, 169.0), (330.0, 124.0), (224.0, 224.0)][c.e(ROSTO) as usize], CALENDARIO => (380.0, 275.0), MUSICA => [(580.0, 160.0), (380.0, 106.0), (248.0, 350.0)][c.e(PLAYER) as usize], CLAUDE => (380.0, tanques(c).1), FONE => (380.0, 150.0), _ => { let (v, l, a) = postos(c); (l, if v.is_empty() { 88.0 } else { a }) } }
}
/// Onde fica cada mostrador do desempenho: medida (ou NG e o disco), centro e raio. Depois, a largura e a altura do widget.
fn postos(c: &Config) -> (Vec<(usize, u8, f32, f32, f32)>, f32, f32) {
    let m: Vec<usize> = [MEMO, VIDEO, PROC].into_iter().filter(|k| c.ger[*k] == 1).collect(); let d: Vec<u8> = discos(c).collect(); let l = if m.len() == 3 || d.len() > 3 { 580.0 } else { 380.0 }; let mut v = vec![]; let mut y = 0.0;
    match m.len() {
        3 => { v.extend([(MEMO, 0, 88.0, 348.0, 78.0), (VIDEO, 0, 492.0, 86.0, 78.0), (PROC, 0, 290.0, 209.0, 154.0)]); y = 434.0; }
        2 => { for (i, k) in m.iter().rev().enumerate() { v.push((*k, 0, l / 2.0 - 95.0 + 190.0 * i as f32, 95.0, 87.0)); } y = 190.0; }
        1 => { v.push((m[0], 0, l / 2.0, 122.0, 114.0)); y = 244.0; }
        _ => {}
    }
    if !d.is_empty() { let n = d.len() as f32; let r = (l / n / 2.12).min(78.0); let passo = (l / n).min(2.0 * r * 1.05 + 14.0); if y > 0.0 { y += 8.0; } for (i, k) in d.iter().enumerate() { v.push((NG, *k, l / 2.0 + (i as f32 - (n - 1.0) / 2.0) * passo, y + r * 1.05 + 2.0, r)); } y += 2.0 * r * 1.05 + 4.0; }
    (v, l, y)
}
const BLOCO: f32 = 184.0;
/// Onde começa cada IA e onde o widget termina.
fn tanques(c: &Config) -> ([Option<f32>; NIA], f32) { let mut y = 0.0; let mut v = [None; NIA]; for k in ia::ias(c) { v[k] = Some(y); y += if k < NANEL { BLOCO } else { 60.0 } + 4.0; } (v, if y == 0.0 { 88.0 } else { y - 4.0 }) }
/// No 1×1 cabe um tanque: qual das IAs escolhidas ele mostra.
fn tanque_atual(c: &Config) -> Option<usize> { let v: Vec<usize> = ia::ias(c).collect(); (!v.is_empty()).then(|| v[c.ger[TANQUE] as usize % v.len()]) }
/// O aro de cada tanque: é nele que a luz corre quando a IA trabalha.
pub fn aneis(c: &Config) -> [Option<[f32; 4]>; NANEL] {
    if c.quadrado(CLAUDE) { let q = tanque_atual(c); return std::array::from_fn(|k| (q == Some(k)).then_some([90.0, 90.0, 85.8, 1.8])); }
    let b = tanques(c).0; std::array::from_fn(|k| b[k].map(|y| [92.0, y + 92.0, 86.8, 1.8]))
}
/// As peças que fazem sombra na área de trabalho: centro, metade da largura e da altura, e raio dos cantos.
pub fn formas(i: usize, c: &Config) -> Vec<[f32; 5]> {
    let (l, a) = crate::widgets::tam(i, c); let caixa = |x: f32, y: f32, l: f32, a: f32| [x + l / 2.0, y + a / 2.0, l / 2.0, a / 2.0, 11.0]; let roda = |x: f32, y: f32, r: f32| [x, y, r * 1.05, r * 1.05, r * 1.05]; let q = i != RELOGIO && c.quadrado(i);
    match i {
        RELOGIO if c.e(ROSTO) == 2 => vec![roda(112.0, 112.0, 104.0)],
        SISTEMA if q => if celulas(&Sis::default(), c).is_empty() { vec![caixa(0.0, 0.0, l, a)] } else { vec![roda(90.0, 90.0, 84.0)] },
        SISTEMA => { let v = postos(c).0; if v.is_empty() { vec![caixa(0.0, 0.0, l, a)] } else { v.iter().map(|m| roda(m.2, m.3, m.4)).collect() } }
        CLAUDE if q => match tanque_atual(c) { Some(k) if k < NANEL => vec![roda(90.0, 90.0, 84.0)], _ => vec![caixa(0.0, 0.0, l, a)] },
        CLAUDE => { let b = tanques(c).0; let mut v = vec![]; for (k, y) in b.iter().enumerate() { let Some(y) = y else { continue }; if k < NANEL { v.push(roda(92.0, y + 92.0, 85.0)); v.push(caixa(BORDO[0], y + BORDO[1], BORDO[2], BORDO[3])); } else { v.push(caixa(0.0, *y, l, 60.0)); } } if v.is_empty() { v.push(caixa(0.0, 0.0, l, a)); } v }
        _ => vec![caixa(0.0, 0.0, l, a)],
    }
}
/// O computador de bordo, ao lado do tanque: x, y (a contar do bloco), largura e altura.
const BORDO: [f32; 4] = [188.0, 12.0, 192.0, 160.0];

// ---------- relógio ----------
const DIAS3: [&str; 7] = ["DOM", "SEG", "TER", "QUA", "QUI", "SEX", "SÁB"];
fn turno(t: &SYSTEMTIME, c: &Config) -> &'static str { if c.ger[DOZE] == 0 { "24H" } else if t.wHour < 12 { "AM" } else { "PM" } }
/// "23:47" ou, em doze horas, " 9:47": a casa vazia continua no lugar.
fn hora_fixa(t: &SYSTEMTIME, c: &Config) -> String { let h = if c.ger[DOZE] == 1 { (t.wHour + 11) % 12 + 1 } else { t.wHour }; if c.ger[DOZE] == 1 { format!("{h:>2}:{:02}", t.wMinute) } else { format!("{h:02}:{:02}", t.wMinute) } }
pub fn relogio(p: &mut Pincel, t: &SYSTEMTIME, c: &Config, lig: bool) {
    p.placa = true; let z = luzes(c, lig); let data = c.ger[DATA] == 1; let peso = [0.105, 0.125, 0.15][c.ger[TRACO] as usize]; let vazio = |s: String| if lig { s } else { apagado(&s) };
    match c.e(ROSTO) {
        0 => em(p, 0.0, 0.0, K, |p| {
            corpo(p, 0.0, 0.0, 440.0, 196.0, 12.0); let k = lcd(p, 20.0, 20.0, 400.0, 134.0, &z); let num = Seg { peso, ..Seg::num(k) };
            if data { for (i, d) in DIAS3.iter().enumerate() { let a = 36.0 + i as f32 * 42.0; let hoje = lig && i == t.wDayOfWeek as usize; if hoje { p.barra(a - 5.0, 29.0, 36.0, 18.0, 2.0, rgb(k, 0.93)); } letra(p, d, a, 43.0, 14.0, Semi, Esq, if hoje { TELAS[z.tela][0] } else { k }, if hoje { 1.0 } else { 0.22 }, 0.0); } }
            letra(p, turno(t, c), 404.0, 43.0, 14.0, Semi, Dir, k, 0.9, 0.0); let (y, h) = if data { (60.0, 80.0) } else { (42.0, 98.0) }; seg(p, &vazio(hora_fixa(t, c)), 36.0, y, h, Esq, &num);
            if data { seg(p, &vazio(format!("{:02}-{:02}", t.wDay, t.wMonth)), 306.0, 62.0, 25.0, Esq, &Seg { ar: 0.16, ..Seg::let14(k) }); } seg(p, &vazio(format!("{:02}", t.wSecond)), if data { 318.0 } else { 350.0 }, 100.0, 40.0, Esq, &num); brilho(p, 20.0, 20.0, 400.0, 134.0, z.reflexo);
            marca(p, "GOTA", 22.0, 181.5, 15.0, Semi, CREME, 2.4); marca(p, "QUARTZO", 98.0, 181.0, 12.0, Normal, FRACO, 1.2);
            for (i, s) in ["H", "M"].iter().enumerate() { let a = 346.0 + i as f32 * 50.0; letra(p, s, a - 14.0, 181.5, 13.0, Normal, Dir, FRACO, 1.0, 0.0); p.barra(a - 9.5, 171.5, 27.0, 14.5, 7.0, rgb(0, 0.55)); chapa(p, a - 9.0, 170.0, 26.0, 13.0, 6.5, 0x4b4843, 0x1f1d1b); }
        }),
        1 => {
            corpo(p, 0.0, 0.0, 330.0, 124.0, 11.0); let k = lcd(p, 14.0, 14.0, 302.0, 96.0, &z); let num = Seg { peso, ..Seg::num(k) }; seg(p, &vazio(hora_fixa(t, c)), 25.0, 30.0, 64.0, Esq, &num); letra(p, turno(t, c), 304.0, 36.0, 12.0, Semi, Dir, k, 0.9, 0.0);
            if data { letra(p, DIAS3[t.wDayOfWeek as usize], 243.0, 36.0, 12.0, Semi, Esq, k, if lig { 0.93 } else { 0.2 }, 0.0); seg(p, &vazio(format!("{:02}-{:02}", t.wDay, t.wMonth)), 304.0, 46.0, 15.5, Dir, &Seg { ar: 0.16, ..Seg::let14(k) }); } seg(p, &vazio(format!("{:02}", t.wSecond)), 304.0, 69.0, 25.0, Dir, &num); brilho(p, 14.0, 14.0, 302.0, 96.0, z.reflexo);
        }
        _ => {
            Face { x: 112.0, y: 112.0, r: 104.0, cor: z.proc, de: -90.0, ate: 270.0, n: 12, sub: 5, nums: &["12", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", ""], alerta: 99.0 }.poe(p, &z);
            if data { let (x, y, l, a) = (112.0 - 27.0, 112.0 + 27.0, 54.0, 18.0); let k = lcd(p, x, y, l, a, &z); seg(p, &vazio(format!("{} {:02}", &visor_de(DIAS3[t.wDayOfWeek as usize]).unwrap_or_default(), t.wDay)), 112.0, y + 4.5, 9.0, Meio, &Seg { fundo: 0.05, sombra: false, ar: 0.24, peso: 0.12, ..Seg::let14(k) }); }
        }
    }
}

// ---------- calendário ----------
pub fn calendario(p: &mut Pincel, t: &SYSTEMTIME, c: &Config, lig: bool) {
    p.placa = true; let z = luzes(c, lig); let q = c.quadrado(CALENDARIO); let primeiro = (t.wDayOfWeek as i32 - (t.wDay as i32 - 1)).rem_euclid(7); let n = dias_no_mes(t.wYear, t.wMonth) as i32; let mes = visor_de(MESES[t.wMonth as usize - 1]).unwrap_or_default(); let mes = if lig { mes } else { " ".repeat(mes.chars().count()) };
    // tela, mês, ano, linha, letras, primeira coluna, passo, primeira linha, altura da linha e do número
    let (k, corpo_l): (f32, [f32; 2]) = if q { (1.0, [LADO, LADO]) } else { (K, [440.0, 318.0]) };
    em(p, 0.0, 0.0, k, |p| {
        corpo(p, 0.0, 0.0, corpo_l[0], corpo_l[1], if q { 11.0 } else { 12.0 }); let tela = if q { [10.0, 10.0, 160.0, 160.0] } else { [18.0, 18.0, 404.0, 282.0] }; let k = lcd(p, tela[0], tela[1], tela[2], tela[3], &z); let ano = if lig { t.wYear.to_string() } else { "    ".into() };
        let (x0, passo, y0, alt, h, let_y, let_t) = if q { (28.0, 20.7, 56.0, 18.2, 11.0, 50.0, 10.5) } else { (64.0, 52.5, 97.0, 33.0, 20.0, 88.0, 14.5) };
        if q { seg(p, &mes, 20.0, 19.0, 13.0, Esq, &Seg { ar: 0.17, ..Seg::let14(k) }); seg(p, &ano, 161.0, 19.0, 13.0, Dir, &Seg { ar: 0.17, ..Seg::num(k) }); p.barra(19.0, 37.0, 142.0, 1.0, 0.0, rgb(k, 0.85)); }
        else { seg(p, &mes, 36.0, 32.0, 25.0, Esq, &Seg::let14(k)); seg(p, &ano, 404.0, 32.0, 25.0, Dir, &Seg::num(k)); p.barra(34.0, 68.0, 372.0, 2.0, 0.0, rgb(k, 0.85)); }
        for (i, d) in ["D", "S", "T", "Q", "Q", "S", "S"].iter().enumerate() { letra(p, d, x0 + i as f32 * passo, let_y, let_t, Semi, Meio, k, 0.9, 0.0); }
        for i in 0..42 {
            let d = i - primeiro + 1; let (x, y) = (x0 + (i % 7) as f32 * passo, y0 + (i / 7) as f32 * alt); let s = if d < 1 || d > n || !lig { "  ".to_string() } else { format!("{d:>2}") }; let hoje = lig && d == t.wDay as i32;
            if hoje { let (m, a) = if q { (10.0, 3.2) } else { (20.5, 5.0) }; p.barra(x - m, y - a, 2.0 * m, h + 2.0 * a, 2.5, rgb(k, 0.93)); }
            seg(p, &s, x, y, h, Meio, &Seg { fundo: if hoje { 0.09 } else { 0.05 }, sombra: !hoje && !q, ar: if q { 0.24 } else { 0.20 }, ..Seg::num(if hoje { TELAS[z.tela][0] } else { k }) });
        }
        brilho(p, tela[0], tela[1], tela[2], tela[3], z.reflexo);
    });
}

// ---------- desempenho ----------
/// O que um mostrador diz: posição do ponteiro, divisões, números, alerta, valor, nome e unidade.
struct Mostra { v: Option<f32>, cor: Tom, n: u32, sub: u32, nums: &'static [&'static str], alerta: f32, val: String, nome: String, uni: String }
const DEZ: [&str; 11] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10"];
const CEM: [&str; 5] = ["0", "25", "50", "75", "100"];
fn mostra(qual: usize, disco_l: u8, r: f32, s: &Sis, c: &Config, z: &Luzes) -> Mostra {
    let por = |f: f32| format!("{:.0}%", f * 100.0); let mini = r < 56.0;
    match qual {
        PROC => { let g = s.cpu_c.filter(|_| c.ger[GRAUS] == 1); let grande = r > 80.0; Mostra { v: Some(s.cpu), cor: z.proc, n: 10, sub: if grande { 5 } else { 2 }, nums: &DEZ, alerta: 8.5, val: por(s.cpu), nome: if r > 100.0 { "CPU × 10" } else { "CPU" }.into(), uni: g.map_or("em uso".into(), |g| format!("{g:.0} °C")) } }
        MEMO => Mostra { v: Some(s.ram), cor: z.memo, n: 4, sub: 5, nums: &CEM, alerta: 3.6, val: por(s.ram), nome: "RAM".into(), uni: de_ram(s) },
        VIDEO => match (s.gpu_c.filter(|_| c.ger[GRAUS] == 1), s.gpu) {
            (Some(g), u) => Mostra { v: Some((g - 30.0) / 80.0), cor: z.video, n: 4, sub: 5, nums: &["30", "50", "70", "90", "110"], alerta: 3.2, val: format!("{g:.0}°"), nome: "GPU".into(), uni: u.map_or(String::new(), |u| format!("{} em uso", por(u))) },
            (None, u) => Mostra { v: u, cor: z.video, n: 4, sub: 5, nums: &CEM, alerta: 3.6, val: u.map_or("–".into(), por), nome: "GPU".into(), uni: "em uso".into() } },
        _ => { let d = s.discos.iter().find(|d| d.letra == disco_l).filter(|d| d.la); Mostra { v: d.map(|d| d.uso), cor: z.disco, n: 4, sub: if mini { 2 } else { 5 }, nums: if mini { &[] } else { &["0", "", "½", "", "1"] }, alerta: 3.6, val: d.map_or("–".into(), |d| gigas(d.livre_gb)), nome: format!("{}:", disco_l as char), uni: if d.is_some() { "livres" } else { "desligado" }.into() } }
    }
}
/// No 1×1 aparece uma medida por vez; o clique passa para a próxima.
fn medida_atual(c: &Config) -> Option<(usize, u8)> { let mut v: Vec<(usize, u8)> = [PROC, VIDEO, MEMO].into_iter().filter(|k| c.ger[*k] == 1).map(|k| (k, 0)).collect(); v.extend(discos(c).map(|d| (NG, d))); (!v.is_empty()).then(|| v[c.ger[MOSTRADOR] as usize % v.len()]) }
fn no_sistema(c: &Config) -> Vec<(usize, u8, f32, f32, f32)> { if c.quadrado(SISTEMA) { medida_atual(c).map(|(k, d)| (k, d, 90.0, 90.0, 84.0)).into_iter().collect() } else { postos(c).0 } }
/// Uma peça só com uma mensagem na tela.
fn recado(p: &mut Pincel, l: f32, a: f32, linhas: &[&str], z: &Luzes) { corpo(p, 0.0, 0.0, l, a, 11.0); let k = lcd(p, 11.0, 11.0, l - 22.0, a - 22.0, z); let n = linhas.len() as f32; for (i, s) in linhas.iter().enumerate() { letra(p, s, l / 2.0, a / 2.0 + 5.0 + (i as f32 - (n - 1.0) / 2.0) * 18.0, 14.0, Semi, Meio, k, 0.93, l - 36.0); } brilho(p, 11.0, 11.0, l - 22.0, a - 22.0, z.reflexo); }
pub fn sistema(p: &mut Pincel, s: &Sis, c: &Config, lig: bool) {
    p.placa = true; let z = luzes(c, lig); let v = no_sistema(c); let (l, a) = crate::widgets::tam(SISTEMA, c); if v.is_empty() { return if c.quadrado(SISTEMA) { recado(p, l, a, &["Escolha o que", "mostrar"], &z) } else { recado(p, l, a, &["Escolha o que mostrar em Personalizar"], &z) }; }
    for (qual, d, x, y, r) in v { let m = mostra(qual, d, r, s, c, &z); let f = Face { x, y, r, cor: m.cor, de: GIRO.0, ate: GIRO.1, n: m.n, sub: m.sub, nums: m.nums, alerta: m.alerta }; f.poe(p, &z); f.escreve(p, &z, &m.val, &m.nome, &m.uni); }
}

// ---------- limites de IA ----------
/// Quanto resta no tanque e a luz da bomba: apagada (0), vai acabar antes de renovar (1) ou acabou (2).
fn resta(i: &Ia) -> (Option<f32>, u8) { let u = i.anel.iter().flatten().copied().reduce(f32::max); (u.map(|u| 1.0 - u), if i.legenda != "contexto" && u.is_some_and(|u| u >= 0.995) { 2 } else if i.alerta.contains(&true) { 1 } else { 0 }) }
fn bomba(p: &mut Pincel, x: f32, y: f32, k: f32, nivel: u8, z: &Luzes) {
    let cor = match nivel { _ if !z.lig => [0x3a352c, 0], 1 => AMBAR, 2 => VERMELHO, _ => [0x3a352c, 0] };
    em(p, x, y, k, |p| luz(p, [0.0, 0.0, 24.0, 21.0], 3.4, if nivel > 0 && z.lig { 1.1 * z.forca } else { 0.0 }, |p| {
        let c = rgb(cor[0], 1.0); p.barra(0.0, 0.0, 13.0, 20.0, 2.0, c); p.barra(3.0, 3.0, 7.0, 6.0, 0.0, rgb(0x0b0a09, 1.0));
        for w in [(13.0, 10.0), (18.0, 10.0), (18.0, 17.0), (19.2, 19.2), (21.8, 19.2), (23.0, 17.0), (23.0, 5.0), (19.0, 1.0)].windows(2) { p.risco(w[0].0, w[0].1, w[1].0, w[1].1, 1.0, c); }
    }));
}
/// O tanque de uma IA: `x`, `y` e `r` são o centro e o raio.
fn tanque(p: &mut Pincel, x: f32, y: f32, r: f32, i: &Ia, k: usize, l: &Leitura, z: &Luzes) {
    let f = Face { x, y, r, cor: z.proc, de: TANQUE_G.0, ate: TANQUE_G.1, n: 4, sub: 4, nums: &["E", "", "½", "", "F"], alerta: 99.0 }; f.poe(p, z); let (q, h) = (r / 140.0, if z.lig { z.forca } else { 0.0 }); let (nivel, tem) = { let (v, n) = resta(i); (n, v.is_some()) };
    luz(p, [x - r, y - r, 2.0 * r, r], r * 0.04, 0.9 * h, |p| arco(p, x, y, r * 0.95, r * 0.036, TANQUE_G.0, TANQUE_G.0 + 136.0 * 0.14, rgb(if z.lig { z.tom(0xe8220f) } else { 0x3a1712 }, 1.0)));
    let topo = 26.0 * q; p.forma(x, y, r, r, rgb(0x070706, 1.0), |a, b| (a.hypot(b) - r * 0.985).max(topo - b)); p.forma(x, y, r, r, rgb(z.proc[0], 0.22), |a, b| (a.hypot(b) - r * 0.985).max(topo - b).max(b - topo - 1.0));
    bomba(p, x + 48.0 * q, y - 12.0 * q, 1.05 * q, nivel, z); let nome = z.tom(if z.lig { [0xffc87a, 0xff8a70, 0x9dffc0, 0xfff1d8][[AMBAR, VERMELHO, VERDE, BRANCO].iter().position(|t| *t == z.proc).unwrap_or(0)] } else { APAGADO });
    aceso(p, NOMES_IA[k], x, y + 55.0 * q, 22.0 * q, Semi, nome, 0.5 * h, 0.0);
    if k == 0 && tem {      // hodômetro: milhares de tokens de hoje
        let d: Vec<char> = format!("{:06}", l.mil.min(999_999)).chars().collect(); let fundo = if z.lig { 1.0 } else { 0.45 };
        for (n, d) in d.iter().enumerate() {
            let a = x + (-79.0 + n as f32 * 26.6) * q; let claro = n == 5; let (w, g) = (24.5 * q, 32.0 * q); let y = y + 66.0 * q; let meio = if claro { 0xefe6d2 } else { 0x34312d };
            p.forma_cor(a + w / 2.0, y + g / 2.0, w / 2.0, g / 2.0, |u, v| { let t = (v / g).abs() * 2.0; let c = mescla(meio, 0x050505, t); (ret(u, v, w / 2.0, g / 2.0, 1.6), [c[0] * fundo, c[1] * fundo, c[2] * fundo, 1.0]) }); letra(p, d.encode_utf8(&mut [0; 4]), a + w / 2.0, y + 24.4 * q, 24.0 * q, Normal, Meio, if claro { 0x191713 } else { 0xf4efe2 }, fundo, 0.0);
        }
        letra(p, "mil tokens hoje", x, y + 117.0 * q, (16.0 * q).max(10.0), Normal, Meio, 0xb5ad9c, fundo, 0.0);
    } else {
        let t = if i.entrar { "ver limite" } else { i.centro.as_str() }; aceso(p, t, x, y + 90.0 * q, 34.0 * q, Semi, if z.lig { z.tom(0xfff1d8) } else { APAGADO }, 0.4 * h, 150.0 * q);
        let s = if i.entrar { "clique aqui" } else if tem && i.legenda != "contexto" { "no tanque" } else { i.legenda }; letra(p, s, x, y + 114.0 * q, (16.0 * q).max(10.0), Normal, Meio, 0xb5ad9c, if z.lig { 1.0 } else { 0.4 }, 0.0);
    }
}
/// "renova sáb 17:13" vira ("RENOVA", "SAB 17:13").
fn prazo(s: &str) -> Option<(String, String)> { let (a, b) = s.trim().split_once(' ')?; let b = visor_de(b.trim_start_matches("às ").trim_start_matches("volta ").trim_start_matches("às "))?; let a = a.trim_end_matches(','); Some((if a == "acabou" { "VOLTA".into() } else { a.to_uppercase() }, b)) }
/// O computador de bordo: as duas janelas de uso e quando renovam (ou quando acabam, nesse ritmo).
fn bordo(p: &mut Pincel, y: f32, i: &Ia, z: &Luzes) {
    let [bx, by, bl, ba] = BORDO; let y = y + by; corpo(p, bx, y, bl, ba, 11.0); let (x, y0, l, a) = (bx + 10.0, y + 10.0, bl - 20.0, ba - 34.0); let k = lcd(p, x, y0, l, a, z); let vis = |s: &str| if z.lig { s.to_string() } else { apagado(s) }; let tinta = if z.lig { 0.93 } else { 0.2 };
    // o que ela está fazendo; esperando a pessoa, a faixa fica invertida
    let chama = i.modo == Modo::Espera && z.lig; let est = i.estado.to_uppercase(); let ctx = i.linhas.iter().find(|l| l.nome == "Contexto" && l.valor != "–"); if chama { p.barra(x + 5.0, y0 + 5.0, l - 10.0, 17.0, 2.0, rgb(k, 0.93)); }
    let w = ctx.map_or(0.0, |c| letra(p, &format!("CTX {}", c.valor), x + l - 8.0, y0 + 17.2, 9.7, Semi, Dir, if chama { TELAS[z.tela][0] } else { k }, tinta, 0.0) + 5.0); letra(p, &est, x + 8.0, y0 + 17.2, 9.7, Semi, Esq, if chama { TELAS[z.tela][0] } else { k }, tinta, l - 16.0 - w);
    p.barra(x + 8.0, y0 + 25.5, l - 16.0, 1.0, 0.0, rgb(k, 0.55)); let meio = x + l / 2.0 + 3.0; let js: Vec<_> = i.linhas.iter().filter(|l| l.ponto < 2).take(2).collect(); let pressa = js.iter().find(|l| l.alerta).filter(|l| l.lado.contains(" · "));
    for (n, j) in js.iter().enumerate() {
        let x = if n == 0 { x + 9.0 } else { meio }; letra(p, &j.nome.to_uppercase(), x, y0 + 40.0, 11.0, Semi, Esq, k, tinta, 0.0); let v = if j.valor == "–" { "--%".into() } else { format!("{:>3}", j.valor) }; seg(p, &vis(&v), x, y0 + 45.0, 27.0, Esq, &Seg::num(k));
        let pr = match pressa { Some(l) => l.lado.split(" · ").nth(n).and_then(prazo), None => prazo(&j.lado) }; if let Some((r, q)) = pr { letra(p, &r, x, y0 + 92.0, 10.5, Semi, Esq, k, tinta, 0.0); let o = Seg { fundo: 0.045, peso: 0.12, ar: 0.21, ..Seg::let14(k) }; let h = (70.0 / o.mede(&q, 1.0)).min(13.0); seg(p, &vis(&q), x, y0 + 97.0 + (13.5 - h) / 2.0, h, Esq, &o); } else if !j.lado.is_empty() { letra(p, &j.lado.to_uppercase(), x, y0 + 105.0, 10.5, Semi, Esq, k, tinta, l / 2.0 - 8.0); }
    }
    p.barra(x + 8.0, y0 + 79.0, l - 16.0, 1.0, 0.0, rgb(k, 0.55)); brilho(p, x, y0, l, a, z.reflexo); marca(p, &i.plano.to_uppercase(), bx + 13.0, y + ba - 9.0, 11.0, Normal, FRACO, 0.8); for (n, c) in [AMBAR, VERDE].into_iter().enumerate() { let on = z.lig && if n == 0 { i.modo == Modo::Espera } else { i.modo == Modo::Trabalha }; let x = bx + bl - 18.0 - 14.0 * n as f32; luz(p, [x - 3.0, y + ba - 16.0, 6.0, 6.0], 2.2, if on { z.forca } else { 0.0 }, |p| p.circulo(x, y + ba - 13.0, 2.5, rgb(if on { c[0] } else { 0x2c2a26 }, 1.0))); }
}
fn saldo(p: &mut Pincel, x: f32, y: f32, l: f32, i: &Ia, z: &Luzes) {
    corpo(p, x, y, l, 60.0, 11.0); let k = lcd(p, x + 10.0, y + 10.0, l - 20.0, 40.0, z); letra(p, "DEEPSEEK", x + 20.0, y + 27.0, 11.5, Semi, Esq, k, 0.93, 0.0); letra(p, "SALDO", x + 20.0, y + 42.0, 11.0, Semi, Esq, k, 0.6, 0.0);
    let (t, h) = (if i.centro.is_empty() { &i.estado } else { &i.centro }, 21.0); match visor_de(t).filter(|_| !i.centro.is_empty()) { Some(t) => { let o = Seg::let14(k); let h = (250.0 / o.mede(&t, 1.0)).min(h); seg(p, &if z.lig { t } else { " ".repeat(10) }, x + l - 20.0, y + 30.0 - h / 2.0, h, Dir, &o); } None => { letra(p, t, x + l - 20.0, y + 35.0, 14.0, Semi, Dir, k, if z.lig { 0.93 } else { 0.0 }, l - 120.0); } } brilho(p, x + 10.0, y + 10.0, l - 20.0, 40.0, z.reflexo);
}
pub fn limites(p: &mut Pincel, s: &Leitura, c: &Config, lig: bool) {
    p.placa = true; let z = luzes(c, lig); let vazia = Ia::default(); let de = |k: usize| s.de(k).unwrap_or(&vazia); let (l, a) = crate::widgets::tam(CLAUDE, c);
    if c.quadrado(CLAUDE) { match tanque_atual(c) {
        None => recado(p, l, a, &["Escolha o que", "mostrar"], &z), Some(k) if k < NANEL => tanque(p, 90.0, 90.0, 84.0, de(k), k, s, &z),
        _ => { let i = de(DEEPSEEK); corpo(p, 0.0, 0.0, l, a, 11.0); let k = lcd(p, 10.0, 10.0, 160.0, 160.0, &z); letra(p, "DEEPSEEK", 90.0, 52.0, 16.0, Semi, Meio, k, 0.93, 0.0); letra(p, "SALDO", 90.0, 70.0, 12.0, Semi, Meio, k, 0.6, 0.0); p.barra(26.0, 84.0, 128.0, 1.0, 0.0, rgb(k, 0.55)); let t = if i.centro.is_empty() { &i.estado } else { &i.centro }; match visor_de(t).filter(|_| !i.centro.is_empty()) { Some(t) => { let o = Seg::let14(k); let h = (138.0 / o.mede(&t, 1.0)).min(24.0); seg(p, &if z.lig { t } else { "      ".into() }, 90.0, 118.0 - h / 2.0, h, Meio, &o); } None => { letra(p, t, 90.0, 122.0, 12.0, Semi, Meio, k, 0.93, 144.0); } } brilho(p, 10.0, 10.0, 160.0, 160.0, z.reflexo); }
    } return; }
    let b = tanques(c).0; if b.iter().all(Option::is_none) { return recado(p, l, a, &["Escolha o que mostrar em Personalizar"], &z); }
    for (k, y) in b.iter().enumerate() { let Some(y) = *y else { continue }; if k < NANEL { tanque(p, 92.0, y + 92.0, 85.0, de(k), k, s, &z); bordo(p, y, de(k), &z); } else { saldo(p, 0.0, y, l, de(k), &z); } }
}

// ---------- fone ----------
/// Quantos quadros tem a animação na tela de pontos.
pub const PULOS: f32 = 24.0;
/// Tela de pontos, como a dos sons de carro: a cena do fone em preto e branco, com meio-tom.
fn pontos(p: &mut Pincel, [x, y, l, a]: [f32; 4], t: f32, arco: bool, k: u32) {
    const G: f32 = 2.0; const B: [f32; 16] = [0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0]; let (w, h) = ((l / G) as usize, (a / G) as usize); let d = crate::estojo::desenha(t, [0.0; 3], arco, w, h, h as f32 / 6.3, false);
    let cheio = |i: i32, j: i32| i >= 0 && j >= 0 && i < w as i32 && j < h as i32 && d[(j as usize * w + i as usize) * 4 + 3] >= 128;
    for j in 0..h as i32 { for i in 0..w as i32 {
        let o = (j as usize * w + i as usize) * 4; let borda = cheio(i, j) && !(cheio(i - 1, j) && cheio(i + 1, j) && cheio(i, j - 1) && cheio(i, j + 1)); let claro = d[o + 1] as f32 / d[o + 3].max(1) as f32;
        let on = borda || cheio(i, j) && (0.93 - claro) * 1.9 > (B[(j as usize % 4) * 4 + i as usize % 4] + 0.5) / 16.0; if on { p.barra(x + i as f32 * G, y + j as f32 * G, G * 0.88, G * 0.88, 0.0, rgb(k, 0.90)); }
    } }
}
/// A carga em blocos de cristal; os apagados continuam aparecendo de leve.
fn pilha(p: &mut Pincel, x: f32, y: f32, l: f32, a: f32, n: usize, v: f32, k: u32) { let passo = l / n as f32; let on = (v * n as f32 - 0.04).ceil().max(0.0) as usize; for i in 0..n { p.barra(x + passo * i as f32, y, passo - 2.4, a, 0.0, rgb(k, if i < on { 0.92 } else { 0.08 })); } }
pub fn fone(p: &mut Pincel, f: &Fone, n: &Cena, c: &Config, lig: bool) {
    p.placa = true; let z = luzes(c, lig); let (l, a) = crate::widgets::tam(FONE, c); corpo(p, 0.0, 0.0, l, a, 11.0); let quad = c.quadrado(FONE); let v = if quad { [11.0, 11.0, 158.0, 158.0] } else { [13.0, 13.0, 354.0, 124.0] }; let k = lcd(p, v[0], v[1], v[2], v[3], &z);
    let t = (n.t * PULOS).round() / PULOS; let on = f.conectado; let nome = if f.nome.is_empty() { "Fone Bluetooth" } else { &f.nome }; let tinta = if lig { 0.93 } else { 0.0 };
    // o nome em segmentos, cortado se não couber; em letra comum se tiver algo que o visor não forma
    let titulo = |p: &mut Pincel, x: f32, y: f32, h: f32, l: f32, meio: bool| { let o = Seg { ar: 0.17, sombra: !quad, ..Seg::let14(k) }; match visor_de(nome) { Some(s) => { let cabem = ((l + h * o.ar) / (o.cel(h) + h * o.ar)) as usize; let s: String = s.chars().take(cabem).collect(); let s = s.trim_end(); let s = if lig { s.to_string() } else { " ".repeat(s.chars().count()) }; seg(p, &s, if meio { x + l / 2.0 } else { x }, y, h, if meio { Meio } else { Esq }, &o); } None => { letra(p, nome, if meio { x + l / 2.0 } else { x }, y + h * 0.95, h * 1.2, Semi, if meio { Meio } else { Esq }, k, tinta, l); } } };
    let num = |i: usize| (n.nivel[i].x.clamp(0.0, 1.0) * 100.0).round(); let fora = sem_fone(f); let andando = on && n.t < 0.62; let estado = if !on { fora[0].to_uppercase() } else if andando { "CONECTANDO".into() } else { "CONECTADO".into() }; let sinal = |p: &mut Pincel, s: &str, x: f32, y: f32, t: f32, lado: Lado, a: f32| { letra(p, s, x, y, t, Semi, lado, k, a * tinta, 0.0); };
    if quad {
        pontos(p, [20.0, 17.0, 140.0, 84.0], t, n.arco, k); titulo(p, 19.0, 107.0, 12.0, 142.0, true);
        if !on || andando || f.carga_geral().is_none() { sinal(p, &estado, 90.0, 141.0, 11.5, Meio, 0.93); if !on { sinal(p, &fora[1].to_uppercase(), 90.0, 157.0, 10.5, Meio, 0.6); } }
        else if f.lados() { let m: Vec<usize> = (0..3).filter(|i| f.partes[*i].is_some()).collect(); for (q, i) in m.iter().enumerate() { let x = 90.0 + (q as f32 - (m.len() as f32 - 1.0) / 2.0) * 48.0; sinal(p, ["ESQ", "DIR", "ESTOJO"][*i], x, 135.0, 9.5, Meio, 0.75); seg(p, &format!("{:.0}", num(i + 1)), x, 141.0, 19.0, Meio, &Seg { sombra: false, ..Seg::num(k) }); } }
        else { seg(p, &format!("{:.0}%", num(0)), 90.0, 127.0, 21.0, Meio, &Seg { sombra: false, ..Seg::num(k) }); pilha(p, 25.0, 154.0, 132.0, 8.0, 10, n.nivel[0].x, k); }
        brilho(p, v[0], v[1], v[2], v[3], z.reflexo); return;
    }
    pontos(p, [21.0, 19.0, 128.0, 112.0], t, n.arco, k); let x = 162.0; titulo(p, x, 24.0, 15.0, 196.0, false); sinal(p, &estado, x, 56.0, 11.5, Esq, 0.93); p.barra(x, 62.0, 196.0, 1.0, 0.0, rgb(k, 0.55));
    if !on { sinal(p, &fora[1].to_uppercase(), x, 80.0, 11.5, Esq, 0.7); if !f.nome.is_empty() { pilha(p, x, 112.0, 196.0, 14.0, 12, 0.0, k); } }
    else if f.lados() { for i in 0..3 { let x = x + 67.0 * i as f32; let s = f.partes[i].map_or("--".into(), |_| format!("{:.0}", num(i + 1))); sinal(p, ["ESQUERDO", "DIREITO", "ESTOJO"][i], x, 76.0, 10.0, Esq, 0.8); seg(p, &format!("{s:>3}"), x - 12.0, 82.0, 24.0, Esq, &Seg { fundo: 0.0, ..Seg::num(k) }); pilha(p, x, 114.0, 62.0, 11.0, 5, n.nivel[i + 1].x, k); } }
    else if f.geral.is_some() { seg(p, &format!("{:>3.0}", num(0)), x, 70.0, 36.0, Esq, &Seg::num(k)); letra(p, "%", x + 86.0, 106.0, 22.0, Semi, Esq, k, tinta, 0.0); if f.baixa() { sinal(p, "BATERIA FRACA", 358.0, 104.0, 10.5, Dir, 0.93); } pilha(p, x, 113.0, 196.0, 14.0, 12, n.nivel[0].x, k); }
    brilho(p, v[0], v[1], v[2], v[3], z.reflexo);
}

// ---------- som de carro ----------
/// Botões de cada formato, e onde ficam as barras: x, base, quantas, passo e altura do degrau.
type Teclas = Vec<(Acao, [f32; 4])>;
fn teclas(c: &Config) -> Teclas {
    use Acao::*; if c.quadrado(MUSICA) { return vec![(Anterior, [11.0, 127.0, 44.0, 41.0]), (Toca, [60.0, 127.0, 60.0, 41.0]), (Proxima, [125.0, 127.0, 44.0, 41.0])]; }
    match c.e(PLAYER) {
        0 => vec![(Anterior, [156.0, 118.0, 74.0, 30.0]), (Toca, [237.0, 118.0, 104.0, 30.0]), (Proxima, [348.0, 118.0, 74.0, 30.0]), (Repete, [431.0, 118.0, 60.0, 30.0]), (Mistura, [498.0, 118.0, 60.0, 30.0])],
        1 => vec![(Anterior, [12.0, 68.0, 76.0, 27.0]), (Toca, [93.0, 68.0, 88.0, 27.0]), (Proxima, [186.0, 68.0, 76.0, 27.0]), (Repete, [269.0, 68.0, 47.0, 27.0]), (Mistura, [321.0, 68.0, 47.0, 27.0])],
        _ => vec![(Anterior, [14.0, 296.0, 62.0, 40.0]), (Toca, [82.0, 296.0, 84.0, 40.0]), (Proxima, [172.0, 296.0, 62.0, 40.0])] }
}
/// O botão de volume: centro e raio.
pub const VOLUME: [f32; 3] = [80.0, 84.0, 45.0];
pub fn tem_volume(c: &Config) -> bool { c.carro() && c.e(PLAYER) == 0 && !c.quadrado(MUSICA) }
/// x, base, passo e altura do degrau; quantas barras e quantos degraus.
pub fn barras(c: &Config) -> ([f32; 4], usize, usize) { if c.quadrado(MUSICA) { ([20.0, 107.0, 7.0, 4.1], 20, 11) } else { match c.e(PLAYER) { 0 => ([392.0, 101.0, 7.1, 5.1], 22, 12), 1 => ([266.0, 52.0, 7.0, 3.5], 13, 10), _ => ([24.0, 272.0, 9.1, 3.2], 22, 5) } } }
/// O botão em (x, y), em unidades do widget.
pub fn acao(i: usize, c: &Config, x: f32, y: f32) -> Option<Acao> {
    let em = |r: &[f32; 4]| x >= r[0] - 2.0 && x < r[0] + r[2] + 2.0 && y >= r[1] - 2.0 && y < r[1] + r[3] + 2.0;
    match i { MUSICA => if tem_volume(c) && (x - VOLUME[0]).hypot(y - VOLUME[1]) < VOLUME[2] + 8.0 { Some(Acao::Volume) } else { teclas(c).iter().find(|t| em(&t.1)).map(|t| t.0) }, SISTEMA if c.quadrado(i) && medidas_total(c) > 1 => Some(Acao::Troca), CLAUDE if c.quadrado(i) && ia::ias(c).count() > 1 => Some(Acao::Troca), _ => None }
}
fn medidas_total(c: &Config) -> usize { c.ger[PROC] as usize + c.ger[VIDEO] as usize + c.ger[MEMO] as usize + discos(c).count() }
/// Passa o 1×1 para a próxima medida ou para a próxima IA.
pub fn troca(i: usize, c: &mut Config) { let (k, n) = if i == SISTEMA { (MOSTRADOR, medidas_total(c)) } else { (TANQUE, ia::ias(c).count()) }; if n > 0 { c.ger[k] = ((c.ger[k] as usize % n + 1) % n) as u8; } }

/// Desde quando esta música está no visor: o letreiro espera um pouco antes de andar.
static LETREIRO: Mutex<Option<(String, Instant)>> = Mutex::new(None);
/// O pedaço de `s` que aparece agora em `cabem` letras: parado por 3 s, depois uma letra por vez, até dar a volta.
fn janela(s: &str, cabem: usize, passo: usize) -> String { let n = s.chars().count(); if n <= cabem { return s.to_string(); } let v: Vec<char> = s.chars().chain("   ".chars()).collect(); let k = passo % (v.len() + 11); let k = k.saturating_sub(11).min(v.len()); (0..cabem).map(|i| v[(k + i) % v.len()]).collect() }
/// Em que passo está o letreiro (0 = parado); muda umas quatro vezes por segundo só se o título não couber.
pub fn letreiro(t: &Tocando, c: &Config) -> usize { let (h, l) = titulo(c); let o = Seg::verde(0, true, 0.0); let cabe = |s: &str| visor_de(s).is_none_or(|s| o.mede(&s, h) <= l); if !t.ativo || cabe(&t.titulo) { return 0; } let mut m = LETREIRO.lock().unwrap(); if m.as_ref().is_none_or(|m| m.0 != t.titulo) { *m = Some((t.titulo.clone(), Instant::now())); } if demo() { 0 } else { (m.as_ref().unwrap().1.elapsed().as_millis() / 270) as usize } }
/// Altura da letra do título e a largura que ele tem.
fn titulo(c: &Config) -> (f32, f32) { if c.quadrado(MUSICA) { (12.5, 142.0) } else { match c.e(PLAYER) { 0 => (17.0, 212.0), 1 => (14.0, 236.0), _ => (15.0, 200.0) } } }
fn verde_ou_letra(p: &mut Pincel, s: &str, x: f32, y: f32, h: f32, l: f32, cor: u32, passo: usize, z: &Luzes) {
    let forca = z.forca; let o = Seg::verde(z.tom(cor), true, forca); let cabem = ((l + h * o.ar) / (o.cel(h) + h * o.ar)) as usize;
    match visor_de(s) { _ if !z.lig => { seg(p, &" ".repeat(cabem), x, y, h, Esq, &o); } Some(s) => { let s = if o.mede(&s, h) <= l { s } else { janela(&s, cabem, passo) }; let sobra = ((l - o.mede(&s, h)) / (o.cel(h) + h * o.ar)).max(0.0) as usize; seg(p, &(s + &" ".repeat(sobra)), x, y, h, Esq, &o); }
        None => luz(p, [x, y - h * 0.3, l, h * 1.6], h * 0.13, 0.7 * forca, |p| { letra(p, s, x, y + h * 0.95, h * 1.25, Normal, Esq, z.tom(cor), 1.0, l); }) }      // japonês, russo...: o visor não tem essas letras
}
/// Visor do som: vidro quase preto, por trás das letras verdes.
fn visor(p: &mut Pincel, x: f32, y: f32, l: f32, a: f32) { p.barra(x - 1.6, y - 1.6, l + 3.2, a + 3.2, 6.6, rgb(0, 1.0)); chapa(p, x, y, l, a, 5.0, 0x060906, 0x0b110c); p.barra(x, y + a + 1.6, l, 0.8, 0.4, rgb(0xfff5e1, 0.09)); }
/// O botão giratório: marcas acesas até o volume, borda serrilhada e topo de alumínio escovado.
fn volume(p: &mut Pincel, v: f32, baixo: bool, z: &Luzes) {
    let [x, y, r] = VOLUME; let (de, ate) = (135.0f32, 405.0f32); let g = de + (ate - de) * v.clamp(0.0, 1.0); arco(p, x, y, r + 7.0, 2.2, de, ate, rgb(0x33261a, 1.0)); let cor = if z.proc == BRANCO { AMBAR } else { z.proc };
    if z.lig && v > 0.004 { luz(p, [x - r - 9.0, y - r - 9.0, 2.0 * r + 18.0, 2.0 * r + 18.0], 3.4, 0.95 * z.forca, |p| arco(p, x, y, r + 7.0, 2.4, de, g, rgb(z.tom(cor[0]), 1.0))); }
    for (d, k) in [(7.0, 0.20), (4.0, 0.25), (1.5, 0.30)] { p.circulo(x, y + d * 0.9, r + d * 0.35, rgb(0, k)); }
    p.forma_cor(x, y, r, r, |a, b| {
        let q = a.hypot(b); let ang = b.atan2(a); let f = q / r; let c = if f > 0.86 { let s = ((ang - g.to_radians()) * 36.0).cos() * 0.5 + 0.5; let k = 0.07 + 0.13 * s; [k * 1.02, k, k * 0.95] }
            else { let w = (ang * 4.0 - 1.1).cos() * 0.5 + 0.5; let fio = ((q * 3.1).sin() * 0.5 + 0.5) * 0.035; let k = if baixo { 0.85 } else { 1.0 }; let v = (0.10 + 0.24 * w.powf(1.5) + fio) * k * if f > 0.80 { 1.0 - (f - 0.80) * 6.0 } else { 1.0 }; [v * 1.02, v, v * 0.94] }; (q - r, [c[0], c[1], c[2], 1.0]) });
    let (s, c) = g.to_radians().sin_cos(); luz(p, [x - r, y - r, 2.0 * r, 2.0 * r], 2.2, if z.lig { 0.8 * z.forca } else { 0.0 }, |p| p.risco(x + c * r * 0.52, y + s * r * 0.52, x + c * r * 0.76, y + s * r * 0.76, 1.6, rgb(if z.lig { z.tom(0xffc06a) } else { 0x57524a }, 1.0)));
}
pub fn musica(p: &mut Pincel, t: &Tocando, c: &Config, vol: Option<f32>, girando: bool, lig: bool) {
    p.placa = true; let z = luzes(c, lig); let (l, a) = crate::widgets::tam(MUSICA, c); corpo(p, 0.0, 0.0, l, a, 11.0); let q = c.quadrado(MUSICA); let e = c.e(PLAYER); let passo = letreiro(t, c);
    let (ti, ar) = if t.ativo { (t.titulo.as_str(), t.artista.as_str()) } else { ("SEM DISCO", "DÊ PLAY EM QUALQUER APP") }; let dito; let ti = match vol { Some(v) if girando => { dito = format!("VOLUME {:.0}", v * 100.0); dito.as_str() } _ => ti };
    let (c1, c2, c3) = (0x7dffab, 0x48d67d, 0x3fb56c); let (h, larg) = titulo(c); let tem = t.ativo && t.dur > 0.0; let min = |s: f32| { let s = s.max(0.0) as u32; format!("{}:{:02}", s / 60, s % 60) }; let v7 = |cor: u32| Seg::verde(z.tom(cor), false, z.forca); let apaga = |s: String| if lig { s } else { apagado(&s) };
    if q { visor(p, 11.0, 11.0, 158.0, 105.0); verde_ou_letra(p, ti, 19.0, 19.0, h, larg, c1, passo, &z); verde_ou_letra(p, ar, 19.0, 38.0, 9.5, larg, c2, 0, &z); }
    else { match e {
        0 => {
            p.barra(156.0, 11.0, 402.0, 7.0, 3.5, rgb(0, 1.0)); p.barra(159.0, 17.4, 396.0, 0.8, 0.4, rgb(0xffffff, 0.12)); marca(p, "GOTA", 22.0, 24.5, 13.0, Semi, CREME, 2.4); volume(p, vol.unwrap_or(0.0), girando, &z);
            visor(p, 156.0, 27.0, 402.0, 82.0); verde_ou_letra(p, ti, 168.0, 37.0, h, larg, c1, passo, &z); verde_ou_letra(p, ar, 168.0, 62.0, 11.0, larg, c2, 0, &z); marca(p, "FAIXA", 168.0, 100.5, 10.0, Semi, z.tom(c3), 0.4); seg(p, &apaga(if t.faixa > 0 { format!("{:02}", t.faixa % 100) } else { "--".into() }), 202.0, 87.0, 13.5, Esq, &v7(c2));
            seg(p, &apaga(if tem { format!("{:>5}", min(t.agora())) } else { "--:--".into() }), 234.0, 84.0, 16.5, Esq, &v7(c1)); seg(p, &apaga(if tem { format!("{:>5}", min(t.dur)) } else { "--:--".into() }), 300.0, 88.5, 12.0, Esq, &v7(c3));
        }
        1 => { visor(p, 12.0, 12.0, 356.0, 46.0); verde_ou_letra(p, ti, 21.0, 19.0, h, larg, c1, passo, &z); verde_ou_letra(p, ar, 21.0, 40.5, 10.0, 176.0, c2, 0, &z); seg(p, &apaga(if tem { format!("{:>5}", min(t.agora())) } else { "--:--".into() }), 254.0, 39.5, 11.5, Dir, &v7(c1)); }
        _ => { visor(p, 14.0, 14.0, 220.0, 268.0); capa(p, t, 28.0, 22.0, 192.0, &z); verde_ou_letra(p, ti, 24.0, 222.0, h, larg, c1, passo, &z); verde_ou_letra(p, ar, 24.0, 243.0, 10.0, 146.0, c2, 0, &z); seg(p, &apaga(if tem { format!("{:>5}", min(t.agora())) } else { "--:--".into() }), 224.0, 242.0, 11.5, Dir, &v7(c1)); }
    } }
    let k = if q { 0.95 } else if e == 2 { 1.1 } else { 0.92 };
    for (n, r) in teclas(c) {
        let baixo = apertado(MUSICA, n); let (x, y) = tecla(p, r, baixo); let cor = if t.ativo && lig { [z.tom(0xffb04a), 0] } else { [0x5a5145, 0] }; let f = if t.ativo && lig { z.forca } else { 0.0 };
        match n { Acao::Anterior => sinal(p, x, y, k, -1, cor, f), Acao::Proxima => sinal(p, x, y, k, 1, cor, f), Acao::Toca => sinal(p, x, y, k, if t.tocando { 2 } else { 0 }, cor, f),
            _ => { let (s, on, pode) = if n == Acao::Repete { (if t.repete == 1 { "RPT 1" } else { "RPT" }, t.repete > 0, t.pode[0]) } else { ("RDM", t.mistura, t.pode[1]) }; let on = on && lig; let cor = if on { z.tom(0x7dffab) } else if pode && t.ativo && lig { z.tom(0xc98a3c) } else { 0x4a4439 }; luz(p, [x - r[2] / 2.0, y - 8.0, r[2], 16.0], 2.4, if on { z.forca } else { 0.0 }, |p| { letra(p, s, x, y + 4.6, 12.5, Semi, Meio, cor, 1.0, r[2] - 4.0); }); } }
    }
}
/// A capa do disco no visor, em pontos verdes.
fn capa(p: &mut Pincel, t: &Tocando, x: f32, y: f32, l: f32, z: &Luzes) {
    const M: usize = 64; let passo = l / M as f32; let e = p.e; let verde = rgb(0x7dffab, 1.0); let mut g = [0f32; M * M];
    if t.capa.len() == CAPA * CAPA * 4 { let k = CAPA / M; for (i, v) in g.iter_mut().enumerate() { let (a, b) = (i % M * k, i / M * k); let mut s = 0u32; for j in 0..k { for i in 0..k { let q = &t.capa[((b + j) * CAPA + a + i) * 4..]; s += q[0] as u32 * 29 + q[1] as u32 * 150 + q[2] as u32 * 77; } } *v = s as f32 / (k * k * 256 * 255) as f32; } }
    else { for (i, v) in g.iter_mut().enumerate() { let (a, b) = ((i % M) as f32 - 31.5, (i / M) as f32 - 31.5); let q = a.hypot(b); *v = if q < 29.0 && q > 9.0 { 0.32 + 0.30 * (b.atan2(a) * 2.0 + 0.6).cos().powi(8) } else if q < 7.0 && q > 3.0 { 0.55 } else { 0.0 }; } }
    let (lo, hi) = g.iter().fold((1.0f32, 0.0f32), |m, v| (m.0.min(*v), m.1.max(*v))); let faixa = (hi - lo).max(0.15); let forca = if z.lig { z.forca.min(1.2) } else { 0.0 };
    for j in 0..(l * e) as i32 { for i in 0..(l * e) as i32 { let (u, v) = ((i as f32 + 0.5) / e / passo, (j as f32 + 0.5) / e / passo); let k = (v as usize).min(M - 1) * M + (u as usize).min(M - 1); let n = ((g[k] - lo) / faixa).clamp(0.0, 1.0).powf(1.15); let grade = ((u.fract() - 0.5).abs().max((v.fract() - 0.5).abs()) * 2.0 - 0.78) / 0.22; let c = 1.0 - 0.72 * grade.clamp(0.0, 1.0); p.poe((x * e) as i32 + i, (y * e) as i32 + j, verde, (0.045 + 0.90 * n * forca).min(1.0) * c); } }
}

// ---------- ponteiros ----------
/// Os ponteiros de um widget, para o shader. `c` diz onde ficam; os dados dizem para onde apontam.
pub fn ponteiros(i: usize, c: &Config, s: &Sis, l: &Leitura, t: &SYSTEMTIME) -> Vec<Ponteiro> {
    let z = luzes(c, true); let base = Ponteiro { x: 0.0, y: 0.0, r: 1.0, v: 0.0, de: GIRO.0, ate: GIRO.1, comp: 0.84, larg: 1.0, cor: 0, fim: true, tanque: false, alerta: 9.0 };
    match i {
        RELOGIO if c.e(ROSTO) == 2 => { let (h, m, s) = (t.wHour as f32, t.wMinute as f32, t.wSecond as f32); let b = Ponteiro { x: 112.0, y: 112.0, r: 104.0, de: -90.0, ate: 270.0, fim: false, cor: 1, ..base }; let seg = z.agulha(BRANCO); vec![Ponteiro { v: (h + m / 60.0) / 12.0, larg: 2.0, comp: 0.5, ..b }, Ponteiro { v: (m + s / 60.0) / 60.0, larg: 1.4, comp: 0.76, ..b }, Ponteiro { v: s / 60.0, larg: 0.7, cor: seg, fim: true, ..b }] }
        SISTEMA => no_sistema(c).into_iter().map(|(q, d, x, y, r)| { let m = mostra(q, d, r, s, c, &z); Ponteiro { x, y, r, v: m.v.unwrap_or(0.0).clamp(0.0, 1.0), cor: z.agulha(m.cor), alerta: m.alerta / m.n as f32, larg: if r < 60.0 { 1.4 } else { 1.0 }, ..base } }).collect(),
        CLAUDE => { let vazia = Ia::default(); let b = Ponteiro { de: TANQUE_G.0, ate: TANQUE_G.1, tanque: true, cor: z.agulha(z.proc), ..base }; let v: Vec<(usize, f32, f32, f32)> = if c.quadrado(i) { tanque_atual(c).filter(|k| *k < NANEL).map(|k| (k, 90.0, 90.0, 84.0)).into_iter().collect() } else { tanques(c).0.iter().take(NANEL).enumerate().filter_map(|(k, y)| y.map(|y| (k, 92.0, y + 92.0, 85.0))).collect() }; v.into_iter().map(|(k, x, y, r)| Ponteiro { x, y, r, v: resta(l.de(k).unwrap_or(&vazia)).0.unwrap_or(0.0), ..b }).collect() }
        _ => vec![],
    }
}
// ---------- o próprio app ----------
/// Ponteiro, miolo e reflexo desenhados aqui mesmo, para prévias e avisos (nos widgets quem faz isso é o shader). `x`, `y` e `r` são do mostrador.
pub fn ponteiro(p: &mut Pincel, x: f32, y: f32, r: f32, g: f32, comp: f32, larg: f32, cor: usize, fim: Option<f32>) {
    let t = TONS[cor]; let (s, c) = g.to_radians().sin_cos(); let (a0, a1) = (-r * 0.2, r * comp); let m = (a0 + a1) / 2.0; let (hx, hy) = ((a1 - a0) / 2.0, r * 0.026 * larg);
    luz(p, [x - r, y - r, 2.0 * r, 2.0 * r], (r * 0.055).max(0.8), 0.9, |p| p.forma_cor(x + c * m, y + s * m, c.abs() * hx + s.abs() * hy + 1.0, s.abs() * hx + c.abs() * hy + 1.0, |a, b| { let (u, v) = (a * c + b * s, b * c - a * s); let k = (u / hx + 1.0) / 2.0; let q = mescla(t[1], t[0], k * 1.1); ((v.abs() - hy * (1.0 - 0.68 * k)).max(u.abs() - hx), [q[0], q[1], q[2], 1.0]) }));
    let Some(reflexo) = fim else { return }; let q = r * 0.115; p.circulo(x, y, q + r * 0.03, rgb(0, 0.45)); p.forma_cor(x, y, q, q, |a, b| { let k = (a + r * 0.04).hypot(b + r * 0.05) / (r * 0.13); let c = if k < 0.6 { mescla(0x4a4743, 0x1b1a19, k / 0.6) } else { mescla(0x1b1a19, 0x080808, (k - 0.6) / 0.4) }; (a.hypot(b) - q, [c[0], c[1], c[2], 1.0]) });
    p.forma_cor(x, y, r, r, |a, b| { let (u, v) = (a + r * 0.1, b + r * 0.72); let w = (u * 0.984 - v * 0.179) / (r * 1.02); let z = (u * 0.179 + v * 0.984) / (r * 0.62); ((a.hypot(b) - r * 0.99).max((w.hypot(z) - 1.0) * r * 0.62), [1.0, 0.98, 0.93, 0.17 * reflexo * (1.0 - (b + r) / (r * 1.1)).clamp(0.0, 1.0)]) });
}
/// Um conta-giros pronto, com o ponteiro em `v` (0 a 1).
pub fn giros(p: &mut Pincel, x: f32, y: f32, r: f32, c: &Config, val: &str, nome: &str, v: Option<f32>) {
    let z = luzes(c, true); let f = Face { x, y, r, cor: z.proc, de: GIRO.0, ate: GIRO.1, n: if r < 40.0 { 4 } else { 10 }, sub: if r < 70.0 { 2 } else { 5 }, nums: if r < 40.0 { &[] } else { &DEZ }, alerta: if r < 40.0 { 3.4 } else { 8.5 } }; f.poe(p, &z); if r >= 40.0 { f.escreve(p, &z, val, nome, ""); }
    if let Some(v) = v { ponteiro(p, x, y, r, GIRO.0 + (GIRO.1 - GIRO.0) * v, 0.84, if r < 40.0 { 1.8 } else { 1.1 }, z.agulha(f.cor), Some(z.reflexo)); }
}
/// O relógio escolhido e um conta-giros, na prévia do Personalizar.
pub fn miniatura(p: &mut Pincel, cx: f32, cy: f32, t: &SYSTEMTIME, c: &Config) {
    let (l, a) = tam(RELOGIO, c); let k = (208.0 / l).min(104.0 / a); let x = cx - 74.0; let sombra = |p: &mut Pincel, hx: f32, hy: f32, x: f32, r: f32| p.forma_cor(x, cy + 6.0, hx + 18.0, hy + 18.0, |a, b| (-9.0, [0.0, 0.0, 0.0, 0.7 * (-ret(a, b, hx, hy, r).max(0.0) / 7.0).exp()]));
    if c.e(ROSTO) == 2 { sombra(p, 50.0, 50.0, x, 50.0); } else { sombra(p, l * k / 2.0, a * k / 2.0, x, 5.0); } em(p, x - l * k / 2.0, cy - a * k / 2.0, k, |p| { relogio(p, t, c, true); for q in ponteiros(RELOGIO, c, &Sis::default(), &Leitura::default(), t) { ponteiro(p, q.x, q.y, q.r, q.de + (q.ate - q.de) * q.v, q.comp, q.larg, q.cor, q.fim.then_some(luzes(c, true).reflexo)); } });
    sombra(p, 54.0, 54.0, cx + 112.0, 54.0); giros(p, cx + 112.0, cy, 54.0, c, "62%", "CPU", Some(0.62)); p.placa = true;
}
/// Desenho dos estilos nos cartões da aba Estilos.
pub fn icone(p: &mut Pincel, cx: f32, cy: f32, player: bool, i: u8, c: &Config) {
    let z = luzes(c, true); let tinta = TELAS[z.tela][2]; let tela = |p: &mut Pincel, x: f32, y: f32, l: f32, a: f32| { p.barra(x - 1.5, y - 1.5, l + 3.0, a + 3.0, 2.5, rgb(0x030303, 1.0)); chapa(p, x, y, l, a, 1.5, TELAS[z.tela][0], TELAS[z.tela][1]); }; let traco = Seg { fundo: 0.0, sombra: false, peso: 0.14, ..Seg::num(tinta) };
    match (player, i) {
        (false, 0) => { corpo(p, cx - 40.0, cy - 19.0, 80.0, 38.0, 4.0); tela(p, cx - 35.0, cy - 14.0, 70.0, 24.0); seg(p, "10:09", cx - 31.0, cy - 7.0, 14.0, Esq, &traco); seg(p, "32", cx + 31.0, cy, 7.0, Dir, &traco); p.barra(cx - 31.0, cy - 11.0, 30.0, 1.5, 0.0, rgb(tinta, 0.5)); }
        (false, 1) => { corpo(p, cx - 36.0, cy - 16.0, 72.0, 32.0, 4.0); tela(p, cx - 31.5, cy - 11.5, 63.0, 23.0); seg(p, "10:09", cx, cy - 7.5, 15.0, Meio, &traco); }
        (false, _) => { let f = Face { x: cx, y: cy, r: 22.0, cor: z.proc, de: -90.0, ate: 270.0, n: 12, sub: 1, nums: &[], alerta: 99.0 }; f.poe(p, &z); for (g, k) in [(215.0, 0.5), (-36.0, 0.78)] { ponteiro(p, cx, cy, 22.0, g, k, 2.4, 1, (k > 0.6).then_some(1.0)); } }
        (_, k) => {
            let (l, a) = [(84.0, 28.0), (70.0, 24.0), (32.0, 46.0)][k as usize]; corpo(p, cx - l / 2.0, cy - a / 2.0, l, a, 4.0); let (vx, vl, va) = match k { 0 => (cx - 17.0, 55.0, 14.0), 1 => (cx - 31.0, 62.0, 11.0), _ => (cx - 13.0, 26.0, 32.0) }; let vy = cy - a / 2.0 + 3.5; p.barra(vx, vy, vl, va, 1.5, rgb(0x060906, 1.0));
            if k == 0 { p.circulo(cx - 30.0, cy, 9.0, rgb(0x2b2927, 1.0)); arco(p, cx - 30.0, cy, 10.4, 1.4, 135.0, 300.0, rgb(z.proc[0], 1.0)); }
            if k == 2 { p.barra(cx - 9.0, vy + 3.0, 18.0, 18.0, 0.5, rgb(0x48d67d, 0.55)); p.circulo(cx, vy + 12.0, 5.5, rgb(0x7dffab, 0.8)); p.barra(cx - 9.0, vy + 25.0, 18.0, 2.4, 0.0, rgb(0x7dffab, 1.0)); }
            else { p.barra(vx + 3.0, vy + 3.0, vl * 0.42, 2.6, 0.0, rgb(0x7dffab, 1.0)); p.barra(vx + 3.0, vy + va - 4.6, vl * 0.26, 1.6, 0.0, rgb(0x48d67d, 1.0)); for (n, h) in [3.0, 6.0, 8.0, 5.0, 7.0, 4.0].iter().enumerate() { p.barra(vx + vl - 22.0 + 3.3 * n as f32, vy + va - 2.0 - h, 2.3, *h, 0.0, rgb(0x5df794, 1.0)); } }
            let n = if k == 0 { vx } else { vx + 1.0 }; let t = if k == 2 { 7.6 } else { vl / 3.0 - 1.0 }; for i in 0..3 { p.barra(n + i as f32 * (t + 1.6), cy + a / 2.0 - 7.0, t, 3.6, 1.0, rgb(0x3a3733, 1.0)); }
        }
    }
}
/// Uma luz para escolher: bolinha acesa; a mista tem as três cores.
pub fn bolinha(p: &mut Pincel, x: f32, y: f32, i: usize) {
    let r = 9.5; luz(p, [x - r, y - r, 2.0 * r, 2.0 * r], 3.0, 0.75, |p| if i > 0 { let c = [AMBAR, VERMELHO, VERDE, BRANCO][i - 1]; p.circulo(x, y, r, rgb(c[0], 1.0)); } else { for (n, c) in [AMBAR, VERDE, VERMELHO].iter().enumerate() { let g = (n as f32 * 120.0 - 30.0).to_radians(); p.forma(x, y, r, r, rgb(c[0], 1.0), |a, b| { let q = a.hypot(b); let d = (b.atan2(a) - g + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI; (q - r).max((d.abs() - 60f32.to_radians()) * q) }); } });
}
/// Uma tela para escolher, com o "88" aceso.
pub fn telinha(p: &mut Pincel, x: f32, y: f32, i: usize, c: &Config) { let z = Luzes { tela: i, ..luzes(c, true) }; let k = lcd(p, x - 27.0, y - 14.0, 54.0, 28.0, &z); seg(p, "88", x, y - 8.0, 16.0, Meio, &Seg::num(k)); }
/// Contorno aceso de quem está escolhido; `v` de 0 a 1.
pub fn escolhido(p: &mut Pincel, x: f32, y: f32, l: f32, a: f32, r: f32, v: f32) { let v = v.clamp(0.0, 1.0); if v < 0.02 { return; } luz(p, [x, y, l, a], 2.6, 0.7 * v, |p| p.forma(x + l / 2.0, y + a / 2.0, l / 2.0, a / 2.0, rgb(0xffcf8c, v), |u, w| (ret(u, w, l / 2.0, a / 2.0, r) + 0.9).abs() - 0.9)); }
/// Texto que acende conforme `v`: apagado em bege, aceso em âmbar.
pub fn letreiro_ambar(p: &mut Pincel, s: &str, x: f32, y: f32, t: f32, v: f32, max: f32) { let v = v.clamp(0.0, 1.0); let c = mescla(0xa8a192, 0xffc87a, v); let peso = if v > 0.5 { Semi } else { Normal }; if v < 0.03 { p.texto(s, x, y, t, peso, Meio, [c[0], c[1], c[2], 1.0], max); } else { luz(p, [x - max / 2.0 - 2.0, y - t, max + 4.0, t * 1.4], 3.4, 0.55 * v, |p| { p.texto(s, x, y, t, peso, Meio, [c[0], c[1], c[2], 1.0], max); }); } }
/// Botão basculante com a luz verde de ligado.
pub fn basculante(p: &mut Pincel, x: f32, y: f32, v: f32) { let v = v.clamp(0.0, 1.0); let (l, a) = (46.0, 27.0); p.barra(x - 1.5, y - a / 2.0 - 0.5, l + 3.0, a + 4.0, 5.0, rgb(0, 0.55)); let c = |a: u32, b: u32| { let m = mescla(a, b, v); m.iter().enumerate().fold(0u32, |s, (i, f)| s | ((f * 255.0) as u32) << (16 - 8 * i)) }; chapa(p, x, y - a / 2.0, l, a, 4.0, c(0x3b3834, 0x100f0e), c(0x100f0e, 0x3b3834)); p.forma(x + l / 2.0, y, l / 2.0, a / 2.0, rgb(0xfff5e1, 0.18), |u, w| (ret(u, w, l / 2.0, a / 2.0, 4.0) + 0.5).abs() - 0.5); luz(p, [x + l / 2.0 - 6.0, y - 2.0, 12.0, 4.0], 2.8, v, |p| p.barra(x + l / 2.0 - 6.0, y - 2.0, 12.0, 4.0, 0.6, rgb(c(0x3a352c, 0x6dffa0), 1.0))); }
/// Régua com 21 riscos e um cursor de metal.
pub fn regua(p: &mut Pincel, x0: f32, l: f32, y: f32, v: f32, g: f32) {
    luz(p, [x0, y - 8.0, l * v + 2.0, 14.0], 2.2, 0.55, |p| for i in 0..=20 { if i as f32 / 20.0 <= v + 0.005 { p.barra(x0 + l * i as f32 / 20.0 - 1.0, y - 7.0, 2.0, if i % 5 == 0 { 13.0 } else { 8.0 }, 0.0, rgb(0xffb04a, 1.0)); } }); for i in 0..=20 { if i as f32 / 20.0 > v + 0.005 { p.barra(x0 + l * i as f32 / 20.0 - 1.0, y - 7.0, 2.0, if i % 5 == 0 { 13.0 } else { 8.0 }, 0.0, rgb(0x4a443a, 1.0)); } }
    let x = x0 + l * v; let (h, a) = (8.5 + 0.8 * g, 14.0 + 1.5 * g); for (d, k) in [(3.5, 0.25), (1.8, 0.35)] { p.barra(x - h - d * 0.6, y - a + d, 2.0 * (h + d * 0.6), 2.0 * a, 3.0 + d, rgb(0, k)); } p.forma_cor(x, y, h, a, |u, w| { let t = (u / h).abs(); let c = mescla(0x827d74, 0x1c1b19, t); (ret(u, w, h, a, 2.6), [c[0], c[1], c[2], 1.0]) }); luz(p, [x - 1.0, y - a + 3.0, 2.0, 2.0 * a - 6.0], 1.8, 0.8, |p| p.barra(x - 1.0, y - a + 3.0, 2.0, 2.0 * a - 6.0, 0.0, rgb(0xffc87a, 1.0)));
}
/// Traço de luz âmbar, embaixo da aba escolhida.
pub fn risca_acesa(p: &mut Pincel, x: f32, y: f32, l: f32, a: f32) { luz(p, [x, y, l, a], 3.0, 0.9, |p| p.barra(x, y, l, a, 1.0, rgb(0xffb04a, 1.0))); }
/// Os blocos acesos de uma barra de andamento.
pub fn blocos(p: &mut Pincel, x: f32, y: f32, l: f32, n: usize, dentro: &dyn Fn(usize) -> bool) { luz(p, [x, y, l, 10.0], 2.6, 0.8, |p| for i in 0..n { if dentro(i) { p.barra(x + i as f32 * l / n as f32, y, l / n as f32 - 2.5, 10.0, 0.6, rgb(0xffb04a, 1.0)); } }); }
/// O papel de parede da prévia: um túnel à noite, com as luminárias correndo para o fundo.
pub fn tunel(a: f32, b: f32) -> [f32; 3] {
    let (x, y) = (a, b + 14.0); let r = x.hypot(y * 1.7).max(1.0); let g = (y * 1.7).atan2(x); let fundo = (-r / 46.0).exp(); let mut c = [0.050 + 0.55 * fundo, 0.043 + 0.31 * fundo, 0.040 + 0.12 * fundo]; let z = 90.0 / r;
    let mut soma = |k: f32, q: [f32; 3]| for i in 0..3 { c[i] += k * q[i]; };
    for (lado, passo) in [(-2.35f32, 1.0f32), (-0.79, 1.0)] { let d = (g - lado).abs() * r; let w = r * 0.045; let faixa = ((z * 2.6 * passo + 0.2).fract() - 0.36).abs() * 2.0; let corte = (1.0 - (faixa - 0.42) / 0.10).clamp(0.0, 1.0); let perto = (r / 60.0).min(1.0); soma((1.0 - (d - w) / 1.6).clamp(0.0, 1.0) * corte * perto, [0.98, 0.70, 0.36]); soma((-(d / (r * 0.16)).powi(2)).exp() * 0.20 * perto, [1.0, 0.52, 0.16]); }
    if y > 0.0 { let chao = (y / r).clamp(0.0, 1.0); soma(0.10 * chao * (-((g - 1.57).abs() / 0.5).powi(2)).exp() * (r / 80.0).min(1.0), [1.0, 0.62, 0.28]); let d = (g - 1.57).abs() * r; if (z * 3.0).fract() < 0.5 && d < r * 0.022 { soma(0.42, [1.0, 0.95, 0.85]); } }
    c.map(|v| v.min(1.0))
}

/// A cor da luz que corre no aro dos tanques, na ordem de `TONS`.
pub fn tom_do_aro(c: &Config) -> usize { if !c.carro() { return 0; } let z = luzes(c, true); TONS.iter().position(|t| *t == z.proc).unwrap_or(2) }
/// A luz na partida, de 0 a 1: pisca duas vezes e firma.
pub fn acende(t: f32) -> f32 { const V: [(f32, f32); 9] = [(0.0, 0.0), (0.18, 0.0), (0.22, 0.9), (0.30, 0.15), (0.38, 0.15), (0.42, 1.0), (0.50, 0.35), (0.62, 0.9), (0.9, 1.0)]; let i = V.iter().rposition(|v| v.0 <= t).unwrap_or(0); if i + 1 >= V.len() { return 1.0; } let (a, b) = (V[i], V[i + 1]); a.1 + (b.1 - a.1) * (t - a.0) / (b.0 - a.0) }
/// Até quando os ponteiros sobem na partida, e quando tudo já assentou.
pub const VARRE: (f32, f32) = (0.35, 1.25);
pub const PARTIU: f32 = 2.6;

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn letras_do_visor() { assert_eq!(visor_de("Maré Alta").as_deref(), Some("MARE ALTA")); assert_eq!(visor_de("São João (ao vivo) 7,5%").as_deref(), Some("SAO JOAO (AO VIVO) 7,5%")); assert!(visor_de("夜に駆ける").is_none()); assert_eq!(visor_de("US$ 18,42").as_deref(), Some("US$ 18,42")); }
    #[test] fn letreiro_anda() { assert_eq!(janela("CURTO", 8, 99), "CURTO"); let s = "UM TITULO COMPRIDO"; assert_eq!(janela(s, 8, 0), "UM TITUL"); assert_eq!(janela(s, 8, 11), "UM TITUL"); assert_eq!(janela(s, 8, 12), "M TITULO"); for k in 0..90 { assert_eq!(janela(s, 8, k).chars().count(), 8); } }
    #[test] fn prazos() { assert_eq!(prazo("renova sáb 17:13"), Some(("RENOVA".into(), "SAB 17:13".into()))); assert_eq!(prazo("renova às 12:22"), Some(("RENOVA".into(), "12:22".into()))); assert_eq!(prazo("acabou, volta às 6:40"), Some(("VOLTA".into(), "6:40".into()))); assert_eq!(prazo("acaba 12:00"), Some(("ACABA".into(), "12:00".into()))); assert!(prazo("").is_none()); }
    #[test] fn partida() { assert_eq!(acende(-1.0), 0.0); assert_eq!(acende(0.0), 0.0); assert_eq!(acende(5.0), 1.0); for i in 0..200 { let v = acende(i as f32 / 100.0); assert!((0.0..=1.0).contains(&v)); } }
    /// Tudo o que é redondo ou faz sombra fica dentro do widget, com qualquer escolha de medidas, discos e IAs.
    #[test] fn pecas_cabem() {
        let mut c = Config::padrao(); c.tema = PAINEL; let (s, l) = (sis_demo(), ia::demo()); let t = SYSTEMTIME { wYear: 2026, wMonth: 12, wDay: 24, wHour: 23, wMinute: 47, ..Default::default() };
        for q in 0..2 { c.formato = [q; N]; for m in 0..8u8 { for nd in 0..=6u32 { for k in 0..3 { c.ger[PROC + k] = m >> k & 1; c.ger[IA + k] = m >> k & 1; } c.discos = (1 << nd) - 1 << 2; for e in 0..3 { c.est[3][PLAYER] = e; c.est[3][ROSTO] = e; for i in 0..N {
            let (w, h) = crate::widgets::tam(i, &c); assert!(w <= MAX[i].0.max(MAX_L) && h <= MAX[i].1, "{i} {q} {m} {nd} {e}: {w}x{h}"); for f in formas(i, &c) { assert!(f[0] - f[2] >= -0.01 && f[0] + f[2] <= w + 0.01 && f[1] - f[3] >= -0.01 && f[1] + f[3] <= h + 0.01, "{i} {q} {m} {nd}: {f:?} em {w}x{h}"); }
            for p in ponteiros(i, &c, &s, &l, &t) { assert!(formas(i, &c).iter().any(|f| (f[0] - p.x).abs() < 0.1 && (f[1] - p.y).abs() < 0.1)); } } } } } }
    }
}
