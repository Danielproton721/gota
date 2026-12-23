//! O widget do Claude: estado, contexto, tokens do dia e limite do plano, lidos dos arquivos que o Claude Code já deixa no PC.
//! Só leitura e só números: nada de credenciais, nada de rede, e o texto das conversas nunca sai da linha em que foi lido.
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::*;
use windows::Win32::System::{SystemInformation::*, Threading::*, Time::TzSpecificLocalTimeToSystemTime};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_CLAUDE: u32 = WM_APP + 8;
static ESTADO: Mutex<Option<Leitura>> = Mutex::new(None);
pub fn estado() -> Option<Leitura> { ESTADO.lock().unwrap().clone() }

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Modo { /** Nenhuma sessão aberta. */ #[default] Fora, Parado, Trabalha, /** Precisa da pessoa. */ Espera }
/// O que aparece no widget, já em texto: se nada mudou, não há por que redesenhar.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Leitura { pub modo: Modo, pub titulo: String, pub sub: String, /** Quanto do contexto está ocupado, de 0 a 1. */ pub frac: Option<f32>, pub contexto: String, pub hoje: String, pub limite: String }
pub fn demo() -> Leitura { Leitura { modo: Modo::Trabalha, titulo: "Rodando um comando".into(), sub: "Opus 5.6 · 2 sessões".into(), frac: Some(0.42), contexto: "168 de 400 mil".into(), hoje: "1,2 mi de tokens".into(), limite: "5 h 30% · semana 48%".into() } }

/// Onde o Claude Code guarda as coisas dele.
fn pasta() -> Option<PathBuf> { std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(".claude"))) }
pub fn existe() -> bool { crate::widgets::demo() || pasta().is_some_and(|p| p.join("projects").is_dir()) }

// ---------- JSON ----------
// O mínimo para andar por uma linha sem copiar nada. Linha torta ou cortada só devolve menos campos.
fn branco(j: &[u8], mut i: usize) -> usize { while matches!(j.get(i), Some(b' ' | b'\t' | b'\r' | b'\n')) { i += 1; } i }
/// Fim do valor que começa em `i`.
fn fim(j: &[u8], mut i: usize) -> usize {
    let mut fundo = 0usize;
    while let Some(c) = j.get(i) {
        match c {
            b'"' => { i += 1; while let Some(c) = j.get(i) { if *c == b'\\' { i += 1; } else if *c == b'"' { break; } i += 1; } if fundo == 0 { return (i + 1).min(j.len()); } }
            b'{' | b'[' => fundo += 1,
            b'}' | b']' => { if fundo <= 1 { return if fundo == 0 { i } else { i + 1 }; } fundo -= 1; }
            b',' | b' ' | b'\r' | b'\n' if fundo == 0 => return i,
            _ => {}
        }
        i += 1;
    }
    j.len()
}
/// Passa por cada campo de um objeto, sem entrar nos de dentro.
fn campos<'a>(j: &'a [u8], mut f: impl FnMut(&'a [u8], &'a [u8])) {
    let mut i = branco(j, 0); if j.get(i) != Some(&b'{') { return; } i += 1;
    loop {
        i = branco(j, i); if j.get(i) != Some(&b'"') { return; } let k = fim(j, i); let Some(nome) = j.get(i + 1..k.saturating_sub(1)) else { return };
        i = branco(j, k); if j.get(i) != Some(&b':') { return; } i = branco(j, i + 1); let k = fim(j, i); if k <= i { return; }
        f(nome, &j[i..k]); i = branco(j, k); if j.get(i) != Some(&b',') { return; } i += 1;
    }
}
fn itens<'a>(j: &'a [u8], mut f: impl FnMut(&'a [u8])) {
    let mut i = branco(j, 0); if j.get(i) != Some(&b'[') { return; } i += 1;
    loop { i = branco(j, i); let k = fim(j, i); if k <= i { return; } f(&j[i..k]); i = branco(j, k); if j.get(i) != Some(&b',') { return; } i += 1; }
}
fn pega<'a>(j: &'a [u8], nome: &str) -> Option<&'a [u8]> { let mut r = None; campos(j, |k, v| if k == nome.as_bytes() { r = Some(v); }); r }
fn texto(v: &[u8]) -> &str { std::str::from_utf8(v).unwrap_or("").trim_matches('"') }
fn num(v: &[u8]) -> f64 { texto(v).parse().unwrap_or(0.0) }
fn conta(j: &[u8], nome: &str) -> u64 { pega(j, nome).map_or(0.0, num).max(0.0) as u64 }
fn marca(v: &[u8]) -> u64 { v.iter().fold(0xcbf29ce484222325, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3)) }

