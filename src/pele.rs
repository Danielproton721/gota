//! A cara do próprio app (painel e avisos), que acompanha o tema: placa preta no Liquid Glass, janela Aero no Vista,
//! janela cinza no Windows 98 e peça de carro no Painel. As posições são as mesmas em todas; só o desenho dos controles muda.
use crate::carro;
use crate::config::*;
use crate::pincel::{ret, rgb, Cor, Lado::{self, *}, Peso::{self, *}, Pincel};
use crate::retro::{self, CINZA, FACE, PRETO};
use crate::ui::{self, c3, mix, suave, BRANCO, SUAVE};

#[derive(Clone, Copy, PartialEq)]
pub struct Pele { pub tema: u8, cor: u8 }
/// Barra de botões do rodapé, no Vista, e o quadro das abas, no 98.
const RODAPE: f32 = 660.0;

/// Cores de um botão do Vista na altura `v` (0 a 1): normal, com o mouse em cima e escolhido.
fn aero(v: f32, q: f32, k: f32) -> [f32; 3] {
    let f = |a: u32, b: u32, c: u32, d: u32| if v < 0.5 { mix(c3(a), c3(b), v * 2.0) } else { mix(c3(c), c3(d), v * 2.0 - 1.0) };
    mix(mix(f(0xf4f5f5, 0xebeded, 0xdde0e0, 0xcfd3d4), f(0xeaf7f9, 0xd9f0f4, 0xbfe5ec, 0xa9dae3), q), f(0xe2f3f6, 0xc6e7ed, 0x9ad2dd, 0x7fc4d2), k)
}
fn placa_aero(p: &mut Pincel, x: f32, y: f32, l: f32, a: f32, r: f32, q: f32, k: f32) {
    let (q, k) = (q.clamp(0.0, 1.0), k.clamp(0.0, 1.0)); let borda = mix(c3(0x8a9296), c3(0x3c8c9e), q.max(k));
    p.forma_cor(x + l / 2.0, y + a / 2.0, l / 2.0, a / 2.0, |u, w| { let d = ret(u, w, l / 2.0, a / 2.0, r); let mut c = aero(w / a + 0.5, q, k); if d > -1.0 { c = borda; } else if d > -2.0 { c = mix(c, [1.0; 3], 0.70 * (1.0 - k)); } (d, [c[0], c[1], c[2], 1.0]) });
}
fn icone(p: &mut Pincel, x: f32, y: f32, r: f32, c: Cor) { p.forma(x, y, r, r, c, move |a, b| ui::gota(a / r * 0.72, b / r * 0.72 + 0.12) * r / 0.72); }
/// Quadriculado de um ponto: o fundo dos botões que ficam apertados no 98.
fn xadrez(p: &mut Pincel, q: [i32; 4]) { let u = (p.e.round() as i32).max(1); for y in q[1]..q[3] { for x in q[0]..q[2] { p.poe(x, y, rgb(if (x / u + y / u) % 2 == 0 { 0xffffff } else { FACE }, 1.0), 1.0); } } }

/// Entre duas cores, para textos que acendem.
fn mix3(a: u32, b: u32, t: f32) -> Cor { let c = mix(c3(a), c3(b), t.clamp(0.0, 1.0)); [c[0], c[1], c[2], 1.0] }

impl Pele {
    pub fn de(c: &Config) -> Self { Self { tema: c.tema, cor: if c.w98() { c.e(COR) } else { 0 } } }
    pub fn velha(&self) -> bool { self.tema == W98 }
    /// As duas escuras, com a chave à direita do texto.
    pub fn preta(&self) -> bool { self.tema == LIQUID || self.carro() }
    pub fn carro(&self) -> bool { self.tema == PAINEL }
    pub fn texto(&self) -> Cor { [BRANCO, rgb(0x14242b, 1.0), rgb(PRETO, 1.0), rgb(0xeee7d8, 1.0)][self.tema as usize] }
    pub fn suave(&self) -> Cor { [SUAVE, rgb(0x4d5f68, 1.0), rgb(0x404040, 1.0), rgb(0xa8a192, 1.0)][self.tema as usize] }
    /// Onde começa o texto de uma linha com chave: no Vista e no 98 a caixinha vem antes dele.
    pub fn margem(&self) -> f32 { if self.preta() { 24.0 } else { 46.0 } }
    /// Escreve com a letra do tema. No 98 tudo tem o mesmo tamanho, como era.
    pub fn escreve(&self, p: &mut Pincel, s: &str, x: f32, y: f32, tam: f32, peso: Peso, lado: Lado, cor: Cor, max: f32) -> f32 {
        let (t, peso) = match self.tema { LIQUID => (tam, peso), VISTA => (tam * 0.93, peso), PAINEL => (tam * 1.05, peso), _ => (if tam < 18.0 { 12.0 } else { tam * 0.65 }, if peso == Semi { Normal } else { peso }) };
        p.texto(s, x, y - (tam - t) * 0.36, t, peso, lado, cor, max)
    }

