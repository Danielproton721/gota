//! Versões novas: consulta o site, mostra o que mudou e deixa atualizar, pular ou decidir depois.
//! O aviso só lê um arquivo de texto (versao.txt) e não envia nada além da versão do app. O instalador
//! baixado só roda se o tamanho e o SHA-256 baterem com os do aviso.
use crate::tela::{self, Tela};
use crate::fisica::Mola;
use crate::instalador::{self, placa, L};
use crate::pele::Pele;
use crate::pincel::{mascara, Lado::*, Peso::*, Pincel};
use crate::ui::*;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Instant;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, ScreenToClient, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};
use windows::Win32::System::{LibraryLoader::GetModuleHandleW, Registry::*};
use windows::Win32::UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*};

/// Onde o site está publicado. Quem já instalou procura aqui: se mudar de endereço, mantenha este no ar.
const SITE: &str = "gota-widgets.vercel.app";
pub const VERSAO: &str = env!("CARGO_PKG_VERSION");
const ARQUIVO: &str = "Gota-Instalador.exe";
pub const WM_NOVA: u32 = WM_APP + 5;
const WM_BAIXOU: u32 = WM_APP + 6;
type Res<T> = std::result::Result<T, String>;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Nova { pub versao: String, sha: String, bytes: usize, notas: Vec<String> }

/// "1.10.2" vira (1, 10, 2); qualquer outra coisa não é versão.
fn numero(v: &str) -> Option<(u32, u32, u32)> { let mut p = v.trim().split('.').map(|x| x.parse::<u32>().ok()); let r = (p.next()??, p.next()??, p.next()??); if p.next().is_some() { None } else { Some(r) } }

/// As novidades de cada versão, gravadas no próprio app: o log abre até sem internet.
const LOG: &str = include_str!("../novidades.txt");
/// Junta as linhas "- novidade" das seções [versão] que interessam.
fn notas(texto: &str, serve: impl Fn((u32, u32, u32)) -> bool) -> Vec<String> {
    let mut v = vec![]; let mut dentro = false;
    for l in texto.lines().map(str::trim) {
        if let Some(s) = l.strip_prefix('[').and_then(|x| x.strip_suffix(']')) { dentro = numero(s).is_some_and(&serve); }
        else if let (true, Some(t)) = (dentro, l.strip_prefix("- ")) { v.push(t.chars().filter(|c| !c.is_control()).take(160).collect()); }
    } v
}
/// O log desta versão ou, logo depois de atualizar, de tudo que saiu desde a versão `antes`.
pub fn log(antes: Option<&str>) -> Fase { let a = antes.and_then(numero); let eu = numero(VERSAO); Fase::Log(antes.is_some(), notas(LOG, |v| Some(v) == eu || a.is_some_and(|a| v > a && Some(v) < eu))) }

/// Lê o versao.txt: campos no topo e, abaixo, uma seção [versão] com as novidades de cada lançamento.
/// Devolve só o que é mais novo que `atual`, juntando as notas de todas as versões puladas.
fn le(texto: &str, atual: &str) -> Res<Option<Nova>> {
    let mut n = Nova::default(); let agora = numero(atual).ok_or("versão atual inválida")?;
    for (k, v) in texto.trim_start_matches('\u{feff}').lines().take_while(|l| !l.starts_with('[')).filter_map(|l| l.split_once('=')) {
        match k.trim() { "versao" => n.versao = v.trim().into(), "sha256" => n.sha = v.trim().to_lowercase(), "bytes" => n.bytes = v.trim().parse().unwrap_or(0), _ => {} }
    }
    n.notas = notas(texto, |v| v > agora);
    let nova = numero(&n.versao).ok_or("aviso de versão ilegível")?;
    if nova <= agora { return Ok(None); }
    if n.sha.len() != 64 || !n.sha.bytes().all(|c| c.is_ascii_hexdigit()) || !(100_000..60_000_000).contains(&n.bytes) { return Err("aviso de versão incompleto".into()); }
    Ok(Some(n))
}

