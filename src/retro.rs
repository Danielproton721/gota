//! Tema Windows 98: cada widget é uma janela cinza com relevo de um pixel, título em degradê e letra sem suavização.
//! Cores e proporções conferidas nas telas originais (Data/Hora, CD Player) e no 98.css (MIT). Tudo é desenhado por código.
use crate::ia::{self, Ia, Leitura, DEEPSEEK, NIA, NOMES_IA};
use crate::config::*;
use crate::{estojo::Cena, fone::{Fone, BAIXA}};
use crate::musica::{Tocando, CAPA};
use crate::pincel::{rgb, Lado::{self, *}, Peso::{self, *}, Pincel};
use crate::widgets::*;
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU8, Ordering::Relaxed};
use windows::Win32::Foundation::SYSTEMTIME;

pub const FACE: u32 = 0xc0c0c0;
pub const CINZA: u32 = 0x808080;
pub const PRETO: u32 = 0;
const BRANCO: u32 = 0xffffff;
/// Relevos, da linha de fora para a de dentro: (em cima e à esquerda, embaixo e à direita).
type Relevo = &'static [(u32, u32)];
const JANELA: Relevo = &[(0xdfdfdf, PRETO), (BRANCO, CINZA)];
const BOTAO: Relevo = &[(BRANCO, PRETO), (0xdfdfdf, CINZA)];
const FUNDO: Relevo = &[(PRETO, BRANCO), (CINZA, 0xdfdfdf)];
const CAMPO: Relevo = &[(CINZA, BRANCO), (PRETO, 0xdfdfdf)];
const RASO: Relevo = &[(CINZA, BRANCO)];

/// Cor do título: nome, começo e fim do degradê. O começo também pinta as barras e o dia de hoje.
pub const CORES: [(&str, u32, u32); 6] = [("Padrão", 0x000080, 0x1084d0), ("Verde-água", 0x005050, 0x30a8a0), ("Floresta", 0x1c4a2a, 0x6aa870), ("Tijolo", 0x7a1810, 0xd07048), ("Abóbora", 0x8a4a00, 0xe8b048), ("Grafite", 0x282828, 0x9a9a9a)];

/// Botão apertado agora: widget e ação (0 = nenhum).
static APERTO: AtomicU8 = AtomicU8::new(0);
fn cod(i: usize, a: Acao) -> u8 { i as u8 * 20 + a as u8 + 1 }
pub fn aperta(i: usize, a: Acao) { APERTO.store(cod(i, a), Relaxed); }
pub fn apertado(i: usize, a: Acao) -> bool { APERTO.load(Relaxed) == cod(i, a) }
/// Meses entre o que o calendário mostra e hoje, e o segundo do último clique nele.
static FOLHA: (AtomicI32, AtomicU32) = (AtomicI32::new(0), AtomicU32::new(0));
pub fn folheia(a: Acao, agora: u32) {
    let d = match a { Acao::MesMais => 1, Acao::MesMenos => -1, Acao::AnoMais => 12, Acao::AnoMenos => -12, _ => -FOLHA.0.load(Relaxed) };
    FOLHA.0.store((FOLHA.0.load(Relaxed) + d).clamp(-2400, 2400), Relaxed); FOLHA.1.store(agora, Relaxed);
}
/// Esquecido em outro mês, o calendário volta sozinho para hoje. Diz se voltou.
pub fn desfolha(agora: u32) -> bool { FOLHA.0.load(Relaxed) != 0 && agora.wrapping_sub(FOLHA.1.load(Relaxed)) >= 30 && FOLHA.0.swap(0, Relaxed) != 0 }
/// Solta o botão e diz se havia algum.
pub fn solta() -> bool { APERTO.swap(0, Relaxed) != 0 }

pub fn tam(i: usize, c: &Config) -> (f32, f32) {
    match i { RELOGIO => [(330.0, 150.0), (330.0, 156.0), (224.0, 224.0)][c.e(ROSTO) as usize], CALENDARIO => (380.0, 188.0), MUSICA => [(380.0, 176.0), (380.0, 88.0), (248.0, 350.0)][c.e(PLAYER) as usize], CLAUDE => (380.0, if ia::ias(c).count() == 0 { 88.0 } else { blocos_ia(c).1 }), FONE => (380.0, 164.0),
        _ => { let n = discos(c).count() as f32; (380.0, if n > 0.0 { topo(c) + n * LINHA + 8.0 } else if topo(c) > 60.0 { 114.0 } else { 88.0 }) } }
}
const LINHA: f32 = 36.0;
fn topo(c: &Config) -> f32 { if c.ger[PROC] + c.ger[VIDEO] + c.ger[MEMO] > 0 { 112.0 } else { 32.0 } }

/// Fechar e ajustar, no título: os dois da janela Data/Hora original, e os dois funcionam.
fn controles(l: f32) -> [(Acao, [f32; 4]); 2] { [(Acao::Esconde, [l - 22.0, 5.0, 17.0, 15.0]), (Acao::Ajusta, [l - 41.0, 5.0, 17.0, 15.0])] }
fn botoes(c: &Config) -> [(Acao, [f32; 4]); 3] {
    let f = |x: f32, y: f32, l: f32, a: f32, v: f32| [(Acao::Anterior, [x, y, l, a]), (Acao::Toca, [x + l + v, y, l, a]), (Acao::Proxima, [x + 2.0 * (l + v), y, l, a])];
    match c.e(PLAYER) { _ if c.quadrado(MUSICA) => f(84.0, 66.0, 27.4, 32.0, 2.0), 0 => f(240.0, 30.0, 42.0, 38.0, 2.0), 1 => f(260.0, 30.0, 36.0, 46.0, 1.0), _ => f(14.0, 316.0, 72.0, 26.0, 2.0) }
}
const FOLHAS: [(Acao, [f32; 4]); 5] = [(Acao::MesMais, [111.0, 31.0, 18.0, 9.5]), (Acao::MesMenos, [111.0, 40.5, 18.0, 9.5]), (Acao::AnoMais, [111.0, 58.0, 18.0, 9.5]), (Acao::AnoMenos, [111.0, 67.5, 18.0, 9.5]), (Acao::Hoje, [9.0, 83.0, 122.0, 96.0])];
/// No 1×1 só cabe o contador do mês; clicar no nome dele volta para hoje.
const FOLHAS_1X1: [(Acao, [f32; 4]); 3] = [(Acao::MesMais, [152.0, 29.0, 18.0, 9.5]), (Acao::MesMenos, [152.0, 38.5, 18.0, 9.5]), (Acao::Hoje, [8.0, 27.0, 142.0, 23.0])];
fn folhas(c: &Config) -> &'static [(Acao, [f32; 4])] { if c.quadrado(CALENDARIO) { &FOLHAS_1X1 } else { &FOLHAS } }
/// O botão em (x, y), em unidades do widget.
pub fn acao(i: usize, c: &Config, x: f32, y: f32) -> Option<Acao> {
    let em = |r: &[f32; 4]| x >= r[0] - 1.0 && x < r[0] + r[2] + 1.0 && y >= r[1] - 1.0 && y < r[1] + r[3] + 1.0;
    let b = botoes(c); controles(crate::widgets::tam(i, c).0).into_iter().chain(b.into_iter().filter(|_| i == MUSICA)).chain(folhas(c).iter().copied().filter(|_| i == CALENDARIO)).find(|b| em(&b.1)).map(|b| b.0)
}