    /// Janela vazia, com título. `faixa` é a altura em que começa o rodapé (no Vista).
    pub fn janela(&self, l: f32, a: f32, e: f32, titulo: &str, faixa: f32) -> Pincel {
        let mut p = Pincel::novo(l, a, e); p.memoria = true;
        if self.velha() { retro::janela_app(&mut p, l, a, titulo, self.cor as usize); icone(&mut p, 13.0, 12.5, 7.0, BRANCO); return p; }
        p.forma_cor(l / 2.0, a / 2.0, l / 2.0, a / 2.0, |x, y| {
            let (u, v) = (x + l / 2.0, y + a / 2.0); let d = ret(x, y, l / 2.0, a / 2.0, 8.0); let t = -d;
            let mut c = if v < 15.0 { mix(c3(0xeaf3f4), c3(0xc3dade), v / 15.0) } else if v < 32.0 { mix(c3(0x9cc2c9), c3(0xb8d8dc), (v - 15.0) / 17.0) } else { mix(c3(0xb8d8dc), c3(0x93bfbd), (v - 32.0) / (a - 32.0)) };
            let g = u - v * 0.7; c = mix(c, [1.0; 3], 0.30 * (suave(l * 0.30, l * 0.34, g) - suave(l * 0.50, l * 0.62, g)) + 0.22 * (suave(l * 0.66, l * 0.68, g) - suave(l * 0.74, l * 0.80, g)));
            if t < 1.0 { c = [0.13, 0.22, 0.25]; } else if t < 2.0 { c = mix(c, [1.0; 3], 0.75); }
            (d, [c[0], c[1], c[2], 0.95])
        });
        p.barra(7.0, 31.0, l - 14.0, a - 38.0, 1.0, rgb(0x24404a, 0.60)); p.barra(8.0, 32.0, l - 16.0, a - 40.0, 0.0, BRANCO);
        if faixa > 0.0 { p.barra(8.0, faixa, l - 16.0, a - 8.0 - faixa, 0.0, rgb(0xeff3f4, 1.0)); p.barra(8.0, faixa, l - 16.0, 1.0, 0.0, rgb(0xd5dee1, 1.0)); }
        p.forma_cor(100.0, 16.0, 92.0, 13.0, |x, y| (-9.0, [1.0, 1.0, 1.0, 0.55 * (1.0 - ((x / 92.0).powi(2) + (y / 13.0).powi(2))).max(0.0)]));      // o clarão atrás do título
        icone(&mut p, 20.0, 16.0, 8.0, rgb(0x14242b, 1.0)); p.texto(titulo, 34.0, 20.6, 13.0, Normal, Esq, rgb(0x0c181d, 1.0), 220.0); p
    }
    /// A peça de plástico preto do Painel, vazia.
    pub fn peca(&self, l: f32, a: f32, e: f32) -> Pincel { let mut p = Pincel::novo(l, a, e); p.memoria = true; p.placa = true; carro::corpo(&mut p, 0.0, 0.0, l, a, 14.0); p }
    /// A placa preta de cantos redondos, vazia.
    pub fn lisa(&self, l: f32, a: f32, e: f32, raio: f32) -> Pincel {
        let mut p = Pincel::novo(l, a, e); p.memoria = true; p.forma_cor(l / 2.0, a / 2.0, l / 2.0, a / 2.0, |x, y| { let k = 0.085 - 0.022 * (y / a + 0.5); let mut c = [k, k, k + 0.004]; ui::moldura(x, y, l / 2.0, a / 2.0, raio, &mut c); (ret(x, y, l / 2.0, a / 2.0, raio), [c[0], c[1], c[2], 1.0]) }); p
    }
    /// Vidro escuro do Vista, com o reflexo em diagonal: o fundo dos avisos pequenos.
    pub fn escura(&self, l: f32, a: f32, e: f32) -> Pincel {
        let mut p = Pincel::novo(l, a, e); p.memoria = true; p.forma_cor(l / 2.0, a / 2.0, l / 2.0, a / 2.0, |x, y| {
            let (u, v) = (x + l / 2.0, y + a / 2.0); let d = ret(x, y, l / 2.0, a / 2.0, 9.0); let mut c = mix(c3(0x2a3c42), c3(0x0e181b), (v / a).powf(0.8)); if v < a * 0.46 { c = mix(c, [1.0; 3], 0.11 * (1.0 - v / a)); }
            let g = u - v * 0.7; c = mix(c, [1.0; 3], 0.07 * (suave(l * 0.52, l * 0.56, g) - suave(l * 0.70, l * 0.82, g))); if d > -1.0 { c = [0.03, 0.05, 0.06]; } else if d > -2.0 { c = mix(c, [1.0; 3], 0.42); } (d, [c[0], c[1], c[2], 0.94]) }); p
    }
    /// O fundo do painel, com tudo o que não se mexe.
    pub fn painel(&self, l: f32, a: f32, e: f32) -> Pincel {
        if self.carro() { let mut p = self.peca(l, a, e); p.texto("Personalizar", 24.0, 42.0, 23.0, Semi, Esq, self.texto(), 0.0); return p; }
        if self.preta() {
            let mut p = self.lisa(l, a, e, 32.0);
            p.texto("Personalizar", 24.0, 42.0, 21.0, Semi, Esq, BRANCO, 0.0); return p;
        }
        let mut p = self.janela(l, a, e, "Personalizar o Gota", RODAPE); let (x, y, w, h, _) = self.previa();
        if self.velha() { retro::campo(&mut p, x - 2.0, y - 2.0, w + 4.0, h + 4.0, 0x008080); retro::quadro(&mut p, 12.0, 287.0, l - 24.0, RODAPE - 287.0); }
        else { p.barra(x - 1.0, y - 1.0, w + 2.0, h + 2.0, 3.0, rgb(0x5a7680, 1.0)); }
        p
    }
    /// Área da prévia: x, y, largura, altura e raio das quinas.
    pub fn previa(&self) -> (f32, f32, f32, f32, f32) { [(20.0, 60.0, 380.0, 132.0, 20.0), (20.0, 46.0, 380.0, 146.0, 2.0), (20.0, 34.0, 380.0, 158.0, 0.0), (20.0, 58.0, 380.0, 134.0, 5.0)][self.tema as usize] }

