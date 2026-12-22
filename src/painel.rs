//! Painel de personalização. Cada mudança vale na hora, nos widgets e na prévia, e é gravada ao soltar.
use crate::config::*;
use crate::fisica::Mola;
use crate::pincel::{ret, rgb, sdf_hora, Lado::*, Peso::*, Pincel};
use crate::ui::*;
use crate::widgets::{self, N, NOMES, RAIO_DISCO, TRACOS};
use std::time::Instant;
use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::{HiDpi::GetDpiForSystem, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

pub const L: f32 = 420.0;
pub const A: f32 = 716.0;
/// Botões do rodapé: x, y, largura e altura.
const RELATO: [f32; 4] = [116.0, 670.0, 106.0, 32.0];
const BUSCA: [f32; 4] = [230.0, 670.0, 170.0, 32.0];
const RAIO: f32 = 32.0;
const PREVIA: (f32, f32, f32, f32) = (20.0, 60.0, 380.0, 132.0);
/// Trilho das barras: x inicial e largura.
const TRILHO: (f32, f32) = (134.0, 206.0);

/// Tudo em que dá para clicar. `E` é ajuste do tema (CANTOS...), `G` é geral; o segundo número é o valor.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Id { Fechar, Tema(u8), Aba(u8), Barra(usize), E(usize, u8), G(usize, u8), ViraE(usize), ViraG(usize), Widget(usize), Disco(u8), Auto, Padrao, Busca, Relato }

pub struct Painel { pub hwnd: HWND, cfg: Config, auto: bool, aba: u8, e: f32, fundo: Pincel, molas: Vec<(u16, Mola)>, sobre: Option<Id>, apertado: Option<Id>, ult: Instant, sdf: (String, Vec<f32>), pronta: Option<(Config, u8, String, Vec<u8>)>, andando: bool,
    /// Discos do PC e se há de onde ler a temperatura do processador (None até a primeira leitura).
    discos: Vec<(u8, String)>, calor: Option<bool> }

static mut P: *mut Painel = std::ptr::null_mut();
const BARRAS: [(usize, &str); 5] = [(CANTOS, "Cantos"), (DESFOQUE, "Desfoque"), (OPACO, "Opacidade"), (REFRACAO, "Refração"), (PRISMA, "Prisma")];
fn barra_y(i: usize) -> f32 { 310.0 + i as f32 * 37.0 }
fn widget_y(i: usize) -> f32 { 372.0 + i as f32 * 42.0 }
const SDF: (usize, usize) = (260, 112);
const ABAS: [&str; 4] = ["Vidro", "Estilos", "Widgets", "Desempenho"];
const LA: f32 = 380.0 / ABAS.len() as f32;
/// Chaves da aba Desempenho: opção, nome e altura.
const MEDIDAS: [(usize, &str, f32); 4] = [(PROC, "Processador", 320.0), (VIDEO, "Placa de vídeo", 357.0), (MEMO, "Memória", 394.0), (GRAUS, "Temperaturas", 435.0)];
fn disco_em(i: usize) -> (f32, f32) { (20.0 + 130.0 * (i % 3) as f32, 494.0 + 43.0 * (i / 3) as f32) }

impl Painel {
    fn novo(cfg: Config, auto: bool, e: f32) -> Self {
        let mut f = Pincel::novo(L, A, e); f.memoria = true;
        f.forma_cor(L / 2.0, A / 2.0, L / 2.0, A / 2.0, |a, b| { let k = 0.085 - 0.022 * (b / A + 0.5); let mut c = [k, k, k + 0.004]; moldura(a, b, L / 2.0, A / 2.0, RAIO, &mut c); (ret(a, b, L / 2.0, A / 2.0, RAIO), [c[0], c[1], c[2], 1.0]) });
        Self { hwnd: HWND::default(), cfg, auto, aba: 0, e, fundo: f, molas: vec![], sobre: None, apertado: None, ult: Instant::now(), sdf: Default::default(), pronta: None, andando: false, discos: crate::sensores::presentes(), calor: crate::sensores::estado().map(|s| s.cpu_c.is_some()) }
    }
    /// Valor animado: na primeira vez já nasce no lugar, depois persegue o alvo.
    fn m(&mut self, k: u16, alvo: f32) -> f32 {
        if let Some((_, m)) = self.molas.iter_mut().find(|x| x.0 == k) { m.alvo = alvo; m.x } else { self.molas.push((k, Mola::nova(alvo, 0.30, 0.88))); alvo }
    }
    /// Áreas clicáveis da aba atual: a mesma lista serve ao mouse e ao desenho das seleções.
    fn areas(&self) -> Vec<(Id, [f32; 4])> {
        let mut v = vec![(Id::Fechar, [L - 56.0, 12.0, 44.0, 44.0]), (Id::Tema(0), [20.0, 204.0, 190.0, 36.0]), (Id::Tema(1), [210.0, 204.0, 190.0, 36.0])];
        for i in 0..ABAS.len() as u8 { v.push((Id::Aba(i), [20.0 + LA * i as f32, 248.0, LA, 40.0])); }
        let seg = |v: &mut Vec<_>, f: &dyn Fn(u8) -> Id, n: u8, y: f32| { let l = 266.0 / n as f32; for i in 0..n { v.push((f(i), [134.0 + l * i as f32, y - 20.0, l, 40.0])); } };
        let vira = |v: &mut Vec<_>, id: Id, y: f32| v.push((id, [20.0, y - 19.0, L - 40.0, 38.0]));
        match self.aba {
            0 => {
                for (i, b) in BARRAS.iter().enumerate() { v.push((Id::Barra(b.0), [TRILHO.0 - 14.0, barra_y(i) - 17.0, TRILHO.1 + 28.0, 34.0])); }
                vira(&mut v, Id::ViraE(LUZ), 500.0); vira(&mut v, Id::ViraE(SOMBRA), 540.0); seg(&mut v, &|i| Id::G(BOLHAS, i), 3, 584.0);
            }
            1 => {
                for i in 0..3u8 { v.push((Id::E(ROSTO, i), [20.0 + 130.0 * i as f32, 318.0, 120.0, 74.0])); v.push((Id::E(PLAYER, i), [20.0 + 130.0 * i as f32, 538.0, 120.0, 74.0])); }
                seg(&mut v, &|i| Id::G(DOZE, i), 2, 416.0); seg(&mut v, &|i| Id::G(TRACO, i), 3, 456.0); vira(&mut v, Id::ViraG(DATA), 494.0);
            }
            3 => { for (k, _, y) in MEDIDAS { vira(&mut v, Id::ViraG(k), y); } for (i, d) in self.lista().iter().enumerate() { let (x, y) = disco_em(i); v.push((Id::Disco(d.0), [x, y, 120.0, 36.0])); } }
            _ => { vira(&mut v, Id::ViraG(ESCONDIDO), 318.0); for i in 0..N { vira(&mut v, Id::Widget(i), widget_y(i)); } seg(&mut v, &|i| Id::G(TAMANHO, i), 3, 548.0); vira(&mut v, Id::Auto, 590.0); }
        }
        v.push((Id::Padrao, [L / 2.0 - 90.0, 622.0, 180.0, 32.0])); v.push((Id::Busca, BUSCA)); v.push((Id::Relato, RELATO)); v
    }
    /// Os discos que existem e os escolhidos que estão desligados (para poder tirar).
    fn lista(&self) -> Vec<(u8, String)> {
        let mut v = self.discos.clone(); for i in 0..26u8 { if self.cfg.discos >> i & 1 == 1 && !v.iter().any(|d| d.0 == b'A' + i) { v.push((b'A' + i, String::new())); } } v.sort(); v.truncate(9); v
    }
    fn alvo(&self, x: f32, y: f32) -> Option<Id> { self.areas().into_iter().find(|(_, r)| x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3]).map(|a| a.0) }

    /// Aplica um clique (ou o arraste de uma barra, com `x`) e devolve se algo mudou.
    fn muda(&mut self, id: Id, x: f32) -> bool {
        let antes = (self.cfg.clone(), self.auto, self.aba); let t = self.cfg.vista as usize; let vira = |v: &mut u8| *v = 1 - *v;
        match id {
            Id::Tema(v) => self.cfg.vista = v == 1, Id::Aba(i) => self.aba = i,
            Id::Barra(i) => self.cfg.est[t][i] = ((x - TRILHO.0) / TRILHO.1 * 100.0).round().clamp(0.0, 100.0) as u8,
            Id::E(i, v) => self.cfg.est[t][i] = v, Id::G(i, v) => self.cfg.ger[i] = v, Id::ViraE(i) => vira(&mut self.cfg.est[t][i]), Id::ViraG(i) => vira(&mut self.cfg.ger[i]),
            // com tudo escondido, escolher um widget mostra só ele
            Id::Widget(i) => if self.cfg.ger[ESCONDIDO] == 1 { self.cfg.ger[ESCONDIDO] = 0; self.cfg.ligado = std::array::from_fn(|k| k == i); } else { self.cfg.ligado[i] = !self.cfg.ligado[i]; },
            Id::Disco(l) => { let b = 1 << (l - b'A'); if self.cfg.discos & b != 0 || (self.cfg.discos.count_ones() as usize) < widgets::MAX_DISCOS { self.cfg.discos ^= b; } }
            Id::Auto => self.auto = !self.auto, Id::Padrao => self.cfg.restaura(), Id::Fechar | Id::Busca | Id::Relato => {}
        }
        antes != (self.cfg.clone(), self.auto, self.aba)
    }
    fn passo(&mut self) -> bool {
        let dt = self.ult.elapsed().as_secs_f32().min(0.05); #[cfg(feature = "filme")] let dt = crate::filme::passo().unwrap_or(dt);
        self.ult = Instant::now(); let mut anda = false;
        for (_, m) in &mut self.molas { m.passo(dt); anda |= !m.parada(); } anda
    }

    fn previa(&mut self, p: &mut Pincel) {
        // só recalcula a óptica quando algo dela muda; passar o mouse ou trocar de aba reaproveita
        let (x, y, w, h) = PREVIA; let (cx, cy) = (x + w / 2.0, y + h / 2.0); let v = self.cfg.vista; let agora = widgets::hora(&widgets::agora(), &self.cfg);
        let faixa = (y * self.e) as usize * p.w * 4..((y + h) * self.e).ceil() as usize * p.w * 4; let aba = (self.aba == 1) as u8;
        if let Some((_, _, _, px)) = self.pronta.as_ref().filter(|f| f.0 == self.cfg && f.1 == aba && f.2 == agora) { p.px[faixa].copy_from_slice(px); return; }
        p.forma_cor(cx, cy, w / 2.0, h / 2.0, |a, b| { let c = cenario(v, a, b, h, 0.0); (ret(a, b, w / 2.0, h / 2.0, 20.0), [c[0], c[1], c[2], 1.0]) });
        let r = self.cfg.f(CANTOS); let c = &self.cfg; let t = widgets::agora(); let hora = widgets::hora(&t, c);
        if self.aba == 1 && c.e(ROSTO) == 0 {
            let traco = c.ger[TRACO] as usize; let k = format!("{hora}|{traco}|{}", crate::macio(c));
            if self.sdf.0 != k { self.sdf = (k, sdf_hora(&hora, SDF.0, SDF.1, 86.0, TRACOS[traco], crate::macio(c).min(4))); }
            let s = &self.sdf.1; let le = |i: i32, j: i32| s[(j.clamp(0, SDF.1 as i32 - 1) as usize) * SDF.0 + i.clamp(0, SDF.0 as i32 - 1) as usize];
            let d = |a: f32, b: f32| { let (u, v) = (a + SDF.0 as f32 / 2.0 - 0.5, b + SDF.1 as f32 / 2.0 - 0.5); let (i, j) = (u.floor(), v.floor()); let (f, g) = (u - i, v - j); let (i, j) = (i as i32, j as i32);
                (le(i, j) * (1.0 - f) + le(i + 1, j) * f) * (1.0 - g) + (le(i, j + 1) * (1.0 - f) + le(i + 1, j + 1) * f) * g };
            vidro(p, cx, cy, (0.0, 0.0), h, &Forma { hx: 128.0, hy: 50.0, bisel: 8.0, claro: 1.0, d: &d }, c);
        } else if self.aba == 1 && c.e(ROSTO) == 2 {
            vidro(p, cx, cy, (0.0, 0.0), h, &Forma { hx: 58.0, hy: 58.0, bisel: 15.0, claro: 0.0, d: &|a, b| a.hypot(b) - 58.0 }, c);
            ponteiros(p, cx, cy, 58.0, t.wHour as f32 + t.wMinute as f32 / 60.0);
        } else {
            let (hx, hy) = (118.0, 46.0); let r = r * hy;
            vidro(p, cx, cy, (0.0, 0.0), h, &Forma { hx, hy, bisel: 18.0, claro: 0.0, d: &|a, b| { let (qx, qy) = ((a.abs() - hx + r).max(0.0), (b.abs() - hy + r).max(0.0)); let q = if qx > 0.0 && qy > 0.0 { (qx.powf(2.45) + qy.powf(2.45)).powf(1.0 / 2.45) } else { qx.max(qy) }; if qx > 0.0 || qy > 0.0 { q - r } else { (a.abs() - hx).max(b.abs() - hy) } } }, c);
            p.texto(&hora, cx, cy + 15.0, 44.0, TRACOS[c.ger[TRACO] as usize], Meio, BRANCO, 0.0);
        }
        self.pronta = Some((self.cfg.clone(), aba, agora, p.px[faixa].to_vec()));
    }

    fn desenha(&mut self) -> Pincel {
        let mut p = self.fundo.clone(); let c = self.cfg.clone(); let rot = |p: &mut Pincel, t: &str, y: f32| { p.texto(t, 24.0, y + 5.0, 15.0, Normal, Esq, BRANCO, 0.0); };
        p.texto("Personalizar", 24.0, 42.0, 21.0, Semi, Esq, BRANCO, 0.0); fechar(&mut p, L - 34.0, 34.0, self.sobre == Some(Id::Fechar));
        self.previa(&mut p);
        let s = self.m(1, c.vista as u8 as f32); seletor(&mut p, 20.0, 204.0, 380.0, 36.0, &["Liquid Glass", "Windows Vista"], s);
        let ab = self.m(2, self.aba as f32);
        for (i, n) in ABAS.iter().enumerate() { let k = (1.0 - (ab - i as f32).abs()).clamp(0.0, 1.0); p.texto(n, 20.0 + LA * (i as f32 + 0.5), 271.0, 15.0, Semi, Meio, rgb(0xffffff, 0.56 + 0.44 * k), 0.0); }
        p.barra(20.0, 287.0, 380.0, 1.0, 0.5, rgb(0xffffff, 0.12)); p.barra(20.0 + LA * (ab + 0.5) - 16.0, 286.0, 32.0, 3.0, 1.5, BRANCO);
        match self.aba {
            0 => {
                for (i, (k, n)) in BARRAS.iter().enumerate() {
                    let y = barra_y(i); rot(&mut p, n, y); let v = if self.apertado == Some(Id::Barra(*k)) { let v = c.f(*k); if let Some(m) = self.molas.iter_mut().find(|m| m.0 == 10 + i as u16) { m.1.fixa(v); } v } else { self.m(10 + i as u16, c.f(*k)) }.clamp(0.0, 1.0);
                    let x = TRILHO.0 + TRILHO.1 * v; p.barra(TRILHO.0, y - 3.0, TRILHO.1, 6.0, 3.0, rgb(0xffffff, 0.18)); p.barra(TRILHO.0, y - 3.0, (TRILHO.1 * v).max(6.0), 6.0, 3.0, BRANCO);
                    let g = self.m(20 + i as u16, (self.apertado == Some(Id::Barra(*k))) as u8 as f32); p.circulo(x, y + 1.5, 12.0 + 1.5 * g, rgb(0, 0.35)); p.circulo(x, y, 10.5 + 1.5 * g, BRANCO);
                    p.texto(&c.e(*k).to_string(), L - 22.0, y + 5.0, 14.0, Semi, Dir, SUAVE, 0.0);
                }
                for (i, (k, n, y)) in [(LUZ, "Luz nas bordas", 500.0), (SOMBRA, "Sombra", 540.0)].into_iter().enumerate() { rot(&mut p, n, y); let v = self.m(30 + i as u16, c.f(k)); chave(&mut p, L - 72.0, y, v); }
                rot(&mut p, "Bolhas", 584.0); let v = self.m(32, c.ger[BOLHAS] as f32); seletor(&mut p, 134.0, 568.0, 266.0, 32.0, &["Sempre", "Ao tocar", "Nunca"], v);
            }
            1 => {
                p.texto("Relógio", 24.0, 309.0, 13.0, Semi, Esq, SUAVE, 0.0); p.texto("Player", 24.0, 529.0, 13.0, Semi, Esq, SUAVE, 0.0);
                for i in 0..3u8 { self.cartao(&mut p, 318.0, i, false); self.cartao(&mut p, 538.0, i, true); }
                rot(&mut p, "Formato", 416.0); let v = self.m(40, c.ger[DOZE] as f32); seletor(&mut p, 134.0, 400.0, 266.0, 32.0, &["24 horas", "12 horas"], v);
                rot(&mut p, "Traço", 456.0); let v = self.m(41, c.ger[TRACO] as f32); seletor(&mut p, 134.0, 440.0, 266.0, 32.0, &["Fino", "Médio", "Grosso"], v);
                rot(&mut p, "Mostrar data", 494.0); let v = self.m(42, c.ger[DATA] as f32); chave(&mut p, L - 72.0, 494.0, v);
            }
            3 => {
                for (i, (k, n, y)) in MEDIDAS.into_iter().enumerate() { rot(&mut p, n, if k == GRAUS { y - 7.0 } else { y }); let v = self.m(80 + i as u16, c.ger[k] as f32); chave(&mut p, L - 72.0, y, v); }
                p.texto(if self.calor == Some(false) && c.ger[GRAUS] == 1 { "Processador: só com Core Temp ou Afterburner aberto" } else { "Do processador e da placa de vídeo" }, 24.0, 449.0, 12.5, Normal, Esq, SUAVE, 316.0);
                p.barra(24.0, 468.0, L - 48.0, 1.0, 0.5, rgb(0xffffff, 0.10)); p.texto("Discos", 24.0, 486.0, 13.0, Semi, Esq, SUAVE, 0.0);
                for (i, (l, nome)) in self.lista().into_iter().enumerate() {
                    let (x, y) = disco_em(i); let v = self.m(90 + (l - b'A') as u16, (c.discos >> (l - b'A') & 1) as f32).clamp(0.0, 1.0); let q = (self.sobre == Some(Id::Disco(l))) as u8 as f32;
                    p.barra(x - 2.0, y - 2.0, 124.0, 40.0, 14.0, rgb(0xffffff, 0.95 * v)); p.barra(x, y, 120.0, 36.0, 12.0, rgb(0x1f1f21, 1.0)); p.barra(x, y, 120.0, 36.0, 12.0, rgb(0xffffff, 0.04 + 0.05 * q + 0.05 * v));
                    let cor = rgb(0xffffff, 0.60 + 0.40 * v); p.texto(&if nome.is_empty() { format!("Disco {}:", l as char) } else { format!("{}: {nome}", l as char) }, x + 60.0, y + 23.0, 13.5, Semi, Meio, cor, 104.0);
                }
            }
            _ => {
                let n = (0..N).filter(|i| c.aparece(*i)).count(); p.texto("Mostrar na tela", 24.0, 316.0, 15.0, Semi, Esq, BRANCO, 0.0);
                p.texto(&match n { 0 => "Nenhum widget visível".into(), 1 => format!("1 widget de {N}"), _ => format!("{n} widgets de {N}") }, 24.0, 334.0, 12.5, Normal, Esq, SUAVE, 0.0);
                let v = self.m(50, 1.0 - c.ger[ESCONDIDO] as f32); chave(&mut p, L - 72.0, 320.0, v); p.barra(24.0, 348.0, L - 48.0, 1.0, 0.5, rgb(0xffffff, 0.10));
                for i in 0..N { let y = widget_y(i); let v = self.m(51 + i as u16, c.aparece(i) as u8 as f32); p.texto(NOMES[i], 24.0, y + 5.0, 15.0, Normal, Esq, rgb(0xffffff, 0.60 + 0.40 * v.clamp(0.0, 1.0)), 0.0); chave(&mut p, L - 72.0, y, v); }
                p.barra(24.0, 522.0, L - 48.0, 1.0, 0.5, rgb(0xffffff, 0.10));
                rot(&mut p, "Tamanho", 548.0); let v = self.m(60, c.ger[TAMANHO] as f32); seletor(&mut p, 134.0, 532.0, 266.0, 32.0, &["Pequeno", "Médio", "Grande"], v);
                rot(&mut p, "Iniciar com o Windows", 590.0); let v = self.m(61, self.auto as u8 as f32); chave(&mut p, L - 72.0, 590.0, v);
            }
        }
        p.texto(if c.vista { "Restaurar o Windows Vista" } else { "Restaurar o Liquid Glass" }, L / 2.0, 643.0, 13.5, Semi, Meio, if self.sobre == Some(Id::Padrao) { BRANCO } else { SUAVE }, 0.0);
        // rodapé: a versão instalada, o relato de bug e o botão que procura (ou baixa) a mais nova
        let nova = crate::app().and_then(|a| a.nova.as_ref().map(|n| n.versao.clone()));
        p.barra(24.0, 660.0, L - 48.0, 1.0, 0.5, rgb(0xffffff, 0.10)); p.texto(&format!("Gota {}", crate::novidades::VERSAO), 24.0, 691.0, 13.5, Semi, Esq, SUAVE, 0.0);
        let busca = nova.as_ref().map_or("Verificar atualização".into(), |n| format!("Atualizar para a {n}"));
        for (i, (id, [x, y, w, h], t, claro)) in [(Id::Relato, RELATO, "Relatar bug", false), (Id::Busca, BUSCA, busca.as_str(), nova.is_some())].into_iter().enumerate() {
            let q = (self.sobre == Some(id)) as u8 as f32; let k = self.m(120 + i as u16, (self.apertado == Some(id)) as u8 as f32) * 2.0;
            p.barra(x + k, y + k * 0.4, w - 2.0 * k, h - 0.8 * k, h / 2.0 - 0.4 * k, rgb(0xffffff, if claro { 0.92 + 0.08 * q } else { 0.12 + 0.07 * q })); p.texto(t, x + w / 2.0, y + 21.0, 13.5, Semi, Meio, if claro { rgb(0x1d1d1f, 1.0) } else { BRANCO }, 0.0);
        }
        p
    }
    fn cartao(&mut self, p: &mut Pincel, y: f32, i: u8, player: bool) {
        let campo = if player { PLAYER } else { ROSTO }; let x = 20.0 + 130.0 * i as f32; let id = Id::E(campo, i);
        let v = self.m(70 + i as u16 + 3 * player as u16, (self.cfg.e(campo) == i) as u8 as f32).clamp(0.0, 1.0); let q = (self.sobre == Some(id)) as u8 as f32;
        p.barra(x - 2.0, y - 2.0, 124.0, 78.0, 17.0, rgb(0xffffff, 0.95 * v)); p.barra(x, y, 120.0, 74.0, 15.0, rgb(0x1f1f21, 1.0)); p.barra(x, y, 120.0, 74.0, 15.0, rgb(0xffffff, 0.04 + 0.05 * q + 0.05 * v));
        let (cx, t, f) = (x + 60.0, rgb(0xffffff, 0.92), rgb(0xffffff, 0.24));
        let nome = if player {
            match i {
                0 => { p.barra(cx - 34.0, y + 11.0, 68.0, 34.0, 7.0, f); p.barra(cx - 29.0, y + 16.0, 13.0, 13.0, 3.0, t); p.barra(cx - 12.0, y + 18.0, 32.0, 3.0, 1.5, t); p.barra(cx - 12.0, y + 24.0, 20.0, 3.0, 1.5, t); p.barra(cx - 29.0, y + 33.0, 58.0, 2.0, 1.0, t); for d in [-9.0, 0.0, 9.0] { p.circulo(cx + d, y + 39.5, 2.0, t); } "Completo" }
                1 => { p.barra(cx - 38.0, y + 18.0, 76.0, 20.0, 8.0, f); p.barra(cx - 33.0, y + 22.0, 12.0, 12.0, 3.0, t); p.barra(cx - 16.0, y + 24.0, 22.0, 3.0, 1.5, t); p.barra(cx - 16.0, y + 30.0, 14.0, 2.0, 1.0, t); for d in [14.0, 22.0, 30.0] { p.circulo(cx + d, y + 28.0, 2.2, t); } "Compacto" }
                _ => { p.barra(cx - 15.0, y + 7.0, 30.0, 42.0, 6.0, f); p.barra(cx - 11.0, y + 11.0, 22.0, 22.0, 3.0, t); p.barra(cx - 11.0, y + 36.5, 22.0, 2.0, 1.0, t); for d in [-6.0, 0.0, 6.0] { p.circulo(cx + d, y + 43.5, 1.7, t); } "Capa grande" }
            }
        } else {
            match i {
                0 => { p.texto("10:09", cx, y + 39.0, 30.0, Forte, Meio, rgb(0xffffff, 0.50), 0.0); p.texto("10:09", cx - 0.6, y + 38.2, 30.0, Forte, Meio, rgb(0xffffff, 0.46), 0.0); "Vidro" }
                1 => { p.barra(cx - 36.0, y + 12.0, 72.0, 34.0, 9.0, f); p.texto("10:09", cx, y + 35.0, 19.0, Semi, Meio, BRANCO, 0.0); "Placa" }
                _ => { p.circulo(cx, y + 28.0, 19.0, f); ponteiros(p, cx, y + 28.0, 19.0, 10.15); "Ponteiros" }
            }
        };
        p.texto(nome, cx, y + 65.0, 12.5, Semi, Meio, rgb(0xffffff, 0.72 + 0.28 * v), 0.0);
    }
}
fn ponteiros(p: &mut Pincel, cx: f32, cy: f32, r: f32, h: f32) {
    let volta = std::f32::consts::TAU; let k = r / RAIO_DISCO;
    if r > 30.0 { for i in 0..12 { let g = i as f32 / 12.0 * volta; p.risco(cx + g.sin() * r * 0.80, cy - g.cos() * r * 0.80, cx + g.sin() * r * 0.88, cy - g.cos() * r * 0.88, 1.1, BRANCO); } }
    for (g, l, e) in [(h % 12.0 / 12.0 * volta, 50.0, 3.4), (h.fract() * volta, 74.0, 2.4)] { p.risco(cx, cy, cx + g.sin() * l * k, cy - g.cos() * l * k, (e * k).max(1.1), BRANCO); }
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    let Some(j) = P.as_mut() else { return DefWindowProcW(h, m, wp, l) };
    let ponto = |v: isize| ((v & 0xffff) as i16 as i32, ((v >> 16) & 0xffff) as i16 as i32); let xy = || { let p = ponto(l.0); (p.0 as f32 / j.e, p.1 as f32 / j.e) };
    // aplica nos widgets; a barra só grava no arquivo quando é solta
    let manda = |j: &Painel, grava: bool| if let Some(a) = crate::app() { a.muda(j.cfg.clone(), grava); };
    let acorda = |j: &mut Painel| if !j.andando { j.andando = true; j.ult = Instant::now(); SetTimer(Some(h), 1, 16, None); };
    match m {
        WM_TIMER => { let anda = j.passo(); let p = j.desenha(); mostra(h, &p); if !anda && j.molas.iter().all(|m| m.1.parada()) { j.andando = false; let _ = KillTimer(Some(h), 1); } }
        WM_NCHITTEST => { let p = ponto(l.0); let mut p = POINT { x: p.0, y: p.1 }; let _ = windows::Win32::Graphics::Gdi::ScreenToClient(h, &mut p); return LRESULT(if j.alvo(p.x as f32 / j.e, p.y as f32 / j.e).is_some() { HTCLIENT } else { HTCAPTION } as isize); }
        WM_SETCURSOR => { SetCursor(LoadCursorW(None, IDC_ARROW).ok()); return LRESULT(1); }
        WM_MOUSEMOVE => {
            let (x, y) = xy();
            if let Some(id @ Id::Barra(_)) = j.apertado { if j.muda(id, x) { manda(j, false); acorda(j); } }
            else { let s = j.alvo(x, y); if s != j.sobre { j.sobre = s; acorda(j); } let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); }
        }
        0x02A3 => { j.sobre = None; acorda(j); }
        WM_LBUTTONDOWN => { let (x, y) = xy(); j.apertado = j.alvo(x, y); if !crate::app().is_some_and(|a| a.mudo) { SetCapture(h); } if let Some(id @ Id::Barra(_)) = j.apertado { if j.muda(id, x) { manda(j, false); } } acorda(j); }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture(); let (x, y) = xy(); let Some(id) = j.apertado.take() else { return LRESULT(0) }; acorda(j);
            if let Id::Barra(_) = id { manda(j, true); }
            else if j.alvo(x, y) == Some(id) {
                if id == Id::Fechar { let _ = DestroyWindow(h); return LRESULT(0); }
                if id == Id::Busca { if let Some(a) = crate::app() { a.verifica(); } return LRESULT(0); }
                if id == Id::Relato { crate::novidades::relata(j.cfg.vista); return LRESULT(0); }
                if j.muda(id, x) { if id == Id::Auto { crate::inicia_com_windows(Some(j.auto)); } else if !matches!(id, Id::Aba(_)) { manda(j, true); } }
            }
        }
        WM_MOUSEWHEEL => if let Some(Id::Barra(i)) = j.sobre { let t = j.cfg.vista as usize; let d = ((wp.0 >> 16) as i16 as i32).signum() * 2; j.cfg.est[t][i] = (j.cfg.est[t][i] as i32 + d).clamp(0, 100) as u8; manda(j, true); acorda(j); },
        WM_KEYDOWN => if VIRTUAL_KEY(wp.0 as u16) == VK_ESCAPE { let _ = DestroyWindow(h); },
        WM_CLOSE => { let _ = DestroyWindow(h); }
        WM_DESTROY => { let _ = KillTimer(Some(h), 1); let j = Box::from_raw(std::mem::replace(&mut *std::ptr::addr_of_mut!(P), std::ptr::null_mut())); drop(j); }
        _ => return DefWindowProcW(h, m, wp, l),
    }
    LRESULT(0)
}