struct Alca(*mut core::ffi::c_void);
impl Drop for Alca { fn drop(&mut self) { unsafe { let _ = WinHttpCloseHandle(self.0); } } }
fn abre(h: *mut core::ffi::c_void) -> Res<Alca> { if h.is_null() { Err("Sem conexão com a internet".into()) } else { Ok(Alca(h)) } }

/// Baixa um arquivo do site, sempre por HTTPS. `teto` impede que uma resposta errada encha a memória.
fn baixa(nome: &str, teto: usize, prog: impl Fn(usize)) -> Res<Vec<u8>> { match pede(SITE, nome, None, teto, prog)? { (200, b) => Ok(b), (st, _) => Err(format!("O site respondeu com erro {st}")) } }
/// Um GET em `dono`, sempre por HTTPS: devolve o código e o corpo. Com `cab` (cabeçalhos, que podem levar uma chave), nunca segue redirecionamento.
pub fn pede(dono: &str, nome: &str, cab: Option<&str>, teto: usize, prog: impl Fn(usize)) -> Res<(u32, Vec<u8>)> { unsafe {
    // nos ensaios (GOTA_TESTE), GOTA_ORIGEM=porta troca o site por um servidor local
    let local = std::env::var("GOTA_TESTE").and(std::env::var("GOTA_ORIGEM")).ok().and_then(|p| p.parse::<u16>().ok());
    let (dono, porta, modo) = match local { Some(p) => ("localhost", p, WINHTTP_FLAG_REFRESH), None => (dono, 443, WINHTTP_FLAG_REFRESH | WINHTTP_FLAG_SECURE) };
    let rede = |_| "Sem conexão com a internet".to_string();
    let s = abre(WinHttpOpen(&HSTRING::from(format!("Gota/{VERSAO}")), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
    let _ = WinHttpSetTimeouts(s.0, 8000, 8000, 15000, 15000);
    let c = abre(WinHttpConnect(s.0, &HSTRING::from(dono), porta, 0))?;
    let r = abre(WinHttpOpenRequest(c.0, w!("GET"), &HSTRING::from(format!("/{nome}")), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), modo))?;
    let cab: Option<Vec<u16>> = cab.map(|c| c.encode_utf16().collect()); if cab.is_some() { let _ = WinHttpSetOption(Some(r.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes())); }
    WinHttpSendRequest(r.0, cab.as_deref(), None, 0, 0, 0).map_err(rede)?; WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(rede)?;
    let (mut st, mut n) = (0u32, 4u32); WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut st as *mut _ as _), &mut n, std::ptr::null_mut()).map_err(rede)?;
    let mut tudo = Vec::new(); let mut b = vec![0u8; 32768];
    loop {
        let mut n = 0u32; WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n).map_err(|_| "A conexão caiu no meio".to_string())?;
        if n == 0 { return Ok((st, tudo)); }
        tudo.extend_from_slice(&b[..n as usize]); prog(tudo.len()); if tudo.len() > teto { return Err("O arquivo veio maior que o esperado".into()); }
    }
} }
fn sha256(d: &[u8]) -> String { let mut h = [0u8; 32]; if unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, d, &mut h) }.is_err() { return String::new(); } h.iter().map(|b| format!("{b:02x}")).collect() }