    /// Área do botão de fechar numa janela de largura `l`; `m` é a distância dele até as bordas na placa preta.
    pub fn area_fechar(&self, l: f32, m: f32) -> [f32; 4] { match self.tema { LIQUID | PAINEL => [l - m - 22.0, m - 22.0, 44.0, 44.0], VISTA => [l - 55.0, 0.0, 48.0, 22.0], _ => [l - 24.0, 3.0, 21.0, 19.0] } }
    pub fn fechar(&self, p: &mut Pincel, l: f32, m: f32, sobre: bool, aperta: bool) {
        match self.tema {
            LIQUID => ui::fechar(p, l - m, m, sobre),
            PAINEL => { let c = if sobre { rgb(0xffc87a, 1.0) } else { rgb(0xb9b2a2, 1.0) }; for s in [-1.0, 1.0] { p.risco(l - m - 5.5, m - 5.5 * s, l - m + 5.5, m + 5.5 * s, 1.1, c); } }
            VISTA => {
                let q = sobre as u8 as f32 * if aperta { 0.4 } else { 1.0 }; let (w, h) = (46.0, 19.0); let (cx, cy) = (l - 31.0, 1.0 + h / 2.0);
                p.forma_cor(cx, cy, w / 2.0, h / 2.0, |x, y| { let d = ret(x, y - 4.0, w / 2.0, h / 2.0 + 4.0, 4.0).max(-y - h / 2.0); let v = y / h + 0.5; let mut c = if v < 0.48 { mix(c3(0xe6b5a8), c3(0xcf6a55), v / 0.48) } else { mix(c3(0xae2a16), c3(0xd8684a), ((v - 0.48) / 0.52).powi(2)) };
                    c = mix(c, c3(0xff9a70), 0.45 * q * v); if d > -1.0 { c = [0.24, 0.07, 0.05]; } else if d > -2.0 { c = mix(c, [1.0; 3], 0.35); } (d, [c[0], c[1], c[2], 1.0]) });
                for (r, c) in [(2.1, rgb(0x4a140c, 0.85)), (1.15, BRANCO)] { for s in [-1.0, 1.0] { p.risco(cx - 3.6, cy - 3.4 * s, cx + 3.6, cy + 3.4 * s, r, c); } }
            }
            _ => retro::fecha_app(p, l, aperta && sobre),
        }
    }
    pub fn linha(&self, p: &mut Pincel, x: f32, y: f32, l: f32) { match self.tema { LIQUID => p.barra(x, y, l, 1.0, 0.5, rgb(0xffffff, 0.10)), PAINEL => p.barra(x, y, l, 1.0, 0.0, rgb(0xfff0d2, 0.14)), VISTA => p.barra(x, y, l, 1.0, 0.0, rgb(0xd5dee1, 1.0)), _ => { for (d, c) in [(0.0, CINZA), (1.0, 0xffffff)] { let q = retro::r(p, x, y, l, 0.0); let u = (p.e.round() as i32).max(1); retro::cheio(p, [q[0], q[1] + d as i32 * u, q[2], q[1] + (d as i32 + 1) * u], c); } } } }