// ---------- relógio ----------
fn agora() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }
/// No formato dos registros ("2026-12-23T03:00:00"), que se compara como texto.
fn carimbo(t: &SYSTEMTIME) -> String { format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond) }
/// Quando o dia de hoje começou aqui, em UTC.
fn meia_noite() -> String { unsafe {
    let l = GetLocalTime(); let l = SYSTEMTIME { wHour: 0, wMinute: 0, wSecond: 0, wMilliseconds: 0, ..l };
    let mut u = l; let _ = TzSpecificLocalTimeToSystemTime(None, &l, &mut u); carimbo(&u)
} }

// ---------- textos ----------
fn mil(v: u64) -> String { if v >= 999_500 { format!("{:.1} mi", v as f64 / 1e6).replace('.', ",") } else if v >= 1000 { format!("{:.0} mil", v as f64 / 1e3) } else { v.to_string() } }
fn de(a: u64, b: u64) -> String { let (x, y) = (mil(a), mil(b)); let m = if b % 1_000_000 == 0 { format!("{} mi", b / 1_000_000) } else { y }; if x.ends_with(" mil") && m.ends_with(" mil") { format!("{} de {m}", &x[..x.len() - 4]) } else { format!("{x} de {m}") } }
/// "claude-opus-5-6" vira "Opus 5.6"; a data no fim de alguns nomes fica de fora.
fn modelo(n: &str) -> String {
    let mut p = n.strip_prefix("claude-").unwrap_or(n).split(['-', '[']).filter(|s| s.len() < 8 || !s.bytes().all(|b| b.is_ascii_digit())); let nome = crate::widgets::maiuscula(p.next().unwrap_or(""));
    let v: Vec<&str> = p.take_while(|s| s.bytes().all(|b| b.is_ascii_digit())).collect(); if v.is_empty() { nome } else { format!("{nome} {}", v.join(".")) }
}
fn ha(ms: u64) -> String { let m = ms / 60_000; if m == 0 { "agora".into() } else if m < 60 { format!("há {m} min") } else if m < 1440 { format!("há {} h", m / 60) } else { format!("há {} d", m / 1440) } }

/// Quantos tokens cabem antes de o Claude Code resumir a conversa (code.claude.com/docs/en/model-config).
fn janela(m: &str, versao: &str, escolha: Option<u64>) -> u64 {
    let v = |s: &str| s.split('.').map(|p| p.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>(); let p: Vec<&str> = m.strip_prefix("claude-").unwrap_or(m).split(['-', '[']).collect();
    let n = |i: usize| p.get(i).filter(|s| s.len() < 4).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0); let ver = (n(1), n(2));
    let nativo = match p[0] { "fable" => true, "opus" => ver >= (4, 7), "sonnet" => ver >= (5, 0), "haiku" => ver >= (5, 5), _ => false };
    let teto = if nativo || m.contains("[1m]") { 1_000_000 } else { 200_000 };
    escolha.filter(|e| *e > 0).unwrap_or(if nativo && v(versao) >= vec![2, 1, 334] { 400_000 } else { teto }).min(teto)
}

// ---------- registros ----------
#[derive(Clone, Copy, PartialEq)]
enum Faz { Comando, Edita, Le, Pesquisa, Agentes, Outra, /** Pergunta que só a pessoa responde. */ Pergunta }
fn faz(nome: &str) -> Faz { match nome { "Bash" | "PowerShell" | "Monitor" => Faz::Comando, "Edit" | "Write" | "NotebookEdit" => Faz::Edita, "Read" | "Grep" | "Glob" => Faz::Le, "WebSearch" | "WebFetch" => Faz::Pesquisa, "Agent" | "Task" | "Workflow" => Faz::Agentes, "AskUserQuestion" | "ExitPlanMode" => Faz::Pergunta, _ => Faz::Outra } }

