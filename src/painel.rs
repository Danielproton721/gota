//! Painel de personalização. Cada mudança vale na hora, nos widgets e na prévia, e é gravada ao soltar.
use crate::config::*;
use crate::fisica::Mola;
use crate::ia;
use crate::retro::CORES;
use crate::pele::Pele;
use crate::pincel::{ret, rgb, sdf_hora, Cor, Lado::*, Peso::*, Pincel};
use crate::tela::{self, Tela};
use crate::ui::*;
use crate::widgets::{self, MUSICA, N, NOMES, RAIO_DISCO, TRACOS};
use std::time::Instant;
use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

pub const L: f32 = 420.0;
pub const A: f32 = 716.0;
/// Botões do rodapé: x, y, largura e altura.
const RELATO: [f32; 4] = [116.0, 670.0, 106.0, 32.0];
const BUSCA: [f32; 4] = [230.0, 670.0, 170.0, 32.0];
/// Trilho das barras: x inicial e largura.
const TRILHO: (f32, f32) = (134.0, 206.0);

/// Tudo em que dá para clicar. `E` é ajuste do tema (CANTOS...), `G` é geral; o segundo número é o valor.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Id { Fechar, Tema(u8), Cor(u8), Aba(u8), Barra(usize), E(usize, u8), G(usize, u8), ViraE(usize), ViraG(usize), Widget(usize), Tamanho(usize, u8), Formato(usize, u8), Disco(u8), Chave, Auto, Padrao, Busca, Relato }

pub struct Painel { pub hwnd: HWND, cfg: Config, auto: bool, aba: u8, e: f32, fundo: Pincel, molas: Vec<(u16, Mola)>, sobre: Option<Id>, apertado: Option<Id>, ult: Instant, sdf: (String, Vec<f32>), pronta: Option<(Config, u8, String, Vec<u8>)>, andando: bool,
    /// A cara do painel, o último quadro mostrado e o que está saindo na troca de tema.
    pele: Pele, ultimo: Vec<u8>, saindo: (Vec<u8>, bool), vira: Mola,
    /// Discos do PC e se há de onde ler a temperatura do processador (None até a primeira leitura).
    discos: Vec<(u8, String)>, calor: Option<bool>,
    /// O que foi copiado não parecia uma chave da DeepSeek.
    recusa: bool }

static mut P: *mut Painel = std::ptr::null_mut();
const BARRAS: [(usize, &str); 5] = [(CANTOS, "Cantos"), (DESFOQUE, "Desfoque"), (OPACO, "Opacidade"), (REFRACAO, "Refração"), (PRISMA, "Prisma")];
/// Barras da aba de aparência e a altura da primeira: no Windows 98 só há cor, opacidade e sombra; no Painel, a luz e o vidro.
fn barras(c: &Config) -> (&'static [(usize, &'static str)], f32) { if c.carro() { (&[(BRILHO, "Brilho da luz"), (REFLEXO, "Reflexo")], 462.0) } else if c.w98() { (&[(OPACO, "Opacidade")], 434.0) } else { (&BARRAS, 308.0) } }
/// Distância entre as barras.
const PASSO: f32 = 36.0;
const CARTAO: (f32, f32) = (120.0, 130.0);
fn cor_em(i: usize) -> (f32, f32) { (20.0 + CARTAO.1 * (i % 3) as f32, 320.0 + 45.0 * (i / 3) as f32) }
/// Onde ficam as luzes e as telas do Painel (centro).
fn luz_em(i: usize) -> (f32, f32) { (216.0 + 42.0 * i as f32, 318.0) }
fn tela_em(i: usize) -> (f32, f32) { (220.0 + 72.0 * i as f32, 368.0) }
fn widget_y(i: usize) -> f32 { 370.0 + i as f32 * 37.0 }
const SDF: (usize, usize) = (260, 112);
const ABAS: [&str; 5] = ["Vidro", "Estilos", "Widgets", "Desempenho", "IA"];
/// x e largura de cada aba, conforme o nome.
const FAIXAS: [(f32, f32); 5] = [(20.0, 68.0), (88.0, 75.0), (163.0, 79.0), (242.0, 102.0), (344.0, 56.0)];
/// Chaves da aba IA: altura de cada uma, na ordem de ia::NOMES_IA. O botão da chave da DeepSeek fica na linha dela.
const IAS: [f32; ia::NIA] = [324.0, 374.0, 424.0];
const CHAVE: [f32; 4] = [212.0, 408.0, 102.0, 32.0];
/// Chaves da aba Desempenho: opção, nome e altura.
const MEDIDAS: [(usize, &str, f32); 4] = [(PROC, "Processador", 320.0), (VIDEO, "Placa de vídeo", 357.0), (MEMO, "Memória RAM", 394.0), (GRAUS, "Temperaturas", 435.0)];
fn disco_em(i: usize) -> (f32, f32) { (20.0 + 130.0 * (i % 3) as f32, 494.0 + 43.0 * (i / 3) as f32) }