// ---------- peças ----------
type R = [i32; 4];      // esquerda, cima, direita e baixo, em pixels da tela
pub fn u(p: &Pincel) -> i32 { (p.e.round() as i32).max(1) }
pub fn r(p: &Pincel, x: f32, y: f32, l: f32, a: f32) -> R { let f = |v: f32| (v * p.e).round() as i32; [f(x), f(y), f(x + l), f(y + a)] }
pub fn cheio(p: &mut Pincel, r: R, c: u32) { let c = rgb(c, 1.0); for y in r[1]..r[3] { for x in r[0]..r[2] { p.poe(x, y, c, 1.0); } } }
/// Desenha o relevo e devolve o que sobrou por dentro.
fn relevo(p: &mut Pincel, mut r: R, v: Relevo) -> R {
    let u = u(p);
    for &(a, b) in v {
        cheio(p, [r[0], r[3] - u, r[2], r[3]], b); cheio(p, [r[2] - u, r[1], r[2], r[3]], b); cheio(p, [r[0], r[1], r[2] - u, r[1] + u], a); cheio(p, [r[0], r[1], r[0] + u, r[3] - u], a);
        r = [r[0] + u, r[1] + u, r[2] - u, r[3] - u];
    }
    r
}
pub fn campo(p: &mut Pincel, x: f32, y: f32, l: f32, a: f32, c: u32) -> R { let q = r(p, x, y, l, a); let q = relevo(p, q, CAMPO); cheio(p, q, c); q }
fn letra(p: &mut Pincel, s: &str, x: f32, y: f32, t: f32, peso: Peso, lado: Lado, c: u32, max: f32) -> f32 { p.texto(s, x, y, t, peso, lado, rgb(c, 1.0), max) }
/// Desenho em pontos, centrado em (x, y).
fn pontos(p: &mut Pincel, linhas: &[&str], x: i32, y: i32, c: u32) {
    let u = u(p); let (l, a) = (linhas[0].len() as i32, linhas.len() as i32); let (x0, y0) = (x - l * u / 2, y - a * u / 2);
    for (j, s) in linhas.iter().enumerate() { for (i, b) in s.bytes().enumerate() { if b == b'#' { let (x, y) = (x0 + i as i32 * u, y0 + j as i32 * u); cheio(p, [x, y, x + u, y + u], c); } } }
}
/// Polígono cheio, sem suavização (coordenadas do widget).
fn poligono(p: &mut Pincel, v: &[(f32, f32)], c: u32) {
    let e = p.e; let v: Vec<_> = v.iter().map(|q| (q.0 * e, q.1 * e)).collect(); let c = rgb(c, 1.0);
    let lim = |f: fn(f32, f32) -> f32, k: fn(&(f32, f32)) -> f32| v.iter().map(k).reduce(f).unwrap_or(0.0);
    let (x0, x1, y0, y1) = (lim(f32::min, |q| q.0) as i32 - 1, lim(f32::max, |q| q.0) as i32 + 1, lim(f32::min, |q| q.1) as i32 - 1, lim(f32::max, |q| q.1) as i32 + 1);
    for y in y0..=y1 { for x in x0..=x1 {
        let (a, b) = (x as f32 + 0.5, y as f32 + 0.5); let mut dentro = false;
        for i in 0..v.len() { let (q, w) = (v[i], v[(i + 1) % v.len()]); if (q.1 > b) != (w.1 > b) && a < (w.0 - q.0) * (b - q.1) / (w.1 - q.1) + q.0 { dentro = !dentro; } }
        if dentro { p.poe(x, y, c, 1.0); }
    } }
}
pub fn botao(p: &mut Pincel, q: [f32; 4], apertado: bool) -> (f32, f32) {
    let k = r(p, q[0], q[1], q[2], q[3]); let d = relevo(p, k, if apertado { FUNDO } else { BOTAO }); cheio(p, d, FACE);
    let s = if apertado { u(p) as f32 / p.e } else { 0.0 }; (q[0] + q[2] / 2.0 + s, q[1] + q[3] / 2.0 + s)
}
/// Barra de progresso em blocos, afundada um pixel, cheia de `de` até `f`.
pub fn blocos(p: &mut Pincel, x: f32, y: f32, l: f32, a: f32, de: f32, f: f32, cor: u32) {
    let q = r(p, x, y, l, a); let q = relevo(p, q, RASO); let u = u(p); let (b, v) = ((8.0 * p.e).round() as i32, 2 * u); let fim = q[0] + ((q[2] - q[0]) as f32 * f.clamp(0.0, 1.0)).round() as i32;
    let ini = q[0] + ((q[2] - q[0]) as f32 * de.clamp(0.0, 1.0)).round() as i32; let mut x = q[0] + u; while x < fim - u { if x >= ini { cheio(p, [x, q[1] + u, (x + b).min(q[2] - u), q[3] - u], cor); } x += b + v; }
}
/// O degradê do título, na cor escolhida.
fn degrade(p: &mut Pincel, x: f32, y: f32, l: f32, a: f32, cor: usize) {
    let (a0, a1) = (rgb(CORES[cor].1, 1.0), rgb(CORES[cor].2, 1.0)); let t = r(p, x, y, l, a);
    for i in t[0]..t[2] { let k = (i - t[0]) as f32 / (t[2] - t[0]) as f32; let c = std::array::from_fn(|n| a0[n] + (a1[n] - a0[n]) * k); for j in t[1]..t[3] { p.poe(i, j, c, 1.0); } }
}
fn xis(p: &mut Pincel, q: [f32; 4], baixo: bool) { let (x, y) = botao(p, q, baixo); let (x, y) = ((x * p.e).round() as i32, (y * p.e).round() as i32); pontos(p, &["##....##", ".##..##.", "..####..", "...##...", "..####..", ".##..##.", "##....##"], x, y, PRETO); }