static ACHADO: Mutex<Option<Res<Option<Nova>>>> = Mutex::new(None);
/// Consulta o site em segundo plano; a resposta chega em `msg` como WM_NOVA (wParam 1 = pedido pelo usuário).
pub fn procura(msg: HWND, manual: bool) {
    let h = msg.0 as isize;
    std::thread::spawn(move || {
        let r = baixa("versao.txt", 200_000, |_| ()).and_then(|b| le(&String::from_utf8_lossy(&b), VERSAO));
        *ACHADO.lock().unwrap() = Some(r); unsafe { let _ = PostMessageW(Some(HWND(h as _)), WM_NOVA, WPARAM(manual as usize), LPARAM(0)); }
    });
}
pub fn resposta() -> Option<Res<Option<Nova>>> { ACHADO.lock().unwrap().take() }
/// Jogo ou apresentação em tela cheia: o aviso espera.
/// O estado QUNS_BUSY do Windows não serve: com um dock ou overlay do tamanho da tela aberto, ele nunca sai de "ocupado".
pub fn ocupado() -> bool { unsafe {
    if SHQueryUserNotificationState().is_ok_and(|s| matches!(s, QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)) { return true; }
    let h = GetForegroundWindow(); if h.is_invalid() || matches!(crate::fundo::classe(h).as_str(), "Progman" | "WorkerW") || GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 { return false; }
    let (mut r, mut m) = (RECT::default(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }); let _ = GetWindowRect(h, &mut r); let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m); let t = m.rcMonitor;
    r.left <= t.left && r.top <= t.top && r.right >= t.right && r.bottom >= t.bottom
} }

/// Abre no navegador o formulário de bug, já com a versão e o básico do PC. Vai depois do #, que o navegador não manda ao site:
/// a pessoa vê a lista na página e pode desligar antes de enviar.
pub fn relata(tema: u8) { unsafe {
    let mut b = [0u16; 16]; let mut n = size_of_val(&b) as u32;
    let _ = RegGetValueW(HKEY_LOCAL_MACHINE, w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"), w!("CurrentBuild"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n));
    let win = String::from_utf16_lossy(&b); let win = win.trim_end_matches('\0');
    let u = endereco(win, tema, &crate::sensores::placa(), GetSystemMetrics(SM_CMONITORS));
    if std::env::var_os("GOTA_TESTE").is_some() { eprintln!("relato: {u}"); return; }
    ShellExecuteW(None, w!("open"), &HSTRING::from(u), None, None, SW_SHOWNORMAL);
} }
fn endereco(win: &str, tema: u8, video: &str, telas: i32) -> String {
    let cod = |t: &str| t.bytes().map(|c| if c.is_ascii_alphanumeric() || b"-._".contains(&c) { (c as char).to_string() } else { format!("%{c:02X}") }).collect::<String>();
    format!("https://{SITE}/relatar#versao={VERSAO}&windows={}&tema={}&video={}&telas={telas}", cod(win), cod(crate::config::NOMES_TEMA[tema as usize]), cod(video))
}

static BAIXADO: AtomicU32 = AtomicU32::new(0);
static FIM: Mutex<Option<Res<()>>> = Mutex::new(None);
fn baixador(n: &Nova) -> std::path::PathBuf { std::env::temp_dir().join(format!("Gota-Instalador-{}.exe", n.versao)) }
/// Apaga o instalador que trouxe esta versão.
pub fn faxina() { std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_secs(8)); let _ = std::fs::remove_file(baixador(&Nova { versao: VERSAO.into(), ..Default::default() })); }); }
fn atualiza(n: Nova, h: isize) {
    BAIXADO.store(0, Relaxed);
    std::thread::spawn(move || {
        let r = (|| -> Res<()> {
            let d = baixa(ARQUIVO, n.bytes, |b| BAIXADO.store(b as u32, Relaxed))?;
            if d.len() != n.bytes || !d.starts_with(b"MZ") || sha256(&d) != n.sha { return Err("O arquivo baixado não confere, nada foi trocado".into()); }
            let arq = baixador(&n); std::fs::write(&arq, &d).map_err(|e| format!("Não deu para salvar: {e}"))?;
            // fora da pasta de instalação (cópia solta), abre o instalador normal em vez de trocar sozinho
            let mut c = std::process::Command::new(&arq); if instalador::instalado() { c.arg("--atualizar"); } c.spawn().map_err(|e| format!("Não deu para abrir o instalador: {e}"))?; Ok(())
        })();
        *FIM.lock().unwrap() = Some(r); unsafe { let _ = PostMessageW(Some(HWND(h as _)), WM_BAIXOU, WPARAM(0), LPARAM(0)); }
    });
}

// ------------------------------------------------------------------ a janela

