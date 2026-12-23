//! O que cada widget mostra. Unidades lógicas; a escala fica por conta do Pincel.
use crate::claude::Leitura;
use crate::config::*;
use crate::musica::{Tocando, CAPA};
use crate::pincel::{rgb, Cor, Lado::*, Peso::{self, *}, Pincel};
use windows::Win32::Foundation::SYSTEMTIME;

pub const N: usize = 5;
pub const RELOGIO: usize = 0;
pub const CALENDARIO: usize = 1;
pub const SISTEMA: usize = 2;
pub const MUSICA: usize = 3;
pub const CLAUDE: usize = 4;
pub const NOMES: [&str; N] = ["Relógio", "Calendário", "Desempenho", "Música", "Claude"];
/// Espaço reservado para cada um: o maior tamanho entre os estilos.
pub const MAX: [(f32, f32); N] = [(520.0, 224.0), (380.0, 188.0), (380.0, 342.0), (380.0, 350.0), (380.0, 180.0)];
/// Lado do 1×1: dois deles, com o vão de 20 no meio, dão a largura de um 2×1.
pub const LADO: f32 = 180.0;
const TAM_RELOGIO: [(f32, f32); 3] = [(520.0, 224.0), (330.0, 156.0), (224.0, 224.0)];
const TAM_PLAYER: [(f32, f32); 3] = [(380.0, 176.0), (380.0, 88.0), (248.0, 350.0)];
pub const RAIO_DISCO: f32 = 104.0;
pub fn tam(i: usize, c: &Config) -> (f32, f32) { if i != RELOGIO && c.quadrado(i) { return (LADO, LADO); } if c.w98() { return crate::retro::tam(i, c); } match i { RELOGIO => TAM_RELOGIO[c.e(ROSTO) as usize], MUSICA => TAM_PLAYER[c.e(PLAYER) as usize], SISTEMA => (380.0, altura_sistema(c)), CLAUDE => (380.0, 168.0), _ => MAX[i] } }
/// Anterior, tocar/pausar e próxima: centro e raio, em cada estilo de player.
const BOTOES: [[(f32, f32, f32); 3]; 3] = [[(136.0, 142.0, 20.0), (190.0, 142.0, 24.0), (244.0, 142.0, 20.0)], [(258.0, 44.0, 18.0), (302.0, 44.0, 22.0), (346.0, 44.0, 18.0)], [(66.0, 315.0, 20.0), (124.0, 315.0, 26.0), (182.0, 315.0, 20.0)]];
const BOTOES_1X1: [(f32, f32, f32); 3] = [(46.0, 148.0, 15.0), (90.0, 148.0, 19.0), (134.0, 148.0, 15.0)];
fn botoes(c: &Config) -> [(f32, f32, f32); 3] { if c.quadrado(MUSICA) { BOTOES_1X1 } else { BOTOES[c.e(PLAYER) as usize] } }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Acao { Anterior, Toca, Proxima, Esconde, Ajusta, MesMais, MesMenos, AnoMais, AnoMenos, Hoje }
/// O botão em (x, y), em unidades do widget.
pub fn acao(i: usize, c: &Config, x: f32, y: f32) -> Option<Acao> {
    if c.w98() { return crate::retro::acao(i, c, x, y); } if i != MUSICA { return None; }
    botoes(c).iter().position(|b| (x - b.0).hypot(y - b.1) < b.2 + 4.0).map(|k| [Acao::Anterior, Acao::Toca, Acao::Proxima][k])
}
pub const TRACOS: [Peso; 3] = [Normal, Semi, Forte];
/// Quanto o conteúdo encolhe para não vazar por cantos muito redondos.
pub fn folga(c: &Config) -> f32 { if c.w98() { return 1.0; } let t = ((c.f(CANTOS) - 0.45) / 0.55).clamp(0.0, 1.0); 1.0 - 0.15 * t }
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
    Tocando { ativo: true, titulo: "Chuva na janela".into(), artista: "Maré Alta".into(), capa, tocando: true, pos: 74.0, dur: 212.0, lido: None }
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
fn de_ram(s: &Sis) -> String { let u = gigas(s.ram_gb); if s.ram_max < 1.0 { return u; } format!("{} de {:.0} GB", u.trim_end_matches(" GB"), s.ram_max) }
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

/// Centro, raio e meia espessura do anel do Claude, que quem desenha é a placa de vídeo (vidro.hlsl).
pub fn anel_claude(c: &Config) -> [f32; 4] { match (c.w98(), c.quadrado(CLAUDE)) { (true, false) => [62.0, 82.0, 39.0, 6.0], (true, true) => [90.0, 72.0, 31.0, 5.0], (false, false) => [74.0, 84.0, 47.0, 4.2], (false, true) => [90.0, 72.0, 47.0, 4.2] } }
/// Segunda linha do 1×1: o contexto, ou o que fazer se faltar entrar na conta.
pub fn resumo_claude(l: &Leitura) -> String { if l.entrar { return "Clique no anel".into(); } match l.linhas.first().and_then(|(_, v)| v.split_once(" – ")) { Some((p, _)) if l.legenda != "contexto" => format!("Contexto {p}"), Some((_, d)) => d.into(), None => String::new() } }
/// O texto do widget do Claude: o limite de 5 horas dentro do anel e, ao lado, estado, contexto, tokens de hoje e a semana.
pub fn claude(p: &mut Pincel, l: &Leitura, c: &Config) {
    let [x, y, ..] = anel_claude(c); p.texto(&l.centro, x, y + if l.entrar { 3.0 } else { 5.0 }, if l.entrar { 15.0 } else { 21.0 }, Semi, Meio, BRANCO, 0.0); p.texto(l.legenda, x, y + 19.0, 11.0, Normal, Meio, SUAVE, 0.0);
    if c.quadrado(CLAUDE) { p.texto(&l.titulo, 90.0, 145.0, 14.5, Semi, Meio, BRANCO, 156.0); p.texto(&resumo_claude(l), 90.0, 162.0, 12.5, Normal, Meio, SUAVE, 150.0); return; }
    p.texto(&l.titulo, 142.0, 40.0, 17.0, Semi, Esq, BRANCO, 220.0); p.texto(&l.sub, 142.0, 59.0, 13.0, Normal, Esq, SUAVE, 220.0);
    for (i, (n, v)) in l.linhas.iter().enumerate() { let y = 84.0 + 20.0 * i as f32; let w = p.texto(v, 360.0, y, 13.0, Semi, Dir, BRANCO, 158.0); p.texto(n, 142.0, y, 13.0, Normal, Esq, SUAVE, 212.0 - w); }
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
    #[test] fn quadrado_encaixa_no_largo() { let mut c = Config::padrao(); for t in 0..NT as u8 { c.tema = t; for i in CALENDARIO..N { c.formato[i] = 0; assert_eq!(tam(i, &c).0, if i == MUSICA && c.e(PLAYER) == 2 { 248.0 } else { 380.0 }); c.formato[i] = 1; assert_eq!(tam(i, &c), (LADO, LADO)); assert!(MAX[i].0 >= LADO && MAX[i].1 >= LADO); } } assert_eq!(2.0 * LADO + 20.0, 380.0); }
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