// ---------- a janela do próprio app (painel e avisos) ----------
pub fn janela_app(p: &mut Pincel, l: f32, a: f32, titulo: &str, cor: usize) { p.dura = true; let q = r(p, 0.0, 0.0, l, a); cheio(p, q, FACE); relevo(p, q, JANELA); degrade(p, 3.0, 3.0, l - 6.0, 19.0, cor); letra(p, titulo, 24.0, 16.6, 12.0, Forte, Esq, BRANCO, l - 60.0); }
pub fn fecha_app(p: &mut Pincel, l: f32, baixo: bool) { xis(p, controles(l)[0].1, baixo); }
/// Quadro em relevo: a página debaixo das abas.
pub fn quadro(p: &mut Pincel, x: f32, y: f32, l: f32, a: f32) { let q = r(p, x, y, l, a); relevo(p, q, BOTAO); }
/// Aba de folha de propriedades; a escolhida se emenda com a página.
pub fn aba(p: &mut Pincel, x: f32, y: f32, l: f32, a: f32, atual: bool) {
    let q = r(p, x, y, l, a); let u = u(p); cheio(p, [q[0], q[1] + 2 * u, q[2], q[3]], FACE); cheio(p, [q[0] + 2 * u, q[1], q[2] - 2 * u, q[1] + 2 * u], FACE); let b = if atual { q[3] } else { q[3] - u };
    cheio(p, [q[0] + 2 * u, q[1], q[2] - 2 * u, q[1] + u], BRANCO); cheio(p, [q[0], q[1] + 2 * u, q[0] + u, b], BRANCO); cheio(p, [q[0] + u, q[1] + u, q[0] + 2 * u, q[1] + 2 * u], BRANCO);
    cheio(p, [q[2] - u, q[1] + 2 * u, q[2], b], PRETO); cheio(p, [q[2] - 2 * u, q[1] + 2 * u, q[2] - u, b], CINZA); cheio(p, [q[2] - 2 * u, q[1] + u, q[2] - u, q[1] + 2 * u], PRETO);
    if !atual { cheio(p, [q[0], q[3] - u, q[2], q[3]], BRANCO); }
}
pub fn caixinha(p: &mut Pincel, x: f32, y: f32, sim: bool) {
    let q = campo(p, x, y, 13.0, 13.0, BRANCO); if sim { pontos(p, &["......#", ".....##", "#...###", "##.###.", "#####..", ".###...", "..#...."], (q[0] + q[2]) / 2, (q[1] + q[3]) / 2, PRETO); }
}
/// Marcador que corre num trilho, com a ponta para baixo.
fn marcador(p: &mut Pincel, x: f32, y: f32) {
    let d = u(p) as f32 / p.e; let q = [(x, y), (x + 11.0, y), (x + 11.0, y + 12.0), (x + 5.5, y + 18.0), (x, y + 12.0)];
    poligono(p, &q.map(|q| (q.0 + d, q.1 + d)), PRETO); poligono(p, &q, CINZA); poligono(p, &q.map(|q| (q.0 - d, q.1 - d)), BRANCO); poligono(p, &[(x, y), (x + 11.0 - d, y), (x + 11.0 - d, y + 11.6), (x + 5.5, y + 16.4), (x, y + 11.6)], FACE);
}
pub fn regua(p: &mut Pincel, x: f32, y: f32, l: f32, v: f32) {
    campo(p, x - 6.0, y - 5.0, l + 12.0, 5.0, BRANCO); for i in 0..11 { let q = r(p, x + l * i as f32 / 10.0, y + 12.0, 1.0, if i % 5 == 0 { 5.0 } else { 3.0 }); cheio(p, [q[0], q[1], q[0] + u(p), q[3]], PRETO); } marcador(p, x + l * v - 5.5, y - 11.0);
}
/// Amostra de cor do título; a escolhida fica afundada, com um quadro preto em volta.
pub fn amostra(p: &mut Pincel, x: f32, y: f32, l: f32, a: f32, cor: usize, sim: bool) {
    if sim { let q = r(p, x - 2.0, y - 2.0, l + 4.0, a + 4.0); cheio(p, q, PRETO); } botao(p, [x, y, l, a], sim); let d = 2.0 * u(p) as f32 / p.e; degrade(p, x + d, y + d, l - 2.0 * d, a - 2.0 * d, cor);
    letra(p, CORES[cor].0, x + l / 2.0, y + a / 2.0 + 4.4, 12.0, Forte, Meio, BRANCO, l - 10.0);
}

/// Moldura e título. O cinza de dentro é do shader, para a opacidade valer; `solida` pinta aqui mesmo (prévias).
fn janela(p: &mut Pincel, i: usize, l: f32, a: f32, titulo: &str, c: &Config, solida: bool) {
    p.dura = true; let q = r(p, 0.0, 0.0, l, a); if solida { cheio(p, q, FACE); } relevo(p, q, JANELA);
    degrade(p, 3.0, 3.0, l - 6.0, 19.0, c.e(COR) as usize);
    letra(p, titulo, 7.0, 16.6, 12.0, Forte, Esq, BRANCO, l - 54.0);
    for (k, q) in controles(l) {
        let baixo = APERTO.load(Relaxed) == cod(i, k); if k == Acao::Esconde { xis(p, q, baixo); continue; } let (x, y) = botao(p, q, baixo); let (x, y) = ((x * p.e).round() as i32, (y * p.e).round() as i32);
        pontos(p, &[".####.", "##..##", "...##.", "..##..", "..##..", "......", "..##.."], x, y, PRETO);
    }
}

// ---------- widgets ----------
/// Dígito de sete segmentos, como o contador do Campo Minado: aceso em vermelho, apagado em vinho.
fn segmentos(p: &mut Pincel, d: u8, x: f32, y: f32, l: f32, a: f32, e: f32) {
    let m = [0x3fu8, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f][d as usize % 10]; let (h, v) = (e / 2.0, 1.2); let meio = a / 2.0;
    let deitado = |y: f32| vec![(x + h + v, y), (x + e + v, y - h), (x + l - e - v, y - h), (x + l - h - v, y), (x + l - e - v, y + h), (x + e + v, y + h)];
    let em_pe = |x: f32, y0: f32, y1: f32| vec![(x, y0 + v), (x + h, y0 + h + v), (x + h, y1 - h - v), (x, y1 - v), (x - h, y1 - h - v), (x - h, y0 + h + v)];
    let s = [deitado(y + h), em_pe(x + l - h, y + h, y + meio), em_pe(x + l - h, y + meio, y + a - h), deitado(y + a - h), em_pe(x + h, y + meio, y + a - h), em_pe(x + h, y + h, y + meio), deitado(y + meio)];
    for aceso in [false, true] { for (k, v) in s.iter().enumerate() { if (m >> k & 1 == 1) == aceso { poligono(p, v, if aceso { 0xff0000 } else { 0x480000 }); } } }
}
pub fn relogio(p: &mut Pincel, t: &SYSTEMTIME, c: &Config, solida: bool) {
    let (l, a) = tam(RELOGIO, c); let data = c.ger[DATA] == 1; let dia = maiuscula(DIAS[t.wDayOfWeek as usize]); let ext = format!("{dia}, {} de {}", t.wDay, MESES[t.wMonth as usize - 1]);
    let turno = if c.ger[DOZE] == 0 { "" } else if t.wHour < 12 { "AM" } else { "PM" }; let peso = TRACOS[c.ger[TRACO] as usize]; let estilo = c.e(ROSTO);
    let titulo = if !data || estilo == 1 { "Relógio".to_string() } else if estilo == 2 { format!("{dia}, {}", t.wDay) } else { ext.clone() };
    janela(p, RELOGIO, l, a, &titulo, c, solida);
    match estilo {
        0 => {
            campo(p, 10.0, 30.0, 310.0, 110.0, PRETO); let s = hora(t, c); let (dl, da, e) = (48.0, 82.0, [7.0, 9.5, 12.0][c.ger[TRACO] as usize]);
            let larg: f32 = s.chars().map(|c| if c == ':' { 26.0 } else { dl + 10.0 }).sum::<f32>() - 10.0; let mut x = 165.0 - larg / 2.0 - if turno.is_empty() { 0.0 } else { 12.0 };
            for k in s.chars() {
                if let Some(d) = k.to_digit(10) { segmentos(p, d as u8, x, 44.0, dl, da, e); x += dl + 10.0; } else { for y in [68.0, 96.0] { let q = r(p, x + 8.0 - e / 2.0 - 1.0, y - e / 2.0 + 1.0, e, e); cheio(p, q, 0xff0000); } x += 26.0; }
            }
            if !turno.is_empty() { letra(p, turno, 312.0, 130.0, 14.0, Forte, Dir, 0xff0000, 0.0); }
        }
        1 => {
            campo(p, 10.0, 30.0, 310.0, if data { 90.0 } else { 114.0 }, BRANCO); let y = if data { 102.0 } else { 115.0 };
            let w = letra(p, &hora(t, c), 165.0, y, 78.0, peso, Meio, PRETO, 0.0); if !turno.is_empty() { letra(p, turno, 165.0 + w / 2.0 + 4.0, y, 14.0, Forte, Esq, PRETO, 0.0); }
            if data { for (x, l, s) in [(5.0, 236.0, ext), (243.0, 82.0, t.wYear.to_string())] { let q = r(p, x, 128.0, l, 22.0); relevo(p, q, RASO); letra(p, &s, x + 7.0, 143.4, 12.0, Normal, Esq, PRETO, l - 12.0); } }
        }
        _ => {
            let (cx, cy, raio) = (112.0, 106.0, 72.0); let volta = std::f32::consts::TAU; let un = u(p);
            for i in 0..60 {
                let g = i as f32 / 60.0 * volta; let (x, y) = (((cx + g.sin() * raio) * p.e).round() as i32, ((cy - g.cos() * raio) * p.e).round() as i32);
                if i % 5 == 0 { let k = 2 * un; let q = [x - k, y - k, x + k + un, y + k + un]; let q = relevo(p, q, &[(BRANCO, PRETO)]); cheio(p, q, 0x008080); }
                else { cheio(p, [x, y, x + un, y + un], CINZA); cheio(p, [x + un, y + un, x + 2 * un, y + 2 * un], BRANCO); }
            }
            let (h, m, s) = (t.wHour as f32, t.wMinute as f32, t.wSecond as f32);
            // ponteiros em losango: sombra embaixo, luz em cima e o verde-água no meio
            for (g, frente, tras, larg) in [((h % 12.0 + m / 60.0) / 12.0 * volta, 42.0, 11.0, 6.0), ((m + s / 60.0) / 60.0 * volta, 60.0, 13.0, 5.0)] {
                let (sn, cs) = g.sin_cos(); let q = |f: f32, w: f32, d: f32| (cx + sn * f + cs * w + d, cy - cs * f + sn * w + d); let losango = |d: f32| [q(frente, 0.0, d), q(0.0, larg, d), q(-tras, 0.0, d), q(0.0, -larg, d)]; let d = un as f32 / p.e;
                poligono(p, &losango(d), 0x404040); poligono(p, &losango(-d), BRANCO); poligono(p, &losango(0.0), 0x008080);
            }
            let g = s / 60.0 * volta; let (sn, cs) = g.sin_cos(); let n = (74.0 * p.e) as i32; for k in 0..n { let f = k as f32 / p.e - 10.0; let (x, y) = (((cx + sn * f) * p.e).floor() as i32, ((cy - cs * f) * p.e).floor() as i32); cheio(p, [x, y, x + un, y + un], PRETO); }
            campo(p, 57.0, 190.0, 110.0, 24.0, BRANCO); let hr = if turno.is_empty() { t.wHour } else { (t.wHour + 11) % 12 + 1 };
            letra(p, &format!("{hr:02}:{:02}:{:02}{}{turno}", t.wMinute, t.wSecond, if turno.is_empty() { "" } else { " " }), 112.0, 206.6, 13.0, Normal, Meio, PRETO, 0.0);
        }
    }
}

