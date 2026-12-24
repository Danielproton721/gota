//! O Claude no widget de limites: estado, contexto, tokens do dia e limite do plano, lidos dos arquivos que o Claude Code já deixa no PC.
//! Só leitura e só números: o texto das conversas nunca sai da linha em que foi lido, e as credenciais nunca são abertas.
//! O limite quem consulta é o próprio Claude Code, com o comando oficial `claude -p /usage`, que não gasta tokens.
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use crate::ia::{agora, epoca, ha, ordena, por, veste, Ia, Janela, Linha, Modo, DIA};
use std::sync::Mutex;
use std::time::SystemTime;
use windows::Win32::Foundation::*;
use windows::Win32::System::{SystemInformation::*, Threading::*, Time::*};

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
pub fn campos<'a>(j: &'a [u8], mut f: impl FnMut(&'a [u8], &'a [u8])) {
    let mut i = branco(j, 0); if j.get(i) != Some(&b'{') { return; } i += 1;
    loop {
        i = branco(j, i); if j.get(i) != Some(&b'"') { return; } let k = fim(j, i); let Some(nome) = j.get(i + 1..k.saturating_sub(1)) else { return };
        i = branco(j, k); if j.get(i) != Some(&b':') { return; } i = branco(j, i + 1); let k = fim(j, i); if k <= i { return; }
        f(nome, &j[i..k]); i = branco(j, k); if j.get(i) != Some(&b',') { return; } i += 1;
    }
}
pub fn itens<'a>(j: &'a [u8], mut f: impl FnMut(&'a [u8])) {
    let mut i = branco(j, 0); if j.get(i) != Some(&b'[') { return; } i += 1;
    loop { i = branco(j, i); let k = fim(j, i); if k <= i { return; } f(&j[i..k]); i = branco(j, k); if j.get(i) != Some(&b',') { return; } i += 1; }
}
pub fn pega<'a>(j: &'a [u8], nome: &str) -> Option<&'a [u8]> { let mut r = None; campos(j, |k, v| if k == nome.as_bytes() { r = Some(v); }); r }
pub fn texto(v: &[u8]) -> &str { std::str::from_utf8(v).unwrap_or("").trim_matches('"') }
pub fn num(v: &[u8]) -> f64 { texto(v).parse().unwrap_or(0.0) }
pub fn conta(j: &[u8], nome: &str) -> u64 { pega(j, nome).map_or(0.0, num).max(0.0) as u64 }
fn marca(v: &[u8]) -> u64 { v.iter().fold(0xcbf29ce484222325, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3)) }

// ---------- relógio ----------
/// No formato dos registros ("2026-12-23T03:00:00"), que se compara como texto.
fn carimbo(t: &SYSTEMTIME) -> String { format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond) }
/// Quando o dia de hoje começou aqui, em UTC.
fn meia_noite() -> String { unsafe {
    let l = GetLocalTime(); let l = SYSTEMTIME { wHour: 0, wMinute: 0, wSecond: 0, wMilliseconds: 0, ..l };
    let mut u = l; let _ = TzSpecificLocalTimeToSystemTime(None, &l, &mut u); carimbo(&u)
} }

