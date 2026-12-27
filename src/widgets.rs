//! O que cada widget mostra. Unidades lógicas; a escala fica por conta do Pincel.
use crate::ia::{self, Ia, Leitura, Modo, CODEX, DEEPSEEK, NIA, NOMES_IA};
use crate::config::*;
use crate::estojo::{self, Cena};
use crate::fone::{Fone, BAIXA, ESTOJO};
use crate::musica::{Tocando, CAPA};
use crate::pincel::{rgb, Cor, Lado::*, Peso::{self, *}, Pincel};
use windows::Win32::Foundation::SYSTEMTIME;

pub const N: usize = 6;
pub const RELOGIO: usize = 0;
pub const CALENDARIO: usize = 1;
pub const SISTEMA: usize = 2;
pub const MUSICA: usize = 3;
pub const CLAUDE: usize = 4;
pub const FONE: usize = 5;
pub const NOMES: [&str; N] = ["Relógio", "Calendário", "Desempenho", "Música", "Limites de IA", "Fone"];
/// Espaço reservado para cada um: o maior tamanho entre os estilos.
pub const MAX: [(f32, f32); N] = [(520.0, 224.0), (380.0, 275.0), (580.0, 610.0), (580.0, 350.0), (380.0, 436.0), (380.0, 180.0)];
/// A largura do mais largo de todos: é a da textura que guarda os desenhos.
pub const MAX_L: f32 = 580.0;
/// Lado do 1×1: dois deles, com o vão de 20 no meio, dão a largura de um 2×1.
pub const LADO: f32 = 180.0;
const TAM_RELOGIO: [(f32, f32); 3] = [(520.0, 224.0), (330.0, 156.0), (224.0, 224.0)];
const TAM_PLAYER: [(f32, f32); 3] = [(380.0, 176.0), (380.0, 88.0), (248.0, 350.0)];
pub const RAIO_DISCO: f32 = 104.0;
pub fn tam(i: usize, c: &Config) -> (f32, f32) { if i != RELOGIO && c.quadrado(i) { return (LADO, LADO); } if c.w98() { return crate::retro::tam(i, c); } if c.carro() { return crate::carro::tam(i, c); } match i { RELOGIO => TAM_RELOGIO[c.e(ROSTO) as usize], MUSICA => TAM_PLAYER[c.e(PLAYER) as usize], SISTEMA => (380.0, altura_sistema(c)), CLAUDE => (380.0, altura_ias(c)), FONE => (380.0, 168.0), _ => (380.0, 188.0) } }
/// Anterior, tocar/pausar e próxima: centro e raio, em cada estilo de player.
const BOTOES: [[(f32, f32, f32); 3]; 3] = [[(136.0, 142.0, 20.0), (190.0, 142.0, 24.0), (244.0, 142.0, 20.0)], [(258.0, 44.0, 18.0), (302.0, 44.0, 22.0), (346.0, 44.0, 18.0)], [(66.0, 315.0, 20.0), (124.0, 315.0, 26.0), (182.0, 315.0, 20.0)]];
const BOTOES_1X1: [(f32, f32, f32); 3] = [(46.0, 148.0, 15.0), (90.0, 148.0, 19.0), (134.0, 148.0, 15.0)];
fn botoes(c: &Config) -> [(f32, f32, f32); 3] { if c.quadrado(MUSICA) { BOTOES_1X1 } else { BOTOES[c.e(PLAYER) as usize] } }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Acao { Anterior, Toca, Proxima, Esconde, Ajusta, MesMais, MesMenos, AnoMais, AnoMenos, Hoje, /** Do som de carro: volume, repetir e ordem aleatória. */ Volume, Repete, Mistura, /** No Painel, o 1×1 passa para a próxima medida. */ Troca }
/// O botão em (x, y), em unidades do widget.
pub fn acao(i: usize, c: &Config, x: f32, y: f32) -> Option<Acao> {
    if c.w98() { return crate::retro::acao(i, c, x, y); } if c.carro() { return crate::carro::acao(i, c, x, y); } if i != MUSICA { return None; }
    botoes(c).iter().position(|b| (x - b.0).hypot(y - b.1) < b.2 + 4.0).map(|k| [Acao::Anterior, Acao::Toca, Acao::Proxima][k])
}
pub const TRACOS: [Peso; 3] = [Normal, Semi, Forte];
/// Quanto o conteúdo encolhe para não vazar por cantos muito redondos.
pub fn folga(c: &Config) -> f32 { if c.solido() { return 1.0; } let t = ((c.f(CANTOS) - 0.45) / 0.55).clamp(0.0, 1.0); 1.0 - 0.15 * t }
pub fn hora(t: &SYSTEMTIME, c: &Config) -> String { if c.ger[DOZE] == 1 { format!("{}:{:02}", (t.wHour + 11) % 12 + 1, t.wMinute) } else { format!("{:02}:{:02}", t.wHour, t.wMinute) } }

pub const DIAS: [&str; 7] = ["domingo", "segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado"];
pub const MESES: [&str; 12] = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"];
const BRANCO: Cor = rgb(0xffffff, 1.0);
const SUAVE: Cor = rgb(0xffffff, 0.74);
const TRILHO: Cor = rgb(0xffffff, 0.20);

pub static DEMO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn demo() -> bool { DEMO.load(std::sync::atomic::Ordering::Relaxed) }
pub fn agora() -> SYSTEMTIME {
    let mut t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }; if demo() { (t.wHour, t.wMinute, t.wSecond) = (10, 9, 34); #[cfg(feature = "filme")] { t.wSecond = (34 + crate::filme::segundos()) % 60; } } t
}
pub fn musica_demo() -> Tocando {
    let mut capa = vec![0u8; CAPA * CAPA * 4]; let l = CAPA as f32;
    for (i, p) in capa.chunks_mut(4).enumerate() { let (x, y) = ((i % CAPA) as f32 / l - 0.5, (i / CAPA) as f32 / l - 0.5); let v = ((0.5 - crate::ui::gota(x * 1.75, y * 1.75 - 0.04) * l / 1.75).clamp(0.0, 1.0) * 222.0 + 18.0) as u8; p.copy_from_slice(&[v, v, v, 255]); }
    Tocando { ativo: true, titulo: "Chuva na janela".into(), artista: "Maré Alta".into(), capa, tocando: true, pos: 74.0, dur: 212.0, lido: None, faixa: 3, repete: 0, mistura: false, pode: [true; 2] }
}

/// Uma leitura do computador. Temperaturas em Celsius; None quando o PC não informa.
#[derive(Default, Clone)]
pub struct Sis { pub cpu: f32, pub cpu_c: Option<f32>, pub gpu: Option<f32>, pub gpu_c: Option<f32>, pub ram: f32, pub ram_gb: f32, /** Quanta RAM o PC tem, em GB. */ pub ram_max: f32, pub discos: Vec<Disco> }
#[derive(Default, Clone, PartialEq)]
pub struct Disco { pub letra: u8, pub nome: String, pub uso: f32, pub livre_gb: f32, pub la: bool }
impl Sis {
    /// Os números como aparecem na tela: se não mudaram, não há por que redesenhar.
    pub fn visivel(&self) -> ([i32; 6], &[Disco]) { let r = |v: Option<f32>, k: f32| v.map_or(-1, |v| (v * k).round() as i32); ([r(Some(self.cpu), 100.0), r(self.cpu_c, 1.0), r(self.gpu, 100.0), r(self.gpu_c, 1.0), r(Some(self.ram), 100.0), r(Some(self.ram_gb), 10.0)], &self.discos) }
}
pub fn sis_demo() -> Sis {
    let d = |letra, nome: &str, uso, livre_gb| Disco { letra, nome: nome.into(), uso, livre_gb, la: true };
    Sis { cpu: 0.07, cpu_c: Some(46.0), gpu: Some(0.12), gpu_c: Some(51.0), ram: 0.46, ram_gb: 7.3, ram_max: 15.9, discos: vec![d(b'C', "", 0.61, 187.0), d(b'D', "Jogos", 0.83, 160.0), d(b'E', "Arquivos", 0.34, 1229.0)] }
}