    /// Escolha entre poucas opções; `pos` é a posição (animada) da escolhida.
    pub fn seletor(&self, p: &mut Pincel, x: f32, y: f32, w: f32, h: f32, nomes: &[&str], pos: f32) {
        if self.carro() {
            let l = w / nomes.len() as f32; for (i, n) in nomes.iter().enumerate() { let k = (1.0 - (pos - i as f32).abs()).clamp(0.0, 1.0); let q = [x + l * i as f32 + if i > 0 { 1.5 } else { 0.0 }, y + 1.0, l - if i > 0 { 1.5 } else { 0.0 } - if i + 1 < nomes.len() { 1.5 } else { 0.0 }, h - 2.0]; let (cx, cy) = carro::tecla(p, q, k > 0.5); carro::letreiro_ambar(p, n, cx, cy + 5.0, 14.2, k, q[2] - 6.0); } return;
        }
        if self.preta() { return ui::seletor(p, x, y, w, h, nomes, pos); }
        let l = w / nomes.len() as f32; let (y, h) = (y + 3.0, h - 6.0);
        for (i, n) in nomes.iter().enumerate() {
            let k = (1.0 - (pos - i as f32).abs()).clamp(0.0, 1.0); let x = x + l * i as f32;
            if self.velha() { let s = self.tecla(p, [x, y, l - 2.0, h], k > 0.5); self.escreve(p, n, x + l / 2.0 - 1.0 + s, y + h / 2.0 + 4.4 + s, 13.5, if k > 0.5 { Forte } else { Normal }, Meio, self.texto(), l - 8.0); }
            else { placa_aero(p, x, y, l + if i + 1 < nomes.len() { 1.0 } else { 0.0 }, h, 3.0, 0.0, k); self.escreve(p, n, x + l / 2.0, y + h / 2.0 + 4.8, 13.5, if k > 0.5 { Semi } else { Normal }, Meio, self.texto(), l - 8.0); }
        }
    }
    /// Enfraquece uma área do painel, para o controle de algo que está desligado.
    pub fn apaga(&self, p: &mut Pincel, x: f32, y: f32, l: f32, a: f32, k: f32) { let k = 0.55 * k.clamp(0.0, 1.0); if self.carro() { p.barra(x - 2.0, y - 1.0, l + 4.0, a + 4.0, 5.0, rgb(0x141312, k * 1.2)); } else if self.preta() { p.barra(x, y, l, a, a / 2.0, rgb(0x121213, k)); } else { p.barra(x, y + 3.0, l, a - 6.0, 3.0, rgb(0xffffff, k)); } }
    /// Botão que fica apertado (98). Devolve quanto o conteúdo afunda.
    fn tecla(&self, p: &mut Pincel, q: [f32; 4], baixa: bool) -> f32 { retro::botao(p, q, baixa); if !baixa { return 0.0; } let r = retro::r(p, q[0], q[1], q[2], q[3]); let u = 2 * (p.e.round() as i32).max(1); xadrez(p, [r[0] + u, r[1] + u, r[2] - u, r[3] - u]); 1.0 }
    /// `faixas`: x e largura de cada aba.
    pub fn abas(&self, p: &mut Pincel, nomes: &[&str], faixas: &[(f32, f32)], pos: f32) {
        let n = nomes.len(); let perto = |i: usize| (1.0 - (pos - i as f32).abs()).clamp(0.0, 1.0); let meio = |i: usize| faixas[i].0 + faixas[i].1 / 2.0;
        if self.carro() {
            for (i, t) in nomes.iter().enumerate() { let k = perto(i); p.texto(t, meio(i), 271.0, 15.4, if k > 0.5 { Semi } else { Normal }, Meio, [0.66 + 0.34 * k, 0.63 + 0.33 * k, 0.57 + 0.29 * k, 1.0], 0.0); }
            self.linha(p, faixas[0].0, 287.0, faixas[n - 1].0 + faixas[n - 1].1 - faixas[0].0); let q = pos.clamp(0.0, n as f32 - 1.0); let k = (q as usize).min(n - 2); let x = meio(k) + (meio(k + 1) - meio(k)) * (q - k as f32); carro::risca_acesa(p, x - 19.0, 285.5, 38.0, 3.0); return;
        }
        if self.preta() {
            for (i, t) in nomes.iter().enumerate() { p.texto(t, meio(i), 271.0, 15.0, Semi, Meio, rgb(0xffffff, 0.56 + 0.44 * perto(i)), 0.0); }
            p.barra(faixas[0].0, 287.0, faixas[n - 1].0 + faixas[n - 1].1 - faixas[0].0, 1.0, 0.5, rgb(0xffffff, 0.12)); let q = pos.clamp(0.0, n as f32 - 1.0); let k = (q as usize).min(n - 2); p.barra(meio(k) + (meio(k + 1) - meio(k)) * (q - k as f32) - 16.0, 286.0, 32.0, 3.0, 1.5, BRANCO); return;
        }
        let atual = pos.round() as usize; if !self.velha() { p.barra(9.0, 287.0, 402.0, 1.0, 0.0, rgb(0x8a9296, 1.0)); }
        for i in (0..n).filter(|i| *i != atual).chain([atual]) {      // a escolhida por último, por cima das vizinhas
            let s = i == atual; let (x, l) = faixas[i]; let (x, y, w, h) = (x - if s { 2.0 } else { 0.0 }, if s { 260.0 } else { 263.0 }, l + if s { 4.0 } else { 0.0 }, if s { 29.0 } else { 24.0 });
            if self.velha() { retro::aba(p, x, y, w, h, s); }
            else { p.forma_cor(x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0, |a, b| { let d = ret(a, b + 3.0, w / 2.0, h / 2.0 + 3.0 + 6.0, 3.0).max(b - h / 2.0).max(-b - h / 2.0); let topo = ret(a, b - 6.0, w / 2.0, h / 2.0 + 6.0, 3.0); let c = if topo > -1.0 { c3(0x8a9296) } else if s { [1.0; 3] } else { aero(b / h + 0.5, 0.0, 0.0) }; (d.max(topo), [c[0], c[1], c[2], 1.0]) }); }
            self.escreve(p, nomes[i], meio(i), y + if s { 18.0 } else { 17.0 }, 14.0, Normal, Meio, self.texto(), l - 6.0);
        }
    }
    /// Chave liga e desliga; no Vista e no 98, a caixinha antes do texto.
    pub fn chave(&self, p: &mut Pincel, l: f32, y: f32, v: f32) {
        let v = v.clamp(0.0, 1.0); if self.carro() { return carro::basculante(p, l - 70.0, y, v); } if self.preta() { return ui::chave(p, l - 72.0, y, v); }
        if self.velha() { return retro::caixinha(p, 24.0, y - 6.5, v > 0.5); }
        p.forma_cor(31.0, y, 7.0, 7.0, |a, b| { let d = ret(a, b, 7.0, 7.0, 1.0); let c = if d > -1.0 { c3(0x6f7b80) } else if d > -2.0 { c3(0xf6f8f8) } else { mix(c3(0xd2dadc), c3(0xf8fafa), ((a + b) / 14.0 + 0.5).clamp(0.0, 1.0)) }; (d, [c[0], c[1], c[2], 1.0]) });
        let c = rgb(0x0d5566, v); p.risco(27.8, y + 0.2, 30.2, y + 3.0, 1.15, c); p.risco(30.2, y + 3.0, 34.6, y - 3.8, 1.15, c);
    }
    /// Barra de valor de 0 a 1; `g` é quanto está sendo segurada.
    pub fn barra(&self, p: &mut Pincel, x0: f32, l: f32, y: f32, v: f32, g: f32) {
        let x = x0 + l * v;
        match self.tema {
            LIQUID => { p.barra(x0, y - 3.0, l, 6.0, 3.0, rgb(0xffffff, 0.18)); p.barra(x0, y - 3.0, (l * v).max(6.0), 6.0, 3.0, BRANCO); p.circulo(x, y + 1.5, 12.0 + 1.5 * g, rgb(0, 0.35)); p.circulo(x, y, 10.5 + 1.5 * g, BRANCO); }
            PAINEL => carro::regua(p, x0, l, y, v, g),
            VISTA => { p.barra(x0 - 1.0, y - 3.0, l + 2.0, 6.0, 2.0, rgb(0x9aa6ab, 1.0)); p.barra(x0, y - 2.0, l, 4.0, 1.0, rgb(0xe9edee, 1.0)); p.barra(x0, y - 2.0, (l * v).max(1.0), 4.0, 1.0, rgb(0x8fd0db, 1.0)); placa_aero(p, x - 6.0, y - 10.0, 12.0, 20.0, 3.0, 0.45 + 0.55 * g, 0.5 * g); }
            _ => retro::regua(p, x0, y, l, v),
        }
    }
    /// Fundo de um cartão que se escolhe: `v` é o quanto está escolhido, `q` o mouse em cima. Devolve quanto o conteúdo afunda.
    pub fn cartao(&self, p: &mut Pincel, q: [f32; 4], raio: f32, v: f32, sobre: f32) -> f32 {
        let [x, y, l, a] = q;
        match self.tema {
            LIQUID => { p.barra(x - 2.0, y - 2.0, l + 4.0, a + 4.0, raio + 2.0, rgb(0xffffff, 0.95 * v)); p.barra(x, y, l, a, raio, rgb(0x1f1f21, 1.0)); p.barra(x, y, l, a, raio, rgb(0xffffff, 0.04 + 0.05 * sobre + 0.05 * v)); 0.0 }
            PAINEL => { carro::tecla(p, q, false); p.barra(x, y, l, a, 4.0, rgb(0xffffff, 0.035 * sobre)); carro::escolhido(p, x - 1.0, y - 1.0, l + 2.0, a + 2.0, 5.0, v); 0.0 }
            VISTA => {
                let k = (0.45 * sobre).max(v); let borda = mix(c3(0xd2dade), c3(0x5aa9ba), k);
                p.forma_cor(x + l / 2.0, y + a / 2.0, l / 2.0, a / 2.0, |u, w| { let d = ret(u, w, l / 2.0, a / 2.0, 3.0); let mut c = mix(mix(c3(0xffffff), c3(0xf3f6f7), w / a + 0.5), mix(c3(0xeef9fb), c3(0xbfe4ec), w / a + 0.5), k); if d > -1.0 { c = borda; } else if d > -2.0 { c = mix(c, [1.0; 3], 0.6); } (d, [c[0], c[1], c[2], 1.0]) }); 0.0
            }
            _ => self.tecla(p, q, v > 0.5),
        }
    }
    /// Cor do texto de um cartão.
    pub fn no_cartao(&self, v: f32) -> Cor { if self.carro() { mix3(0xa8a192, 0xffe2b4, v) } else if self.preta() { rgb(0xffffff, 0.70 + 0.30 * v) } else { self.texto() } }
    /// Botão comum. `k` é o quanto está apertado; `forte`, o botão principal.
    pub fn botao(&self, p: &mut Pincel, q: [f32; 4], t: &str, tam: f32, sobre: f32, k: f32, forte: bool) {
        let [x, y, w, h] = q;
        match self.tema {
            LIQUID => { let z = k * 2.0; p.barra(x + z, y + z * 0.4, w - 2.0 * z, h - 0.8 * z, h / 2.0 - 0.4 * z, rgb(0xffffff, if forte { 0.92 + 0.08 * sobre } else { 0.12 + 0.07 * sobre })); p.texto(t, x + w / 2.0, y + h / 2.0 + tam * 0.37, tam, Semi, Meio, if forte { rgb(0x1d1d1f, 1.0) } else { BRANCO }, w - 16.0); }
            PAINEL => { let (cx, cy) = carro::tecla(p, q, k > 0.4); if forte { carro::letreiro_ambar(p, t, cx, cy + tam * 0.37, tam * 1.04, 1.0, w - 16.0); } else { p.texto(t, cx, cy + tam * 0.37, tam * 1.04, Normal, Meio, mix3(0xd8d0c0, 0xfff4dc, sobre), w - 14.0); } }
            VISTA => { let (y, h) = (y + h / 2.0 - 13.0, 26.0); placa_aero(p, x, y, w, h, 3.0, sobre.max(0.45 * forte as u8 as f32), k); self.escreve(p, t, x + w / 2.0, y + h / 2.0 + 5.0, 13.5, Normal, Meio, self.texto(), w - 12.0); }
            _ => { let mut q = [x, y + h / 2.0 - 12.0, w, 24.0]; if forte { let r = retro::r(p, q[0], q[1], q[2], q[3]); retro::cheio(p, r, PRETO); q = [q[0] + 1.0, q[1] + 1.0, q[2] - 2.0, q[3] - 2.0]; } let c = retro::botao(p, q, k > 0.5); self.escreve(p, t, c.0, c.1 + 4.4, 13.5, Normal, Meio, self.texto(), w - 12.0); }
        }
    }
    /// Andamento de `a` até `b` (de 0 a 1), para baixar e procurar versão.
    pub fn progresso(&self, p: &mut Pincel, x: f32, y: f32, l: f32, a: f32, b: f32) {
        match self.tema {
            LIQUID => { p.barra(x, y, l, 6.0, 3.0, rgb(0xffffff, 0.20)); p.barra(x + l * a, y, (l * (b - a)).max(6.0), 6.0, 3.0, BRANCO); }
            PAINEL => { let n = (l / 9.0) as usize; let dentro = |i: usize| { let f = (i as f32 + 0.5) / n as f32; f >= a && f <= b }; for i in 0..n { if !dentro(i) { p.barra(x + i as f32 * l / n as f32, y - 2.0, l / n as f32 - 2.5, 10.0, 0.6, rgb(0x2b261f, 1.0)); } } carro::blocos(p, x, y - 2.0, l, n, &dentro); }
            VISTA => {      // a barra verde lustrosa
                let h = 15.0; let (cx, cy) = (x + l / 2.0, y + h / 2.0);
                p.forma_cor(cx, cy, l / 2.0, h / 2.0, |u, w| { let d = ret(u, w, l / 2.0, h / 2.0, 3.0); let f = u / l + 0.5; let v = w / h + 0.5; let mut c = mix(c3(0xf4f6f6), c3(0xd9dedf), v);
                    if f >= a && f <= b { c = if v < 0.46 { mix(c3(0xcdf7c8), c3(0x86e47e), v / 0.46) } else { mix(c3(0x2fc42a), c3(0x5fe056), (v - 0.46) / 0.54) }; } if d > -1.0 { c = c3(0x8f999d); } (d, [c[0], c[1], c[2], 1.0]) });
            }
            _ => retro::blocos(p, x, y, l, 16.0, a, b, retro::CORES[self.cor as usize].1),
        }
    }
}

/// Mistura o quadro antigo com o novo na troca de tema: por trama de pontos se um dos dois é o 98, por transparência entre os vidros.
pub fn mistura(p: &mut Pincel, antes: &[u8], k: f32, pontos: bool) {
    if antes.len() != p.px.len() || k >= 1.0 { return; } let (w, u) = (p.w, (p.e.round() as usize).max(1) * 2); let m = (k.max(0.0) * 256.0) as u32;
    const B: [f32; 16] = [0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0];
    for (i, (n, a)) in p.px.chunks_exact_mut(4).zip(antes.chunks_exact(4)).enumerate() {
        if pontos { let (x, y) = (i % w / u % 4, i / w / u % 4); if (B[y * 4 + x] + 0.5) / 16.0 >= k { n.copy_from_slice(a); } }
        else { for (n, a) in n.iter_mut().zip(a) { *n = ((*n as u32 * m + *a as u32 * (256 - m)) >> 8) as u8; } }
    }
}
