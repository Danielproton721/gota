//! O widget de limites de IA: junta Claude, Codex e DeepSeek, e faz a conta do ritmo ("acaba em 1h53 nesse ritmo").
//! O Codex sai dos registros que ele mesmo deixa no PC, só os números. O saldo da DeepSeek vem da consulta oficial dela,
//! com uma chave que a pessoa cola no painel e que fica no Gerenciador de Credenciais do Windows.
use crate::claude::{self, *};
use crate::config::*;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::{mpsc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::{HSTRING, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Security::Credentials::*;
use windows::Win32::System::{DataExchange::*, Memory::*, Time::*};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const NIA: usize = 3;
pub const CODEX: usize = 1;
pub const DEEPSEEK: usize = 2;
pub const NOMES_IA: [&str; NIA] = ["Claude", "Codex", "DeepSeek"];
pub const WM_IA: u32 = WM_APP + 8;
static ESTADO: Mutex<Option<Leitura>> = Mutex::new(None);
pub fn estado() -> Option<Leitura> { ESTADO.lock().unwrap().clone() }
/// As IAs que aparecem, na ordem do widget (0 = Claude).
pub fn ias(c: &Config) -> impl Iterator<Item = usize> + '_ { (0..NIA).filter(|k| c.ger[IA + k] == 1) }

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Modo { /** Nenhuma sessão aberta. */ #[default] Fora, Parado, Trabalha, /** Precisa da pessoa. */ Espera }
/// Uma linha ao lado do anel. `ponto`: 0 = anel de fora, 1 = de dentro, 2 = o que resta, 3 = sem ponto.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Linha { pub ponto: u8, pub nome: &'static str, pub valor: String, pub lado: String, pub alerta: bool }
/// O que aparece de uma IA, já em texto: se nada mudou, não há por que redesenhar.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Ia { pub qual: usize, /** Modelo ou plano, na etiqueta. */ pub plano: String, pub estado: String, pub modo: Modo, /** Os dois anéis, de 0 a 1. */ pub anel: [Option<f32>; 2], /** Anel em âmbar: vai acabar antes de renovar. */ pub alerta: [bool; 2],
    pub centro: String, pub legenda: &'static str, pub linhas: Vec<Linha>, /** Falta entrar no Claude Code para ver o limite: o anel vira botão. */ pub entrar: bool }
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Leitura { pub ias: Vec<Ia>, pub hoje: String, /** Milhares de tokens de hoje no Claude. */ pub mil: u64 }
impl Leitura { pub fn de(&self, k: usize) -> Option<&Ia> { self.ias.iter().find(|i| i.qual == k) } }

pub fn demo() -> Leitura {
    let l = |ponto, nome, valor: &str, lado: &str, alerta| Linha { ponto, nome, valor: valor.into(), lado: lado.into(), alerta };
    Leitura { hoje: "hoje 1,2 mi de tokens".into(), mil: 1_247, ias: vec![
        Ia { qual: 0, plano: "Opus 5.6".into(), estado: "Rodando um comando".into(), modo: Modo::Trabalha, anel: [Some(0.58), Some(0.34)], centro: "42%".into(), legenda: "resta",
            linhas: vec![l(0, "Semana", "58%", "renova sáb 17:13", false), l(1, "5 horas", "34%", "renova às 12:22", false), l(2, "Resta", "42%", "cerca de 19% por dia", false), l(3, "Contexto", "38%", "152 de 400 mil", false)], ..Default::default() },
        Ia { qual: CODEX, plano: "Plus".into(), estado: "usado há 6 min".into(), modo: Modo::Parado, anel: [Some(0.61), Some(0.46)], alerta: [false, true], centro: "39%".into(), legenda: "resta",
            linhas: vec![l(0, "Semana", "61%", "renova sáb 17:13", false), l(1, "5 horas", "46%", "acaba 12:00 · renova 13:33", true), l(2, "Resta", "39%", "cerca de 18% por dia", false)], ..Default::default() },
        Ia { qual: DEEPSEEK, plano: "Saldo".into(), centro: "US$ 18,42".into(), ..Default::default() }] }
}

// ---------- tempo ----------
pub fn agora() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }
const MIN: u64 = 60_000;
const HORA: u64 = 60 * MIN;
pub const DIA: u64 = 24 * HORA;
/// Milissegundos desde 1970 de um "2026-08-04T05:09:59.8+00:00", arredondados para o minuto.
pub fn epoca(iso: &str) -> Option<u64> {
    let n = |a: usize, b: usize| iso.get(a..b)?.parse::<u16>().ok(); let t = SYSTEMTIME { wYear: n(0, 4)?, wMonth: n(5, 7)?, wDay: n(8, 10)?, wHour: n(11, 13)?, wMinute: n(14, 16)?, wSecond: n(17, 19)?, ..Default::default() };
    let mut f = FILETIME::default(); unsafe { SystemTimeToFileTime(&t, &mut f).ok()?; } let v = (((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) / 10_000).checked_sub(11_644_473_600_000)?; Some((v + MIN / 2) / MIN * MIN)
}
fn local(ms: u64) -> Option<SYSTEMTIME> { unsafe {
    let v = (ms.checked_add(11_644_473_600_000)?).checked_mul(10_000)?; let (mut u, mut l) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    FileTimeToSystemTime(&FILETIME { dwLowDateTime: v as u32, dwHighDateTime: (v >> 32) as u32 }, &mut u).ok()?; SystemTimeToTzSpecificLocalTime(None, &u, &mut l).ok()?; Some(l)
} }
/// "53 min", "1h53", "14h" ou "3 dias".
fn dura(ms: u64) -> String { let m = ms / MIN; if m < 1 { "menos de 1 min".into() } else if m < 60 { format!("{m} min") } else if m < 24 * 60 { if m % 60 == 0 || m >= 12 * 60 { format!("{}h", m / 60) } else { format!("{}h{:02}", m / 60, m % 60) } } else if m < 48 * 60 { "1 dia".into() } else { format!("{} dias", m / 1440) } }
/// "às 6:40", "qui 17:13" ou "31 dez", conforme a distância: a mesma hora que o app da IA mostra, para dar para comparar.
fn quando(volta: u64, agora: u64) -> String {
    let f = volta.saturating_sub(agora); let Some(t) = local(volta) else { return String::new() }; if f < 12 * HORA { return format!("às {}:{:02}", t.wHour, t.wMinute); } let tres = |s: &str| s.chars().take(3).collect::<String>();
    if f < 13 * DIA / 2 { format!("{} {}:{:02}", tres(crate::widgets::DIAS[t.wDayOfWeek as usize % 7]), t.wHour, t.wMinute) } else { format!("{} {}", t.wDay, tres(crate::widgets::MESES[(t.wMonth as usize).clamp(1, 12) - 1])) }
}
pub fn ha(ms: u64) -> String { let m = ms / MIN; if m == 0 { "agora".into() } else if m < 60 { format!("há {m} min") } else if m < 1440 { format!("há {} h", m / 60) } else { format!("há {} d", m / 1440) } }

// ---------- limites ----------
/// Uma janela de uso: quanto já foi (0 a 100), quando renova e quanto dura.
#[derive(Clone, Debug, PartialEq)]
pub struct Janela { pub usado: f64, pub volta: Option<u64>, pub dura: u64 }
impl Janela {
    pub fn nome(&self) -> &'static str { match self.dura / HORA { 0..=4 => "Sessão", 5 => "5 horas", 6..=36 => "Dia", 37..=240 => "Semana", _ => "Mês" } }
    /// O que dizer ao lado, e se é caso de alerta: no ritmo médio desde que a janela abriu, o limite acaba antes de renovar?
    fn lado(&self, agora: u64) -> (String, bool) {
        let Some(v) = self.volta else { return (String::new(), false) }; let falta = v.saturating_sub(agora); if self.usado >= 100.0 { return (format!("acabou, volta {}", quando(v, agora)), true); }
        let foi = self.dura.saturating_sub(falta); if self.usado >= 10.0 && foi >= self.dura / 10 {      // no comecinho da janela o ritmo ainda não quer dizer nada
            let fim = (100.0 - self.usado) / self.usado * foi as f64; if fim < falta as f64 * 0.95 && fim + (5 * MIN) as f64 <= falta as f64 { let cinco = 5 * MIN; let q = |v| quando(v, agora).replace("às ", ""); return (format!("acaba {} · renova {}", q((agora + fim as u64 + cinco / 2) / cinco * cinco), q(v)), true); } }
        (format!("renova {}", quando(v, agora)), false)
    }
    /// Quanto do que resta dá para gastar por dia até renovar.
    fn resta(&self, agora: u64) -> String {
        let r = 100.0 - self.usado.floor(); let Some(f) = self.volta.map(|v| v.saturating_sub(agora)).filter(|_| r > 0.0) else { return String::new() };
        if f < HORA { return format!("para os próximos {} min", (f / MIN).max(1)); } if f < 36 * HORA { return format!("para as próximas {}", if f < DIA { dura(f) } else { format!("{}h", f / HORA) }); }
        let d = r / (f as f64 / DIA as f64); if d < 1.0 { "menos de 1% por dia".into() } else { format!("cerca de {d:.0}% por dia") }
    }
}
pub fn por(v: f64) -> String { format!("{:.0}%", v.clamp(0.0, 100.0).floor()) }
/// Preenche anéis, centro e linhas com as janelas, a do anel de fora primeiro. O número do meio é o que resta da mais apertada: é ela que para o trabalho.
pub fn veste(i: &mut Ia, js: &[Janela], agora: u64) {
    for (k, j) in js.iter().take(2).enumerate() { let (lado, alerta) = j.lado(agora); i.anel[k] = Some((j.usado / 100.0).clamp(0.0, 1.0) as f32); i.alerta[k] = alerta; i.linhas.push(Linha { ponto: k as u8, nome: j.nome(), valor: por(j.usado), lado, alerta }); }
    if let Some(j) = js.iter().take(2).max_by_key(|j| (j.usado.clamp(0.0, 100.0) as u32, j.dura)) { let r = por(100.0 - j.usado.clamp(0.0, 100.0).floor()); i.linhas.push(Linha { ponto: 2, nome: "Resta", valor: r.clone(), lado: j.resta(agora), alerta: false }); i.centro = r; i.legenda = "resta"; }
}
/// A janela que manda no anel de fora: a mais longa, ou a mais curta se a pessoa preferir.
pub fn ordena(js: &mut [Janela], curta: bool) { js.sort_by_key(|j| if curta { j.dura } else { u64::MAX - j.dura }); }

// ---------- Codex ----------
fn pasta() -> Option<PathBuf> { std::env::var_os("CODEX_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(".codex"))) }
pub fn tem_codex() -> bool { crate::widgets::demo() || pasta().is_some_and(|p| p.join("sessions").is_dir()) }
#[derive(Default, Clone, Debug, PartialEq)]
struct Uso { js: Vec<Janela>, plano: String, /** Quando o Codex anotou isso. */ lido: u64, /** Última tarefa: começou (true) ou terminou, e quando. */ tarefa: Option<(bool, u64)> }
#[derive(Default)]
struct Codex { vez: u32, arqs: Vec<(PathBuf, SystemTime)>, visto: Option<(PathBuf, u64)>, mexido: u64, uso: Uso }
/// Tira de um registro os números do limite; o resto da linha nem é olhado.
fn registro(l: &[u8], u: &mut Uso) {
    let vazio: &[u8] = b""; let [mut hora, mut corpo, mut tipo] = [vazio; 3]; campos(l, |k, v| match k { b"timestamp" => hora = v, b"payload" => corpo = v, b"type" => tipo = v, _ => {} }); if texto(tipo) != "event_msg" { return; }
    let t = epoca(texto(hora)).unwrap_or(0);
    match pega(corpo, "type").map_or("", texto) {
        "task_started" => u.tarefa = Some((true, t)), "task_complete" | "turn_aborted" => u.tarefa = Some((false, t)),
        "token_count" => {
            let Some(r) = pega(corpo, "rate_limits").filter(|r| r.first() == Some(&b'{')) else { return }; if !matches!(pega(r, "limit_id").map_or("null", texto), "null" | "codex") { return; }      // há limites à parte para modelos avulsos
            let js: Vec<Janela> = ["primary", "secondary"].iter().filter_map(|n| { let j = pega(r, n).filter(|j| j.first() == Some(&b'{'))?; let volta = pega(j, "resets_at").map(num).filter(|v| *v > 0.0).map(|v| v as u64 * 1000).or_else(|| pega(j, "resets_in_seconds").map(|v| t + num(v) as u64 * 1000));
                Some(Janela { usado: pega(j, "used_percent").map(num)?.clamp(0.0, 100.0), volta, dura: conta(j, "window_minutes").max(1) * MIN }) }).collect();
            if !js.is_empty() { u.js = js; u.plano = pega(r, "plan_type").map(texto).filter(|p| *p != "null").unwrap_or("").into(); u.lido = t; }
        }
        _ => {}
    }
}
/// O fim do arquivo, do mais novo para trás, até achar um limite (ou desistir em 16 MB).
fn cauda(f: &mut File, tam: u64) -> Option<Uso> {
    let mut n = 1u64 << 19;
    loop {
        let ini = tam.saturating_sub(n); f.seek(SeekFrom::Start(ini)).ok()?; let mut b = vec![]; f.take(tam - ini).read_to_end(&mut b).ok()?; let mut u = Uso::default();
        for l in b.split(|c| *c == b'\n').skip((ini > 0) as usize) { if l.len() < 1 << 16 && [&b"\"token_count\""[..], b"\"task_started\"", b"\"task_complete\"", b"\"turn_aborted\""].iter().any(|k| l.windows(k.len()).any(|w| w == *k)) { registro(l, &mut u); } }
        if !u.js.is_empty() || ini == 0 { return Some(u); } if n >= 1 << 24 { return Some(u); } n *= 4;
    }
}
impl Codex {
    /// Os registros ficam em sessions\ano\mês\dia; os mexidos por último, na frente.
    fn procura(&mut self) {
        let mut v = vec![]; let mut fila = vec![(pasta().unwrap_or_default().join("sessions"), 0)];
        while let Some((d, n)) = fila.pop() { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); let Ok(m) = e.metadata() else { continue }; if m.is_dir() { if n < 3 { fila.push((p, n + 1)); } } else if p.extension().is_some_and(|x| x == "jsonl") { if let Ok(t) = m.modified() { v.push((p, t)); } } } }
        v.sort_by_key(|a| std::cmp::Reverse(a.1)); v.truncate(6); self.arqs = v;
    }
    fn le(&mut self, curta: bool) -> Ia {
        if self.vez % 15 == 0 { self.procura(); } self.vez = self.vez.wrapping_add(1);
        for (i, (p, _)) in self.arqs.iter().enumerate() {      // normalmente só o primeiro; os outros, se nele ainda não houver limite
            let Ok(mut f) = File::open(p) else { continue }; let Ok(m) = f.metadata() else { continue }; let tam = m.len();
            if i == 0 { self.mexido = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64); if self.visto == Some((p.clone(), tam)) { break; } self.visto = Some((p.clone(), tam)); }
            let Some(u) = cauda(&mut f, tam) else { continue }; if i == 0 { self.uso.tarefa = u.tarefa; } if u.js.is_empty() { continue; } let tarefa = self.uso.tarefa; self.uso = Uso { tarefa, ..u }; break;
        }
        self.mostra(curta, agora())
    }
    fn mostra(&self, curta: bool, t: u64) -> Ia {
        let u = &self.uso; let mut i = Ia { qual: CODEX, ..Default::default() }; if !u.plano.is_empty() { i.plano = if u.plano == "free" { "Grátis".into() } else { crate::widgets::maiuscula(&u.plano.replace('_', " ")) }; }
        if u.js.is_empty() { i.estado = "sem uso ainda".into(); i.centro = "–".into(); i.legenda = "resta"; i.linhas = vec![Linha { ponto: 0, nome: "Semana", valor: "–".into(), lado: "aparece no próximo uso".into(), ..Default::default() }]; return i; }
        // a janela venceu depois do último uso aqui: recomeçou do zero
        let mut js: Vec<Janela> = u.js.iter().map(|j| if j.volta.is_some_and(|v| v <= t) { Janela { usado: 0.0, volta: None, dura: j.dura } } else { j.clone() }).collect(); ordena(&mut js, curta); veste(&mut i, &js, t);
        for l in &mut i.linhas { if l.ponto < 2 && js[l.ponto as usize].volta.is_none() { l.lado = "renovou".into(); } }
        // um registro parado há dez minutos não está trabalhando, mesmo que a tarefa não tenha terminado direito
        if u.tarefa.is_some_and(|q| q.0) && t.saturating_sub(self.mexido) < 10 * MIN { i.modo = Modo::Trabalha; i.estado = "Trabalhando".into(); } else { i.modo = Modo::Parado; i.estado = format!("usado {}", ha(t.saturating_sub(u.lido.max(u.tarefa.map_or(0, |q| q.1))))); } i
    }
}

// ---------- DeepSeek ----------
fn alvo() -> HSTRING { HSTRING::from(if std::env::var_os("GOTA_TESTE").is_some() { "GotaTeste/DeepSeek" } else { "Gota/DeepSeek" }) }
fn chave() -> Option<String> { unsafe {
    let mut c = std::ptr::null_mut(); CredReadW(&alvo(), CRED_TYPE_GENERIC, None, &mut c).ok()?; let r = &*c; let s = std::slice::from_raw_parts(r.CredentialBlob, r.CredentialBlobSize as usize).to_vec(); CredFree(c as _); String::from_utf8(s).ok()
} }
/// Há chave guardada? Lembra a resposta, porque o painel pergunta a cada quadro.
pub fn tem_chave() -> bool { let mut t = TEM.lock().unwrap(); *t.get_or_insert_with(|| crate::widgets::demo() || chave().is_some()) }
static TEM: Mutex<Option<bool>> = Mutex::new(None);
fn parece_chave(s: &str) -> bool { s.starts_with("sk-") && (20..=200).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') }
/// Guarda a chave que está na área de transferência. Ela não aparece na tela nem vai para arquivo nenhum do Gota.
pub fn cola_chave() -> bool { unsafe {
    if OpenClipboard(None).is_err() { return false; }
    let s = GetClipboardData(13).ok().map(|h| { let g = HGLOBAL(h.0); let p = GlobalLock(g) as *const u16; if p.is_null() { return String::new(); } let n = GlobalSize(g) / 2; let v = std::slice::from_raw_parts(p, n.min(4096)); let s = String::from_utf16_lossy(&v[..v.iter().position(|c| *c == 0).unwrap_or(v.len())]); let _ = GlobalUnlock(g); s }).unwrap_or_default(); let _ = CloseClipboard();
    let mut s = s.trim().as_bytes().to_vec(); if !std::str::from_utf8(&s).is_ok_and(parece_chave) { return false; }
    let mut nome: Vec<u16> = alvo().iter().copied().chain([0]).collect(); let mut dono: Vec<u16> = "Gota\0".encode_utf16().collect();
    let r = CredWriteW(&CREDENTIALW { Type: CRED_TYPE_GENERIC, TargetName: PWSTR(nome.as_mut_ptr()), UserName: PWSTR(dono.as_mut_ptr()), CredentialBlobSize: s.len() as u32, CredentialBlob: s.as_mut_ptr(), Persist: CRED_PERSIST_LOCAL_MACHINE, ..Default::default() }, 0).is_ok();
    *TEM.lock().unwrap() = Some(r); *SALDO.lock().unwrap() = Saldo::default(); r
} }
pub fn tira_chave() { unsafe { let _ = CredDeleteW(&alvo(), CRED_TYPE_GENERIC, None); } *TEM.lock().unwrap() = Some(false); *SALDO.lock().unwrap() = Saldo::default(); }
#[derive(Clone, Copy, PartialEq, Default, Debug)]
enum Conexao { #[default] Nada, Certa, /** A DeepSeek não aceitou a chave. */ Recusada, Falhou }
#[derive(Clone, Default)]
struct Saldo { rodando: bool, valor: Option<String>, vazio: bool, con: Conexao, quando: u64 }
static SALDO: Mutex<Saldo> = Mutex::new(Saldo { rodando: false, valor: None, vazio: false, con: Conexao::Nada, quando: 0 });
/// "US$ 1.234,56".
fn dinheiro(moeda: &str, v: f64) -> String {
    let c = (v.abs() * 100.0).round() as u64; let mut s = (c / 100).to_string(); let mut i = s.len(); while i > 3 { i -= 3; s.insert(i, '.'); }
    format!("{}{} {s},{:02}", if v < 0.0 && c > 0 { "−" } else { "" }, match moeda { "USD" => "US$", "CNY" => "¥", m => m }, c % 100)
}
/// Resposta de /user/balance: o saldo (na moeda que tiver mais) e se dá para usar.
fn saldo(j: &[u8]) -> Option<(String, bool)> {
    let mut v: Vec<(String, f64)> = vec![]; itens(pega(j, "balance_infos")?, |b| { let m: String = pega(b, "currency").map_or("", texto).chars().filter(char::is_ascii_alphabetic).take(4).collect(); if let Some(t) = pega(b, "total_balance").and_then(|t| texto(t).parse::<f64>().ok()) { v.push((m, t)); } });
    let m = v.into_iter().max_by(|a, b| a.1.total_cmp(&b.1))?; Some((dinheiro(&m.0, m.1), pega(j, "is_available") == Some(b"false")))
}
fn consulta() {
    let antes = { let mut s = SALDO.lock().unwrap(); if s.rodando { return; } s.rodando = true; s.clone() };
    std::thread::spawn(move || {
        let r = chave().map(|k| crate::novidades::pede("api.deepseek.com", "user/balance", Some(&format!("Authorization: Bearer {k}\r\nAccept: application/json\r\n")), 1 << 16, |_| ()));
        let base = Saldo { rodando: false, quando: agora(), ..antes };
        let novo = match r { Some(Ok((200, b))) => match saldo(&b) { Some((v, vazio)) => Saldo { valor: Some(v), vazio, con: Conexao::Certa, ..base }, None => Saldo { con: Conexao::Falhou, ..base } }, Some(Ok((401 | 403, _))) => Saldo { valor: None, con: Conexao::Recusada, ..base }, Some(_) => Saldo { con: Conexao::Falhou, ..base }, None => Saldo::default() };
        let mut s = SALDO.lock().unwrap(); if s.rodando { *s = novo; }      // trocaram a chave no meio do caminho: esta resposta não vale mais
    });
}
fn deepseek() -> Ia {
    let mut i = Ia { qual: DEEPSEEK, plano: "Saldo".into(), ..Default::default() }; if !tem_chave() { i.estado = "cole a chave em Personalizar".into(); return i; }
    let s = SALDO.lock().unwrap().clone(); let espera = match s.con { Conexao::Nada => 0, Conexao::Certa => 10 * MIN, Conexao::Recusada => 6 * HORA, Conexao::Falhou => 2 * MIN }; if !s.rodando && agora().saturating_sub(s.quando) >= espera { consulta(); }
    i.centro = s.valor.clone().unwrap_or_default(); let (t, a) = match s.con { Conexao::Recusada => ("chave recusada", true), Conexao::Falhou => ("sem resposta", false), Conexao::Certa if s.vazio => ("sem saldo", true), Conexao::Nada => ("consultando", false), _ => ("", false) }; i.estado = t.into(); i.alerta[0] = a; i
}
/// Pede tudo de novo já na próxima leitura.
pub fn refresca() { claude::refresca(); let mut s = SALDO.lock().unwrap(); if !s.rodando { s.con = Conexao::Nada; s.quando = 0; } }

// ---------- a tarefa ----------
/// Quais IAs ler, e se a janela mais curta manda no anel.
#[derive(Clone, Copy)]
pub struct Pedido { pub quais: [bool; NIA], pub curta: bool }
impl Pedido { pub fn de(c: &Config) -> Self { Self { quais: std::array::from_fn(|k| c.ger[IA + k] == 1), curta: c.ger[FOCO] == 1 } } }
#[derive(Default)]
struct Leitor { claude: Option<claude::Leitor>, codex: Codex }
impl Leitor {
    fn novo() -> Self { Self { claude: claude::Leitor::novo(), codex: Codex::default() } }
    fn le(&mut self, p: Pedido) -> Leitura {
        let mut l = Leitura::default();
        if p.quais[0] { if let Some(c) = &mut self.claude { let (i, hoje) = c.le(p.curta); l.hoje = hoje; l.mil = c.tokens() / 1000; l.ias.push(i); } } if p.quais[CODEX] { l.ias.push(self.codex.le(p.curta)); } if p.quais[DEEPSEEK] { l.ias.push(deepseek()); } l
    }
}
/// Começa a tarefa de leitura; cada pedido só responde (com WM_IA em `msg`) se algo mudou.
pub fn inicia(msg: HWND) -> mpsc::Sender<Pedido> {
    let (tx, rx) = mpsc::channel::<Pedido>(); let h = msg.0 as isize;
    std::thread::spawn(move || {
        let mut l = Leitor::novo();
        while let Ok(mut p) = rx.recv() { while let Ok(q) = rx.try_recv() { p = q; } let n = Some(l.le(p)); let mut e = ESTADO.lock().unwrap(); if *e != n { *e = n; drop(e); unsafe { let _ = PostMessageW(Some(HWND(h as _)), WM_IA, WPARAM(0), LPARAM(0)); } } }
    }); tx
}
/// `--ia`: mostra no terminal o que o widget leria, com o tempo de cada leitura.
pub fn mostra(curta: bool) {
    let mut l = Leitor::novo(); let p = Pedido { quais: [true; NIA], curta };
    for i in 0..4 { let t = std::time::Instant::now(); let r = l.le(p); println!("{:.1} ms", t.elapsed().as_secs_f32() * 1000.0); if i == 0 || i == 3 { println!("{r:#?}"); } std::thread::sleep(std::time::Duration::from_millis(700)); }
    if let Some(c) = &l.claude { c.resumo(); } println!("{:#?}", l.le(p).ias.first());
}

#[cfg(test)]
mod testes {
    use super::*;
    const T: u64 = 1_798_100_000_000;
    fn falsa() -> String { format!("sk-{}", "0".repeat(32)) }
    fn j(usado: f64, falta: u64, dura: u64) -> Janela { Janela { usado, volta: Some(T + falta), dura } }
    #[test] fn ritmo() {
        // os números da imagem de referência: 46% em 96 minutos acabam em 1h53, antes de renovar
        let hora = |m: u64| quando(T + m * MIN, T); assert_eq!(j(46.0, 200 * MIN, 5 * HORA).lado(T), (format!("acaba {} · renova {}", hora(117), hora(200)).replace("às ", ""), true)); assert_eq!(j(34.0, 133 * MIN, 5 * HORA).lado(T), (format!("renova {}", hora(133)), false)); assert!(!j(99.0, 5 * MIN, 5 * HORA).lado(T).1);
        assert_eq!(j(58.0, 53 * HORA, 7 * DIA).resta(T), "cerca de 19% por dia"); assert_eq!(j(99.4, 4 * DIA, 7 * DIA).resta(T), "menos de 1% por dia"); assert_eq!(j(20.0, 14 * HORA, 7 * DIA).resta(T), "para as próximas 14h"); assert_eq!(j(20.0, 25 * HORA, 7 * DIA).resta(T), "para as próximas 25h"); assert_eq!(j(20.0, 40 * MIN, 5 * HORA).resta(T), "para os próximos 40 min");
        assert!(!j(60.0, 295 * MIN, 5 * HORA).lado(T).1);      // comecinho da janela
        assert!(!j(95.0, 10 * MIN, 5 * HORA).lado(T).1); assert_eq!(j(100.0, 80 * MIN, 5 * HORA).lado(T), (format!("acabou, volta {}", hora(80)), true)); assert!(j(100.0, 80 * MIN, 5 * HORA).resta(T).is_empty());
        assert_eq!(Janela { usado: 3.0, volta: None, dura: DIA }.lado(T), (String::new(), false)); assert!(hora(80).starts_with("às ")); assert!(!hora(13 * 60).starts_with("às "));
    }
    #[test] fn anel_e_linhas() {
        let mut js = vec![j(34.9, 133 * MIN, 5 * HORA), j(58.0, 53 * HORA, 7 * DIA)]; let mut i = Ia::default(); ordena(&mut js, false); veste(&mut i, &js, T); assert_eq!((i.centro.as_str(), i.linhas[0].nome, i.linhas[1].valor.as_str(), i.linhas.len()), ("42%", "Semana", "34%", 3));
        let mut i = Ia::default(); ordena(&mut js, true); veste(&mut i, &js, T); assert_eq!((i.centro.as_str(), i.linhas[0].nome), ("42%", "5 horas")); let mut i = Ia::default(); js[0].usado = 62.0; js[1].usado = 8.0; ordena(&mut js, false); veste(&mut i, &js, T); assert_eq!((i.centro.as_str(), i.linhas[0].nome, i.linhas[2].valor.as_str(), i.linhas[2].lado.as_str()), ("38%", "Semana", "38%", "para as próximas 2h13")); assert_eq!(j(1.0, 1, 30 * DIA).nome(), "Mês"); assert_eq!(por(250.0), "100%"); assert_eq!(por(-3.0), "0%");
    }
    #[test] fn registros_do_codex() {
        let l = |id: &str, a: &str, b: &str| format!(r#"{{"timestamp":"2026-12-24T08:00:00.000Z","type":"event_msg","payload":{{"type":"token_count","info":null,"rate_limits":{{"limit_id":{id},"primary":{a},"secondary":{b},"plan_type":"plus"}}}}}}"#);
        let mut u = Uso::default(); registro(l("\"codex\"", r#"{"used_percent":46.0,"window_minutes":300,"resets_at":1798760453}"#, r#"{"used_percent":61.5,"window_minutes":10080,"resets_at":1798960453}"#).as_bytes(), &mut u);
        assert_eq!(u.js, [Janela { usado: 46.0, volta: Some(1_798_760_453_000), dura: 5 * HORA }, Janela { usado: 61.5, volta: Some(1_798_960_453_000), dura: 7 * DIA }]); assert_eq!(u.plano, "plus"); let bom = u.clone();
        registro(l("\"codex_outro\"", r#"{"used_percent":1.0,"window_minutes":300,"resets_at":1}"#, "null").as_bytes(), &mut u); registro(l("null", "null", "null").as_bytes(), &mut u); registro(br#"{"type":"response_item","payload":{"type":"token_count","rate_limits":{"primary":{"used_percent":9}}}}"#, &mut u); assert_eq!(u, bom);
        let c = l("null", r#"{"used_percent":7,"window_minutes":300,"resets_in_seconds":600}"#, "null"); for i in 0..c.len() { registro(&c.as_bytes()[..i], &mut u); } registro(c.as_bytes(), &mut u); assert_eq!(u.js[0].volta, Some(u.lido + 600_000));
        registro(br#"{"timestamp":"2026-12-24T08:01:00.000Z","type":"event_msg","payload":{"type":"task_started"}}"#, &mut u); assert!(u.tarefa.is_some_and(|t| t.0));
        // tarefa que nunca terminou não fica "trabalhando" para sempre, e janela vencida volta a zero
        let t = u.lido + 2 * HORA; let c = Codex { uso: u.clone(), mexido: t - MIN, ..Default::default() }; assert_eq!(c.mostra(false, t).modo, Modo::Trabalha); let c = Codex { uso: u, mexido: t - HORA, ..Default::default() }; let i = c.mostra(false, t); assert_eq!((i.modo, i.estado.as_str(), i.centro.as_str(), i.linhas[0].lado.as_str()), (Modo::Parado, "usado há 1 h", "100%", "renovou"));
    }
    #[test] fn saldo_da_deepseek() {
        let s = |t: &str| saldo(t.as_bytes()); assert_eq!(s(r#"{"is_available": true, "balance_infos": [{"currency": "CNY", "total_balance": "110.00", "granted_balance": "10.00", "topped_up_balance": "100.00"}]}"#), Some(("¥ 110,00".into(), false)));
        assert_eq!(s(r#"{"is_available":false,"balance_infos":[{"currency":"CNY","total_balance":"0.00"},{"currency":"USD","total_balance":"1234.5"}]}"#), Some(("US$ 1.234,50".into(), true))); assert_eq!(s("{}"), None); assert_eq!(s(r#"{"balance_infos":[]}"#), None); assert_eq!(s("<html>"), None);
        assert_eq!(dinheiro("USD", 1_234_567.891), "US$ 1.234.567,89"); assert_eq!(dinheiro("USD", -0.5), "−US$ 0,50"); assert_eq!(dinheiro("USD", 999.999), "US$ 1.000,00");
        assert!(parece_chave(&falsa())); assert!(!parece_chave("sk-curta")); assert!(!parece_chave(&format!("{}\r\nX: y", falsa()))); assert!(!parece_chave("senha qualquer que estava copiada"));
    }
    /// Mexe na área de transferência e no Gerenciador de Credenciais: só de propósito, com GOTA_TESTE e numa estação de janelas à parte.
    #[test] #[ignore] fn cola_e_tira() {
        assert!(std::env::var_os("GOTA_TESTE").is_some()); let passo = std::env::var("GOTA_CHAVE").unwrap(); if passo == "tira" { tira_chave(); assert!(chave().is_none() && !tem_chave()); return; }
        let r = cola_chave(); println!("colou={r} tem={}", tem_chave()); assert_eq!(r, passo == "boa"); if r { assert_eq!(chave(), Some(falsa())); }
    }
    #[test] fn datas() {
        assert_eq!(epoca("1970-01-02T00:00:29Z"), Some(DIA)); assert_eq!(epoca("2026-12-31T23:40:53.000Z"), Some(1_798_760_460_000)); assert!(epoca("null").is_none()); assert!(epoca("").is_none()); assert!(epoca("2026-13-40T99:99:99").is_none());
        assert_eq!(dura(113 * MIN), "1h53"); assert_eq!(dura(120 * MIN), "2h"); assert_eq!(dura(5 * MIN), "5 min"); assert_eq!(dura(3 * DIA + HORA), "3 dias"); assert!(quando(T + 3 * DIA, T).contains(':')); assert!(quando(T + 20 * DIA, T).ends_with("jan")); assert!(local(u64::MAX).is_none());
    }
}