/// Um arquivo de conversa sendo acompanhado: até onde já foi lido e o que se sabe dele.
#[derive(Default)]
struct Registro { lido: u64, resto: Vec<u8>, contexto: u64, modelo: String, versao: String, abertas: HashMap<u64, Faz>, limite: bool, /** O fim do arquivo já foi lido. */ fundo: bool }
impl Registro {
    fn linha(&mut self, l: &[u8], dia: &str, hoje: &mut HashMap<u64, u64>) {
        let vazio: &[u8] = b""; let [mut tipo, mut hora, mut lado, mut msg, mut erro, mut sub, mut resumo, mut versao] = [vazio; 8];
        campos(l, |k, v| match k { b"type" => tipo = v, b"timestamp" => hora = v, b"isSidechain" => lado = v, b"message" => msg = v, b"error" => erro = v, b"subtype" => sub = v, b"compactMetadata" => resumo = v, b"version" => versao = v, _ => {} });
        let principal = lado != b"true";
        match texto(tipo) {
            "assistant" => {
                let [mut id, mut m, mut uso, mut corpo] = [vazio; 4]; campos(msg, |k, v| match k { b"id" => id = v, b"model" => m = v, b"usage" => uso = v, b"content" => corpo = v, _ => {} });
                if texto(m) == "<synthetic>" { if principal { self.limite = texto(erro) == "rate_limit"; self.abertas.clear(); } return; }
                let (entra, grava, sai) = (conta(uso, "input_tokens"), conta(uso, "cache_creation_input_tokens"), conta(uso, "output_tokens"));
                // a mesma resposta ocupa várias linhas, e conversas continuadas repetem as antigas: cada uma conta uma vez
                if texto(hora) >= dia { let t = hoje.entry(marca(id)).or_default(); *t = (*t).max(entra + grava + sai); }
                if !principal { return; }
                self.limite = false; self.contexto = entra + grava + conta(uso, "cache_read_input_tokens"); if self.modelo != texto(m) { self.modelo = texto(m).into(); } if self.versao != texto(versao) { self.versao = texto(versao).into(); }
                itens(corpo, |b| if pega(b, "type").map(texto) == Some("tool_use") { self.abertas.insert(marca(pega(b, "id").unwrap_or(b"")), faz(pega(b, "name").map_or("", texto))); });
            }
            "user" if principal => {
                let corpo = pega(msg, "content").unwrap_or(b""); let mut respostas = 0;
                itens(corpo, |b| if let Some(id) = pega(b, "tool_use_id") { respostas += 1; self.abertas.remove(&marca(id)); }); if respostas == 0 { self.abertas.clear(); self.limite = false; }
            }
            "system" => match texto(sub) { "compact_boundary" => self.contexto = conta(resumo, "postTokens"), "stop_hook_summary" => self.abertas.clear(), _ => {} },
            _ => {}
        }
    }
    /// Lê só o que foi acrescentado desde a última vez. `fundo` garante o fim do arquivo mesmo se ele for de outro dia.
    fn le(&mut self, arq: &Path, fundo: bool, dia: &str, hoje: &mut HashMap<u64, u64>) -> Option<()> {
        let mut f = File::open(arq).ok()?; let tam = f.seek(SeekFrom::End(0)).ok()?;
        if fundo && !self.fundo { self.fundo = true; if self.modelo.is_empty() { self.lido = 0; self.resto.clear(); } } let novo = self.lido == 0;       // reler não conta em dobro
        if novo { let i = comeco(&mut f, tam, dia); self.lido = if fundo { i.min(tam.saturating_sub(2 << 20)) } else { i }; }
        if tam < self.lido { self.lido = tam; self.resto.clear(); } if tam == self.lido { return None; }
        f.seek(SeekFrom::Start(self.lido)).ok()?; let mut cortada = novo && self.lido > 0; let mut b = vec![0u8; 1 << 18];
        loop {
            let n = f.read(&mut b).ok()?; if n == 0 { return Some(()); } self.lido += n as u64; let mut v = &b[..n];
            while let Some(i) = v.iter().position(|c| *c == b'\n') {
                let l = std::mem::take(&mut self.resto); if std::mem::take(&mut cortada) {} else if l.is_empty() { self.linha(&v[..i], dia, hoje); } else { let mut l = l; l.extend_from_slice(&v[..i]); self.linha(&l, dia, hoje); }
                v = &v[i + 1..];
            }
            if !cortada { self.resto.extend_from_slice(v); }
        }
    }
}
/// Busca binária pelo ponto em que o dia começa: um arquivo de 100 MB custa umas vinte leituras curtas.
fn comeco(f: &mut File, tam: u64, dia: &str) -> u64 {
    let (mut a, mut b) = (0, tam); let mut t = vec![0u8; 1 << 16]; let chave = b"\"timestamp\":\"20";
    while b - a > 1 << 18 {
        let m = (a + b) / 2; let mut p = m; let mut hora = None;
        while hora.is_none() && p < b { if f.seek(SeekFrom::Start(p)).is_err() { return a; } let n = f.read(&mut t).unwrap_or(0); if n < 64 { break; } hora = t[..n - 40].windows(chave.len()).position(|w| w == chave).map(|i| String::from_utf8_lossy(&t[i + 13..i + 32]).into_owned()); p += n as u64 - 40; }
        if hora.is_some_and(|h| h.as_str() < dia) { a = m; } else { b = m; }
    }
    a
}