/// Dia da semana do primeiro dia do mês (0 = domingo).
fn comeco(a: i32, m: i32) -> i32 { let (a, m) = if m < 3 { (a - 1, m + 9) } else { (a, m - 3) }; let d = 365 * a + a / 4 - a / 100 + a / 400 + (153 * m + 2) / 5; (d + 3).rem_euclid(7) }
pub fn calendario(p: &mut Pincel, t: &SYSTEMTIME, c: &Config) {
    let quad = c.quadrado(CALENDARIO); let (l, a) = crate::widgets::tam(CALENDARIO, c); janela(p, CALENDARIO, l, a, "Calendário", c, false); let cor = CORES[c.e(COR) as usize].1;
    let n = t.wYear as i32 * 12 + t.wMonth as i32 - 1 + FOLHA.0.load(Relaxed); let (ano, mes) = (n.div_euclid(12), n.rem_euclid(12) + 1); let atual = ano == t.wYear as i32 && mes == t.wMonth as i32;
    // mês e ano em contadores, como na janela Data/Hora; o dia grande traz o calendário de volta para hoje
    if quad { campo(p, 8.0, 27.0, 164.0, 23.0, BRANCO); let q = r(p, 11.0, 30.0, 139.0, 17.0); cheio(p, q, cor); letra(p, &format!("{} {ano}", maiuscula(MESES[mes as usize - 1])), 14.0, 43.0, 12.0, Normal, Esq, BRANCO, 132.0); }
    else { campo(p, 9.0, 29.0, 122.0, 23.0, BRANCO); let q = r(p, 12.0, 32.0, 97.0, 17.0); cheio(p, q, cor); letra(p, &maiuscula(MESES[mes as usize - 1]), 15.0, 45.0, 12.0, Normal, Esq, BRANCO, 90.0);
    campo(p, 9.0, 56.0, 122.0, 23.0, BRANCO); letra(p, &ano.to_string(), 15.0, 72.0, 12.0, Normal, Esq, PRETO, 0.0); }
    for &(k, q) in folhas(c).iter().filter(|f| f.0 != Acao::Hoje) { let (x, y) = botao(p, q, APERTO.load(Relaxed) == cod(CALENDARIO, k)); let (x, y) = ((x * p.e).round() as i32, (y * p.e).round() as i32); pontos(p, if matches!(k, Acao::MesMais | Acao::AnoMais) { &["..#..", ".###.", "#####"] } else { &["#####", ".###.", "..#.."] }, x, y, PRETO); }
    if !quad { campo(p, 9.0, 83.0, 122.0, 96.0, BRANCO); letra(p, &t.wDay.to_string(), 70.0, 146.0, 66.0, Forte, Meio, PRETO, 0.0); letra(p, &maiuscula(DIAS[t.wDayOfWeek as usize]), 70.0, 168.0, 12.0, Normal, Meio, PRETO, 112.0); }
    // folha do mês: campo, faixa das letras, primeira coluna, largura da coluna e altura de todas as linhas
    let (f, faixa, x0, cel, resto) = if quad { ([8.0, 53.0, 164.0, 119.0], 16.0, 22.0, 22.7, 99.0) } else { ([138.0, 29.0, 233.0, 150.0], 19.0, 158.0, 32.2, 126.0) };
    campo(p, f[0], f[1], f[2], f[3], BRANCO); let q = r(p, f[0] + 2.0, f[1] + 2.0, f[2] - 4.0, faixa); cheio(p, q, CINZA);
    for (i, d) in ["D", "S", "T", "Q", "Q", "S", "S"].iter().enumerate() { letra(p, d, x0 + i as f32 * cel, f[1] + faixa / 2.0 + 6.5, 12.0, Normal, Meio, BRANCO, 0.0); }
    let primeiro = comeco(ano, mes); let n = dias_no_mes(ano as u16, mes as u16) as i32; let alt = resto / ((primeiro + n + 6) / 7).max(5) as f32;
    for d in 1..=n {
        let k = primeiro + d - 1; let (x, y) = (x0 + (k % 7) as f32 * cel, f[1] + faixa + 3.0 + ((k / 7) as f32 + 0.5) * alt); let hoje = atual && d == t.wDay as i32;
        if hoje { let (m, h) = if quad { (10.0, 7.5) } else { (11.0, 8.5) }; let q = r(p, x - m, y - h, 2.0 * m, 2.0 * h); cheio(p, q, cor); }
        letra(p, &d.to_string(), x, y + 4.4, 12.0, Normal, Meio, if hoje { BRANCO } else { PRETO }, 0.0);
    }
}