#[derive(Clone, PartialEq, Debug)]
pub enum Fase { Procurando, Nova(Nova), Baixando(Nova), EmDia, /** O que mudou; `true` logo depois de atualizar. */ Log(bool, Vec<String>), Erro(String, Option<Nova>) }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Alvo { Fechar, Botao, Pular }
struct Aviso { pele: Pele, hwnd: HWND, fase: Fase, linhas: Vec<(String, bool)>, alt: f32, fundo: Pincel, e: f32, prog: Mola, entra: Mola, aperto: Mola, apertado: Option<Alvo>, sobre: Option<Alvo>, ult: Instant, vida: f32, andando: bool, mudo: bool, tela: Tela }
static mut V: *mut Aviso = std::ptr::null_mut();

/// Quebra o texto em linhas que cabem em `larg`.
fn quebra(t: &str, tam: f32, larg: f32, placa: bool) -> Vec<String> {
    let mut v: Vec<String> = vec![]; let mut l = String::new();
    for p in t.split_whitespace() { let c = if l.is_empty() { p.to_string() } else { format!("{l} {p}") }; if !l.is_empty() && mascara(&c, tam, Normal, 0.0, false, placa).1 > larg { v.push(std::mem::replace(&mut l, p.to_string())); } else { l = c; } }
    if !l.is_empty() { v.push(l); } v
}
const MAX_LINHAS: usize = 9;
/// Altura do aviso mais alto, com a lista cheia.
const MAX_ALT: f32 = 390.0 + MAX_LINHAS as f32 * 22.0;
impl Aviso {
    fn novo(fase: Fase, e: f32, mudo: bool, tela: Tela) -> Self {
        let m = |x, r| Mola::nova(x, r, 1.0);
        let mut a = Self { pele: crate::app().map_or(Pele::de(&crate::config::Config::padrao()), |a| Pele::de(&a.cfg)), hwnd: HWND::default(), fase: Fase::EmDia, linhas: vec![], alt: 0.0, fundo: Pincel::novo(1.0, 1.0, 1.0), e, prog: m(0.0, 0.35), entra: m(0.0, 0.42), aperto: m(0.0, 0.22), apertado: None, sobre: None, ult: Instant::now(), vida: 0.0, andando: false, mudo, tela };
        a.entra.alvo = 1.0; a.troca(fase); a
    }
    fn troca(&mut self, f: Fase) {
        let carro = self.pele.carro(); self.linhas = match &f { Fase::Nova(Nova { notas, .. }) | Fase::Baixando(Nova { notas, .. }) | Fase::Log(_, notas) => {
            let mut v: Vec<(String, bool)> = notas.iter().flat_map(|t| quebra(t, if carro { 15.75 } else { 15.0 }, L - 90.0, carro).into_iter().enumerate().map(|(i, l)| (l, i == 0))).collect();
            if v.len() > MAX_LINHAS { v.truncate(MAX_LINHAS - 1); v.push(("e outras melhorias".into(), true)); } v
        } _ => vec![] };
        let alt = if self.linhas.is_empty() { 332.0 } else { (if matches!(f, Fase::Log(..)) { 346.0 } else { 390.0 }) + self.linhas.len() as f32 * 22.0 } + if matches!(f, Fase::Nova(_) | Fase::Baixando(_)) && self.linhas.is_empty() { 50.0 } else { 0.0 };
        // no Vista e no 98 os botões ficam lado a lado no rodapé, e a janela é mais baixa
        let alt = if self.pele.preta() { alt } else { if self.linhas.is_empty() { 306.0 } else { 324.0 + self.linhas.len() as f32 * 22.0 } }; let novo = crate::app().map_or(self.pele, |a| Pele::de(&a.cfg));
        if novo != self.pele { self.pele = novo; self.alt = 0.0; return self.troca(f); }
        if alt != self.alt { self.alt = alt; self.fundo = if self.pele.carro() { self.pele.peca(L, alt, self.e) } else if self.pele.preta() { placa(self.e, alt) } else { self.moldura(alt) }; }
        self.vida = 0.0; self.fase = f;
    }
    /// A janela do tema com o desenho da gota num quadro, no alto.
    fn moldura(&self, alt: f32) -> Pincel {
        let (e, w) = (self.e, Pele::velha(&self.pele)); let mut p = self.pele.janela(L, alt, e, "Atualização do Gota", alt - 56.0); let arte = placa(e, 480.0); let (x, y, l, a) = if w { (14.0, 34.0, L - 28.0, 142.0) } else { (8.0, 32.0, L - 16.0, 146.0) };
        if w { crate::retro::campo(&mut p, x - 2.0, y - 2.0, l + 4.0, a + 4.0, 0); }
        let q = crate::retro::r(&p, x, y, l, a); let sobe = (6.0 * e) as i32; for j in q[1]..q[3] { for i in q[0]..q[2] { let k = ((j - q[1] + (28.0 * e) as i32 - sobe) as usize * arte.w + i as usize) * 4; let c = &arte.px[k..k + 4]; p.poe(i, j, [c[2] as f32 / 255.0, c[1] as f32 / 255.0, c[0] as f32 / 255.0, 1.0], 1.0); } }
        if w { crate::retro::trama(&mut p, q); } p
    }
    /// Áreas do botão principal e do "Pular".
    fn botoes(&self) -> ([f32; 4], [f32; 4]) {
        let dois = matches!(self.fase, Fase::Nova(_) | Fase::Baixando(_)); let a = self.alt;
        if !self.pele.preta() { return if dois { ([L - 300.0, a - 45.0, 136.0, 30.0], [L - 156.0, a - 45.0, 136.0, 30.0]) } else { ([L - 156.0, a - 45.0, 136.0, 30.0], [0.0; 4]) }; }
        if dois { ([32.0, a - 118.0, L - 64.0, 50.0], [32.0, a - 60.0, L - 64.0, 42.0]) } else { ([32.0, a - 74.0, L - 64.0, 50.0], [0.0; 4]) }
    }
    fn alvo(&self, x: f32, y: f32) -> Option<Alvo> {
        let em = |r: [f32; 4]| x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3]; let (b1, b2) = self.botoes();
        if em(self.pele.area_fechar(L, 36.0)) { return Some(Alvo::Fechar); }
        if !matches!(self.fase, Fase::Procurando | Fase::Baixando(_)) && em(b1) { return Some(Alvo::Botao); }
        if matches!(self.fase, Fase::Nova(_)) && em(b2) { return Some(Alvo::Pular); } None
    }
    /// Avança as molas; devolve se ainda há o que animar.
    fn passo(&mut self) -> bool {
        let dt = self.ult.elapsed().as_secs_f32().min(0.05); self.ult = Instant::now(); self.vida += dt;
        if let Fase::Baixando(n) = &self.fase { self.prog.alvo = BAIXADO.load(Relaxed) as f32 / n.bytes.max(1) as f32; }
        let mut anda = matches!(self.fase, Fase::Baixando(_) | Fase::Procurando); for m in [&mut self.prog, &mut self.entra, &mut self.aperto] { m.passo(dt); anda |= !m.parada(); } anda
    }
    fn desenha(&self) -> Pincel {
        let mut p = self.fundo.clone(); let pl = self.pele; let (forte, suave) = (pl.texto(), pl.suave()); pl.fechar(&mut p, L, 36.0, self.sobre == Some(Alvo::Fechar), self.apertado == Some(Alvo::Fechar));
        if pl.carro() {      // um conta-giros no lugar da gota: ele mostra o andamento
            let c = crate::app().map_or_else(|| { let mut c = crate::config::Config::padrao(); c.tema = crate::config::PAINEL; c }, |a| a.cfg.clone()); let v = match &self.fase { Fase::Baixando(_) => self.prog.x.clamp(0.0, 1.0), Fase::Procurando => 0.10 + 0.55 * ((self.vida * 2.6).sin() * 0.5 + 0.5), Fase::Erro(..) => 0.0, _ => 0.72 } * self.entra.x.clamp(0.0, 1.0);
            crate::carro::giros(&mut p, L / 2.0, 98.0, 76.0, &c, if let Fase::Nova(n) | Fase::Baixando(n) = &self.fase { &n.versao } else { VERSAO }, "GOTA", Some(v));
        }
        let (tit, sub) = match &self.fase {
            Fase::Procurando => ("Procurando".into(), "Vendo se saiu versão nova".into()), Fase::EmDia => ("Tudo em dia".into(), format!("O Gota {VERSAO} é a versão mais nova")),
            Fase::Nova(n) => (format!("Gota {}", n.versao), format!("Versão nova. Você está na {VERSAO}")), Fase::Baixando(n) => (format!("Gota {}", n.versao), "O app reabre sozinho quando terminar".into()),
            Fase::Log(true, _) => ("Atualizado".into(), format!("O que há de novo no Gota {VERSAO}")), Fase::Log(..) => ("Novidades".into(), format!("O que mudou no Gota {VERSAO}")), Fase::Erro(m, _) => ("Não deu certo".into(), m.clone()) };
        pl.escreve(&mut p, &tit, L / 2.0, 208.0, 32.0, Forte, Meio, forte, L - 40.0); pl.escreve(&mut p, &sub, L / 2.0, 233.0, 15.0, Normal, Meio, suave, L - 48.0);
        for (i, (t, novo)) in self.linhas.iter().enumerate() { let y = 272.0 + i as f32 * 22.0; if *novo { p.circulo(41.0, y - 5.0, 2.6, forte); } pl.escreve(&mut p, t, 56.0, y, 15.0, Normal, Esq, forte, 0.0); }
        let (b1, b2) = self.botoes(); let q = |a: Alvo| (self.sobre == Some(a)) as u8 as f32; let k = |a: Alvo| if self.apertado == Some(a) { self.aperto.x } else { 0.0 };
        match &self.fase {
            Fase::Baixando(_) => { let v = self.prog.x.clamp(0.0, 1.0); let t = if v < 0.995 { format!("Baixando {:.0}%", v * 100.0) } else { "Instalando".into() };
                if pl.preta() { p.texto(&t, L / 2.0, b1[1] + 24.0, 15.0, Semi, Meio, forte, 0.0); pl.progresso(&mut p, 32.0, b1[1] + 46.0, L - 64.0, 0.0, v); } else { pl.escreve(&mut p, &t, 24.0, b1[1] + 20.0, 13.5, Normal, Esq, forte, 0.0); pl.progresso(&mut p, 150.0, b1[1] + 8.0, L - 174.0, 0.0, v); } }
            Fase::Procurando => { let c = (self.vida * 2.2).sin() * 0.5 + 0.5; let w = 90.0 / (L - 64.0); let y = if pl.preta() { b1[1] + 22.0 } else { b1[1] + 8.0 }; pl.progresso(&mut p, 32.0, y, L - 64.0, (1.0 - w) * c, (1.0 - w) * c + w); }
            f => {
                pl.botao(&mut p, b1, match f { Fase::Nova(_) => "Atualizar agora", Fase::Erro(..) => "Tentar de novo", _ => "Fechar" }, 17.0, q(Alvo::Botao), k(Alvo::Botao), true);
                if matches!(f, Fase::Nova(_)) { pl.botao(&mut p, b2, "Pular esta versão", 15.0, q(Alvo::Pular), k(Alvo::Pular), false); }
            }
        }
        let k = self.entra.x.clamp(0.0, 1.0); if k < 0.998 { let k = (k * 256.0) as u32; for v in &mut p.px { *v = (*v as u32 * k >> 8) as u8; } } p
    }
    /// Canto de baixo à direita, acima da barra de tarefas; entra subindo um pouco.
    unsafe fn lugar(&self) {
        let a = self.tela.trab;
        let (w, h, m) = ((L * self.e).round() as i32, (self.alt * self.e).round() as i32, (18.0 * self.e) as i32); let (x, y) = if self.mudo { (-20000, 0) } else { (a.right - w - m, a.bottom - h - m + ((1.0 - self.entra.x) * 26.0 * self.e) as i32) };
        let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_NOOWNERZORDER);
    }
    unsafe fn acorda(&mut self) { if !self.andando { self.andando = true; self.ult = Instant::now(); SetTimer(Some(self.hwnd), 1, 16, None); } }
}
unsafe fn aciona(j: &mut Aviso, a: Alvo) {
    let h = j.hwnd;
    match (a, j.fase.clone()) {
        (Alvo::Botao, Fase::Nova(n)) | (Alvo::Botao, Fase::Erro(_, Some(n))) => { j.prog.fixa(0.0); atualiza(n.clone(), h.0 as isize); j.troca(Fase::Baixando(n)); j.lugar(); }
        (Alvo::Botao, Fase::Erro(_, None)) => { j.troca(Fase::Procurando); j.lugar(); if let Some(a) = crate::app() { procura(a.msg, true); } }
        (Alvo::Pular, Fase::Nova(n)) => { if let Some(a) = crate::app() { a.cfg.pula = n.versao; a.guarda(); } let _ = DestroyWindow(h); }
        _ => { let _ = DestroyWindow(h); }
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    let Some(j) = V.as_mut() else { return DefWindowProcW(h, m, wp, l) };
    let ponto = |v: isize| ((v & 0xffff) as i16 as i32, ((v >> 16) & 0xffff) as i16 as i32); let xy = || { let p = ponto(l.0); (p.0 as f32 / j.e, p.1 as f32 / j.e) };
    match m {
        WM_TIMER => { let anda = j.passo(); if j.entra.x < 0.999 { j.lugar(); } mostra(h, &j.desenha()); if !anda { j.andando = false; let _ = KillTimer(Some(h), 1); } }
        WM_NCHITTEST => { let p = ponto(l.0); let mut p = POINT { x: p.0, y: p.1 }; let _ = ScreenToClient(h, &mut p); return LRESULT(if j.alvo(p.x as f32 / j.e, p.y as f32 / j.e).is_some() { HTCLIENT } else { HTCAPTION } as isize); }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_SETCURSOR => { SetCursor(LoadCursorW(None, IDC_ARROW).ok()); return LRESULT(1); }
        WM_MOUSEMOVE => { let (x, y) = xy(); let s = j.alvo(x, y); if s != j.sobre { j.sobre = s; j.acorda(); } let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); }
        0x02A3 => { j.sobre = None; j.acorda(); }
        WM_LBUTTONDOWN => { let (x, y) = xy(); j.apertado = j.alvo(x, y); j.aperto.alvo = 1.0; if !j.mudo { SetCapture(h); } j.acorda(); }
        WM_LBUTTONUP => { let _ = ReleaseCapture(); let (x, y) = xy(); j.aperto.alvo = 0.0; j.acorda(); if let Some(a) = j.apertado { if j.alvo(x, y) == Some(a) { aciona(j, a); } } }
        WM_BAIXOU => { let r = FIM.lock().unwrap().take(); match (r, j.fase.clone()) {
            (Some(Ok(())), _) => PostQuitMessage(0),        // o instalador assume daqui e reabre o Gota
            (Some(Err(t)), Fase::Baixando(n)) => { j.troca(Fase::Erro(t, Some(n))); j.lugar(); j.acorda(); } _ => {} } }
        WM_CLOSE => { let _ = DestroyWindow(h); }
        WM_DESTROY => { let _ = KillTimer(Some(h), 1); drop(Box::from_raw(std::mem::replace(&mut *std::ptr::addr_of_mut!(V), std::ptr::null_mut()))); }
        _ => return DefWindowProcW(h, m, wp, l),
    }
    LRESULT(0)
}
/// O tema mudou com o aviso aberto: ele troca de cara junto.
pub fn veste() { unsafe { if let Some(j) = V.as_mut() { j.troca(j.fase.clone()); j.lugar(); mostra(j.hwnd, &j.desenha()); } } }
pub fn aberta() -> Option<Fase> { unsafe { V.as_ref().map(|j| j.fase.clone()) } }
/// Mostra (ou atualiza) o aviso sem roubar o foco de quem está usando o PC.
pub fn mostra_aviso(f: Fase, mudo: bool) { unsafe {
    // quem pediu vê a resposta no monitor em que clicou; o aviso que vem sozinho fica no principal
    let t = if !mudo && matches!(f, Fase::Procurando | Fase::Log(false, _)) { Some(tela::do_mouse()) } else { None };
    if let Some(j) = V.as_mut() { if !matches!(j.fase, Fase::Baixando(_)) { if let Some(t) = t { j.tela = t; let e = t.janela(MAX_ALT); if e != j.e { j.e = e; j.alt = 0.0; } } j.troca(f); j.lugar(); mostra(j.hwnd, &j.desenha()); j.acorda(); } return; }
    let Ok(inst) = GetModuleHandleW(None).map(HINSTANCE::from) else { return };
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: w!("GotaAviso"), ..Default::default() });
    let t = t.unwrap_or_else(tela::principal); let mut j = Box::new(Aviso::novo(f, t.janela(MAX_ALT), mudo, t));
    let Ok(h) = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("GotaAviso"), w!("Atualização do Gota"), WS_POPUP, -20000, 0, 10, 10, None, None, Some(inst), None) else { return };
    j.hwnd = h; j.lugar(); mostra(h, &j.desenha()); V = Box::into_raw(j); let _ = ShowWindow(h, SW_SHOWNOACTIVATE); if let Some(j) = V.as_mut() { j.acorda(); }
} }