// ---------- limite do plano ----------
#[derive(Clone, Copy, PartialEq, Default, Debug)]
enum Fonte { /** Ainda não perguntou. */ #[default] Nada, Certo, /** O login do Claude Code venceu ou nunca foi feito. */ Entrar, /** Sem Claude Code no terminal, versão antiga ou conta sem limite de plano. */ Sem, /** Sem internet ou recusado: tenta de novo depois. */ Falhou }
#[derive(Clone, Default)]
struct Consulta { rodando: bool, fonte: Fonte, quando: u64, /** Lido da resposta, se o Claude Code não gravou o arquivo dele. */ achado: Option<(f64, Option<f64>)> }
static CONSULTA: Mutex<Consulta> = Mutex::new(Consulta { rodando: false, fonte: Fonte::Nada, quando: 0, achado: None });
/// Pasta de onde a consulta roda: por ela, a sessão de um instante que ela abre não entra na lista.
const CANTO: &str = "gota-claude";
/// O Claude Code do terminal: a instalação própria, a do npm ou o que estiver no PATH.
fn programa() -> Option<PathBuf> {
    let v = |n: &str| std::env::var_os(n).map(PathBuf::from); let mut l = vec![];
    if let Some(u) = v("USERPROFILE") { l.push(u.join(".local\\bin\\claude.exe")); } if let Some(a) = v("APPDATA") { l.push(a.join("npm\\claude.cmd")); }
    for d in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).filter(|d| d.is_absolute()) { l.push(d.join("claude.exe")); l.push(d.join("claude.cmd")); }
    l.into_iter().find(|p| p.is_file())
}
/// Roda o Claude Code sem janela e devolve o que ele escreveu; desiste em 40 segundos.
fn roda(exe: &Path, args: &[&str]) -> Option<String> {
    let canto = std::env::temp_dir().join(CANTO); let _ = std::fs::create_dir_all(&canto); let mut c = Command::new(exe);
    for (k, _) in std::env::vars_os() { let n = k.to_string_lossy().to_uppercase(); if n.starts_with("CLAUDE") && n != "CLAUDE_CONFIG_DIR" { c.env_remove(&k); } }      // aberto de dentro do Claude, herdaria a sessão dele
    let mut f = c.args(args).current_dir(canto).env("DISABLE_AUTOUPDATER", "1").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0 | BELOW_NORMAL_PRIORITY_CLASS.0).spawn().ok()?;
    let mut s = f.stdout.take()?; let l = std::thread::spawn(move || { let mut v = vec![]; let _ = s.read_to_end(&mut v); String::from_utf8_lossy(&v).into_owned() });
    for _ in 0..400 { match f.try_wait() { Ok(Some(_)) => return l.join().ok(), Ok(None) => std::thread::sleep(std::time::Duration::from_millis(100)), Err(_) => break } }
    let _ = f.kill(); let _ = f.wait(); None
}
/// "Current session: 30% used": o número antes do % na linha que começa com `linha`.
fn acha(t: &str, linha: &str) -> Option<f64> { let i = t.find(linha)?; let r = &t[i + linha.len()..]; let k = r.find('%').filter(|k| *k < 120)?; let n = &r[..k]; let a = n.rfind(|c: char| !c.is_ascii_digit() && c != '.').map_or(0, |a| a + n[a..].chars().next().map_or(1, char::len_utf8)); n[a..].parse().ok() }
fn nova_o_bastante(t: &str) -> bool { t.split(['.', ' ']).take(3).map(|p| p.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>() >= vec![2, 1, 292] }
/// O último programa que serviu e a data dele: a versão só precisa ser perguntada quando ele muda.
static SERVE: Mutex<Option<(PathBuf, SystemTime)>> = Mutex::new(None);
/// Pergunta o limite ao Claude Code; ele mesmo consulta a conta e grava o resultado.
fn consulta() -> (Fonte, Option<(f64, Option<f64>)>) {
    let Some(exe) = programa() else { return (Fonte::Sem, None) }; let cara = std::fs::metadata(&exe).and_then(|m| m.modified()).ok().map(|t| (exe.clone(), t));
    if cara.is_none() || *SERVE.lock().unwrap() != cara { if !roda(&exe, &["--version"]).is_some_and(|v| nova_o_bastante(&v)) { return (Fonte::Sem, None); } *SERVE.lock().unwrap() = cara; }
    let r = roda(&exe, &["-p", "/usage", "--no-session-persistence", "--strict-mcp-config", "--setting-sources", ""]).unwrap_or_default();
    if let Some(h) = acha(&r, "Current session") { return (Fonte::Certo, Some((h, acha(&r, "Current week (all models)")))); }
    let s = roda(&exe, &["auth", "status"]).unwrap_or_default(); let j = s.as_bytes();
    match (pega(j, "loggedIn"), pega(j, "authMethod").map(texto)) { (Some(b"false"), _) => (Fonte::Entrar, None), (Some(b"true"), Some(m)) if m != "claude.ai" && m != "oauth_token" => (Fonte::Sem, None), _ => (Fonte::Falhou, None) }
}
fn pergunta() { let mut c = CONSULTA.lock().unwrap(); if c.rodando { return; } c.rodando = true; drop(c); std::thread::spawn(|| { let (fonte, achado) = consulta(); *CONSULTA.lock().unwrap() = Consulta { rodando: false, fonte, quando: agora(), achado }; }); }
/// Pede uma consulta nova já na próxima leitura.
pub fn refresca() { let mut c = CONSULTA.lock().unwrap(); if !c.rodando { *c = Consulta::default(); } }
/// Abre o login oficial do Claude Code, no terminal dele; quem entra é a pessoa.
pub fn entra() { let Some(exe) = programa() else { return }; if std::env::var_os("GOTA_TESTE").is_some() { eprintln!("entrar: {} auth login", exe.display()); return; } unsafe { use windows::{core::{w, HSTRING}, Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL}}; ShellExecuteW(None, w!("open"), &HSTRING::from(exe.as_os_str()), w!("auth login"), None, SW_SHOWNORMAL); } }