/// O 1×1: até quatro medidas em visores de luz verde; com mais, uma lista de barras em blocos.
fn sistema_1x1(p: &mut Pincel, s: &Sis, c: &Config) {
    janela(p, SISTEMA, LADO, LADO, "Sistema", c, false); let v = celulas(s, c); let n = v.len() as f32; let tinta = CORES[c.e(COR) as usize].1;
    if v.is_empty() { letra(p, "Escolha o que", 90.0, 94.0, 12.0, Normal, Meio, PRETO, 0.0); letra(p, "mostrar", 90.0, 110.0, 12.0, Normal, Meio, PRETO, 0.0); return; }
    let h = ((144.0 - 4.0 * (n - 1.0)) / n).min(68.0).floor(); let topo = if n > 4.0 { 28.0 } else { 28.0 + (144.0 - h * n - 4.0 * (n - 1.0)) / 2.0 };
    for (i, m) in v.into_iter().enumerate() {
        let f = m.uso.unwrap_or(0.0); let por = m.uso.map_or("–".into(), |f| format!("{:.0}%", f * 100.0)); let cor = |alto: bool, c: u32| if alto { 0xff3020 } else { c };
        if n > 4.0 {
            let alt = 144.0 / n; let y = topo + alt * i as f32; let b = (alt - 4.0).min(13.0); letra(p, &m.curto, 10.0, y + alt / 2.0 + 4.4, 12.0, Normal, Esq, PRETO, 0.0); letra(p, &por, 170.0, y + alt / 2.0 + 4.4, 12.0, Normal, Dir, PRETO, 0.0);
            blocos(p, 40.0, y + (alt - b) / 2.0, 94.0, b, 0.0, f, if f > 0.9 { 0xb01010 } else { tinta }); continue;
        }
        let y = topo + (h + 4.0) * i as f32; let grande = h > 60.0; campo(p, 10.0, y, 160.0, h, PRETO); let base = y + if grande { 34.0 } else { h * 0.48 };
        let w = letra(p, &m.curto, 18.0, base, 12.0, Normal, Esq, 0x00a000, 0.0); letra(p, &m.mini, 26.0 + w, base, 12.0, Normal, Esq, cor(m.quente, 0x00a000), 60.0); letra(p, &por, 162.0, base, if grande { 24.0 } else { 14.0 }, Normal, Dir, cor(f > 0.9, 0x00e000), 0.0);
        let aceso = (f * 24.0).round() as i32; for k in 0..24 { let q = r(p, 18.0 + 6.0 * k as f32, y + (h * 0.62).floor(), 4.0, (h * 0.24).round()); cheio(p, q, if k < aceso { cor(f > 0.9, 0x00e000) } else { 0x003800 }); }
    }
}
pub fn sistema(p: &mut Pincel, s: &Sis, c: &Config) {
    if c.quadrado(SISTEMA) { return sistema_1x1(p, s, c); }
    let (l, a) = tam(SISTEMA, c); janela(p, SISTEMA, l, a, "Monitor do sistema", c, false);
    let v = medidas(s, c); let n = v.len() as f32; if v.is_empty() && discos(c).count() == 0 { letra(p, "Escolha o que mostrar em Personalizar", 190.0, 60.0, 12.0, Normal, Meio, PRETO, 340.0); return; }
    // visores pretos com barra de luz verde; acima de 90% (ou 85 °C) ficam vermelhos
    for (i, m) in v.into_iter().enumerate() {
        let x = 190.0 + (i as f32 - (n - 1.0) / 2.0) * 121.0 - 58.0; let f = m.uso.unwrap_or(0.0); let cor = |alto: bool| if alto { 0xff3020 } else { 0x00e000 };
        letra(p, m.nome, x + 1.0, 39.5, 12.0, Normal, Esq, PRETO, 114.0); campo(p, x, 44.0, 116.0, 60.0, PRETO);
        letra(p, &m.uso.map_or("–".into(), |f| format!("{:.0}%", f * 100.0)), x + 8.0, 72.0, 24.0, Normal, Esq, cor(f > 0.9), 0.0); letra(p, &if m.qual == MEMO { gigas(s.ram_gb) } else { m.extra }, x + 109.0, 71.0, 12.0, Normal, Dir, cor(m.quente), 50.0);
        let aceso = (f * 17.0).round() as i32; for k in 0..17 { let q = r(p, x + 8.0 + k as f32 * 5.9, 82.0, 4.0, 13.0); cheio(p, q, if k < aceso { cor(f > 0.9) } else { 0x003800 }); }
    }
    let cor = CORES[c.e(COR) as usize].1;
    for (i, k) in discos(c).enumerate() {
        let y = topo(c) + i as f32 * LINHA; let (nome, livre, uso) = disco(s, k);
        let w = letra(p, &livre, 370.0, y + 12.0, 12.0, Normal, Dir, PRETO, 0.0); letra(p, &nome, 11.0, y + 12.0, 12.0, Normal, Esq, PRETO, 346.0 - w); blocos(p, 10.0, y + 17.0, 360.0, 15.0, 0.0, uso.unwrap_or(0.0), if uso.unwrap_or(0.0) > 0.9 { 0xb01010 } else { cor });
    }
}