/// O que mudou por fora (menu, arraste) aparece no painel aberto.
pub fn atualiza(c: &Config) { unsafe { if let Some(j) = P.as_mut() { if j.cfg != *c { j.cfg = c.clone(); if !j.andando { j.andando = true; j.ult = Instant::now(); SetTimer(Some(j.hwnd), 1, 16, None); } } } } }

/// Apareceu (ou sumiu) uma versão nova: o botão do rodapé muda.
pub fn repinta() { unsafe { if let Some(j) = P.as_mut() { if !j.andando { j.andando = true; j.ult = Instant::now(); SetTimer(Some(j.hwnd), 1, 16, None); } } } }

/// Chegou leitura nova: discos ligados ou tirados aparecem na aba aberta.
pub fn acorda() { unsafe { if let Some(j) = P.as_mut() {
    let (d, q) = (crate::sensores::presentes(), crate::sensores::estado().map(|s| s.cpu_c.is_some())); if d == j.discos && q == j.calor { return; } j.discos = d; j.calor = q;
    if j.aba == 3 && !j.andando { j.andando = true; j.ult = Instant::now(); SetTimer(Some(j.hwnd), 1, 16, None); }
} } }

/// `mudo` abre fora da tela, para os ensaios.
pub fn abre(cfg: Config, auto: bool, mudo: bool) -> Result<()> { unsafe {
    if let Some(j) = P.as_ref() { let _ = SetForegroundWindow(j.hwnd); return Ok(()); }
    let e = GetDpiForSystem() as f32 / 96.0; let inst: HINSTANCE = GetModuleHandleW(None)?.into(); let ic = LoadIconW(Some(inst), PCWSTR(1 as _)).unwrap_or_default();
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, hIcon: ic, lpszClassName: w!("GotaPainel"), ..Default::default() });
    let mut a = RECT::default(); let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut a as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    let e = e.min((a.bottom - a.top) as f32 / (A + 24.0)); #[cfg(feature = "filme")] let e = crate::filme::escala_painel().unwrap_or(e);          // cabe inteiro em telas baixas (notebook de 768 linhas)
    let (w, h) = ((L * e).round() as i32, (A * e).round() as i32);
    let hw = CreateWindowExW(WS_EX_LAYERED | if mudo { WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE } else { WS_EX_APPWINDOW }, w!("GotaPainel"), w!("Personalizar o Gota"), WS_POPUP, if mudo { -20000 } else { (a.left + a.right - w) / 2 }, (a.top + a.bottom - h) / 2, w, h, None, None, Some(inst), None)?;
    let mut j = Box::new(Painel::novo(cfg, auto, e)); j.hwnd = hw; let p = j.desenha(); P = Box::into_raw(j); if let Some(a) = crate::app() { a.mede(true); }
    mostra(hw, &p); if mudo { let _ = ShowWindow(hw, SW_SHOWNOACTIVATE); } else { let _ = ShowWindow(hw, SW_SHOW); let _ = SetForegroundWindow(hw); } Ok(())
} }