/// Grava cada tela do aviso em BMP, sem abrir janela, e confere as regras de versão.
pub fn fotos(pasta: &str) {
    let t = "versao=1.10.0\nsha256=".to_string() + &"a".repeat(64) + "\nbytes=900000\n[1.10.0]\n- Widget de clima, com previsão para os próximos dias\n- Os cantos agora vão até o formato de pílula\n[1.9.0]\n- O player mostra a letra da música\n[1.0.0]\n- Primeira versão\n";
    let n = le(&t, "1.2.0").unwrap().unwrap(); assert_eq!(n.notas.len(), 3); assert_eq!(le(&t, "1.9.0").unwrap().unwrap().notas.len(), 2);
    assert_eq!(le(&t, "1.10.0"), Ok(None)); assert_eq!(le(&t, "1.11.0"), Ok(None)); assert!(le("<html>404</html>", "1.0.0").is_err()); assert!(le("versao=2.0.0\nbytes=900000\nsha256=curto", "1.0.0").is_err()); assert!(le("versao=2.0\n", "1.0.0").is_err());
    assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    for (k, f) in [("nova", Fase::Nova(n.clone())), ("baixando", Fase::Baixando(n.clone())), ("procurando", Fase::Procurando), ("emdia", Fase::EmDia), ("feita", log(Some("1.0.0"))), ("log", log(None)), ("erro", Fase::Erro("Sem conexão com a internet".into(), None))] {
        for t in 0..crate::config::NT as u8 { let mut c = crate::config::Config::padrao(); c.tema = t; let mut j = Aviso::novo(Fase::EmDia, 1.0, true, tela::principal()); j.pele = Pele::de(&c); j.alt = 0.0; j.troca(f.clone()); j.entra.fixa(1.0); j.prog.fixa(0.62); j.vida = 0.4; let _ = std::fs::write(format!("{pasta}/aviso_{k}_{t}.bmp"), bmp(&j.desenha())); }
    }
    assert!(!notas(LOG, |v| Some(v) == numero(VERSAO)).is_empty(), "falta a seção desta versão no novidades.txt"); assert_eq!(notas(&t, |v| v < (1, 9, 0)), ["Primeira versão"]);
    assert!(endereco("22631", crate::config::VISTA, "AMD Radeon(TM) & Cia", 2).ends_with("&windows=22631&tema=Windows%20Vista&video=AMD%20Radeon%28TM%29%20%26%20Cia&telas=2"));
    println!("regras de versão ok");
}