struct Paleta { destaque: Cor, a: Cor, b: Cor, c: Cor, d: Cor }
fn paleta(vista: bool) -> Paleta {
    if vista { Paleta { destaque: rgb(0xffb43c, 1.0), a: rgb(0x9be84a, 1.0), b: rgb(0x45d0f5, 1.0), c: rgb(0xffb43c, 1.0), d: rgb(0x5fe3b4, 1.0) } }
    else { Paleta { destaque: rgb(0xff5247, 1.0), a: BRANCO, b: BRANCO, c: BRANCO, d: BRANCO } }   // vidro não tem cor própria: vermelho só na data
}
pub fn maiuscula(s: &str) -> String { let mut c = s.chars(); c.next().map_or(String::new(), |p| p.to_uppercase().collect::<String>() + c.as_str()) }
pub fn dias_no_mes(a: u16, m: u16) -> u16 { match m { 2 => if a % 4 == 0 && (a % 100 != 0 || a % 400 == 0) { 29 } else { 28 }, 4 | 6 | 9 | 11 => 30, _ => 31 } }
fn mmss(s: f32) -> String { let s = s.max(0.0) as u32; format!("{}:{:02}", s / 60, s % 60) }

pub fn relogio(p: &mut Pincel, t: &SYSTEMTIME, c: &Config) {
    let estilo = c.e(ROSTO); let (cx, cy) = (tam(RELOGIO, c).0 / 2.0, tam(RELOGIO, c).1 / 2.0); let data = c.ger[DATA] == 1;
    let turno = if c.ger[DOZE] == 0 { "" } else if t.wHour < 12 { "AM" } else { "PM" };
    if estilo < 2 {
        let s = format!("{}, {} de {}", maiuscula(DIAS[t.wDayOfWeek as usize]), t.wDay, MESES[t.wMonth as usize - 1]);
        if estilo == 0 {        // os dígitos são do próprio vidro; aqui, só o texto
            let s = if !data { turno.to_string() } else if turno.is_empty() { s } else { format!("{s}  ·  {turno}") };
            p.texto(&s, cx, 27.0, 20.0, Semi, Meio, BRANCO, 0.0);
        } else {
            let y = if data { 88.0 } else { 107.0 }; let l = p.texto(&hora(t, c), cx, y, 82.0, TRACOS[c.ger[TRACO] as usize], Meio, BRANCO, 0.0);
            if !turno.is_empty() { p.texto(turno, (cx + l / 2.0 + 5.0).min(cx * 2.0 - 30.0), y, 15.0, Semi, Esq, SUAVE, 0.0); }
            if data { p.texto(&s, cx, 124.0, 16.0, Semi, Meio, BRANCO, 290.0); }
        }
        return;
    }
    let pal = paleta(c.vista()); let gira = |g: f32, r: f32| (cx + g.sin() * r, cy - g.cos() * r); let volta = std::f32::consts::TAU;
    for i in 0..60 {
        let g = i as f32 / 60.0 * volta; let h = i % 5 == 0;
        let (a, b) = (gira(g, if h { 82.0 } else { 87.0 }), gira(g, 90.0));
        p.risco(a.0, a.1, b.0, b.1, if h { 1.5 } else { 0.6 }, if h { BRANCO } else { SUAVE });
    }
    for (s, i) in [("12", 0), ("3", 3), ("6", 6), ("9", 9)] { let (x, y) = gira(i as f32 / 12.0 * volta, 67.0); p.texto(s, x, y + 7.0, 20.0, Semi, Meio, BRANCO, 0.0); }
    if data { p.texto(&format!("{} {}", &DIAS[t.wDayOfWeek as usize].chars().take(3).collect::<String>(), t.wDay), cx, cy + 41.0, 13.5, Semi, Meio, BRANCO, 0.0); }
    let (h, m, s) = (t.wHour as f32, t.wMinute as f32, t.wSecond as f32);
    let ponteiro = |p: &mut Pincel, g: f32, atras: f32, r: f32, esp: f32, c: Cor| { let (a, b) = (gira(g, -atras), gira(g, r)); p.risco(a.0, a.1, b.0, b.1, esp, c); };
    ponteiro(p, (h % 12.0 + m / 60.0) / 12.0 * volta, 10.0, 46.0, 3.4, BRANCO);
    ponteiro(p, (m + s / 60.0) / 60.0 * volta, 12.0, 70.0, 2.4, BRANCO);
    ponteiro(p, s / 60.0 * volta, 18.0, 80.0, 0.9, pal.destaque);
    p.circulo(cx, cy, 5.0, pal.destaque); p.circulo(cx, cy, 2.0, rgb(0x202830, 1.0));
}

pub fn calendario(p: &mut Pincel, t: &SYSTEMTIME, c: &Config) {
    let vista = c.vista(); let pal = paleta(vista); let data = if vista { pal.destaque } else { rgb(0xff8378, 1.0) }; let mes = maiuscula(MESES[t.wMonth as usize - 1]); let ano = t.wYear.to_string();
    let primeiro = (t.wDayOfWeek as i32 - (t.wDay as i32 - 1)).rem_euclid(7); let n = dias_no_mes(t.wYear, t.wMonth) as i32; let linhas = ((primeiro + n + 6) / 7).max(5) as f32;
    // a folha do mês: primeira coluna, largura da coluna, linha das letras, primeira linha, altura da linha, letra e raio do dia de hoje
    let (x0, cel, letras, y0, alt, corpo, raio): (f32, f32, f32, f32, f32, f32, f32) = if c.quadrado(CALENDARIO) {
        p.texto(&mes, 17.0, 32.0, 15.0, Semi, Esq, data, 104.0); p.texto(&ano, 163.0, 32.0, 12.5, Normal, Dir, SUAVE, 0.0); (23.5, 22.2, 53.0, 73.0, 91.0 / (linhas - 1.0), 12.0, 9.8)
    } else {
        p.texto(&maiuscula(DIAS[t.wDayOfWeek as usize].split('-').next().unwrap()), 24.0, 42.0, 17.0, Semi, Esq, data, 110.0);
        p.texto(&t.wDay.to_string(), 21.0, 113.0, 78.0, Forte, Esq, BRANCO, 0.0);
        p.texto(&mes, 24.0, 142.0, 16.0, Semi, Esq, BRANCO, 0.0); p.texto(&ano, 24.0, 162.0, 13.0, Normal, Esq, SUAVE, 0.0);
        (164.0, 28.5, 33.0, 58.0, 138.0 / linhas, 13.0, 12.0)
    };
    for (i, d) in ["D", "S", "T", "Q", "Q", "S", "S"].iter().enumerate() { p.texto(d, x0 + i as f32 * cel, letras, corpo.min(12.0) - (corpo < 13.0) as u8 as f32, Semi, Meio, SUAVE, 0.0); }
    for d in 1..=n {
        let k = primeiro + d - 1; let (x, y) = (x0 + (k % 7) as f32 * cel, y0 + (k / 7) as f32 * alt);
        let hoje = d == t.wDay as i32;
        if hoje { p.circulo(x, y - corpo * 0.354, raio, pal.destaque); }
        let c = if hoje { if vista { rgb(0x2a1800, 1.0) } else { BRANCO } } else if k % 7 == 0 || k % 7 == 6 { SUAVE } else { BRANCO };
        p.texto(&d.to_string(), x, y, corpo, if hoje { Semi } else { Normal }, Meio, c, 0.0);
    }
}