// ---------- textos ----------
fn mil(v: u64) -> String { if v >= 999_500 { format!("{:.1} mi", v as f64 / 1e6).replace('.', ",") } else if v >= 1000 { format!("{:.0} mil", v as f64 / 1e3) } else { v.to_string() } }
fn de(a: u64, b: u64) -> String { let (x, y) = (mil(a), mil(b)); let m = if b % 1_000_000 == 0 { format!("{} mi", b / 1_000_000) } else { y }; if x.ends_with(" mil") && m.ends_with(" mil") { format!("{} de {m}", &x[..x.len() - 4]) } else { format!("{x} de {m}") } }
/// "claude-opus-5-6" vira "Opus 5.6"; a data no fim de alguns nomes fica de fora.
fn modelo(n: &str) -> String {
    let mut p = n.strip_prefix("claude-").unwrap_or(n).split(['-', '[']).filter(|s| s.len() < 8 || !s.bytes().all(|b| b.is_ascii_digit())); let nome = crate::widgets::maiuscula(p.next().unwrap_or(""));
    let v: Vec<&str> = p.take_while(|s| s.bytes().all(|b| b.is_ascii_digit())).collect(); if v.is_empty() { nome } else { format!("{nome} {}", v.join(".")) }
}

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

/// Uso das 5 horas e da semana (0 a 100), quando cada um renova e quando foi lido.
#[derive(Clone, Default)]
struct Limite { horas: Option<f64>, semana: Option<f64>, volta: String, volta_semana: String, lido: u64 }
struct Viva { id: String, status: String, desde: u64, pedido: u64 }
/// O processo `pid` ainda é o que abriu a sessão em `inicio`? O Windows reaproveita números.
fn vivo(pid: u32, inicio: u64) -> bool { unsafe {
    let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
    let (mut c, mut x) = (0, FILETIME::default()); let mut o = [FILETIME::default(); 3]; let [s, k, u] = &mut o;
    let r = GetExitCodeProcess(h, &mut c).is_ok() && c == 259 && GetProcessTimes(h, &mut x, s, k, u).is_ok(); let _ = CloseHandle(h);
    r && ((x.dwHighDateTime as u64) << 32 | x.dwLowDateTime as u64) / 10_000 <= inicio + 11_644_473_600_000 + 10_000
} }