/// Onde começa cada IA e onde a janela termina.
fn blocos_ia(c: &Config) -> ([Option<f32>; NIA], f32) { let mut y = 30.0; let mut v = [None; NIA]; for k in ia::ias(c) { v[k] = Some(y); y += if k < NANEL { 122.0 } else { 32.0 }; } (v, y - 2.0) }
pub fn aneis(c: &Config) -> [Option<[f32; 4]>; NANEL] {
    let tem: Vec<usize> = ia::ias(c).filter(|k| *k < NANEL).collect(); let saldo = c.ger[IA + DEEPSEEK] == 1;
    if c.quadrado(CLAUDE) { return std::array::from_fn(|k| tem.iter().position(|t| *t == k).map(|i| if tem.len() == 1 { [90.0, if saldo { 73.0 } else { 80.0 }, 34.0, 5.0] } else { [49.0 + 82.0 * i as f32, if saldo { 66.0 } else { 78.0 }, 26.0, 4.0] })); }
    let b = blocos_ia(c).0; std::array::from_fn(|k| b[k].map(|y| [56.0, y + 65.0, 34.0, 5.0]))
}
/// Os visores pretos levam os anéis de luzes, que vêm da placa de vídeo; o número verde fica no meio deles.
pub fn limites(p: &mut Pincel, s: &Leitura, c: &Config) {
    let (l, a) = crate::widgets::tam(CLAUDE, c); janela(p, CLAUDE, l, a, NOMES[CLAUDE], c, false); let vazia = Ia::default(); let de = |k: usize| s.de(k).unwrap_or(&vazia); let aneis = aneis(c); const AMBAR: u32 = 0xa04000;
    if ia::ias(c).count() == 0 { if c.quadrado(CLAUDE) { letra(p, "Escolha o que", 90.0, 94.0, 12.0, Normal, Meio, PRETO, 0.0); letra(p, "mostrar", 90.0, 110.0, 12.0, Normal, Meio, PRETO, 0.0); } else { letra(p, "Escolha o que mostrar em Personalizar", 190.0, 60.0, 12.0, Normal, Meio, PRETO, 340.0); } return; }
    let visor = |p: &mut Pincel, i: &Ia, [x, y, ..]: [f32; 4], m: f32| { campo(p, x - m, y - m, 2.0 * m, 2.0 * m, PRETO); letra(p, &i.centro, x, y + 4.6, 12.0, Normal, Meio, 0x00e000, 0.0); };
    let saldo = |i: &Ia| if i.centro.is_empty() { i.estado.clone() } else { i.centro.clone() };
    if c.quadrado(CLAUDE) {
        let com: Vec<(usize, [f32; 4])> = aneis.into_iter().enumerate().filter_map(|(k, a)| a.map(|a| (k, a))).collect(); let tem = c.ger[IA + DEEPSEEK] == 1;
        for &(k, r) in &com {
            let i = de(k);
            if com.len() == 1 { campo(p, 10.0, r[1] - 45.0, 160.0, 90.0, PRETO); letra(p, &i.centro, r[0], r[1] + 4.6, 12.0, Normal, Meio, 0x00e000, 0.0); letra(p, if k == 0 { &i.estado } else { NOMES_IA[k] }, 90.0, r[1] + 61.0, 12.0, Forte, Meio, PRETO, 164.0); if !tem { letra(p, &resumo_ia(i), 90.0, 160.0, 12.0, Normal, Meio, PRETO, 164.0); } continue; }
            visor(p, i, r, 38.0); letra(p, NOMES_IA[k], r[0], r[1] + 54.0, 12.0, Forte, Meio, PRETO, 78.0); let (s, pressa) = resumo_dois(i); letra(p, &s, r[0], r[1] + 69.0, 12.0, Normal, Meio, if pressa { AMBAR } else { PRETO }, 78.0);
        }
        if tem { let i = de(DEEPSEEK); let y = if com.is_empty() { 92.0 } else { 148.0 }; if com.is_empty() { letra(p, "DeepSeek", 90.0, 80.0, 12.0, Forte, Meio, PRETO, 0.0); } campo(p, 10.0, y, 160.0, 21.0, BRANCO); icone_ia(p, DEEPSEEK, 14.0, y + 4.0, 13.0); letra(p, &saldo(i), 164.0, y + 14.8, 12.0, Normal, Dir, if i.alerta[0] { AMBAR } else { PRETO }, 130.0); }
        return;
    }
    for (n, (k, y)) in blocos_ia(c).0.iter().enumerate().filter_map(|(k, y)| y.map(|y| (k, y))).enumerate() {
        let i = de(k); if n > 0 { let q = r(p, 10.0, y - 9.0, 360.0, 0.0); let u = u(p); cheio(p, [q[0], q[1], q[2], q[1] + u], CINZA); cheio(p, [q[0], q[1] + u, q[2], q[1] + 2 * u], BRANCO); }
        let desce = if k == DEEPSEEK { 3.0 } else { 0.0 }; icone_ia(p, k, 11.0, y - 1.0 + desce, 15.0); let w = letra(p, NOMES_IA[k], 32.0, y + 11.0 + desce, 12.0, Forte, Esq, PRETO, 0.0);
        if k == DEEPSEEK { campo(p, 186.0, y - 1.0, 184.0, 21.0, BRANCO); letra(p, &saldo(i), 192.0, y + 13.8, 12.0, Normal, Esq, if i.alerta[0] { AMBAR } else { PRETO }, 172.0); letra(p, "Saldo:", 180.0, y + 13.8, 12.0, Normal, Dir, PRETO, 0.0); continue; }
        let x = 32.0 + w + if i.plano.is_empty() { 0.0 } else { 6.0 + letra(p, &format!("({})", i.plano), 38.0 + w, y + 11.0, 12.0, Normal, Esq, PRETO, 100.0) }; letra(p, &i.estado, 370.0, y + 11.0, 12.0, Normal, Dir, PRETO, 362.0 - x);
        let Some(q) = aneis[k] else { continue }; visor(p, i, q, 46.0); let m = i.linhas.len() as f32; let passo = if m > 3.0 { 23.3 } else { 26.0 }; let topo = q[1] - 46.0 + (92.0 - passo * (m - 1.0) - 22.0) / 2.0;
        for (z, l) in i.linhas.iter().enumerate() { let y = topo + passo * z as f32; letra(p, l.nome, 112.0, y + 14.8, 12.0, Normal, Esq, PRETO, 60.0); campo(p, 170.0, y, 200.0, 22.0, BRANCO); let w = letra(p, &l.valor, 176.0, y + 15.2, 12.0, if l.ponto < 2 { Forte } else { Normal }, Esq, PRETO, 0.0); let cabe = letra(p, &l.lado, -900.0, y, 12.0, Normal, Esq, PRETO, 0.0) <= 182.0 - w; letra(p, if cabe { &l.lado } else { l.lado.split(" · ").next().unwrap_or("") }, 364.0, y + 15.2, 12.0, Normal, Dir, if l.alerta { AMBAR } else { PRETO }, 182.0 - w); }
    }
}

/// O fone, com a cena em pontos graúdos e poucas cores, num visor; a janela tem barra de estado, como as do Explorer.
pub fn fone(p: &mut Pincel, f: &Fone, n: &Cena, c: &Config) {
    let (l, a) = crate::widgets::tam(FONE, c); janela(p, FONE, l, a, "Fone Bluetooth", c, false); let cor = CORES[c.e(COR) as usize].1; let quad = c.quadrado(FONE); const AMBAR: u32 = 0xa04000; let nome = if f.nome.is_empty() { "Fone Bluetooth" } else { &f.nome };
    let v = if quad { [10.0, 29.0, 160.0, 88.0] } else { [10.0, 30.0, 144.0, 102.0] }; let q = campo(p, v[0], v[1], v[2], v[3], 0x008080); let u = 2 * u(p); let (w, h) = (((q[2] - q[0]) / u) as usize, ((q[3] - q[1]) / u) as usize);
    // a animação anda aos pulos, como tudo naquela época
    let t = (n.t * crate::carro::PULOS).round() / crate::carro::PULOS; let d = crate::estojo::desenha(t, n.luz(), n.arco, w, h, h as f32 / 6.3, true);
    for (j, x) in d.chunks(4).enumerate() { if x[3] < 128 { continue; } let (i, j) = ((j % w) as i32, (j / w) as i32); let k = 255.0 / x[3] as f32; let c = [x[2] as f32 * k / 255.0, x[1] as f32 * k / 255.0, x[0] as f32 * k / 255.0, 1.0]; let (a, b) = (q[0] + i * u, q[1] + j * u); for y in b..b + u { for x in a..a + u { p.poe(x, y, c, 1.0); } } }
    trama(p, q); let on = f.conectado; let fora = sem_fone(f); let por = |i: usize| format!("{:.0}%", n.nivel[i].x.clamp(0.0, 1.0) * 100.0); let tinta = |v: Option<u8>| if v.is_some_and(|v| v <= BAIXA) { AMBAR } else { cor }; let escuro = |v: Option<u8>| if v.is_some_and(|v| v <= BAIXA) { AMBAR } else { PRETO };
    if quad {
        letra(p, nome, 90.0, 132.0, 12.0, Forte, Meio, PRETO, 164.0); if !on { letra(p, &fora[0], 90.0, 149.0, 12.0, Normal, Meio, PRETO, 164.0); letra(p, &fora[1], 90.0, 165.0, 12.0, Normal, Meio, PRETO, 164.0); return; }
        if f.lados() { let t: Vec<String> = (0..3).filter(|i| f.partes[*i].is_some()).map(|i| format!("{} {}", ["E:", "D:", "Estojo:"][i], por(i + 1))).collect(); let m = t.len(); letra(p, &t[..m.min(2)].join("   "), 90.0, 149.0, 12.0, Normal, Meio, if f.baixa() { AMBAR } else { PRETO }, 164.0); if m > 2 { letra(p, &t[2], 90.0, 165.0, 12.0, Normal, Meio, PRETO, 164.0); } }
        else if f.geral.is_some() { blocos(p, 10.0, 143.0, 122.0, 18.0, 0.0, n.nivel[0].x, tinta(f.geral)); letra(p, &por(0), 170.0, 156.6, 12.0, Normal, Dir, escuro(f.geral), 0.0); } else { letra(p, "Conectado", 90.0, 149.0, 12.0, Normal, Meio, PRETO, 0.0); } return;
    }
    letra(p, nome, 164.0, 43.0, 12.0, Forte, Esq, PRETO, 206.0);
    let linhas: Vec<(&str, usize, Option<u8>)> = if f.lados() { vec![("Esquerdo:", 1, f.partes[0]), ("Direito:", 2, f.partes[1]), ("Estojo:", 3, f.partes[2])] } else { vec![("Bateria:", 0, f.geral)] };
    if on { for (i, (r, k, v)) in linhas.iter().enumerate() { let y = if linhas.len() == 1 { 74.0 } else { 54.0 + 26.0 * i as f32 }; letra(p, r, 164.0, y + 13.4, 12.0, Normal, Esq, PRETO, 0.0); blocos(p, 224.0, y, 108.0, 18.0, 0.0, n.nivel[*k].x, tinta(*v)); letra(p, &if v.is_some() { por(*k) } else { "--".into() }, 370.0, y + 13.4, 12.0, Normal, Dir, escuro(*v), 0.0); } }
    else { for (i, t) in fora.iter().enumerate() { letra(p, t, 164.0, 76.0 + 18.0 * i as f32, 12.0, Normal, Esq, PRETO, 206.0); } }
    let (lugar, som) = (r(p, 5.0, 138.0, 246.0, 21.0), r(p, 253.0, 138.0, 122.0, 21.0)); relevo(p, lugar, RASO); relevo(p, som, RASO); letra(p, if on { "Conectado" } else if f.nome.is_empty() { "Nenhum fone" } else { "Desconectado" }, 12.0, 152.6, 12.0, Normal, Esq, PRETO, 0.0);
    letra(p, &if on && f.carga[2] { "Estojo carregando".to_string() } else if on && f.baixa() { "Bateria fraca".into() } else { "Bluetooth".into() }, 260.0, 152.6, 12.0, Normal, Esq, PRETO, 110.0);
}