/// Uma medida escolhida: uso de 0 a 1 (None quando o PC não informa), temperatura ou tamanho ao lado, e se está quente demais.
pub struct Medida { pub qual: usize, pub uso: Option<f32>, pub nome: &'static str, pub extra: String, pub quente: bool }
pub fn gigas(v: f32) -> String { if v >= 1000.0 { format!("{:.1} TB", v / 1024.0).replace('.', ",") } else if v >= 100.0 { format!("{v:.0} GB") } else { format!("{v:.1} GB").replace('.', ",") } }
/// "7,3 de 16 GB". O Windows informa um pouco menos que o instalado, por isso o total é arredondado.
pub fn de_ram(s: &Sis) -> String { let u = gigas(s.ram_gb); if s.ram_max < 1.0 { return u; } format!("{} de {:.0} GB", u.trim_end_matches(" GB"), s.ram_max) }
pub fn medidas(s: &Sis, c: &Config) -> Vec<Medida> {
    let grau = |t: Option<f32>| t.filter(|_| c.ger[GRAUS] == 1).map_or(("em uso".to_string(), false), |t| (format!("{t:.0} °C"), t >= 85.0));
    [(PROC, Some(s.cpu), "Processador", grau(s.cpu_c)), (VIDEO, s.gpu, "Placa de vídeo", grau(s.gpu_c)), (MEMO, Some(s.ram), "Memória RAM", (de_ram(s), false))].into_iter()
        .filter(|m| c.ger[m.0] == 1).map(|(qual, uso, nome, (extra, quente))| Medida { qual, uso, nome, extra, quente }).collect()
}
/// Nome, espaço livre e uso (None se não está ligado) do disco `l`.
pub fn disco(s: &Sis, l: u8) -> (String, String, Option<f32>) {
    let d = s.discos.iter().find(|d| d.letra == l); let nome = d.map_or("", |d| d.nome.as_str());
    (if nome.is_empty() { format!("Disco {}:", l as char) } else { format!("{}: {nome}", l as char) }, match d { Some(d) if d.la => format!("{} livres", gigas(d.livre_gb)), Some(_) => "não conectado".into(), None => String::new() }, d.filter(|d| d.la).map(|d| d.uso))
}

/// Uma medida ou um disco no formato quadrado: nomes e números curtos, porque ali sobra pouco espaço.
pub struct Celula { pub curto: String, pub nome: String, pub uso: Option<f32>, pub mini: String, pub extra: String, pub quente: bool, /** PROC, VIDEO, MEMO ou, nos discos, NG. */ pub qual: usize }
pub fn celulas(s: &Sis, c: &Config) -> Vec<Celula> {
    let mut v: Vec<Celula> = medidas(s, c).into_iter().map(|m| { let mini = if m.qual == MEMO { gigas(s.ram_gb) } else if m.extra.ends_with("°C") { m.extra.replace(" °C", "°") } else { String::new() };
        Celula { curto: match m.qual { PROC => "CPU", VIDEO => "GPU", _ => "RAM" }.into(), nome: m.nome.into(), uso: m.uso, mini, extra: m.extra, quente: m.quente, qual: m.qual } }).collect();
    v.extend(discos(c).map(|l| { let (nome, extra, uso) = disco(s, l); Celula { curto: format!("{}:", l as char), nome, uso, mini: if uso.is_some() { extra.replace(" livres", "") } else { String::new() }, extra, quente: false, qual: NG } })); v
}
/// O 1×1: até quatro medidas viram anéis; com mais, uma lista de barras.
fn sistema_1x1(p: &mut Pincel, s: &Sis, c: &Config) {
    let pal = paleta(c.vista()); let alerta = rgb(0xffb340, 1.0); let v = celulas(s, c); let n = v.len(); let por = |u: Option<f32>| u.map_or("–".to_string(), |f| format!("{:.0}%", f * 100.0));
    if n == 0 { p.texto("Escolha o que", 90.0, 86.0, 14.0, Normal, Meio, SUAVE, 0.0); p.texto("mostrar", 90.0, 104.0, 14.0, Normal, Meio, SUAVE, 0.0); return; }
    for (i, m) in v.into_iter().enumerate() {
        let u = m.uso.unwrap_or(0.0); let cor = if u > 0.9 { alerta } else { match m.qual { PROC => pal.a, VIDEO => pal.d, MEMO => pal.b, _ => pal.c } }; let frio = if m.quente { rgb(0xff6a5e, 1.0) } else { SUAVE };
        if n > 4 {
            let alt = 150.0 / n as f32; let y = 15.0 + alt * (i as f32 + 0.5); let corpo = (alt * 0.72).min(13.0);
            p.texto(&m.curto, 18.0, y + corpo * 0.35, corpo, Semi, Esq, BRANCO, 0.0); p.texto(&por(m.uso), 162.0, y + corpo * 0.35, corpo, Semi, Dir, BRANCO, 0.0);
            p.barra(52.0, y - 2.5, 70.0, 5.0, 2.5, TRILHO); if m.uso.is_some() { p.barra(52.0, y - 2.5, (70.0 * u).max(5.0), 5.0, 2.5, cor); }
            continue;
        }
        let (x, y, r, esp, num) = match n { 1 => (90.0, 72.0, 46.0, 9.0, 27.0), 2 => (50.0 + 80.0 * i as f32, 72.0, 30.0, 7.0, 16.0), _ => (if n == 3 && i == 2 { 90.0 } else { 50.0 + 80.0 * (i % 2) as f32 }, 46.0 + 77.0 * (i / 2) as f32, 25.0, 6.0, 13.5) };
        p.anel(x, y, r, esp, u, TRILHO, cor); p.texto(&por(m.uso), x, y + num * 0.36, num, Semi, Meio, BRANCO, 0.0);
        match n {
            1 => { p.texto(&m.nome, x, 145.0, 15.0, Semi, Meio, BRANCO, 150.0); p.texto(&m.extra, x, 162.0, 12.5, Normal, Meio, frio, 150.0); }
            2 => { p.texto(&m.curto, x, 128.0, 14.0, Semi, Meio, BRANCO, 0.0); p.texto(&m.mini, x, 145.0, 12.0, Normal, Meio, frio, 76.0); }
            _ => {      // nome e número numa linha só, centrados debaixo do anel
                let l = p.texto(&m.curto, -900.0, y + 42.0, 12.0, Semi, Esq, BRANCO, 0.0); let k = if m.mini.is_empty() { 0.0 } else { p.texto(&m.mini, -900.0, y + 42.0, 12.0, Normal, Esq, frio, 0.0) + 4.0 }; let x0 = x - (l + k) / 2.0;
                p.texto(&m.curto, x0, y + 42.0, 12.0, Semi, Esq, BRANCO, 0.0); p.texto(&m.mini, x0 + l + 4.0, y + 42.0, 12.0, Normal, Esq, frio, 0.0);
            }
        }
    }
}
/// Em cima, um anel para cada medida escolhida; embaixo, uma linha por disco.
pub fn sistema(p: &mut Pincel, s: &Sis, c: &Config) {
    if c.quadrado(SISTEMA) { return sistema_1x1(p, s, c); }
    let pal = paleta(c.vista()); let alerta = rgb(0xffb340, 1.0);      // âmbar é alerta: acima de 90%
    let v = medidas(s, c); let n = v.len() as f32; let nd = discos(c).count(); if v.is_empty() && nd == 0 { p.texto("Escolha o que mostrar em Personalizar", 190.0, 49.0, 14.0, Normal, Meio, SUAVE, 340.0); return; }
    let desce = if nd == 0 { 8.0 } else { 0.0 };
    for (i, m) in v.into_iter().enumerate() {
        let x = 190.0 + (i as f32 - (n - 1.0) / 2.0) * 118.0; let y = 49.0 + desce; let u = m.uso.unwrap_or(0.0); let cor = match m.qual { PROC => pal.a, VIDEO => pal.d, _ => pal.b };
        p.anel(x, y, 32.0, 7.0, u, TRILHO, if u > 0.9 { alerta } else { cor });
        p.texto(&m.uso.map_or("–".into(), |f| format!("{:.0}%", f * 100.0)), x, y + 6.0, 16.0, Semi, Meio, BRANCO, 0.0);
        p.texto(m.nome, x, y + 53.0, 13.5, Semi, Meio, BRANCO, 0.0); p.texto(&m.extra, x, y + 69.0, 12.0, Normal, Meio, if m.quente { rgb(0xff6a5e, 1.0) } else { SUAVE }, 0.0);
    }
    for (i, l) in discos(c).enumerate() {
        let y = topo_discos(c) + i as f32 * LINHA; let (nome, livre, uso) = disco(s, l);
        let w = p.texto(&livre, 360.0, y + 12.0, 12.0, Normal, Dir, SUAVE, 0.0); p.texto(&nome, 20.0, y + 12.0, 13.0, Semi, Esq, BRANCO, 326.0 - w);
        p.barra(20.0, y + 19.0, 340.0, 5.0, 2.5, TRILHO); if let Some(u) = uso { p.barra(20.0, y + 19.0, (340.0 * u).max(5.0), 5.0, 2.5, if u > 0.9 { alerta } else { pal.c }); }
    }
}
/// Os discos escolhidos, em ordem de letra; o widget tem lugar para seis.
pub const MAX_DISCOS: usize = 6;
const LINHA: f32 = 34.0;
pub fn discos(c: &Config) -> impl Iterator<Item = u8> + '_ { (0..26u8).filter(|i| c.discos >> i & 1 == 1).map(|i| b'A' + i).take(MAX_DISCOS) }
fn topo_discos(c: &Config) -> f32 { if c.ger[PROC] + c.ger[VIDEO] + c.ger[MEMO] > 0 { 130.0 } else { 14.0 } }
fn altura_sistema(c: &Config) -> f32 { let n = discos(c).count() as f32; if n > 0.0 { topo_discos(c) + n * LINHA + 4.0 } else if topo_discos(c) > 100.0 { 146.0 } else { 88.0 } }

// ---------- limites de IA ----------
/// Quem tem anel (0 = Claude, 1 = Codex); a DeepSeek só tem saldo, numa linha.
pub const NANEL: usize = 2;
const BLOCO: f32 = 118.0;
/// Onde começa cada IA no formato largo, e onde o widget termina.
fn blocos(c: &Config) -> ([Option<f32>; NIA], f32) { let mut y = 43.0; let mut v = [None; NIA]; for k in ia::ias(c) { v[k] = Some(y); y += if k < NANEL { BLOCO + 17.0 } else { 26.0 + 17.0 }; } (v, y) }
fn altura_ias(c: &Config) -> f32 { if ia::ias(c).count() == 0 { 88.0 } else { blocos(c).1 + 1.0 } }
/// Centro, raio e meia espessura do anel de cada IA, que quem desenha é a placa de vídeo (vidro.hlsl).
pub fn aneis(c: &Config) -> [Option<[f32; 4]>; NANEL] {
    if c.w98() { return crate::retro::aneis(c); } if c.carro() { return crate::carro::aneis(c); } let tem: Vec<usize> = ia::ias(c).filter(|k| *k < NANEL).collect();
    if c.quadrado(CLAUDE) { let y = if c.ger[ia::DEEPSEEK + IA] == 1 { 62.0 } else { 72.0 }; return std::array::from_fn(|k| tem.iter().position(|t| *t == k).map(|i| if tem.len() == 1 { [90.0, 70.0, 45.0, 5.2] } else { [50.0 + 80.0 * i as f32, y, 29.5, 3.7] })); }
    let b = blocos(c).0; std::array::from_fn(|k| b[k].map(|y| [60.0, y + 78.0, 35.7, 4.3]))
}
/// Os mesmos tons do shader: anel de fora e de dentro, e o âmbar de quem vai acabar antes da hora.
fn tons(vista: bool) -> [Cor; 2] { if vista { [rgb(0x9be84a, 1.0), rgb(0xd2f4ad, 1.0)] } else { [rgb(0x30d158, 1.0), rgb(0xa2ebb4, 1.0)] } }
fn ambar(vista: bool) -> Cor { rgb(if vista { 0xffd879 } else { 0xffb340 }, 1.0) }

/// O ícone de cada IA no formato de ícone de app: um quadrado de cantos contínuos com um desenho simples.
pub fn icone_ia(p: &mut Pincel, k: usize, x: f32, y: f32, l: f32) {
    let (cx, cy, h) = (x + l / 2.0, y + l / 2.0, l / 2.0); let u = l / 26.0; let (alto, baixo) = [(0xe08a68, 0xcf6a48), (0xffffff, 0xe9e9ec), (0x5b7cff, 0x3f5be8)][k.min(2)]; let (a0, b0) = (rgb(alto, 1.0), rgb(baixo, 1.0));
    if p.dura { let q = crate::retro::r(p, x, y, l, l); crate::retro::cheio(p, q, baixo); }
    else { p.forma_cor(cx, cy, h, h, |a, b| { let (m, n) = (a.abs() / h, b.abs() / h); let r = (m.powi(5) + n.powi(5)).powf(0.2); let t = (b / l + 0.5).clamp(0.0, 1.0); ((r - 1.0) * h * 0.92, std::array::from_fn(|i| a0[i] + (b0[i] - a0[i]) * t)) }); }
    match k {
        0 => for i in 0..11 { let g = i as f32 / 11.0 * std::f32::consts::TAU + 0.12; let r = [8.2, 7.4, 8.4, 7.7][i % 4] * u; p.risco(cx + g.sin() * 1.6 * u, cy - g.cos() * 1.6 * u, cx + g.sin() * r, cy - g.cos() * r, 0.92 * u, rgb(0xfff6ee, 1.0)); },
        1 => { let t = rgb(0x17171a, 1.0); p.risco(cx - 6.6 * u, cy - 4.6 * u, cx - 1.8 * u, cy, 1.15 * u, t); p.risco(cx - 1.8 * u, cy, cx - 6.6 * u, cy + 4.6 * u, 1.15 * u, t); p.risco(cx + 1.0 * u, cy + 4.9 * u, cx + 6.8 * u, cy + 4.9 * u, 1.15 * u, t); }
        _ if p.dura => {      // no 98, ponto por ponto: numa grade de quinze, curva vira borrão
            const PONTOS: [&str; 9] = ["......##.##", ".......###.", "..###...#..", ".#####..##.", "########.#.", "#o########.", "##########.", ".++++++++..", "..++++++..."];
            let q = crate::retro::r(p, x, y, l, l); let u = crate::retro::u(p); let (x0, y0) = (q[0] + (q[2] - q[0] - 11 * u) / 2, q[1] + (q[3] - q[1] - 9 * u) / 2);
            for (j, f) in PONTOS.iter().enumerate() { for (i, b) in f.bytes().enumerate() { let cor = match b { b'#' => 0xffffff, b'+' => 0xc4d0ff, _ => continue }; let (a, b) = (x0 + i as i32 * u, y0 + j as i32 * u); crate::retro::cheio(p, [a, b, a + u, b + u], cor); } }
        }
        _ => {      // uma baleia: corpo, barriga mais clara e olho
            let k = l * 0.0094; let traco = |v: &[(f32, f32)]| curva(v).into_iter().map(|(a, b)| ((a - 53.5) * k, (b - 48.5) * k)).collect::<Vec<_>>(); let (corpo, barriga) = (traco(&BALEIA), traco(&BARRIGA));
            p.forma(cx, cy, h, h, BRANCO, |a, b| dentro(&corpo, a, b)); p.forma(cx, cy, h, h, rgb(0xc4d0ff, 1.0), |a, b| dentro(&corpo, a, b).max(dentro(&barriga, a, b))); p.circulo(cx - 23.0 * k, cy + 5.0 * k, 3.9 * k, rgb(0x3f5be8, 1.0));
        }
    }
}
/// Contornos em curvas de Bézier, num quadro de 100 por 100: o ponto inicial e, depois, três pontos por curva.
const BALEIA: [(f32, f32); 40] = [(14.0, 55.0), (14.0, 39.0), (27.0, 30.0), (42.0, 30.0), (56.0, 30.0), (62.0, 39.0), (66.0, 47.0), (68.0, 51.0), (72.0, 51.0), (73.0, 46.0), (74.0, 42.0), (73.0, 39.0), (71.0, 36.0), (65.0, 35.0), (60.0, 31.0), (59.0, 23.0), (66.0, 21.0), (73.0, 23.0), (77.0, 29.0),
    (79.0, 23.0), (85.0, 19.0), (92.0, 19.0), (93.0, 27.0), (89.0, 34.0), (83.0, 37.0), (85.0, 42.0), (86.0, 47.0), (85.0, 54.0), (83.0, 69.0), (68.0, 78.0), (49.0, 78.0), (36.0, 78.0), (27.0, 76.5), (22.0, 73.0), (16.0, 69.0), (14.0, 63.0), (14.0, 55.0), (14.0, 55.0), (14.0, 55.0), (14.0, 55.0)];
const BARRIGA: [(f32, f32); 10] = [(10.0, 64.0), (26.0, 70.0), (44.0, 68.0), (56.0, 60.0), (66.0, 54.0), (76.0, 56.0), (90.0, 60.0), (90.0, 90.0), (10.0, 90.0), (10.0, 64.0)];
fn curva(p: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut v = vec![p[0]]; for c in p[1..].chunks_exact(3) { let a = *v.last().unwrap(); for n in 1..=8 { let t = n as f32 / 8.0; let u = 1.0 - t; let f = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d; v.push((f(a.0, c[0].0, c[1].0, c[2].0), f(a.1, c[0].1, c[1].1, c[2].1))); } } v
}
/// Distância até o contorno, negativa do lado de dentro.
fn dentro(v: &[(f32, f32)], x: f32, y: f32) -> f32 {
    let (mut d, mut s) = (f32::MAX, 1.0);
    for w in v.windows(2) {
        let ((ax, ay), (bx, by)) = (w[0], w[1]); let (ex, ey, px, py) = (bx - ax, by - ay, x - ax, y - ay); let t = ((px * ex + py * ey) / (ex * ex + ey * ey).max(1e-9)).clamp(0.0, 1.0); d = d.min((px - ex * t).hypot(py - ey * t));
        if (ay > y) != (by > y) && x < ax + (y - ay) / (by - ay) * ex { s = -s; }
    } d * s
}
/// Etiqueta ao lado do nome. Devolve onde ela termina.
fn etiqueta(p: &mut Pincel, t: &str, x: f32, y: f32) -> f32 {
    if t.is_empty() { return x; } let l = p.texto(t, -900.0, y, 11.5, Semi, Esq, BRANCO, 96.0) + 14.0; p.barra(x, y - 13.6, l, 19.0, 6.5, rgb(0xffffff, 0.17)); p.texto(t, x + 7.0, y - 0.1, 11.5, Semi, Esq, rgb(0xffffff, 0.92), 96.0); x + l
}
/// A segunda linha do 1×1 com uma IA só: o contexto do Claude, a outra janela do Codex, ou o que fazer se faltar entrar.
pub fn resumo_ia(i: &Ia) -> String { if i.entrar { return "Clique no anel".into(); } if i.legenda == "contexto" { return i.linhas.first().map_or(String::new(), |l| l.lado.clone()); } let q = if i.qual == 0 { 3 } else { 1 }; i.linhas.iter().find(|l| l.ponto == q).map_or(String::new(), |l| format!("{} {}", l.nome, l.valor)) }
/// O que vai embaixo de cada anel quando há dois no 1×1: o limite que está apertado, a outra janela, ou o que o número quer dizer.
pub fn resumo_dois(i: &Ia) -> (String, bool) {
    if i.entrar { return ("ver limite".into(), false); } let pressa = i.linhas.iter().find(|l| l.alerta); if i.legenda == "contexto" && pressa.is_none() { return ("contexto".into(), false); }
    if let Some(l) = pressa.or(i.linhas.iter().find(|l| l.ponto == 1)).filter(|l| l.valor != "–") { return (format!("{} {}", if l.nome == "5 horas" { "5 h" } else { l.nome }, l.valor), pressa.is_some()); }
    (if i.centro == "–" { if i.qual == CODEX { "sem uso" } else { "consultando" } } else if i.centro.is_empty() { "" } else { "resta" }.into(), false)
}
/// Estado sem o tempo: "Respondeu há 4 min" e "Respondeu há 5 min" são a mesma coisa.
pub fn acao_ia(i: &Ia) -> &str { i.estado.split(" há ").next().unwrap_or("") }
fn no_anel(p: &mut Pincel, i: &Ia, [x, y, r, h]: [f32; 4]) {
    let dentro = r - 3.0 * h - h * 0.4 * if i.anel[1].is_some() { 1.0 } else { -3.0 }; let corpo = (dentro * 0.70).min(21.0) * if i.entrar || i.centro.len() > 3 { 0.86 } else { 1.0 };
    if r < 32.0 { p.texto(&i.centro, x, y + corpo * 0.36, corpo, Semi, Meio, BRANCO, 0.0); return; }
    p.texto(&i.centro, x, y + corpo * 0.16, corpo, Semi, Meio, BRANCO, 0.0); p.texto(i.legenda, x, y + corpo * 0.16 + dentro * 0.43, (dentro * 0.40).clamp(8.8, 11.0), Normal, Meio, SUAVE, 0.0);
}
/// O 1×1: com uma IA, o anel grande e o que ela está fazendo; com duas, os anéis lado a lado; o saldo fica embaixo.
fn ias_1x1(p: &mut Pincel, l: &Leitura, c: &Config) {
    let com: Vec<(usize, [f32; 4])> = aneis(c).into_iter().enumerate().filter_map(|(k, a)| a.map(|a| (k, a))).collect(); let saldo = c.ger[IA + DEEPSEEK] == 1; let ambar = ambar(c.vista()); let vazia = Ia::default(); let de = |k: usize| l.de(k).unwrap_or(&vazia); let dois = com.len() == 2;
    for &(k, a) in &com {
        let i = de(k); no_anel(p, i, a); let x = a[0];
        if !dois {
            let (t, s) = if k == 0 { (i.estado.clone(), resumo_ia(i)) } else { (NOMES_IA[k].into(), resumo_ia(i)) }; if saldo { p.texto(&t, x, 140.0, 13.5, Semi, Meio, BRANCO, 156.0); continue; }
            p.texto(&t, x, 143.0, 14.5, Semi, Meio, BRANCO, 156.0); p.texto(&s, x, 160.0, 12.5, Normal, Meio, SUAVE, 150.0); continue;
        }
        let y = a[1] + 53.0; icone_ia(p, k, x - 29.0, y - 11.5, 14.0); p.texto(NOMES_IA[k], x - 11.0, y, 13.0, Semi, Esq, BRANCO, 48.0);
        let (s, pressa) = resumo_dois(i); p.texto(&s, x, y + 16.0, 11.5, if pressa { Semi } else { Normal }, Meio, if pressa { ambar } else { SUAVE }, 76.0);
    }
    if saldo {
        let i = de(DEEPSEEK); let (t, a) = if i.centro.is_empty() { (i.estado.as_str(), i.alerta[0]) } else { (i.centro.as_str(), i.alerta[0]) }; let cor = if a { ambar } else { BRANCO };
        if com.is_empty() { icone_ia(p, DEEPSEEK, 68.0, 34.0, 44.0); p.texto(NOMES_IA[DEEPSEEK], 90.0, 104.0, 13.0, Normal, Meio, SUAVE, 0.0); p.texto(if i.centro.is_empty() { &i.estado } else { &i.centro }, 90.0, 130.0, if i.centro.is_empty() { 12.0 } else { 20.0 }, Semi, Meio, cor, 156.0); }
        else { p.barra(20.0, 144.5, 140.0, 0.8, 0.4, rgb(0xffffff, 0.16)); let w = p.texto(t, -900.0, 0.0, 12.5, Semi, Esq, cor, 118.0); let x = 90.0 - (w + 20.0) / 2.0; icone_ia(p, DEEPSEEK, x, 150.5, 14.0); p.texto(t, x + 20.0, 162.0, 12.5, Semi, Esq, cor, 118.0); }
    }
    if com.is_empty() && !saldo { p.texto("Escolha o que", 90.0, 86.0, 14.0, Normal, Meio, SUAVE, 0.0); p.texto("mostrar", 90.0, 104.0, 14.0, Normal, Meio, SUAVE, 0.0); }
}
/// O widget largo: para cada IA, ícone, nome, plano e estado; embaixo, os anéis e uma linha por limite.
pub fn limites(p: &mut Pincel, l: &Leitura, c: &Config) {
    if c.quadrado(CLAUDE) { return ias_1x1(p, l, c); } let (b, _) = blocos(c); let (tom, ambar) = (tons(c.vista()), ambar(c.vista())); let vazia = Ia::default();
    p.texto(NOMES[CLAUDE], 20.0, 28.0, 13.0, Semi, Esq, SUAVE, 0.0); if c.ger[IA] == 1 { p.texto(&l.hoje, 360.0, 28.0, 12.5, Normal, Dir, SUAVE, 240.0); }
    if ia::ias(c).count() == 0 { p.texto("Escolha o que mostrar em Personalizar", 190.0, 58.0, 14.0, Normal, Meio, SUAVE, 340.0); return; } let aneis = aneis(c);
    for (k, y0) in b.iter().enumerate().filter_map(|(k, y)| y.map(|y| (k, y))) {
        let i = l.de(k).unwrap_or(&vazia); icone_ia(p, k, 20.0, y0, 26.0); let w = p.texto(NOMES_IA[k], 55.0, y0 + 18.8, 16.5, Semi, Esq, BRANCO, 0.0); let mut x = etiqueta(p, &i.plano, 55.0 + w + 9.0, y0 + 17.6);
        if k == DEEPSEEK { x += p.texto(&i.centro, x + 9.0, y0 + 18.4, 15.0, Semi, Esq, BRANCO, 0.0) + if i.centro.is_empty() { 0.0 } else { 9.0 }; }
        let chama = i.modo == Modo::Espera || i.modo == Modo::Trabalha; p.texto(&i.estado, 360.0, y0 + 18.0, 12.5, if chama { Semi } else { Normal }, Dir, if i.qual == DEEPSEEK && i.alerta[0] { ambar } else if chama { BRANCO } else { SUAVE }, 352.0 - x);
        let Some(a) = aneis.get(k).copied().flatten() else { continue }; no_anel(p, i, a);
        let n = i.linhas.len() as f32; let passo = if n > 3.0 { 21.5 } else { 24.0 }; let topo = a[1] - passo * (n - 1.0) / 2.0 + 4.6;
        for (q, r) in i.linhas.iter().enumerate() {
            let y = topo + passo * q as f32; let fraco = r.ponto > 1; let cor = if fraco { SUAVE } else { BRANCO };
            if r.ponto < 3 { p.circulo(116.0, y - 4.6, 3.6, if r.ponto == 2 { rgb(0xffffff, 0.30) } else if r.alerta { rgb(if r.ponto == 0 { 0xffb340 } else { 0xffd18a }, 1.0) } else { tom[r.ponto as usize] }); }
            let w = p.texto(r.nome, 126.0, y, 13.5, if fraco { Normal } else { Semi }, Esq, cor, 0.0); let v = p.texto(&r.valor, 126.0 + w + 6.0, y, 13.5, if fraco { Normal } else { Semi }, Esq, cor, 0.0);
            let sobra = 360.0 - 126.0 - w - v - 14.0; let (peso, cor) = if r.alerta { (Semi, ambar) } else { (Normal, SUAVE) }; let cabe = p.texto(&r.lado, -900.0, y, 12.0, peso, Esq, cor, 0.0) <= sobra;
            p.texto(if cabe { &r.lado } else { r.lado.split(" · ").next().unwrap_or("") }, 360.0, y, 12.0, peso, Dir, cor, sobra);
        }
    }
}

// ---------- fone ----------
pub fn com(c: Cor, a: f32) -> Cor { [c[0], c[1], c[2], c[3] * a.clamp(0.0, 1.0)] }
/// O que escrever embaixo do nome de um fone desligado.
pub fn sem_fone(f: &Fone) -> [String; 2] { if f.nome.is_empty() { ["Nenhum fone pareado".into(), "Conecte um pelo Windows".into()] } else { ["Desconectado".into(), f.carga_geral().map_or(String::new(), |g| format!("Última carga: {g}%"))] } }
/// Estojo pequeno, para o anel e a linha dele.
fn estojinho(p: &mut Pincel, x: f32, y: f32, l: f32, cor: Cor) { let (hx, hy) = (l / 2.0, l * 0.37); p.forma(x, y, hx, hy, cor, |a, b| { let d = crate::pincel::ret(a, b, hx, hy, hy * 0.74); (d + l * 0.045).abs() - l * 0.045 }); p.barra(x - hx, y - hy * 0.46, l, l * 0.085, 0.0, cor); }
fn relampago(p: &mut Pincel, x: f32, y: f32, h: f32, cor: Cor) { let v: Vec<(f32, f32)> = [(0.10, -0.5), (-0.30, 0.08), (-0.03, 0.08), (-0.10, 0.5), (0.30, -0.10), (0.03, -0.10), (0.10, -0.5)].iter().map(|q| (q.0 * h, q.1 * h)).collect(); p.forma(x, y, h * 0.35, h * 0.55, cor, |a, b| dentro(&v, a, b)); }
/// A cena do fone à esquerda; à direita, o nome e a carga: a do conjunto ou, se o fone contar, a de cada lado e a do estojo.
pub fn fone(p: &mut Pincel, f: &Fone, n: &Cena, c: &Config) {
    let q = c.quadrado(FONE); let (tom, amb) = (tons(c.vista())[0], ambar(c.vista())); let (k, kc) = n.entra(); let (sai, ent) = (1.0 - k * 2.2, k * 2.2 - 1.2); let (area, s) = if q { ([90.0, 65.0, 168.0, 122.0], 16.4) } else { ([99.0, 84.0, 178.0, 158.0], 21.6) };
    estojo::poe(p, area, s, n); let nome = if f.nome.is_empty() { "Fone Bluetooth" } else { &f.nome }; let fora = sem_fone(f); let ultima = f.carga_geral().filter(|_| !f.nome.is_empty()); let f = n.carga(f);
    let cor = |v: Option<u8>| if v.is_some_and(|v| v <= BAIXA) { amb } else { tom }; let num = |i: usize| format!("{:.0}", n.nivel[i].x.clamp(0.0, 1.0) * 100.0); let lados = f.lados();
    if q {
        p.texto(nome, 90.0, 140.0, 14.5, Semi, Meio, BRANCO, 156.0); let t = ultima.map_or(fora[0].clone(), |g| format!("{} · {g}%", fora[0])); p.texto(&t, 90.0, 158.0, 12.5, Normal, Meio, com(SUAVE, sai), 160.0);
        if !lados { if f.geral.is_some() { let t = format!("{}%", num(0)); let w = p.texto(&t, -900.0, 0.0, 13.0, Semi, Esq, BRANCO, 0.0); let x = 90.0 - (w + 36.0) / 2.0; pilha(p, x, 147.8, 28.0, 13.0, n.nivel[0].x, com(cor(f.geral), kc), kc); p.texto(&t, x + 36.0, 159.0, 13.0, Semi, Esq, com(BRANCO, kc), 0.0); } else { p.texto("Conectado", 90.0, 158.0, 12.5, Normal, Meio, com(SUAVE, ent), 0.0); } return; }
        let itens: Vec<(usize, String)> = (0..3).filter(|i| f.partes[*i].is_some()).map(|i| (i, format!("{}%", num(i + 1)))).collect(); let larg = |p: &mut Pincel, t: &str| p.texto(t, -900.0, 0.0, 12.5, Semi, Esq, BRANCO, 0.0);
        let ls: Vec<f32> = itens.iter().map(|(i, t)| larg(p, t) + if *i == ESTOJO { 20.0 } else { 12.0 }).collect(); let mut x = 90.0 - (ls.iter().sum::<f32>() + 10.0 * (ls.len() as f32 - 1.0)) / 2.0;
        for ((i, t), l) in itens.iter().zip(ls) { let g = if *i == ESTOJO { estojinho(p, x + 8.0, 154.6, 15.0, com(SUAVE, kc)); 20.0 } else { p.texto(["E", "D"][*i], x, 159.0, 12.5, Normal, Esq, com(SUAVE, kc), 0.0); 12.0 }; let v = f.partes[*i]; p.texto(t, x + g, 159.0, 12.5, Semi, Esq, com(if v.is_some_and(|v| v <= BAIXA) { amb } else { BRANCO }, kc), 0.0); x += l + 10.0; } return;
    }
    let (x, y) = (200.0, 49.0 + 26.0 * (1.0 - k)); p.texto(nome, x, y, 17.0, Semi, Esq, BRANCO, 160.0);
    p.texto(&fora[0], x, y + 20.0, 13.0, Normal, Esq, com(SUAVE, sai), 160.0); p.texto(&fora[1], x, y + 38.0, 13.0, Normal, Esq, com(SUAVE, sai), 160.0); p.texto("Conectado", x, y + 20.0, 13.0, Normal, Esq, com(SUAVE, ent), 160.0); if kc < 0.004 { return; }
    if !lados { if f.geral.is_some() { p.texto(&format!("{}%", num(0)), x - 1.5, 118.0, 36.0, Semi, Esq, com(BRANCO, kc), 0.0); p.barra(x, 130.0, 160.0, 7.0, 3.5, com(TRILHO, kc)); let v = n.nivel[0].x.clamp(0.0, 1.0); if v > 0.003 { p.barra(x, 130.0, (160.0 * v).max(7.0), 7.0, 3.5, com(cor(f.geral), kc)); } } return; }
    for i in 0..3 {
        let (x, y, v) = (x + 21.0 + 59.0 * i as f32, 102.0, f.partes[i]); let w = if v.is_some() { kc } else { 0.45 * kc }; p.anel(x, y, 18.6, 5.2, n.nivel[i + 1].x, com(TRILHO, w), com(cor(v), kc));
        if i == ESTOJO { estojinho(p, x, y, 16.0, com(BRANCO, w)); } else { p.texto(["E", "D"][i], x, y + 5.2, 14.5, Semi, Meio, com(BRANCO, w), 0.0); }
        let t = if v.is_some() { format!("{}%", num(i + 1)) } else { "–".into() }; let d = if f.carga[i] { 5.0 } else { 0.0 }; let l = p.texto(&t, x + d, 142.0, 13.5, Semi, Meio, com(BRANCO, w), 0.0); if f.carga[i] { relampago(p, x + d - l / 2.0 - 6.5, 137.4, 12.0, com(tom, kc)); }
    }
}
/// A pilha dos aparelhos da Apple: contorno, carga e o bico.
fn pilha(p: &mut Pincel, x: f32, y: f32, l: f32, a: f32, v: f32, cor: Cor, k: f32) {
    let (hx, hy) = (l / 2.0 - 1.4, a / 2.0); let g = com(rgb(0xffffff, 0.55), k); p.forma(x + hx, y + hy, hx, hy, g, |u, w| (crate::pincel::ret(u, w, hx, hy, a * 0.32) + 0.55).abs() - 0.55); p.barra(x + l - 2.0, y + a * 0.33, 1.7, a * 0.34, 0.8, g);
    let m = 2.1; let t = 2.0 * hx - 2.0 * m; let v = v.clamp(0.0, 1.0); if v > 0.003 { p.barra(x + m, y + m, (t * v).max(2.6), a - 2.0 * m, (a * 0.19).min(t * v / 2.0).max(0.9), cor); }
}

pub fn musica(p: &mut Pincel, t: &Tocando, c: &Config) {
    let pal = paleta(c.vista()); let e = c.e(PLAYER) as usize;
    let capa = |p: &mut Pincel, x: f32, y: f32, l: f32, r: f32| if t.capa.is_empty() { p.barra(x, y, l, l, r, rgb(0xffffff, 0.16)); nota(p, x + l / 2.0, y + l / 2.0); } else { p.imagem(&t.capa, CAPA, x, y, l, r); };
    let (ti, ar) = if t.ativo { (t.titulo.as_str(), t.artista.as_str()) } else { ("Nada tocando", "Dê play em qualquer app") };
    let f = if t.dur > 0.0 { t.agora() / t.dur } else { 0.0 }; let tem = t.ativo && t.dur > 0.0; let cheia = if c.vista() { pal.b } else { BRANCO };
    let barra = |p: &mut Pincel, x: f32, y: f32, l: f32| { p.barra(x, y, l, 4.0, 2.0, TRILHO); if tem { p.barra(x, y, (l * f).max(4.0), 4.0, 2.0, cheia); } };
    match e {
        _ if c.quadrado(MUSICA) => { capa(p, 17.0, 17.0, 58.0, 12.0); p.texto(ti, 18.0, 96.0, 15.0, Semi, Esq, BRANCO, 144.0); p.texto(ar, 18.0, 112.0, 12.5, Normal, Esq, SUAVE, 144.0); barra(p, 18.0, 120.0, 144.0); if tem { p.texto(&mmss(t.agora()), 162.0, 31.0, 12.5, Semi, Dir, BRANCO, 0.0); p.texto(&mmss(t.dur), 162.0, 47.0, 12.0, Normal, Dir, SUAVE, 0.0); } }
        0 => {
            capa(p, 20.0, 20.0, 68.0, 14.0);
            p.texto(ti, 104.0, 49.0, 17.0, Semi, Esq, BRANCO, 252.0); p.texto(ar, 104.0, 70.0, 13.5, Normal, Esq, SUAVE, 252.0);
            barra(p, 20.0, 102.0, 340.0);
            if tem { p.barra(20.0 + 332.0 * f - 6.0, 99.0, 20.0, 10.0, 5.0, BRANCO); p.texto(&mmss(t.agora()), 20.0, 128.0, 12.0, Normal, Esq, SUAVE, 0.0); p.texto(&mmss(t.dur), 360.0, 128.0, 12.0, Normal, Dir, SUAVE, 0.0); }
        }
        1 => { capa(p, 16.0, 16.0, 56.0, 14.0); p.texto(ti, 86.0, 37.0, 15.0, Semi, Esq, BRANCO, 144.0); p.texto(ar, 86.0, 55.0, 12.5, Normal, Esq, SUAVE, 144.0); barra(p, 86.0, 65.0, 144.0); }
        _ => { capa(p, 20.0, 20.0, 208.0, 18.0); p.texto(ti, 124.0, 253.0, 17.0, Semi, Meio, BRANCO, 208.0); p.texto(ar, 124.0, 272.0, 13.5, Normal, Meio, SUAVE, 208.0); barra(p, 20.0, 283.0, 208.0); }
    }
    let b = botoes(c); let c = if t.ativo { BRANCO } else { SUAVE };
    for (x, y, d) in [(b[0].0, b[0].1, -1.0), (b[2].0, b[2].1, 1.0)] { p.triangulo(x - 5.5 * d, y, 15.0, d, c); p.triangulo(x + 5.5 * d, y, 15.0, d, c); }
    let (x, y, r) = b[1]; p.circulo(x, y, r - 3.0, c); let (k, esc) = ((r - 3.0) / 21.0, rgb(0x1d1d1f, 1.0));
    if t.tocando { p.barra(x - 6.5 * k, y - 8.0 * k, 4.5 * k, 16.0 * k, 1.6, esc); p.barra(x + 2.0 * k, y - 8.0 * k, 4.5 * k, 16.0 * k, 1.6, esc); } else { p.triangulo(x + 1.8 * k, y, 18.0 * k, 1.0, esc); }
}
fn nota(p: &mut Pincel, x: f32, y: f32) {
    p.circulo(x - 8.0, y + 10.0, 5.0, SUAVE); p.circulo(x + 9.0, y + 7.0, 5.0, SUAVE);
    p.risco(x - 4.4, y + 10.0, x - 4.4, y - 11.0, 1.4, SUAVE); p.risco(x + 12.6, y + 7.0, x + 12.6, y - 14.0, 1.4, SUAVE); p.risco(x - 4.4, y - 10.0, x + 12.6, y - 13.0, 2.6, SUAVE);
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn quadrado_encaixa_no_largo() { let mut c = Config::padrao(); for t in 0..NT as u8 { c.tema = t; for i in CALENDARIO..N { c.formato[i] = 0; assert_eq!(tam(i, &c).0, if i == MUSICA && c.e(PLAYER) == 2 { 248.0 } else if t == PAINEL && (i == MUSICA || i == SISTEMA) { 580.0 } else { 380.0 }); c.formato[i] = 1; assert_eq!(tam(i, &c), (LADO, LADO)); assert!(MAX[i].0 >= LADO && MAX[i].1 >= LADO); } } assert_eq!((2.0 * LADO + 20.0, 3.0 * LADO + 40.0), (380.0, 580.0)); }
    #[test] fn limites_cabem() {
        let mut c = Config::padrao(); for t in 0..NT as u8 { c.tema = t; for q in 0..2 { c.formato[CLAUDE] = q; for m in 0..8u8 { for k in 0..NIA { c.ger[IA + k] = m >> k & 1; } let (l, a) = tam(CLAUDE, &c); assert!(l <= MAX[CLAUDE].0 && a <= MAX[CLAUDE].1, "{t} {q} {m}: {a}");
            for (k, r) in aneis(&c).iter().enumerate() { let junto = t == PAINEL && q == 1; assert!(r.is_some() == (m >> k & 1 == 1) || junto && r.is_none()); let folga = if t == PAINEL { 2.0 } else { 8.0 }; if let Some([x, y, r, h]) = r { let g = r + h; assert!(x - g >= folga && x + g <= l - folga && y - g >= folga && y + g <= a - folga, "{t} {q} {m}"); } } } } }
    }
    #[test] fn botoes_do_quadrado() {
        let mut c = Config::padrao(); c.formato = [1; N];
        for (x, a) in [(46.0, Acao::Anterior), (90.0, Acao::Toca), (134.0, Acao::Proxima)] { assert!(acao(MUSICA, &c, x, 148.0) == Some(a)); } assert!(acao(MUSICA, &c, 90.0, 60.0).is_none()); assert!(acao(CALENDARIO, &c, 160.0, 35.0).is_none());
        c.tema = W98; for (x, a) in [(97.0, Acao::Anterior), (127.0, Acao::Toca), (157.0, Acao::Proxima)] { assert!(acao(MUSICA, &c, x, 82.0) == Some(a)); }
        for (x, y, a) in [(160.0, 33.0, Acao::MesMais), (160.0, 44.0, Acao::MesMenos), (60.0, 40.0, Acao::Hoje), (167.0, 12.0, Acao::Esconde)] { assert!(acao(CALENDARIO, &c, x, y) == Some(a)); } assert!(acao(CALENDARIO, &c, 90.0, 120.0).is_none());
    }
    #[test] fn formato_no_arquivo() {
        let mut c = Config::padrao(); c.formata(SISTEMA, true); c.formata(MUSICA, true); c.formata(RELOGIO, true); c.ger[ANEL] = 2; assert!(c.quadrado(RELOGIO) && c.e(ROSTO) == 2);
        let mut d = Config::padrao(); d.aplica(&c.texto()); assert!(d.formato == c.formato && d.ger == c.ger && d.quadrado(RELOGIO)); d.estilo(PLAYER, 1); assert!(!d.quadrado(MUSICA) && d.quadrado(SISTEMA)); d.formata(RELOGIO, false); assert!(d.e(ROSTO) == 0);
        d.est[0][ROSTO] = 1; d.formata(RELOGIO, false); assert!(d.e(ROSTO) == 1);      // já era largo: a placa fica
        d.formata(RELOGIO, true); d.formata(RELOGIO, false); assert!(d.e(ROSTO) == 1);
        let mut v = Config::padrao(); v.aplica("tema=vista\ntamanho2=0\nformato2=7\nformato9=1\nformato0=1\nanel_do_claude=3"); assert!(v.formato == [0; N] && v.ger[ANEL] == 0);      // arquivo antigo ou torto
    }
}