struct Viva { id: String, status: String, desde: u64, pedido: u64 }
/// O processo `pid` ainda é o que abriu a sessão em `inicio`? O Windows reaproveita números.
fn vivo(pid: u32, inicio: u64) -> bool { unsafe {
    let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
    let (mut c, mut x) = (0, FILETIME::default()); let mut o = [FILETIME::default(); 3]; let [s, k, u] = &mut o;
    let r = GetExitCodeProcess(h, &mut c).is_ok() && c == 259 && GetProcessTimes(h, &mut x, s, k, u).is_ok(); let _ = CloseHandle(h);
    r && ((x.dwHighDateTime as u64) << 32 | x.dwLowDateTime as u64) / 10_000 <= inicio + 11_644_473_600_000 + 10_000
} }

#[derive(Default)]
struct Leitor { base: PathBuf, regs: HashMap<PathBuf, Registro>, onde: HashMap<String, PathBuf>, hoje: HashMap<u64, u64>, dia: String, vez: u32, limite: Option<(String, String, u64)>, visto: Option<SystemTime>, escolhas: Vec<(String, u64)> }
impl Leitor {
    /// Procura as conversas mexidas hoje; `onde` guarda o arquivo de cada sessão.
    fn procura(&mut self) {
        let hoje = SystemTime::now() - std::time::Duration::from_secs(86_400); self.onde.clear(); let mut v = vec![];
        for d in std::fs::read_dir(self.base.join("projects")).into_iter().flatten().flatten() { for e in std::fs::read_dir(d.path()).into_iter().flatten().flatten() {
            let p = e.path(); let Ok(t) = e.file_type() else { continue };
            if t.is_dir() { v.extend(std::fs::read_dir(p.join("subagents")).into_iter().flatten().flatten().filter(|e| e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t > hoje)).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "jsonl"))); }
            else if p.extension().is_some_and(|x| x == "jsonl") { if let Some(s) = p.file_stem() { self.onde.insert(s.to_string_lossy().into_owned(), p.clone()); } if e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t > hoje) { v.push(p); } }
        } }
        for p in v { self.regs.entry(p).or_default(); }
    }
    /// O limite do plano que o próprio Claude Code guardou, e a janela escolhida para cada modelo.
    fn ajustes(&mut self) {
        let arq = if std::env::var_os("CLAUDE_CONFIG_DIR").is_some() { self.base.join(".claude.json") } else { self.base.with_file_name(".claude.json") };
        let t = std::fs::metadata(&arq).and_then(|m| m.modified()).ok(); if t.is_some() && t == self.visto { return; } self.visto = t;
        let j = std::fs::read(&arq).unwrap_or_default();
        self.limite = pega(&j, "cachedUsageUtilization").and_then(|c| { let u = pega(c, "utilization")?; let l = |n: &str| pega(u, n).and_then(|l| Some((num(pega(l, "utilization")?), texto(pega(l, "resets_at")?).get(..19)?.to_string())));
            let (h, volta) = l("five_hour")?; let s = l("seven_day").map_or(String::new(), |s| format!(" · semana {:.0}%", s.0)); Some((format!("5 h {h:.0}%{s}"), volta, conta(c, "fetchedAtMs"))) });
        let j = std::fs::read(self.base.join("settings.json")).unwrap_or_default(); self.escolhas.clear();
        if let Some(m) = pega(&j, "modelSettings") { campos(m, |k, v| { let n = conta(v, "autoCompactWindow"); if n > 0 { self.escolhas.push((texto(k).into(), n)); } }); }
        let geral = conta(&j, "autoCompactWindow"); if geral > 0 { self.escolhas.push((String::new(), geral)); }
    }
    fn vivas(&self) -> Vec<Viva> {
        std::fs::read_dir(self.base.join("sessions")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).filter_map(|p| {
            let j = std::fs::read(p).ok()?; let t = |n: &str| pega(&j, n).map_or("", texto); if !vivo(conta(&j, "pid") as u32, conta(&j, "startedAt")) { return None; }
            Some(Viva { id: t("sessionId").into(), status: t("status").into(), desde: conta(&j, "statusUpdatedAt"), pedido: conta(&j, "promptedAt") })
        }).collect()
    }
    fn le(&mut self) -> Leitura {
        let dia = meia_noite(); if dia != self.dia { self.hoje.clear(); self.dia = dia; } let vivas = self.vivas();
        let todos = self.vez % 15 == 0 || vivas.iter().any(|v| !self.onde.contains_key(&v.id)) && self.vez % 3 == 0; if todos { self.procura(); self.ajustes(); } self.vez = self.vez.wrapping_add(1);
        let abertos: Vec<PathBuf> = vivas.iter().filter_map(|v| self.onde.get(&v.id).cloned()).collect(); for p in &abertos { self.regs.entry(p.clone()).or_default(); }
        for (p, r) in &mut self.regs { let aberto = abertos.contains(p); if todos || aberto { r.le(p, aberto, &self.dia, &mut self.hoje); } }

        // a sessão mostrada: a que precisa da pessoa, depois a que trabalha, depois a última usada
        let nada = Registro::default(); let reg = |v: &Viva| self.onde.get(&v.id).and_then(|p| self.regs.get(p)).unwrap_or(&nada);
        let modo = |v: &Viva| if v.status == "waiting" || v.status == "busy" && reg(v).abertas.values().any(|f| *f == Faz::Pergunta) { Modo::Espera } else if v.status == "busy" { Modo::Trabalha } else { Modo::Parado };
        let s = vivas.iter().max_by_key(|v| (modo(v) as u8, v.pedido.max(v.desde))); let total: u64 = self.hoje.values().sum();
        let limite = self.limite.as_ref().filter(|l| agora().saturating_sub(l.2) < 3_600_000 && l.1 > carimbo(unsafe { &GetSystemTime() })).map_or("sem leitura recente".into(), |l| l.0.clone());
        let hoje = format!("{} de tokens", mil(total)).replace("mil de", "mil"); let hoje = if total < 1000 { format!("{total} tokens") } else { hoje };
        let Some(s) = s else { return Leitura { titulo: "Claude fechado".into(), sub: "Abra uma sessão do Claude Code".into(), contexto: "–".into(), hoje, limite, ..Default::default() } };
        let (r, modo) = (reg(s), modo(s)); let faz_agora = [Faz::Comando, Faz::Edita, Faz::Agentes, Faz::Pesquisa, Faz::Le, Faz::Outra].into_iter().find(|f| r.abertas.values().any(|x| x == f)); let parado = agora().saturating_sub(s.desde);
        let titulo = match modo { Modo::Espera => "Esperando você", Modo::Parado | Modo::Fora => if r.limite { "Limite atingido" } else if s.pedido > 0 && parado < 600_000 { "Respondeu" } else { "Esperando um pedido" },
            Modo::Trabalha => match faz_agora { Some(Faz::Comando) => "Rodando um comando", Some(Faz::Edita) => "Editando arquivos", Some(Faz::Agentes) => "Usando agentes", Some(Faz::Pesquisa) => "Pesquisando na web", Some(Faz::Le) => "Lendo arquivos", Some(_) => "Usando ferramentas", None => "Respondendo" } };
        let mut sub = vec![]; if !r.modelo.is_empty() { sub.push(modelo(&r.modelo)); } if modo == Modo::Parado { sub.push(ha(parado)); } if vivas.len() > 1 { sub.push(format!("{} sessões", vivas.len())); }
        let escolha = self.escolhas.iter().find(|e| e.0 == r.modelo || e.0.is_empty()).map(|e| e.1); let mut j = janela(&r.modelo, &r.versao, escolha); if r.contexto > j { j = 1_000_000.max(r.contexto); }      // passou do ponto: a janela é a inteira
        let tem = r.contexto > 0; Leitura { modo, titulo: titulo.into(), sub: sub.join(" · "), frac: tem.then_some(r.contexto as f32 / j as f32), contexto: if tem { de(r.contexto, j) } else { "–".into() }, hoje, limite }
    }
}
/// Começa a tarefa de leitura; cada pedido só responde (com WM_CLAUDE em `msg`) se algo mudou.
pub fn inicia(msg: HWND) -> mpsc::Sender<()> {
    let (tx, rx) = mpsc::channel::<()>(); let h = msg.0 as isize;
    std::thread::spawn(move || {
        let Some(base) = pasta() else { return }; let mut l = Leitor { base, ..Default::default() };
        while rx.recv().is_ok() { while rx.try_recv().is_ok() {} let n = Some(l.le()); let mut e = ESTADO.lock().unwrap(); if *e != n { *e = n; drop(e); unsafe { let _ = PostMessageW(Some(HWND(h as _)), WM_CLAUDE, WPARAM(0), LPARAM(0)); } } }
    }); tx
}
/// `--claude`: mostra no terminal o que o widget leria, com o tempo de cada leitura.
pub fn mostra() {
    let Some(base) = pasta() else { return }; let mut l = Leitor { base, ..Default::default() };
    for _ in 0..4 { let t = std::time::Instant::now(); let r = l.le(); println!("{:.1} ms  {r:?}", t.elapsed().as_secs_f32() * 1000.0); std::thread::sleep(std::time::Duration::from_millis(700)); }
    println!("arquivos: {}  respostas hoje: {}", l.regs.len(), l.hoje.len());
}