/// Ensaio: aperta em (x0, y0), arrasta até (x1, y1) e solta, em unidades do painel.
pub fn toque(x0: f32, y0: f32, x1: f32, y1: f32) { unsafe {
    let Some((h, e)) = P.as_ref().map(|j| (j.hwnd, j.e)) else { return }; let l = |x: f32, y: f32| LPARAM(((((y * e) as i32) << 16) | ((x * e) as i32 & 0xffff)) as isize);
    for (m, p) in [(WM_LBUTTONDOWN, l(x0, y0)), (WM_MOUSEMOVE, l((x0 + x1) / 2.0, y1)), (WM_MOUSEMOVE, l(x1, y1)), (WM_LBUTTONUP, l(x1, y1))] { SendMessageW(h, m, None, Some(p)); }
} }
/// Para a filmagem: manda o mouse em unidades do painel e devolve o quadro seguinte.
#[cfg(feature = "filme")] pub fn rato(m: u32, x: f32, y: f32) { unsafe { if let Some((h, e)) = P.as_ref().map(|j| (j.hwnd, j.e)) { SendMessageW(h, m, None, Some(LPARAM(((((y * e) as i32) << 16) | ((x * e) as i32 & 0xffff)) as isize))); } } }
#[cfg(feature = "filme")] pub fn proximo() -> Option<Pincel> { unsafe { P.as_mut().map(|j| { j.passo(); j.desenha() }) } }
#[cfg(feature = "filme")] pub fn fecha() { unsafe { if let Some(h) = P.as_ref().map(|j| j.hwnd) { let _ = DestroyWindow(h); } } }
pub fn aberto() -> bool { unsafe { !P.is_null() } }

/// Grava as abas em BMP, sem abrir janela, com os ajustes dados.
pub fn fotos(pasta: &str, cfg: &Config, nome: &str) {
    for i in 0..ABAS.len() as u8 { let mut j = Painel::novo(cfg.clone(), true, 1.0); j.aba = i; let p = j.desenha(); let t = Instant::now(); let _ = j.desenha(); let t1 = t.elapsed(); j.pronta = None; let t = Instant::now(); let _ = j.desenha(); eprintln!("aba {i}: {t1:?} por quadro, {:?} mexendo no vidro", t.elapsed()); let _ = std::fs::write(format!("{pasta}/painel_{nome}_{i}.bmp"), bmp(&p)); }
}