impl Painel {
    fn novo(cfg: Config, auto: bool, e: f32) -> Self {
        let pele = Pele::de(&cfg);
        Self { hwnd: HWND::default(), cfg, auto, aba: 0, e, fundo: pele.painel(L, A, e), pele, ultimo: vec![], saindo: (vec![], false), vira: Mola::nova(1.0, 0.34, 1.0), molas: vec![], sobre: None, apertado: None, ult: Instant::now(), sdf: Default::default(), pronta: None, andando: false, discos: crate::sensores::presentes(), calor: crate::sensores::estado().map(|s| s.cpu_c.is_some()), recusa: false }
    }
    /// Valor animado: na primeira vez já nasce no lugar, depois persegue o alvo.
    fn m(&mut self, k: u16, alvo: f32) -> f32 {
        if let Some((_, m)) = self.molas.iter_mut().find(|x| x.0 == k) { m.alvo = alvo; m.x } else { self.molas.push((k, Mola::nova(alvo, 0.30, 0.88))); alvo }
    }
    /// Onde ficam o formato e o tamanho de cada widget: x e largura. No Vista e no 98 a caixinha vem antes do nome, e sobra espaço à direita.
    fn colunas(&self) -> [(f32, f32); 2] { if self.pele.preta() { [(124.0, 92.0), (224.0, 112.0)] } else { [(148.0, 112.0), (270.0, 130.0)] } }
    /// Áreas clicáveis da aba atual: a mesma lista serve ao mouse e ao desenho das seleções.
    fn areas(&self) -> Vec<(Id, [f32; 4])> {
        let mut v = vec![(Id::Fechar, self.pele.area_fechar(L, 34.0)), ];
        for i in 0..NT as u8 { let l = 380.0 / NT as f32; v.push((Id::Tema(i), [20.0 + l * i as f32, 204.0, l, 36.0])); }
        for (i, f) in FAIXAS.iter().enumerate() { v.push((Id::Aba(i as u8), [f.0, 248.0, f.1, 40.0])); }
        let seg = |v: &mut Vec<_>, f: &dyn Fn(u8) -> Id, n: u8, y: f32| { let l = 266.0 / n as f32; for i in 0..n { v.push((f(i), [134.0 + l * i as f32, y - 20.0, l, 40.0])); } };
        let vira = |v: &mut Vec<_>, id: Id, y: f32| v.push((id, [20.0, y - 19.0, L - 40.0, 38.0]));
        match self.aba {
            0 => {
                let (b, y) = barras(&self.cfg); for (i, b) in b.iter().enumerate() { v.push((Id::Barra(b.0), [TRILHO.0 - 14.0, y + PASSO * i as f32 - 17.0, TRILHO.1 + 28.0, 34.0])); }
                if self.cfg.w98() { for i in 0..CORES.len() { let (x, y) = cor_em(i); v.push((Id::Cor(i as u8), [x, y, CARTAO.0, 36.0])); } vira(&mut v, Id::ViraE(SOMBRA), 474.0); }
                else if self.cfg.carro() { for i in 0..5 { let (x, y) = luz_em(i); v.push((Id::E(LUZES, i as u8), [x - 20.0, y - 20.0, 40.0, 40.0])); } for i in 0..3 { let (x, y) = tela_em(i); v.push((Id::E(TELA, i as u8), [x - 34.0, y - 20.0, 68.0, 40.0])); } seg(&mut v, &|i| Id::E(AGULHA, i), 3, 418.0); vira(&mut v, Id::ViraE(PARTIDA), 548.0); vira(&mut v, Id::ViraE(TREME), 588.0); }
                else { vira(&mut v, Id::ViraE(LUZ), 504.0); vira(&mut v, Id::ViraE(SOMBRA), 542.0); seg(&mut v, &|i| Id::G(BOLHAS, i), 3, 584.0); }
            }
            1 => {
                for i in 0..3u8 { v.push((Id::E(ROSTO, i), [20.0 + 130.0 * i as f32, 318.0, 120.0, 74.0])); v.push((Id::E(PLAYER, i), [20.0 + 130.0 * i as f32, 538.0, 120.0, 74.0])); }
                seg(&mut v, &|i| Id::G(DOZE, i), 2, 416.0); seg(&mut v, &|i| Id::G(TRACO, i), 3, 456.0); vira(&mut v, Id::ViraG(DATA), 494.0);
            }
            4 => { if ia::tem_chave() || self.cfg.ger[IA + ia::DEEPSEEK] == 1 { v.push((Id::Chave, CHAVE)); } for (k, y) in IAS.iter().enumerate() { v.push((Id::ViraG(IA + k), [20.0, y - 21.0, L - 40.0, 48.0])); } if !self.cfg.carro() { seg(&mut v, &|i| Id::G(FOCO, i), 2, 494.0); } seg(&mut v, &|i| Id::G(ANEL, i), 3, if self.cfg.carro() { 494.0 } else { 536.0 }); }
            3 => { for (k, _, y) in MEDIDAS { vira(&mut v, Id::ViraG(k), y); } for (i, d) in self.lista().iter().enumerate() { let (x, y) = disco_em(i); v.push((Id::Disco(d.0), [x, y, 120.0, 36.0])); } }
            _ => { vira(&mut v, Id::ViraG(ESCONDIDO), 318.0); let [(x, l), (x2, l2)] = self.colunas();
                for i in 0..N { for k in 0..2u8 { v.push((Id::Formato(i, k), [x + l / 2.0 * k as f32, widget_y(i) - 18.0, l / 2.0, 36.0])); } for k in 0..3u8 { v.push((Id::Tamanho(i, k), [x2 + l2 / 3.0 * k as f32, widget_y(i) - 18.0, l2 / 3.0, 36.0])); } v.push((Id::Widget(i), [20.0, widget_y(i) - 18.0, L - 40.0, 36.0])); } vira(&mut v, Id::Auto, 566.0); }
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
        let antes = (self.cfg.clone(), self.auto, self.aba); let t = self.cfg.tema as usize; let vira = |v: &mut u8| *v = 1 - *v;
        match id {
            Id::Tema(v) => self.cfg.tema = v, Id::Cor(v) => self.cfg.est[t][COR] = v, Id::Aba(i) => self.aba = i,
            Id::Barra(i) => self.cfg.est[t][i] = ((x - TRILHO.0) / TRILHO.1 * 100.0).round().clamp(0.0, 100.0) as u8,
            Id::E(i, v) => self.cfg.estilo(i, v), Id::G(i, v) => self.cfg.ger[i] = v, Id::ViraE(i) => vira(&mut self.cfg.est[t][i]), Id::ViraG(i) => vira(&mut self.cfg.ger[i]),
            // com tudo escondido, escolher um widget mostra só ele
            Id::Widget(i) => if self.cfg.ger[ESCONDIDO] == 1 { self.cfg.ger[ESCONDIDO] = 0; self.cfg.ligado = std::array::from_fn(|k| k == i); } else { self.cfg.ligado[i] = !self.cfg.ligado[i]; },
            Id::Tamanho(i, k) => self.cfg.tamanho[i] = k, Id::Formato(i, k) => self.cfg.formata(i, k == 1),
            Id::Disco(l) => self.cfg.troca_disco(l - b'A'),
            Id::Chave => if ia::tem_chave() { ia::tira_chave(); self.recusa = false; } else { self.recusa = !ia::cola_chave(); },
            Id::Auto => self.auto = !self.auto, Id::Padrao => self.cfg.restaura(), Id::Fechar | Id::Busca | Id::Relato => {}
        }
        antes != (self.cfg.clone(), self.auto, self.aba)
    }
    fn passo(&mut self) -> bool {
        let dt = self.ult.elapsed().as_secs_f32().min(0.05); #[cfg(feature = "filme")] let dt = crate::filme::passo().unwrap_or(dt);
        self.ult = Instant::now(); let mut anda = false;
        for m in self.molas.iter_mut().map(|m| &mut m.1).chain([&mut self.vira]) { m.passo(dt); anda |= !m.parada(); } anda
    }

    /// Tamanho da janela em pixels.
    fn medida(&self) -> (i32, i32) { ((L * self.e).round() as i32, (A * self.e).round() as i32) }
    /// Refaz o desenho em outra escala. Devolve se mudou.
    fn escala(&mut self, e: f32) -> bool {
        if (e - self.e).abs() < 1e-3 { return false; }
        self.e = e; self.fundo = self.pele.painel(L, A, e); self.pronta = None; self.saindo = (vec![], false); self.vira.fixa(1.0); true
    }
    /// Põe a janela com o canto em (x, y), já no tamanho certo.
    unsafe fn poe(&mut self, x: i32, y: i32) { let (w, h) = self.medida(); let _ = SetWindowPos(self.hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE); let p = self.desenha(); mostra(self.hwnd, &p); }

    fn previa(&mut self, p: &mut Pincel) {
        // só recalcula a óptica quando algo dela muda; passar o mouse ou trocar de aba reaproveita
        let (x, y, w, h, raio) = self.pele.previa(); let (cx, cy) = (x + w / 2.0, y + h / 2.0); let v = self.cfg.tema; let agora = widgets::hora(&widgets::agora(), &self.cfg);
        let faixa = (y * self.e) as usize * p.w * 4..((y + h) * self.e).ceil() as usize * p.w * 4; let aba = (self.aba == 1) as u8;
        if let Some((_, _, _, px)) = self.pronta.as_ref().filter(|f| f.0 == self.cfg && f.1 == aba && f.2 == agora) { p.px[faixa].copy_from_slice(px); return; }
        p.forma_cor(cx, cy, w / 2.0, h / 2.0, |a, b| { let c = cenario(v, a, b, h, 0.0); (ret(a, b, w / 2.0, h / 2.0, raio), [c[0], c[1], c[2], 1.0]) });
        let r = self.cfg.f(CANTOS); let c = &self.cfg; let t = widgets::agora(); let hora = widgets::hora(&t, c);
        if c.w98() { crate::retro::miniatura(p, cx, cy, h, &t, c); }
        else if c.carro() { crate::carro::miniatura(p, cx, cy, &t, c); }
        else if self.aba == 1 && c.e(ROSTO) == 0 {
            let traco = c.ger[TRACO] as usize; let k = format!("{hora}|{traco}|{}", crate::macio(c));
            if self.sdf.0 != k { self.sdf = (k, sdf_hora(&hora, SDF.0, SDF.1, 86.0, TRACOS[traco], crate::macio(c).min(4))); }
            let s = &self.sdf.1; let le = |i: i32, j: i32| s[(j.clamp(0, SDF.1 as i32 - 1) as usize) * SDF.0 + i.clamp(0, SDF.0 as i32 - 1) as usize];
            let d = |a: f32, b: f32| { let (u, v) = (a + SDF.0 as f32 / 2.0 - 0.5, b + SDF.1 as f32 / 2.0 - 0.5); let (i, j) = (u.floor(), v.floor()); let (f, g) = (u - i, v - j); let (i, j) = (i as i32, j as i32);
                (le(i, j) * (1.0 - f) + le(i + 1, j) * f) * (1.0 - g) + (le(i, j + 1) * (1.0 - f) + le(i + 1, j + 1) * f) * g };
            vidro(p, cx, cy, (0.0, 0.0), h, &Forma { hx: 128.0, hy: 50.0, bisel: 8.0, claro: 1.0, d: &d }, c);
        } else if self.aba == 1 && c.e(ROSTO) == 2 {
            vidro(p, cx, cy, (0.0, 0.0), h, &Forma { hx: 58.0, hy: 58.0, bisel: 15.0, claro: 0.0, d: &|a, b| a.hypot(b) - 58.0 }, c);
            ponteiros(p, cx, cy, 58.0, t.wHour as f32 + t.wMinute as f32 / 60.0, BRANCO);
        } else {
            let (hx, hy) = (118.0, 46.0); let r = r * hy;
            vidro(p, cx, cy, (0.0, 0.0), h, &Forma { hx, hy, bisel: 18.0, claro: 0.0, d: &|a, b| { let (qx, qy) = ((a.abs() - hx + r).max(0.0), (b.abs() - hy + r).max(0.0)); let q = if qx > 0.0 && qy > 0.0 { (qx.powf(2.45) + qy.powf(2.45)).powf(1.0 / 2.45) } else { qx.max(qy) }; if qx > 0.0 || qy > 0.0 { q - r } else { (a.abs() - hx).max(b.abs() - hy) } } }, c);
            p.texto(&hora, cx, cy + 15.0, 44.0, TRACOS[c.ger[TRACO] as usize], Meio, BRANCO, 0.0);
        }
        self.pronta = Some((self.cfg.clone(), aba, agora, p.px[faixa].to_vec()));
    }

    fn desenha(&mut self) -> Pincel {
        let pl = Pele::de(&self.cfg);
        if pl != self.pele {     // o tema mudou: o painel troca de cara, partindo do quadro que estava na tela
            self.saindo = (std::mem::take(&mut self.ultimo), pl.velha() || self.pele.velha()); self.vira.fixa(0.0); self.vira.alvo = 1.0; self.pele = pl; self.fundo = pl.painel(L, A, self.e); self.pronta = None;
        }
        let mut p = self.fundo.clone(); let c = self.cfg.clone(); let (forte, suave) = (pl.texto(), pl.suave());
        let rot = |p: &mut Pincel, t: &str, y: f32| { pl.escreve(p, t, 24.0, y + 5.0, 15.0, Normal, Esq, forte, 0.0); }; let com_chave = |p: &mut Pincel, t: &str, y: f32| { pl.escreve(p, t, pl.margem(), y + 5.0, 15.0, Normal, Esq, forte, 0.0); };
        let nota = |p: &mut Pincel, t: &str, x: f32, y: f32| { pl.escreve(p, t, x, y, 12.5, Normal, Esq, suave, 330.0); }; let secao = |p: &mut Pincel, t: &str, y: f32| { pl.escreve(p, t, 24.0, y, 13.0, Semi, Esq, suave, 0.0); };
        pl.fechar(&mut p, L, 34.0, self.sobre == Some(Id::Fechar), self.apertado == Some(Id::Fechar));
        self.previa(&mut p);
        let s = self.m(1, c.tema as f32); pl.seletor(&mut p, 20.0, 204.0, 380.0, 36.0, &NOMES_CURTOS, s);
        let ab = self.m(2, self.aba as f32); let mut abas = ABAS; if c.w98() { abas[0] = "Janela"; } else if c.carro() { abas[0] = "Painel"; } pl.abas(&mut p, &abas, &FAIXAS, ab);
        match self.aba {
            0 => {
                let (lista, y0) = barras(&c); for (i, (k, n)) in lista.iter().enumerate() {
                    let y = y0 + PASSO * i as f32; rot(&mut p, n, y); let v = if self.apertado == Some(Id::Barra(*k)) { let v = c.f(*k); if let Some(m) = self.molas.iter_mut().find(|m| m.0 == 10 + i as u16) { m.1.fixa(v); } v } else { self.m(10 + i as u16, c.f(*k)) }.clamp(0.0, 1.0);
                    let g = self.m(20 + i as u16, (self.apertado == Some(Id::Barra(*k))) as u8 as f32); pl.barra(&mut p, TRILHO.0, TRILHO.1, y, v, g);
                    pl.escreve(&mut p, &c.e(*k).to_string(), L - 22.0, y + 5.0, 14.0, Semi, Dir, suave, 0.0);
                }
                if c.w98() {
                    secao(&mut p, "Cor do título", 309.0); for i in 0..CORES.len() { let (x, y) = cor_em(i); crate::retro::amostra(&mut p, x, y, CARTAO.0, 36.0, i, c.e(COR) as usize == i); }
                    com_chave(&mut p, "Sombra", 474.0); let v = self.m(31, c.f(SOMBRA)); pl.chave(&mut p, L, 474.0, v); pl.linha(&mut p, 24.0, 504.0, L - 48.0);
                    for (i, t) in ["No título de cada janela, o × esconde o widget e o ? abre", "este painel. No calendário, as setas trocam o mês e o ano;", "clique no dia grande para voltar a hoje."].into_iter().enumerate() { nota(&mut p, t, 24.0, 530.0 + 17.0 * i as f32); }
                } else if c.carro() {
                    rot(&mut p, "Luz do painel", 318.0); for i in 0..5 { let (x, y) = luz_em(i); crate::carro::bolinha(&mut p, x, y, i); let v = self.m(150 + i as u16, (c.e(LUZES) as usize == i) as u8 as f32); crate::carro::escolhido(&mut p, x - 15.0, y - 15.0, 30.0, 30.0, 15.0, v); }
                    rot(&mut p, "Tela do relógio", 368.0); for i in 0..3 { let (x, y) = tela_em(i); crate::carro::telinha(&mut p, x, y, i, &c); let v = self.m(155 + i as u16, (c.e(TELA) as usize == i) as u8 as f32); crate::carro::escolhido(&mut p, x - 34.0, y - 21.0, 68.0, 42.0, 9.0, v); }
                    rot(&mut p, "Ponteiro", 418.0); let v = self.m(158, c.e(AGULHA) as f32); pl.seletor(&mut p, 134.0, 402.0, 266.0, 32.0, &["Vermelho", "Branco", "Âmbar"], v); pl.linha(&mut p, 24.0, 524.0, L - 48.0);
                    for (i, (k, n, y)) in [(PARTIDA, "Dar partida ao ligar o PC", 548.0), (TREME, "Ponteiro treme na faixa vermelha", 588.0)].into_iter().enumerate() { com_chave(&mut p, n, y); let v = self.m(159 + i as u16, c.e(k) as f32); pl.chave(&mut p, L, y, v); }
                } else {
                    pl.linha(&mut p, 24.0, 478.0, L - 48.0);
                    for (i, (k, n, y)) in [(LUZ, "Luz nas bordas", 504.0), (SOMBRA, "Sombra", 542.0)].into_iter().enumerate() { com_chave(&mut p, n, y); let v = self.m(30 + i as u16, c.f(k)); pl.chave(&mut p, L, y, v); }
                    rot(&mut p, "Bolhas", 584.0); let v = self.m(32, c.ger[BOLHAS] as f32); pl.seletor(&mut p, 134.0, 568.0, 266.0, 32.0, &["Sempre", "Ao tocar", "Nunca"], v);
                }
            }
            1 => {
                secao(&mut p, "Relógio", 309.0); secao(&mut p, "Player", 529.0);
                for i in 0..3u8 { self.cartao(&mut p, 318.0, i, false); self.cartao(&mut p, 538.0, i, true); }
                rot(&mut p, "Formato", 416.0); let v = self.m(40, c.ger[DOZE] as f32); pl.seletor(&mut p, 134.0, 400.0, 266.0, 32.0, &["24 horas", "12 horas"], v);
                rot(&mut p, "Traço", 456.0); let v = self.m(41, c.ger[TRACO] as f32); pl.seletor(&mut p, 134.0, 440.0, 266.0, 32.0, &["Fino", "Médio", "Grosso"], v);
                com_chave(&mut p, "Mostrar data", 494.0); let v = self.m(42, c.ger[DATA] as f32); pl.chave(&mut p, L, 494.0, v);
            }
            4 => {
                let tem = ia::tem_chave(); let notas = ["Do Claude Code deste PC", if ia::tem_codex() { "Do Codex deste PC" } else { "O Codex não está neste PC" }, if self.recusa { "Isso não é uma chave" } else if c.ger[IA + ia::DEEPSEEK] == 0 { "Saldo da conta na API" } else if tem { "Chave guardada" } else { "Copie a chave da API" }];
                for (k, y) in IAS.into_iter().enumerate() {
                    let x = pl.margem(); let d = if pl.preta() { 32.0 } else { 0.0 }; if pl.preta() { widgets::icone_ia(&mut p, k, 24.0, y - 10.0, 24.0); } pl.escreve(&mut p, ia::NOMES_IA[k], x + d, y - 1.0, 15.0, Semi, Esq, forte, 0.0);
                    pl.escreve(&mut p, notas[k], x + d, y + 16.5, 12.5, Normal, Esq, suave, if k == ia::DEEPSEEK && (tem || c.ger[IA + k] == 1) { CHAVE[0] - x - d - 4.0 } else { 270.0 }); let v = self.m(140 + k as u16, c.ger[IA + k] as f32); pl.chave(&mut p, L, if pl.preta() { y + 3.0 } else { y - 6.0 }, v);
                }
                if tem || c.ger[IA + ia::DEEPSEEK] == 1 { let k = self.m(123, (self.apertado == Some(Id::Chave) && self.sobre == Some(Id::Chave)) as u8 as f32); pl.botao(&mut p, CHAVE, if tem { "Tirar chave" } else { "Colar chave" }, 13.0, (self.sobre == Some(Id::Chave)) as u8 as f32, k, false); }
                pl.linha(&mut p, 24.0, 460.0, L - 48.0);
                if !c.carro() { rot(&mut p, "Anel de fora", 494.0); let v = self.m(44, c.ger[FOCO] as f32); pl.seletor(&mut p, 134.0, 478.0, 266.0, 32.0, &["Semana", "5 horas"], v); }
                let y = if c.carro() { 494.0 } else { 536.0 }; rot(&mut p, if c.carro() { "Luz do aro" } else { "Efeito" }, y); let v = self.m(43, c.ger[ANEL] as f32); pl.seletor(&mut p, 134.0, y - 16.0, 266.0, 32.0, &["Pulsa", "Só gira", "Parado"], v);
                for (i, t) in (if c.carro() { ["O tanque mostra quanto resta do limite mais apertado.", "Bomba âmbar: nesse ritmo, acaba antes de renovar."] } else { ["O número no meio é quanto resta do limite mais apertado.", "Âmbar: nesse ritmo, o limite acaba antes de renovar."] }).into_iter().enumerate() { pl.escreve(&mut p, t, 24.0, if c.carro() { 540.0 } else { 578.0 } + 17.0 * i as f32, 12.5, Normal, Esq, suave, 372.0); }
            }
            3 => {
                for (i, (k, n, y)) in MEDIDAS.into_iter().enumerate() { com_chave(&mut p, n, if k == GRAUS { y - 7.0 } else { y }); let v = self.m(80 + i as u16, c.ger[k] as f32); pl.chave(&mut p, L, if k == GRAUS && !pl.preta() { y - 7.0 } else { y }, v); }
                nota(&mut p, if self.calor == Some(false) && c.ger[GRAUS] == 1 { "Processador: só com Core Temp ou Afterburner aberto" } else { "Do processador e da placa de vídeo" }, pl.margem(), 449.0);
                pl.linha(&mut p, 24.0, 466.0, L - 48.0); secao(&mut p, "Discos", 486.0); pl.escreve(&mut p, "Espaço nos SSDs e HDs", L - 24.0, 486.0, 12.5, Normal, Dir, suave, 0.0);
                for (i, (l, nome)) in self.lista().into_iter().enumerate() {
                    let (x, y) = disco_em(i); let v = self.m(90 + (l - b'A') as u16, (c.discos >> (l - b'A') & 1) as f32).clamp(0.0, 1.0); let q = (self.sobre == Some(Id::Disco(l))) as u8 as f32; let d = pl.cartao(&mut p, [x, y, 120.0, 36.0], 12.0, v, q);
                    pl.escreve(&mut p, &if nome.is_empty() { format!("Disco {}:", l as char) } else { format!("{}: {nome}", l as char) }, x + 60.0 + d, y + 23.0 + d, 13.5, Semi, Meio, pl.no_cartao(v), 104.0);
                }
            }
            _ => {
                let n = (0..N).filter(|i| c.aparece(*i)).count(); pl.escreve(&mut p, "Mostrar na tela", pl.margem(), 316.0, 15.0, Semi, Esq, forte, 0.0);
                nota(&mut p, &match n { 0 => "Nenhum widget visível".into(), 1 => format!("1 widget de {N}"), _ => format!("{n} widgets de {N}") }, pl.margem(), 334.0);
                let v = self.m(50, 1.0 - c.ger[ESCONDIDO] as f32); pl.chave(&mut p, L, if pl.preta() { 320.0 } else { 311.0 }, v); pl.linha(&mut p, 24.0, 348.0, L - 48.0);
                let col = self.colunas(); for (t, (x, l)) in ["Formato", "Tamanho"].into_iter().zip(col) { pl.escreve(&mut p, t, x + l / 2.0, 334.0, 13.0, Normal, Meio, suave, 0.0); }
                for i in 0..N { let y = widget_y(i); let v = self.m(51 + i as u16, c.aparece(i) as u8 as f32); let cor = if pl.preta() { let f = forte; [f[0], f[1], f[2], 0.60 + 0.40 * v.clamp(0.0, 1.0)] } else { forte }; pl.escreve(&mut p, NOMES[i], pl.margem(), y + 5.0, 15.0, Normal, Esq, cor, 0.0); pl.chave(&mut p, L, y, v);
                    let (f, k) = (self.m(130 + i as u16, c.quadrado(i) as u8 as f32), self.m(62 + i as u16, c.tamanho[i] as f32)); pl.seletor(&mut p, col[0].0, y - 16.0, col[0].1, 32.0, &["2×1", "1×1"], f); pl.seletor(&mut p, col[1].0, y - 16.0, col[1].1, 32.0, &["P", "M", "G"], k);
                    if !pl.velha() { for (x, l) in col { pl.apaga(&mut p, x, y - 16.0, l, 32.0, 1.0 - v); } } }
                pl.linha(&mut p, 24.0, 542.0, L - 48.0);
                com_chave(&mut p, "Iniciar com o Windows", 566.0); let v = self.m(61, self.auto as u8 as f32); pl.chave(&mut p, L, 566.0, v);
            }
        }
        let aperto = |j: &mut Self, i: u16, id: Id| j.m(120 + i, (j.apertado == Some(id) && j.sobre == Some(id)) as u8 as f32); let sobre = |j: &Self, id: Id| (j.sobre == Some(id)) as u8 as f32;
        let t = format!("Restaurar o {}", NOMES_TEMA[c.tema as usize]);
        if pl.preta() { p.texto(&t, L / 2.0, 643.0, 13.5, Semi, Meio, if self.sobre == Some(Id::Padrao) { forte } else { suave }, 0.0); }
        else { let k = aperto(self, 2, Id::Padrao); pl.botao(&mut p, [L / 2.0 - 90.0, 622.0, 180.0, 32.0], &t, 13.5, sobre(self, Id::Padrao), k, false); }
        // rodapé: a versão instalada, o relato de bug e o botão que procura (ou baixa) a mais nova
        let nova = crate::app().and_then(|a| a.nova.as_ref().map(|n| n.versao.clone()));
        if pl.preta() { pl.linha(&mut p, 24.0, 660.0, L - 48.0); } pl.escreve(&mut p, &format!("Gota {}", crate::novidades::VERSAO), 24.0, 691.0, 13.5, Semi, Esq, suave, 0.0);
        let busca = nova.as_ref().map_or("Verificar atualização".into(), |n| format!("Atualizar para a {n}"));
        for (i, (id, r, t, claro)) in [(Id::Relato, RELATO, "Relatar bug", false), (Id::Busca, BUSCA, busca.as_str(), nova.is_some())].into_iter().enumerate() { let k = aperto(self, i as u16, id); pl.botao(&mut p, r, t, 13.5, sobre(self, id), k, claro); }
        if self.vira.x < 0.999 { crate::pele::mistura(&mut p, &self.saindo.0, self.vira.x, self.saindo.1); } else { self.saindo.0 = vec![]; }
        self.ultimo.clone_from(&p.px); p
    }
    fn cartao(&mut self, p: &mut Pincel, y: f32, i: u8, player: bool) {
        let campo = if player { PLAYER } else { ROSTO }; let x = 20.0 + 130.0 * i as f32; let id = Id::E(campo, i); let pl = self.pele;
        let v = self.m(70 + i as u16 + 3 * player as u16, (self.cfg.e(campo) == i && !(player && self.cfg.quadrado(MUSICA))) as u8 as f32).clamp(0.0, 1.0); let q = (self.sobre == Some(id)) as u8 as f32;
        let desce = pl.cartao(p, [x, y, 120.0, 74.0], 15.0, v, q); let cx = x + 60.0;
        let nomes = match (player, pl.velha()) { _ if pl.carro() => if player { ["Som de carro", "Compacto", "Com capa"] } else { ["Quartzo", "Só a hora", "Ponteiros"] }, (true, _) => ["Completo", "Compacto", "Capa grande"], (_, true) => ["Digital", "Texto", "Ponteiros"], _ => ["Vidro", "Placa", "Ponteiros"] };
        let (t, f) = if pl.preta() { (rgb(0xffffff, 0.92), rgb(0xffffff, 0.24)) } else { (rgb(0x1b4552, 0.95), rgb(0x1b4552, 0.24)) };
        if pl.velha() { crate::retro::icone(p, cx + desce, y + 28.0 + desce, player, i); }
        else if pl.carro() { let c = self.cfg.clone(); crate::carro::icone(p, cx, y + 29.0, player, i, &c); }
        else if player {
            match i {
                0 => { p.barra(cx - 34.0, y + 11.0, 68.0, 34.0, 7.0, f); p.barra(cx - 29.0, y + 16.0, 13.0, 13.0, 3.0, t); p.barra(cx - 12.0, y + 18.0, 32.0, 3.0, 1.5, t); p.barra(cx - 12.0, y + 24.0, 20.0, 3.0, 1.5, t); p.barra(cx - 29.0, y + 33.0, 58.0, 2.0, 1.0, t); for d in [-9.0, 0.0, 9.0] { p.circulo(cx + d, y + 39.5, 2.0, t); } }
                1 => { p.barra(cx - 38.0, y + 18.0, 76.0, 20.0, 8.0, f); p.barra(cx - 33.0, y + 22.0, 12.0, 12.0, 3.0, t); p.barra(cx - 16.0, y + 24.0, 22.0, 3.0, 1.5, t); p.barra(cx - 16.0, y + 30.0, 14.0, 2.0, 1.0, t); for d in [14.0, 22.0, 30.0] { p.circulo(cx + d, y + 28.0, 2.2, t); } }
                _ => { p.barra(cx - 15.0, y + 7.0, 30.0, 42.0, 6.0, f); p.barra(cx - 11.0, y + 11.0, 22.0, 22.0, 3.0, t); p.barra(cx - 11.0, y + 36.5, 22.0, 2.0, 1.0, t); for d in [-6.0, 0.0, 6.0] { p.circulo(cx + d, y + 43.5, 1.7, t); } }
            }
        } else {
            let com = |a: f32| [t[0], t[1], t[2], a];
            match i {
                0 => { p.texto("10:09", cx, y + 39.0, 30.0, Forte, Meio, com(0.50), 0.0); p.texto("10:09", cx - 0.6, y + 38.2, 30.0, Forte, Meio, com(0.46), 0.0); }
                1 => { p.barra(cx - 36.0, y + 12.0, 72.0, 34.0, 9.0, f); p.texto("10:09", cx, y + 35.0, 19.0, Semi, Meio, com(1.0), 0.0); }
                _ => { p.circulo(cx, y + 28.0, 19.0, f); ponteiros(p, cx, y + 28.0, 19.0, 10.15, com(1.0)); }
            }
        }
        pl.escreve(p, nomes[i as usize], cx + desce, y + 65.0 + desce, 12.5, Semi, Meio, pl.no_cartao(v), 0.0);
    }
}
fn ponteiros(p: &mut Pincel, cx: f32, cy: f32, r: f32, h: f32, cor: Cor) {
    let volta = std::f32::consts::TAU; let k = r / RAIO_DISCO;
    if r > 30.0 { for i in 0..12 { let g = i as f32 / 12.0 * volta; p.risco(cx + g.sin() * r * 0.80, cy - g.cos() * r * 0.80, cx + g.sin() * r * 0.88, cy - g.cos() * r * 0.88, 1.1, cor); } }
    for (g, l, e) in [(h % 12.0 / 12.0 * volta, 50.0, 3.4), (h.fract() * volta, 74.0, 2.4)] { p.risco(cx, cy, cx + g.sin() * l * k, cy - g.cos() * l * k, (e * k).max(1.1), cor); }
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    let Some(j) = P.as_mut() else { return DefWindowProcW(h, m, wp, l) };
    let ponto = |v: isize| ((v & 0xffff) as i16 as i32, ((v >> 16) & 0xffff) as i16 as i32); let xy = || { let p = ponto(l.0); (p.0 as f32 / j.e, p.1 as f32 / j.e) };
    // aplica nos widgets; a barra só grava no arquivo quando é solta
    let manda = |j: &Painel, grava: bool| if let Some(a) = crate::app() { a.muda(j.cfg.clone(), grava); };
    let acorda = |j: &mut Painel| if !j.andando { j.andando = true; j.ult = Instant::now(); SetTimer(Some(h), 1, 16, None); };
    match m {
        WM_TIMER => { let anda = j.passo(); let p = j.desenha(); mostra(h, &p); if !anda && j.vira.parada() && j.molas.iter().all(|m| m.1.parada()) { j.andando = false; let _ = KillTimer(Some(h), 1); } }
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
                if id == Id::Relato { crate::novidades::relata(j.cfg.tema); return LRESULT(0); }
                if j.muda(id, x) || id == Id::Chave { if id == Id::Chave { if let Some(a) = crate::app() { a.pede_ias(); } } else if id == Id::Auto { crate::inicia_com_windows(Some(j.auto)); } else if !matches!(id, Id::Aba(_)) { manda(j, true); } }
            }
        }
        WM_MOUSEWHEEL => if let Some(Id::Barra(i)) = j.sobre { let t = j.cfg.tema as usize; let d = ((wp.0 >> 16) as i16 as i32).signum() * 2; j.cfg.est[t][i] = (j.cfg.est[t][i] as i32 + d).clamp(0, 100) as u8; manda(j, true); acorda(j); },
        WM_KEYDOWN => if VIRTUAL_KEY(wp.0 as u16) == VK_ESCAPE { let _ = DestroyWindow(h); },
        // arrastaram o painel para um monitor com outro zoom
        WM_DPICHANGED => { let r = *(l.0 as *const RECT); if j.escala(tela::em((r.left + r.right) / 2, (r.top + r.bottom) / 2).janela(A)) { j.poe(r.left, r.top); } }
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

/// O zoom do monitor ou o tamanho do texto do Windows mudou com o painel aberto?
pub fn confere() { unsafe { if let Some(j) = P.as_mut() {
    #[cfg(feature = "filme")] if crate::filme::escala_painel().is_some() { return; }
    let t = tela::da_janela(j.hwnd); let (mut r, (w, h)) = (RECT::default(), j.medida()); let _ = GetWindowRect(j.hwnd, &mut r);
    if j.apertado.is_none() && j.escala(t.janela(A)) { let (l, a) = j.medida(); j.poe(r.left + (w - l) / 2, (r.top + (h - a) / 2).max(t.trab.top)); }
} } }

/// Abre no meio do monitor em que o usuário clicou. `mudo` abre fora da tela, para os ensaios.
pub fn abre(cfg: Config, auto: bool, mudo: bool) -> Result<()> { unsafe {
    let t: Tela = tela::do_mouse();
    if let Some(j) = P.as_mut() {
        if !mudo && tela::da_janela(j.hwnd).id != t.id { j.escala(t.janela(A)); let (w, h) = j.medida(); let (x, y) = t.centro(w, h); j.poe(x, y); }
        let _ = SetForegroundWindow(j.hwnd); return Ok(());
    }
    let e = t.janela(A); #[cfg(feature = "filme")] let e = crate::filme::escala_painel().unwrap_or(e);
    let inst: HINSTANCE = GetModuleHandleW(None)?.into(); let ic = LoadIconW(Some(inst), PCWSTR(1 as _)).unwrap_or_default();
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, hIcon: ic, lpszClassName: w!("GotaPainel"), ..Default::default() });
    let mut j = Box::new(Painel::novo(cfg, auto, e)); let (w, h) = j.medida(); let (x, y) = t.centro(w, h);
    let hw = CreateWindowExW(WS_EX_LAYERED | if mudo { WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE } else { WS_EX_APPWINDOW }, w!("GotaPainel"), w!("Personalizar o Gota"), WS_POPUP, if mudo { -20000 } else { x }, y, w, h, None, None, Some(inst), None)?;
    j.hwnd = hw; let p = j.desenha(); P = Box::into_raw(j); if let Some(a) = crate::app() { a.mede(true); }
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
/// Para os ensaios: canto, tamanho e escala do painel aberto.
pub fn lugar() -> Option<(i32, i32, i32, i32, f32)> { unsafe { P.as_ref().map(|j| { let mut r = RECT::default(); let _ = GetWindowRect(j.hwnd, &mut r); (r.left, r.top, r.right - r.left, r.bottom - r.top, j.e) }) } }

/// Grava as abas em BMP, sem abrir janela, com os ajustes dados.
pub fn fotos(pasta: &str, cfg: &Config, nome: &str, e: f32) {
    for i in 0..ABAS.len() as u8 { let mut j = Painel::novo(cfg.clone(), true, e); j.aba = i; let p = j.desenha(); let t = Instant::now(); let _ = j.desenha(); let t1 = t.elapsed(); j.pronta = None; let t = Instant::now(); let _ = j.desenha(); eprintln!("aba {i}: {t1:?} por quadro, {:?} mexendo no vidro", t.elapsed()); let _ = std::fs::write(format!("{pasta}/painel_{nome}_{i}.bmp"), bmp(&p)); }
}
