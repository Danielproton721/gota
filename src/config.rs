//! Preferências em texto simples (gota.cfg), ao lado do executável. Cada tema guarda os próprios ajustes de aparência.
use crate::widgets::{CLAUDE, FONE, MUSICA, N, RELOGIO};
use std::path::PathBuf;

/// Uma opção numérica: nome no arquivo, valor máximo e padrão em cada tema.
type Opcao = (&'static str, u8, [u8; NT]);

pub const LIQUID: u8 = 0;
pub const VISTA: u8 = 1;
pub const W98: u8 = 2;
/// Painel de carro dos anos 2000: mostradores redondos, telas de cristal líquido e som de carro (carro.rs).
pub const PAINEL: u8 = 3;
pub const NT: usize = 4;
pub const TEMAS: [&str; NT] = ["liquid", "vista", "98", "painel"];
pub const NOMES_TEMA: [&str; NT] = ["Liquid Glass", "Windows Vista", "Windows 98", "Painel"];
/// Os mesmos nomes onde há pouco espaço.
pub const NOMES_CURTOS: [&str; NT] = ["Liquid Glass", "Vista", "Windows 98", "Painel"];

// aparência, por tema
pub const CANTOS: usize = 0;    // 0 = quadrado, 100 = bem redondo
pub const DESFOQUE: usize = 1;
pub const OPACO: usize = 2;     // 0 = vidro, 100 = placa sólida
pub const REFRACAO: usize = 3;
pub const PRISMA: usize = 4;
pub const LUZ: usize = 5;
pub const SOMBRA: usize = 6;
pub const ROSTO: usize = 7;     // do relógio: 0 = dígitos de vidro, 1 = placa, 2 = ponteiros
pub const PLAYER: usize = 8;    // 0 = completo, 1 = compacto, 2 = capa grande
pub const COR: usize = 9;       // do título, no Windows 98 (retro::CORES)
// só do Painel
pub const LUZES: usize = 10;   // 0 = misto, 1 = âmbar, 2 = vermelho, 3 = verde, 4 = branco
pub const TELA: usize = 11;    // 0 = calculadora, 1 = âmbar, 2 = verde
pub const AGULHA: usize = 12;  // 0 = vermelho, 1 = branco, 2 = âmbar
pub const BRILHO: usize = 13;
pub const REFLEXO: usize = 14;
pub const PARTIDA: usize = 15; // ao abrir, as luzes piscam e os ponteiros varrem a escala
pub const TREME: usize = 16;   // o ponteiro treme na faixa vermelha
pub const NE: usize = 17;
const ESTILO: [Opcao; NE] = [("cantos", 100, [40, 11, 0, 0]), ("desfoque", 100, [42, 100, 60, 0]), ("opacidade", 100, [0, 0, 100, 0]), ("refracao", 100, [100, 0, 0, 0]), ("prisma", 100, [100, 0, 0, 0]),
    ("luz", 1, [1; NT]), ("sombra", 1, [1, 1, 0, 1]), ("relogio", 2, [0, 2, 2, 0]), ("player", 2, [0; NT]), ("cor", 5, [0; NT]),
    ("luzes", 4, [0; NT]), ("tela", 2, [0; NT]), ("agulha", 2, [0; NT]), ("brilho", 100, [80; NT]), ("reflexo", 100, [40; NT]), ("partida", 1, [1; NT]), ("treme", 1, [1; NT])];

// valem para todos os temas
pub const BOLHAS: usize = 0;    // 0 = sempre, 1 = só ao tocar, 2 = nunca
pub const DOZE: usize = 1;      // relógio de 12 horas
pub const TRACO: usize = 2;     // 0 = fino, 1 = médio, 2 = grosso
pub const DATA: usize = 3;
pub const ESCONDIDO: usize = 4; // esconde tudo sem perder a escolha de cada um
pub const AVISOS: usize = 5;   // avisar quando houver versão nova
// o que o widget de desempenho mostra
pub const PROC: usize = 6;
pub const VIDEO: usize = 7;
pub const MEMO: usize = 8;
pub const GRAUS: usize = 9;    // temperaturas
pub const ANEL: usize = 10;    // efeito do anel do Claude: 0 = gira e pulsa, 1 = só gira, 2 = parado
pub const IA: usize = 11;      // o que o widget de limites mostra: Claude, Codex e DeepSeek (ia::NOMES_IA)
pub const FOCO: usize = 14;    // quem manda no anel: 0 = a semana, 1 = as 5 horas
// no Painel, o quadrado mostra um de cada vez e o clique troca
pub const MOSTRADOR: usize = 15;
pub const TANQUE: usize = 16;
pub const AVISA_FONE: usize = 17;   // cartão quando o fone conecta ou cai
pub const NG: usize = 18;
const GERAL: [Opcao; NG] = [("bolhas", 2, [0; NT]), ("doze_horas", 1, [0; NT]), ("traco", 2, [2; NT]), ("data", 1, [1; NT]), ("escondido", 1, [0; NT]), ("avisos", 1, [1; NT]),
    ("processador", 1, [1; NT]), ("placa_de_video", 1, [1; NT]), ("memoria", 1, [1; NT]), ("temperaturas", 1, [1; NT]), ("anel_do_claude", 2, [0; NT]),
    ("ia_claude", 1, [1; NT]), ("ia_codex", 1, [0; NT]), ("ia_deepseek", 1, [0; NT]), ("ia_foco", 1, [0; NT]), ("mostrador", 8, [0; NT]), ("tanque", 2, [0; NT]), ("avisa_fone", 1, [1; NT])];

#[derive(Clone, PartialEq)]
pub struct Config { pub tema: u8, pub est: [[u8; NE]; NT], pub ger: [u8; NG], pub pos: [Option<(f32, f32)>; N],
    /// Pequeno, médio ou grande (0 a 2), um por widget.
    pub tamanho: [u8; N],
    /// Largo, 2×1 (0), ou quadrado, 1×1 (1). O do relógio é o estilo dele: o de ponteiros já é quadrado.
    pub formato: [u8; N],
    /// Escala em que cada posição foi gravada: se o zoom mudou desde então, os vizinhos se reacomodam.
    pub escala: [f32; N],
    /// Altura que cada um tinha ao ser gravado: se outra versão o desenha maior, os vizinhos também se reacomodam.
    pub altura: [f32; N], pub ligado: [bool; N],
    /// Versão que o usuário escolheu pular.
    pub pula: String,
    /// Discos no widget de desempenho, um bit por letra (A = 1).
    pub discos: u32,
    /// Tipo escolhido à mão para cada fone (fone::numero): 1 = fone de ouvido, 2 = headphone. Quem não está aqui é reconhecido sozinho.
    pub fones: Vec<(u32, u8)> }

/// O tema pelo nome usado no arquivo e na linha de comando.
pub fn tema_de(n: &str) -> u8 { TEMAS.iter().position(|t| *t == n).unwrap_or(0) as u8 }
fn arquivo() -> PathBuf { std::env::current_exe().unwrap_or_default().with_file_name("gota.cfg") }

impl Config {
    pub fn padrao() -> Self {
        let mut ger = GERAL.map(|o| o.2[0]); let (claude, codex) = (crate::claude::existe(), crate::ia::tem_codex()); ger[IA] = (claude || !codex) as u8; ger[IA + crate::ia::CODEX] = codex as u8;
        Self { tema: LIQUID, est: std::array::from_fn(|t| ESTILO.map(|o| o.2[t])), ger, pos: [None; N], tamanho: [1; N], formato: [0; N], escala: [0.0; N], altura: [0.0; N], ligado: std::array::from_fn(|i| match i { CLAUDE => claude || codex, FONE => crate::fone::tem(), _ => true }), pula: String::new(), discos: 0, fones: vec![] }
    }
    /// Ajuste de aparência do tema em uso.
    pub fn e(&self, i: usize) -> u8 { self.est[self.tema as usize][i] }
    /// O mesmo, de 0 a 1.
    pub fn f(&self, i: usize) -> f32 { self.e(i) as f32 / ESTILO[i].1 as f32 }
    pub fn vista(&self) -> bool { self.tema == VISTA }
    pub fn w98(&self) -> bool { self.tema == W98 }
    pub fn carro(&self) -> bool { self.tema == PAINEL }
    /// Temas sem vidro: nada de bolhas, refração ou esticar ao arrastar.
    pub fn solido(&self) -> bool { self.w98() || self.carro() }
    /// Relógio feito de dígitos de vidro, ou num disco? Só nos temas de vidro.
    pub fn digitos(&self) -> bool { self.e(ROSTO) == 0 && !self.solido() }
    pub fn disco(&self) -> bool { self.e(ROSTO) == 2 && !self.solido() }
    pub fn aparece(&self, i: usize) -> bool { self.ligado[i] && self.ger[ESCONDIDO] == 0 }
    pub fn quadrado(&self, i: usize) -> bool { if i == RELOGIO { self.e(ROSTO) == 2 } else { self.formato[i] == 1 } }
    pub fn formata(&mut self, i: usize, quadrado: bool) {
        use std::sync::atomic::{AtomicU8, Ordering::Relaxed}; static LARGO: [AtomicU8; NT] = [const { AtomicU8::new(0) }; NT];      // o estilo que o relógio tinha antes dos ponteiros
        let t = self.tema as usize; if i != RELOGIO { self.formato[i] = quadrado as u8; } else if quadrado != self.quadrado(i) { if quadrado { LARGO[t].store(self.est[t][ROSTO], Relaxed); } self.est[t][ROSTO] = if quadrado { 2 } else { LARGO[t].load(Relaxed) }; }
    }
    /// Escolher um estilo de player desfaz o quadrado, que tem desenho próprio.
    pub fn estilo(&mut self, i: usize, v: u8) { self.est[self.tema as usize][i] = v; if i == PLAYER { self.formato[MUSICA] = 0; } }
    /// Mostra ou tira um disco (0 = A) do widget de desempenho, até o limite que cabe nele.
    pub fn troca_disco(&mut self, i: u8) { let b = 1 << i; if self.discos & b != 0 || (self.discos.count_ones() as usize) < crate::widgets::MAX_DISCOS { self.discos ^= b; } }
    /// Guarda o tipo de um fone; 0 volta ao reconhecimento. Lembra os últimos dezesseis.
    pub fn tipo_fone(&mut self, id: u32, t: u8) { self.fones.retain(|x| x.0 != id); if t > 0 { if self.fones.len() >= 16 { self.fones.remove(0); } self.fones.push((id, t)); } }
    /// Aparência do tema atual de volta ao original; posições e widgets ligados ficam.
    pub fn restaura(&mut self) { let p = Self::padrao(); let t = self.tema as usize; self.est[t] = p.est[t]; let g = self.ger; self.ger = p.ger; for i in [ESCONDIDO, AVISOS, PROC, VIDEO, MEMO, GRAUS, ANEL, IA, IA + 1, IA + 2, FOCO, MOSTRADOR, TANQUE, AVISA_FONE] { self.ger[i] = g[i]; } }

    pub fn le() -> Self { let mut c = Self::padrao(); c.aplica(&std::fs::read_to_string(arquivo()).unwrap_or_default()); c }
    pub fn aplica(&mut self, texto: &str) {
        for l in texto.lines() {
            let Some((k, v)) = l.split_once('=') else { continue }; let (k, v) = (k.trim(), v.trim());
            let num = |o: &Opcao, d: &mut u8| if let Some(x) = v.parse::<u8>().ok().filter(|x| *x <= o.1) { *d = x; };
            if k == "tema" { self.tema = tema_de(v); }
            else if k == "pula" { self.pula = v.chars().filter(|c| c.is_ascii_digit() || *c == '.').take(20).collect(); }
            else if k == "discos" { self.discos = v.bytes().filter(u8::is_ascii_alphabetic).fold(0, |m, l| m | 1 << (l.to_ascii_uppercase() - b'A')); }
            else if let Some(i) = k.strip_prefix("fone_").and_then(|i| u32::from_str_radix(i, 16).ok()) { if let Some(t) = v.parse::<u8>().ok().filter(|t| matches!(t, 1 | 2)) { self.tipo_fone(i, t); } }
            else if let Some(i) = GERAL.iter().position(|o| o.0 == k) { num(&GERAL[i], &mut self.ger[i]); }
            else if let Some((t, n)) = k.split_once('.') {
                if let (Some(t), Some(i)) = (TEMAS.iter().position(|x| *x == t), ESTILO.iter().position(|o| o.0 == n)) { num(&ESTILO[i], &mut self.est[t][i]); }
            }
            // até a 1.6 havia um tamanho só, que valia para todos
            else if k == "tamanho" { if let Some(t) = v.parse::<u8>().ok().filter(|t| *t < 3) { self.tamanho = [t; N]; } }
            else if let Some(i) = k.strip_prefix("tamanho").and_then(|i| i.parse::<usize>().ok()).filter(|i| *i < N) { if let Some(t) = v.parse::<u8>().ok().filter(|t| *t < 3) { self.tamanho[i] = t; } }
            else if let Some(i) = k.strip_prefix("formato").and_then(|i| i.parse::<usize>().ok()).filter(|i| *i < N && *i != RELOGIO) { if let Some(f) = v.parse::<u8>().ok().filter(|f| *f < 2) { self.formato[i] = f; } }
            else if let Some(i) = k.strip_prefix("escala").and_then(|i| i.parse::<usize>().ok()).filter(|i| *i < N) { if let Some(e) = v.parse::<f32>().ok().filter(|e| (0.3..10.0).contains(e)) { self.escala[i] = e; } }
            else if let Some(i) = k.strip_prefix("altura").and_then(|i| i.parse::<usize>().ok()).filter(|i| *i < N) { if let Some(e) = v.parse::<f32>().ok().filter(|e| (20.0..2000.0).contains(e)) { self.altura[i] = e; } }
            else if let Some(i) = k.strip_prefix("widget").and_then(|i| i.parse::<usize>().ok()).filter(|i| *i < N) {
                let p: Vec<&str> = v.split(',').collect();
                if p.len() == 3 { self.ligado[i] = p[0].trim() == "1"; if let (Ok(x), Ok(y)) = (p[1].trim().parse(), p[2].trim().parse()) { self.pos[i] = Some((x, y)); } }
            }
        }
    }
    pub fn texto(&self) -> String {
        let mut s = format!("tema={}\n", TEMAS[self.tema as usize]);
        for (o, v) in GERAL.iter().zip(&self.ger) { s += &format!("{}={v}\n", o.0); }
        s += &format!("discos={}\n", (0..26u8).filter(|i| self.discos >> i & 1 == 1).map(|i| (b'A' + i) as char).collect::<String>());
        if !self.pula.is_empty() { s += &format!("pula={}\n", self.pula); }
        for (i, t) in &self.fones { s += &format!("fone_{i:08x}={t}\n"); }
        for t in 0..NT { for (o, v) in ESTILO.iter().zip(&self.est[t]).take(if t == PAINEL as usize { NE } else { LUZES }) { s += &format!("{}.{}={v}\n", TEMAS[t], o.0); } }
        for i in 0..N { s += &format!("tamanho{i}={}\n", self.tamanho[i]); if i != RELOGIO { s += &format!("formato{i}={}\n", self.formato[i]); } if let Some((x, y)) = self.pos[i] { s += &format!("widget{i}={},{x:.0},{y:.0}\n", self.ligado[i] as u8); } if self.escala[i] > 0.0 { s += &format!("escala{i}={:.3}\n", self.escala[i]); } if self.altura[i] > 0.0 { s += &format!("altura{i}={:.0}\n", self.altura[i]); } }
        s
    }
    pub fn grava(&self) { let _ = std::fs::write(arquivo(), self.texto()); }
}