#[cfg(test)]
mod testes {
    use super::*;
    const DIA: &str = "2026-12-23T03:00:00";
    fn passa(r: &mut Registro, h: &mut HashMap<u64, u64>, l: &str) { r.linha(l.as_bytes(), DIA, h); }
    fn fala(id: &str, hora: &str, lado: bool, sai: u32, corpo: &str) -> String { format!(r#"{{"isSidechain":{lado},"message":{{"model":"claude-opus-5-6","id":"{id}","content":{corpo},"usage":{{"input_tokens":2,"cache_creation_input_tokens":1000,"cache_read_input_tokens":300000,"output_tokens":{sai}}}}},"type":"assistant","timestamp":"{hora}","version":"2.1.355"}}"#) }

    #[test] fn json_torto_nao_derruba() {
        let l = fala("m", "2026-12-23T10:00:00.000Z", false, 5, r#"[{"type":"text","text":"aspas \" e \\ e } ] ,"}]"#);
        for i in 0..l.len() { let (mut r, mut h) = (Registro::default(), HashMap::new()); r.linha(&l.as_bytes()[..i], DIA, &mut h); r.linha(&l.as_bytes()[i..], DIA, &mut h); }
        for s in ["", "{", "[", "{\"", "{\"a\"", "{\"a\":", "{\"a\":}", "]", "{\"a\":\"\\", "[,]", "\"\\"] { campos(s.as_bytes(), |_, _| {}); itens(s.as_bytes(), |_| {}); fim(s.as_bytes(), 0); }
    }
    #[test] fn conta_cada_resposta_uma_vez() {
        let (mut r, mut h) = (Registro::default(), HashMap::new());
        passa(&mut r, &mut h, &fala("a", "2026-12-23T10:00:00.000Z", false, 10, "[]")); passa(&mut r, &mut h, &fala("a", "2026-12-23T10:00:01.000Z", false, 40, "[]"));
        passa(&mut r, &mut h, &fala("b", "2026-12-23T02:59:59.000Z", false, 9999, "[]")); passa(&mut r, &mut h, &fala("c", "2026-12-23T11:00:00.000Z", true, 8, "[]"));
        assert_eq!(h.values().sum::<u64>(), 1042 + 1010); assert_eq!(r.contexto, 301_002);
    }
    #[test] fn acompanha_ferramentas_e_resumo() {
        let (mut r, mut h) = (Registro::default(), HashMap::new()); let hora = "2026-12-23T10:00:00.000Z";
        passa(&mut r, &mut h, &fala("a", hora, false, 1, r#"[{"type":"tool_use","id":"t1","name":"Bash","input":{"type":"x","name":"y"}},{"type":"tool_use","id":"t2","name":"Read","input":{}}]"#)); assert_eq!(r.abertas.len(), 2); assert!(r.abertas.values().any(|f| *f == Faz::Comando));
        passa(&mut r, &mut h, r#"{"type":"user","message":{"content":[{"tool_use_id":"t1","type":"tool_result","content":"ok"}]}}"#); assert_eq!(r.abertas.len(), 1); assert!(r.abertas.values().all(|f| *f == Faz::Le));
        passa(&mut r, &mut h, r#"{"type":"user","message":{"content":"outro pedido"}}"#); assert!(r.abertas.is_empty());
        passa(&mut r, &mut h, r#"{"type":"system","subtype":"compact_boundary","compactMetadata":{"trigger":"auto","preTokens":368000,"postTokens":50124}}"#); assert_eq!(r.contexto, 50_124);
        passa(&mut r, &mut h, r#"{"type":"assistant","error":"rate_limit","message":{"model":"<synthetic>","id":"x","content":[],"usage":{"input_tokens":0}}}"#); assert!(r.limite); assert_eq!(r.contexto, 50_124);
    }
    #[test] fn janelas_da_documentacao() {
        let j = |m, v| janela(m, v, None); assert_eq!(j("claude-opus-5-6", "2.1.355"), 400_000); assert_eq!(j("claude-opus-5-6", "2.1.333"), 1_000_000); assert_eq!(j("claude-opus-4-6", "2.1.355"), 200_000); assert_eq!(j("claude-opus-4-6[1m]", "2.1.355"), 1_000_000);
        assert_eq!(j("claude-haiku-4-5-20251001", "2.1.355"), 200_000); assert_eq!(j("claude-sonnet-5", "2.1.355"), 400_000); assert_eq!(janela("claude-opus-5-5", "2.1.355", Some(1_000_000)), 1_000_000); assert_eq!(janela("claude-opus-4-6", "2.1.355", Some(1_000_000)), 200_000);
    }
    #[test] fn textos() {
        assert_eq!(modelo("claude-opus-5-6"), "Opus 5.6"); assert_eq!(modelo("claude-haiku-4-5-20251001"), "Haiku 4.5"); assert_eq!(modelo("claude-sonnet-5"), "Sonnet 5"); assert_eq!(modelo("claude-opus-4-6[1m]"), "Opus 4.6");
        assert_eq!(mil(850), "850"); assert_eq!(mil(321_456), "321 mil"); assert_eq!(mil(999_600), "1,0 mi"); assert_eq!(mil(1_240_000), "1,2 mi"); assert_eq!(de(321_456, 400_000), "321 de 400 mil"); assert_eq!(de(850, 200_000), "850 de 200 mil"); assert_eq!(de(500_000, 1_000_000), "500 mil de 1 mi");
    }
}