#[derive(Default)]
pub struct Leitor { base: PathBuf, regs: HashMap<PathBuf, Registro>, onde: HashMap<String, PathBuf>, hoje: HashMap<u64, u64>, dia: String, vez: u32, limite: Limite, visto: Option<SystemTime>, /** Quando a última consulta terminou e o login mudou, para notar os próximos. */ vista: u64, login: Option<SystemTime>, escolhas: Vec<(String, u64)> }
impl Leitor {
    pub fn novo() -> Option<Self> { Some(Self { base: pasta()?, ..Default::default() }) }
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
        if let Some(c) = pega(&j, "cachedUsageUtilization") {
            let l = |n: &str| pega(c, "utilization").and_then(|u| pega(u, n)).map_or((None, String::new()), |l| (pega(l, "utilization").filter(|v| *v != b"null").map(num), pega(l, "resets_at").and_then(|v| texto(v).get(..19)).unwrap_or("").to_string()));
            let ((horas, volta), (semana, volta_semana)) = (l("five_hour"), l("seven_day")); let lido = conta(c, "fetchedAtMs"); if lido >= self.limite.lido { self.limite = Limite { horas, semana, volta, volta_semana, lido }; }      // outra sessão pode regravar o arquivo com um número mais velho
        }
        let j = std::fs::read(self.base.join("settings.json")).unwrap_or_default(); self.escolhas.clear();
        if let Some(m) = pega(&j, "modelSettings") { campos(m, |k, v| { let n = conta(v, "autoCompactWindow"); if n > 0 { self.escolhas.push((texto(k).into(), n)); } }); }
        let geral = conta(&j, "autoCompactWindow"); if geral > 0 { self.escolhas.push((String::new(), geral)); }
    }
    /// As sessões em uso. O app do Claude deixa abertas as que a pessoa só olhou: elas só contam se não houver outra.
    fn vivas(&self) -> Vec<Viva> {
        let mut v: Vec<Viva> = std::fs::read_dir(self.base.join("sessions")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).filter_map(|p| {
            let j = std::fs::read(p).ok()?; let t = |n: &str| pega(&j, n).map_or("", texto); if t("cwd").ends_with(CANTO) || !vivo(conta(&j, "pid") as u32, conta(&j, "startedAt")) { return None; }
            Some(Viva { id: t("sessionId").into(), status: t("status").into(), desde: conta(&j, "statusUpdatedAt"), pedido: conta(&j, "promptedAt") })
        }).collect(); let usada = |v: &Viva| v.pedido > 0 || v.status == "busy" || v.status == "waiting"; if v.iter().any(usada) { v.retain(usada); } v
    }
    /// Hora de perguntar o limite de novo? A cada 2 minutos se o Claude está em uso, a cada 30 parado, e assim que a janela renova ou a pessoa entra na conta.
    fn cuida(&mut self, vivas: &[Viva]) -> Fonte {
        let c = CONSULTA.lock().unwrap().clone(); if c.rodando { return c.fonte; } let t = agora(); const MIN: u64 = 60_000;
        if c.quando != self.vista { self.vista = c.quando; self.visto = None; self.ajustes(); if let Some((h, s)) = c.achado { if c.quando.saturating_sub(self.limite.lido) > 2 * MIN { self.limite = Limite { horas: Some(h), semana: s, lido: c.quando, ..Default::default() }; } } }
        let login = std::fs::metadata(self.base.join(".credentials.json")).and_then(|m| m.modified()).ok(); let entrou = login != self.login; self.login = login;      // só a data: o arquivo nunca é aberto
        let usando = vivas.iter().any(|v| v.status == "busy" || v.desde > c.quando); let idade = t.saturating_sub(c.quando.max(self.limite.lido)); let venceu = !self.limite.volta.is_empty() && self.limite.volta <= carimbo(unsafe { &GetSystemTime() });
        let espera = match c.fonte { Fonte::Entrar | Fonte::Sem => if entrou { 0 } else { 360 * MIN }, Fonte::Falhou => 10 * MIN, _ if venceu => MIN, Fonte::Certo if !usando => 30 * MIN, _ => 2 * MIN };
        if idade >= espera { pergunta(); } c.fonte
    }
    pub fn tokens(&self) -> u64 { self.hoje.values().sum() }
    /// O que mostrar, e os tokens de hoje. `curta` põe a janela de 5 horas no anel de fora.
    pub fn le(&mut self, curta: bool) -> (Ia, String) {
        let dia = meia_noite(); if dia != self.dia { self.hoje.clear(); self.dia = dia; } let vivas = self.vivas();
        let todos = self.vez % 15 == 0 || vivas.iter().any(|v| !self.onde.contains_key(&v.id)) && self.vez % 3 == 0; if todos { self.procura(); self.ajustes(); } self.vez = self.vez.wrapping_add(1); let fonte = self.cuida(&vivas);
        let abertos: Vec<PathBuf> = vivas.iter().filter_map(|v| self.onde.get(&v.id).cloned()).collect(); for p in &abertos { self.regs.entry(p.clone()).or_default(); }
        for (p, r) in &mut self.regs { let aberto = abertos.contains(p); if todos || aberto { r.le(p, aberto, &self.dia, &mut self.hoje); } }

        // a sessão mostrada: a que precisa da pessoa, depois a que trabalha, depois a do último pedido. Pela hora do pedido, e não do estado, ela não fica pulando entre duas que trabalham juntas
        let nada = Registro::default(); let reg = |v: &Viva| self.onde.get(&v.id).and_then(|p| self.regs.get(p)).unwrap_or(&nada);
        let modo = |v: &Viva| if v.status == "waiting" || v.status == "busy" && reg(v).abertas.values().any(|f| *f == Faz::Pergunta) { Modo::Espera } else if v.status == "busy" { Modo::Trabalha } else { Modo::Parado };
        let s = vivas.iter().max_by_key(|v| (modo(v) as u8, if v.pedido > 0 { v.pedido } else { v.desde })); let juntas = vivas.iter().filter(|v| modo(v) == Modo::Trabalha).count(); let total: u64 = self.hoje.values().sum();
        let hoje = match total { 0 => String::new(), t if t < 1000 => format!("hoje {t} tokens"), t => format!("hoje {} de tokens", mil(t)).replace("mil de", "mil") };
        // o limite manda no anel; quem não tem como ver o limite fica com o contexto nele
        let l = &self.limite; let t = agora(); let vale = |v: Option<f64>, volta: &str, dura: u64| v.filter(|_| t.saturating_sub(l.lido) < 3_600_000).map(|v| Janela { usado: v.clamp(0.0, 100.0), volta: epoca(volta), dura }).filter(|j| j.volta.is_none_or(|v| v > t));
        let mut js: Vec<Janela> = vec![]; if let Some(h) = vale(l.horas, &l.volta, 5 * DIA / 24) { js.push(h); js.extend(vale(l.semana, &l.volta_semana, 7 * DIA)); }
        let mut i = Ia { entrar: js.is_empty() && fonte == Fonte::Entrar, ..Default::default() }; let espera = js.is_empty() && matches!(fonte, Fonte::Nada | Fonte::Falhou);
        ordena(&mut js, curta); veste(&mut i, &js, t);
        if i.entrar || espera {
            let mut n = ["Semana", "5 horas"]; if curta { n.reverse(); } i.linhas = n.iter().enumerate().map(|(k, n)| Linha { ponto: k as u8, nome: n, valor: "–".into(), lado: if i.entrar && k == 0 { "clique no anel".into() } else { String::new() }, alerta: false }).collect();
            (i.centro, i.legenda) = if i.entrar { ("Entrar".into(), "ver limite") } else { ("–".into(), "resta") };
        }
        let nada_a_ler = Linha { ponto: 3, nome: "Contexto", valor: "–".into(), ..Default::default() };
        let Some(s) = s else { if js.is_empty() && !i.entrar && !espera { i.centro = "–".into(); i.legenda = "contexto"; } i.estado = "fechado".into(); i.linhas.push(nada_a_ler); return (i, hoje) };
        let (r, modo) = (reg(s), modo(s)); let faz_agora = [Faz::Comando, Faz::Edita, Faz::Agentes, Faz::Pesquisa, Faz::Le, Faz::Outra].into_iter().find(|f| r.abertas.values().any(|x| x == f)); let parado = t.saturating_sub(s.desde); i.modo = modo;
        i.estado = match modo { Modo::Espera => "Esperando você".into(), Modo::Parado | Modo::Fora => if r.limite { "Limite atingido".into() } else if s.pedido > 0 { format!("Respondeu {}", ha(parado)) } else { "Esperando um pedido".into() },
            Modo::Trabalha if juntas > 1 => format!("{juntas} trabalhando"),
            Modo::Trabalha => match faz_agora { Some(Faz::Comando) => "Rodando um comando", Some(Faz::Edita) => "Editando arquivos", Some(Faz::Agentes) => "Usando agentes", Some(Faz::Pesquisa) => "Pesquisando na web", Some(Faz::Le) => "Lendo arquivos", Some(_) => "Usando ferramentas", None => "Respondendo" }.into() };
        if !r.modelo.is_empty() { i.plano = modelo(&r.modelo); }
        let escolha = self.escolhas.iter().find(|e| e.0 == r.modelo || e.0.is_empty()).map(|e| e.1); let mut j = janela(&r.modelo, &r.versao, escolha); if r.contexto > j { j = 1_000_000.max(r.contexto); }      // passou do ponto: a janela é a inteira
        if r.contexto > 0 {
            let f = r.contexto as f64 / j as f64; let c = Linha { ponto: 3, nome: "Contexto", valor: por(f * 100.0), lado: de(r.contexto, j), alerta: false };
            if js.is_empty() && !i.entrar && !espera { i.anel[0] = Some(f as f32); i.centro = c.valor.clone(); i.legenda = "contexto"; i.linhas.push(Linha { ponto: 0, ..c }); } else { i.linhas.push(c); }
        } else { if js.is_empty() && !i.entrar && !espera { i.centro = "–".into(); i.legenda = "contexto"; } i.linhas.push(nada_a_ler); }
        if vivas.len() > 1 { return (i, if hoje.is_empty() { format!("{} sessões", vivas.len()) } else { format!("{} sessões · {hoje}", vivas.len()) }); } (i, hoje)
    }
    /// Para `--ia`: quantos arquivos, o programa achado e a resposta da consulta do limite.
    pub fn resumo(&self) {
        println!("arquivos: {}  respostas hoje: {}  programa: {:?}", self.regs.len(), self.hoje.len(), programa().and_then(|p| p.file_name().map(|n| n.to_os_string())));
        let t = std::time::Instant::now(); while CONSULTA.lock().unwrap().rodando && t.elapsed().as_secs() < 90 { std::thread::sleep(std::time::Duration::from_millis(100)); }
        let fonte = CONSULTA.lock().unwrap().fonte; println!("consulta do limite: {fonte:?} em {:.1} s", t.elapsed().as_secs_f32());
    }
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
    #[test] fn limite_na_resposta() {
        let t = "Session\n\nCurrent session: 30% used · resets 5:10am\nCurrent week (all models): 48.5% used · resets Aug 6"; assert_eq!(acha(t, "Current session"), Some(30.0)); assert_eq!(acha(t, "Current week (all models)"), Some(48.5)); assert_eq!(acha("Current session é 7%", "Current session"), Some(7.0)); assert_eq!(acha("nada", "Current session"), None); assert_eq!(acha("Current session ····%", "Current session"), None);
        assert!(nova_o_bastante("2.1.292 (Claude Code)")); assert!(!nova_o_bastante("2.1.99 (Claude Code)")); assert!(nova_o_bastante("3.0.0")); assert!(!nova_o_bastante(""));
    }
    #[test] fn textos() {
        assert_eq!(modelo("claude-opus-5-6"), "Opus 5.6"); assert_eq!(modelo("claude-haiku-4-5-20251001"), "Haiku 4.5"); assert_eq!(modelo("claude-sonnet-5"), "Sonnet 5"); assert_eq!(modelo("claude-opus-4-6[1m]"), "Opus 4.6");
        assert_eq!(mil(850), "850"); assert_eq!(mil(321_456), "321 mil"); assert_eq!(mil(999_600), "1,0 mi"); assert_eq!(mil(1_240_000), "1,2 mi"); assert_eq!(de(321_456, 400_000), "321 de 400 mil"); assert_eq!(de(850, 200_000), "850 de 200 mil"); assert_eq!(de(500_000, 1_000_000), "500 mil de 1 mi");
    }
}