/// Reduz uma imagem às cores de um monitor de 256 cores, com a trama da época.
pub fn trama(p: &mut Pincel, q: R) {
    const B: [f32; 16] = [0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0]; let u = u(p);
    for y in q[1]..q[3] { for x in q[0]..q[2] { let (a, b) = (x + p.ox, y + p.oy); if a < 0 || b < 0 || a >= p.w as i32 || b >= p.h as i32 { continue; }
        let i = (b as usize * p.w + a as usize) * 4; let k = (B[((y / u % 4) * 4 + x / u % 4) as usize] + 0.5) / 16.0; for v in &mut p.px[i..i + 3] { *v = (((*v as f32 / 255.0 * 7.0 + k).floor() / 7.0).min(1.0) * 255.0) as u8; } } }
}
pub fn musica(p: &mut Pincel, t: &Tocando, c: &Config) {
    let e = c.e(PLAYER) as usize; let (l, a) = crate::widgets::tam(MUSICA, c); janela(p, MUSICA, l, a, "CD Player", c, false); let cor = CORES[c.e(COR) as usize].1;
    let (ti, ar) = if t.ativo { (t.titulo.as_str(), t.artista.as_str()) } else { ("Nada tocando", "Dê play em qualquer app") }; let tem = t.ativo && t.dur > 0.0; let f = if tem { (t.agora() / t.dur).clamp(0.0, 1.0) } else { 0.0 };
    let min = |s: f32| { let s = s.max(0.0) as u32; format!("{:02}:{:02}", s / 60, s % 60) };
    let capa = |p: &mut Pincel, x: f32, y: f32, l: f32| {
        let q = campo(p, x, y, l, l, if t.capa.is_empty() { 0x008080 } else { PRETO });
        if t.capa.is_empty() { let (cx, cy, k) = (x + l / 2.0, y + l / 2.0, l * 0.34); for (r, c) in [(1.0, PRETO), (0.95, 0xdfdfdf), (0.40, CINZA), (0.34, BRANCO), (0.15, PRETO), (0.11, 0x008080)] { p.circulo(cx, cy, k * r, rgb(c, 1.0)); } }
        else { let m = (q[0] as f32 / p.e, q[1] as f32 / p.e, (q[2] - q[0]) as f32 / p.e); p.imagem(&t.capa, CAPA, m.0, m.1, m.2, 0.0); trama(p, q); }
    };
    let linha = |p: &mut Pincel, s: &str, x: f32, y: f32, l: f32, cor: u32| { campo(p, x, y, l, 21.0, cor); letra(p, s, x + 6.0, y + 14.8, 12.0, Normal, Esq, PRETO, l - 12.0); };
    match e {
        _ if c.quadrado(MUSICA) => { capa(p, 10.0, 30.0, 68.0); campo(p, 84.0, 30.0, 86.0, 32.0, PRETO); letra(p, &if tem { min(t.agora()) } else { "--:--".into() }, 127.0, 54.0, 22.0, Normal, Meio, 0xa0a000, 0.0); linha(p, ti, 10.0, 104.0, 160.0, BRANCO); linha(p, ar, 10.0, 128.0, 160.0, FACE); blocos(p, 10.0, 154.0, 160.0, 15.0, 0.0, f, cor); }
        0 => {
            capa(p, 10.0, 30.0, 89.0); campo(p, 107.0, 30.0, 126.0, 38.0, PRETO); letra(p, &if tem { min(t.agora()) } else { "--:--".into() }, 170.0, 58.0, 26.0, Normal, Meio, 0xa0a000, 0.0);
            for (y, r, s, c) in [(74.0, "Artista:", ar, FACE), (98.0, "Faixa:", ti, BRANCO)] { letra(p, r, 151.0, y + 14.8, 12.0, Normal, Dir, PRETO, 0.0); linha(p, s, 156.0, y, 214.0, c); }
            // trilho e marcador do Media Player
            campo(p, 16.0, 130.0, 348.0, 9.0, BRANCO); if tem { marcador(p, 18.0 + 332.0 * f, 126.0); }
            for (x, l, s) in [(5.0, 184.0, format!("Total: {}", min(t.dur))), (191.0, 184.0, format!("Faltam: {}", min(t.dur - t.agora())))] { let q = r(p, x, 149.0, l, 22.0); relevo(p, q, RASO); letra(p, &if tem { s } else { String::new() }, x + 7.0, 164.4, 12.0, Normal, Esq, PRETO, 0.0); }
        }
        1 => { capa(p, 8.0, 28.0, 52.0); linha(p, ti, 66.0, 28.0, 188.0, BRANCO); linha(p, ar, 66.0, 50.0, 188.0, FACE); blocos(p, 66.0, 73.0, 188.0, 8.0, 0.0, f, cor); }
        _ => { capa(p, 14.0, 30.0, 220.0); linha(p, ti, 14.0, 254.0, 220.0, BRANCO); linha(p, ar, 14.0, 277.0, 220.0, FACE); blocos(p, 14.0, 301.0, 220.0, 12.0, 0.0, f, cor); }
    }
    let tinta = if t.ativo { PRETO } else { CINZA };
    for (k, q) in botoes(c) {
        let (x, y) = botao(p, q, APERTO.load(Relaxed) == cod(MUSICA, k)); let tri = |x: f32, d: f32| [(x - 4.0 * d, y - 7.0), (x + 4.0 * d, y), (x - 4.0 * d, y + 7.0)];
        let barra = |p: &mut Pincel, x: f32, l: f32| { let q = r(p, x, y - 7.0, l, 14.0); cheio(p, q, tinta); };
        match k { Acao::Toca if t.tocando => { barra(p, x - 6.0, 4.0); barra(p, x + 2.0, 4.0); } Acao::Toca => poligono(p, &[(x - 5.0, y - 8.0), (x + 6.0, y), (x - 5.0, y + 8.0)], tinta),
            _ => { let d = if k == Acao::Proxima { 1.0 } else { -1.0 }; poligono(p, &tri(x - 5.0 * d, d), tinta); poligono(p, &tri(x + 3.0 * d, d), tinta); barra(p, x + if d > 0.0 { 7.0 } else { -9.0 }, 2.0); } }
    }
}

/// O relógio de verdade, inteiro, dentro de uma faixa de altura `alt`: só encolhe se não couber.
pub fn miniatura(p: &mut Pincel, cx: f32, cy: f32, alt: f32, t: &SYSTEMTIME, c: &Config) {
    let (l, a) = tam(RELOGIO, c); let mut q = Pincel::novo(l, a, p.e); relogio(&mut q, t, c, true); let f = 0.35 + 0.65 * c.f(OPACO); let face = [0xc0u8, 0xc0, 0xc0, 255];
    let k = (alt - 18.0) / a; let (w, h) = ((q.w as f32 * k) as i32, (q.h as f32 * k) as i32); let (x0, y0) = ((cx * p.e) as i32 - w / 2, (cy * p.e) as i32 - h / 2);
    if c.e(SOMBRA) == 1 { p.barra(x0 as f32 / p.e + 4.0, y0 as f32 / p.e + 5.0, w as f32 / p.e, h as f32 / p.e, 0.5, rgb(0, 0.30)); }
    const S: i32 = 4;      // amostras por eixo
    for y in 0..h { for x in 0..w {
        let mut s = [0.0f32; 4];
        for j in 0..S { for i in 0..S { let (u, v) = (((x * S + i) as f32 + 0.5) / (S as f32 * k), ((y * S + j) as f32 + 0.5) / (S as f32 * k)); let n = ((v as usize).min(q.h - 1) * q.w + (u as usize).min(q.w - 1)) * 4; let b = &q.px[n..n + 4];
            let o = if b == face { f } else { 1.0 }; for z in 0..3 { s[z] += b[2 - z] as f32 / 255.0 * o; } s[3] += o; } }
        p.poe(x0 + x, y0 + y, [s[0] / s[3], s[1] / s[3], s[2] / s[3], 1.0], s[3] / (S * S) as f32);
    } }
}
/// Janela pequena, só com moldura e título; devolve a área de dentro (x, y, largura, altura).
fn janelinha(p: &mut Pincel, x: f32, y: f32, l: f32, a: f32, titulo: f32) -> [f32; 4] {
    let q = r(p, x, y, l, a); cheio(p, q, FACE); relevo(p, q, JANELA); degrade(p, x + 3.0, y + 3.0, l - 6.0, titulo, 0);
    let b = r(p, x + l - 3.0 - titulo + 1.0, y + 4.0, titulo - 2.0, titulo - 2.0); let b = relevo(p, b, &[(BRANCO, PRETO)]); cheio(p, b, FACE); [x + 4.0, y + titulo + 5.0, l - 8.0, a - titulo - 9.0]
}
/// Janelinha de exemplo do instalador.
pub fn exemplo(p: &mut Pincel, x: f32, y: f32, l: f32, a: f32, texto: &str) {
    let antes = std::mem::replace(&mut p.dura, true); let d = janelinha(p, x, y, l, a, 11.0); campo(p, d[0], d[1], d[2], d[3], BRANCO); letra(p, texto, x + l / 2.0, d[1] + d[3] / 2.0 + 7.0, 20.0, Forte, Meio, PRETO, 0.0); p.dura = antes;
}
/// Desenho dos cartões de estilo no painel.
pub fn icone(p: &mut Pincel, cx: f32, cy: f32, player: bool, i: u8) {
    let antes = std::mem::replace(&mut p.dura, true); let (l, a) = match (player, i) { (false, 2) => (44.0, 46.0), (true, 1) => (80.0, 26.0), (true, 2) => (36.0, 48.0), _ => (74.0, 40.0) }; let [x, y, l, a] = janelinha(p, cx - l / 2.0, cy - a / 2.0, l, a, 7.0);
    let bot = |p: &mut Pincel, x: f32, y: f32, l: f32, a: f32| { let q = r(p, x, y, l, a); let q = relevo(p, q, &[(BRANCO, PRETO)]); cheio(p, q, FACE); };
    let tela = |p: &mut Pincel, x: f32, y: f32, l: f32, a: f32, c: u32| { let q = r(p, x, y, l, a); let q = relevo(p, q, RASO); cheio(p, q, c); };
    match (player, i) {
        (false, 0) => { tela(p, x, y, l, a, PRETO); letra(p, "10:09", x + l / 2.0, y + a / 2.0 + 6.5, 18.0, Forte, Meio, 0xff2020, 0.0); }
        (false, 1) => { tela(p, x, y, l, a, BRANCO); letra(p, "10:09", x + l / 2.0, y + a / 2.0 + 6.5, 18.0, Normal, Meio, PRETO, 0.0); }
        (false, _) => {
            let (cx, cy, r0) = (x + l / 2.0, y + a / 2.0, a / 2.0 - 2.5); let volta = std::f32::consts::TAU;
            for k in 0..12 { let g = k as f32 / 12.0 * volta; let q = r(p, cx + g.sin() * r0 - 1.0, cy - g.cos() * r0 - 1.0, 2.0, 2.0); cheio(p, q, 0x008080); }
            for (g, f) in [(10.15 / 12.0 * volta, 7.5), (0.15 * volta, 11.0)] { let (s, c) = g.sin_cos(); poligono(p, &[(cx + s * f, cy - c * f), (cx + c * 1.8, cy + s * 1.8), (cx - s * 3.0, cy + c * 3.0), (cx - c * 1.8, cy - s * 1.8)], 0x006060); }
        }
        (_, 0) => { tela(p, x, y, 17.0, 17.0, 0x008080); tela(p, x + 19.0, y, 22.0, 9.0, PRETO); for k in 0..3 { bot(p, x + 43.0 + 8.0 * k as f32, y, 7.0, 9.0); } tela(p, x + 19.0, y + 11.0, l - 19.0, 6.0, BRANCO); tela(p, x, y + 19.0, l, a - 19.0, BRANCO); }
        (_, 1) => { tela(p, x, y, a, a, 0x008080); tela(p, x + a + 2.0, y, 33.0, a, BRANCO); for k in 0..3 { bot(p, x + l - 25.0 + 8.5 * k as f32, y, 8.0, a); } }
        _ => { tela(p, x, y, l, 21.0, 0x008080); tela(p, x, y + 23.0, l, 5.0, BRANCO); for k in 0..3 { bot(p, x + 9.5 * k as f32, y + 29.0, 8.5, 7.0); } }
    }
    p.dura = antes;
}
