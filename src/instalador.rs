//! Instalador e desinstalador, no próprio executável do Gota. Instala só para o usuário atual, sem pedir administrador.
use crate::config::{tema_de, Config, LIQUID, PAINEL, NOMES_CURTOS, NT, TEMAS, VISTA, W98};
use crate::fisica::{Bolhas, Mola};
use crate::pincel::{ret, rgb, Lado::*, Peso::*, Pincel};
use crate::ui::*;
use std::path::{Path, PathBuf};
use std::time::Instant;
use windows::core::{w, Interface, GUID, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::{Com::*, LibraryLoader::GetModuleHandleW, Registry::*};
use windows::Win32::UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*};

type Res<T> = std::result::Result<T, String>;
fn txt<E: std::fmt::Display>(o: &str) -> impl Fn(E) -> String + '_ { move |e| format!("{o}: {e}") }

// ------------------------------------------------------------------ o trabalho

struct Locais { destino: PathBuf, menu: PathBuf, mesa: PathBuf, reg: String }
impl Locais {
    fn acha() -> Res<Self> {
        // GOTA_TESTE=<pasta> desvia tudo (arquivos, atalhos e registro) para testar sem tocar no sistema
        if let Some(t) = std::env::var_os("GOTA_TESTE") { let t = PathBuf::from(t); let p = |s: &str| { let d = t.join(s); let _ = std::fs::create_dir_all(&d); d };
            return Ok(Self { destino: p("programa"), menu: p("menu"), mesa: p("mesa"), reg: "Software\\GotaTeste".into() }); }
        let pasta = |id: &GUID| unsafe { SHGetKnownFolderPath(id, KF_FLAG_CREATE, None).map(|p| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); PathBuf::from(s) }).map_err(txt("Pasta do Windows não encontrada")) };
        Ok(Self { destino: pasta(&FOLDERID_UserProgramFiles)?.join("Gota"), menu: pasta(&FOLDERID_Programs)?, mesa: pasta(&FOLDERID_Desktop)?, reg: "Software\\Microsoft\\Windows\\CurrentVersion".into() })
    }
    fn exe(&self) -> PathBuf { self.destino.join("Gota.exe") }
}
fn fecha_rodando() { unsafe {
    for _ in 0..50 {
        let Ok(h) = FindWindowW(w!("GotaMsg"), w!("Gota")) else { return };
        let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); std::thread::sleep(std::time::Duration::from_millis(100));
    }
} }
fn grava_reg(chave: &str, nome: &str, v: &str) -> Res<()> { unsafe {
    let d: Vec<u16> = v.encode_utf16().chain([0]).collect();
    RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(chave), &HSTRING::from(nome), REG_SZ.0, Some(d.as_ptr() as _), d.len() as u32 * 2).ok().map_err(txt("Registro do Windows"))
} }
fn atalho(em: &Path, exe: &Path) -> Res<()> { unsafe {
    let f = || -> windows::core::Result<()> {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(exe))?; l.SetIconLocation(&HSTRING::from(exe), 0)?; l.SetDescription(w!("Widgets de vidro para a área de trabalho"))?;
        if let Some(p) = exe.parent() { l.SetWorkingDirectory(&HSTRING::from(p))?; }
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(em), true)
    };
    f().map_err(txt("Não deu para criar o atalho"))
} }

pub struct Escolhas { pub tema: u8, pub auto: bool, pub mesa: bool }

/// O Gota em execução é o instalado (e não uma cópia solta)?
pub fn instalado() -> bool { let real = |p: PathBuf| std::fs::canonicalize(p).ok(); Locais::acha().ok().and_then(|l| real(l.exe())).is_some_and(|e| std::env::current_exe().ok().and_then(real) == Some(e)) }
/// Se já havia outra versão instalada, o aviso para o Gota abrir mostrando o que mudou desde ela.
unsafe fn anterior(l: &Locais) -> Option<String> {
    let mut b = [0u16; 32]; let mut n = size_of_val(&b) as u32; if !l.exe().exists() { return None; }
    RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(format!("{}\\Uninstall\\Gota", l.reg)), w!("DisplayVersion"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)).ok().ok()?;
    let v = String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]); (v != env!("CARGO_PKG_VERSION")).then(|| format!("--atualizado={v}"))
}
/// O tema em uso na versão já instalada.
fn tema_atual(l: &Locais) -> u8 { std::fs::read_to_string(l.destino.join("gota.cfg")).ok().and_then(|c| c.lines().find_map(|x| x.strip_prefix("tema=").map(|t| tema_de(t.trim())))).unwrap_or(LIQUID) }
/// Troca a versão instalada por esta, mantendo tema, atalhos e início com o Windows. Se falhar, reabre a antiga.
pub fn atualiza() -> Res<()> { unsafe {
    let l = Locais::acha()?; let antes = anterior(&l); let tema = tema_atual(&l);
    let auto = RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(format!("{}\\Run", l.reg)), w!("Gota"), RRF_RT_REG_SZ, None, None, None).is_ok();
    let r = instala(&Escolhas { tema, auto, mesa: l.mesa.join("Gota.lnk").exists() }); let teste = std::env::var_os("GOTA_TESTE").is_some();
    if r.is_err() || teste { let _ = std::process::Command::new(l.exe()).arg("--reinicio").args(antes.filter(|_| r.is_ok())).current_dir(&l.destino).spawn(); }
    r
} }
pub fn instala(o: &Escolhas) -> Res<()> { unsafe {
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let l = Locais::acha()?; let teste = std::env::var_os("GOTA_TESTE").is_some(); let antes = anterior(&l);
    if !teste { fecha_rodando(); }
    std::fs::create_dir_all(&l.destino).map_err(txt("Não deu para criar a pasta do Gota"))?;
    let eu = std::env::current_exe().map_err(txt("Executável"))?; let exe = l.exe();
    // copia ao lado e só então troca: se faltar espaço ou luz no meio, a versão antiga continua inteira
    let novo = l.destino.join("Gota.novo"); if eu != exe { std::fs::copy(&eu, &novo).map_err(|e| { let _ = std::fs::remove_file(&novo); txt("Não deu para copiar o Gota")(e) })?;
        // o antigo pode levar um instante para soltar o arquivo
        let mut r = std::fs::rename(&novo, &exe); for _ in 0..40 { if r.is_ok() { break; } std::thread::sleep(std::time::Duration::from_millis(150)); r = std::fs::rename(&novo, &exe); }
        r.map_err(|e| { let _ = std::fs::remove_file(&novo); txt("Não deu para trocar o Gota")(e) })?; }
    // reinstalar mantém posições e ajustes; só o tema escolhido agora muda
    let cfg = l.destino.join("gota.cfg"); let antigo = std::fs::read_to_string(&cfg).unwrap_or_default();
    let novo: String = std::iter::once(format!("tema={}", TEMAS[o.tema as usize])).chain(antigo.lines().filter(|x| !x.starts_with("tema=")).map(str::to_string)).collect::<Vec<_>>().join("\n") + "\n";
    std::fs::write(&cfg, novo).map_err(txt("Não deu para gravar os ajustes"))?;
    atalho(&l.menu.join("Gota.lnk"), &exe)?;
    let mesa = l.mesa.join("Gota.lnk"); if o.mesa { atalho(&mesa, &exe)?; } else { let _ = std::fs::remove_file(&mesa); }
    let e = exe.display().to_string(); let run = format!("{}\\Run", l.reg);
    if o.auto { grava_reg(&run, "Gota", &format!("\"{e}\""))?; } else { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(run), w!("Gota")); }
    let u = format!("{}\\Uninstall\\Gota", l.reg);
    for (n, v) in [("DisplayName", "Gota"), ("DisplayVersion", env!("CARGO_PKG_VERSION")), ("Publisher", "Gota"), ("DisplayIcon", &e), ("InstallLocation", &l.destino.display().to_string()), ("UninstallString", &format!("\"{e}\" --desinstalar"))] { grava_reg(&u, n, v)?; }
    let kb = (std::fs::metadata(&exe).map(|m| m.len()).unwrap_or(0) / 1024) as u32;
    for (n, v) in [("EstimatedSize", kb), ("NoModify", 1), ("NoRepair", 1)] { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(&u), &HSTRING::from(n), REG_DWORD.0, Some(&v as *const u32 as _), 4); }
    if !teste { std::process::Command::new(&exe).arg("--reinicio").args(antes).current_dir(&l.destino).spawn().map_err(txt("Instalado, mas não abriu"))?; }
    Ok(())
} }

pub fn desinstala() -> Res<()> { unsafe {
    let l = Locais::acha()?; if std::env::var_os("GOTA_TESTE").is_none() { fecha_rodando(); }
    for a in [l.menu.join("Gota.lnk"), l.mesa.join("Gota.lnk"), l.destino.join("gota.cfg")] { let _ = std::fs::remove_file(a); }
    let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(format!("{}\\Run", l.reg)), w!("Gota"));
    let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(format!("{}\\Uninstall\\Gota", l.reg)));
    // um exe não apaga a si mesmo enquanto roda, mas pode ser movido: vai para a pasta temporária, que o Windows limpa
    let exe = l.exe();
    if exe.exists() && std::fs::remove_file(&exe).is_err() { std::fs::rename(&exe, std::env::temp_dir().join(format!("gota-removido-{}.tmp", std::process::id()))).map_err(txt("Não deu para remover o Gota"))?; }
    crate::ia::tira_chave();
    let _ = std::fs::remove_dir(&l.destino);        // só apaga a pasta se estiver vazia
    Ok(())
} }

// ------------------------------------------------------------------ a janela

pub const L: f32 = 440.0;
const A: f32 = 548.0;
const RAIO: f32 = 34.0;
#[derive(Clone, Copy, PartialEq, Debug)]
enum Alvo { Fechar, Tema(u8), Auto, Mesa, Botao, Segundo }
#[derive(Clone, PartialEq)]
enum Fase { Inicio, Fazendo, Pronto, Erro(String) }

struct Janela { remover: bool, fase: Fase, tema: u8, sel: [Mola; NT], auto: Mola, mesa: Mola, prog: Mola, aperto: Mola, apertado: Option<Alvo>, sobre: Option<Alvo>, bolhas: Bolhas, fundo: Pincel, e: f32, ult: Instant }

/// Cartões de tema: x do primeiro, largura e distância entre eles.
const CARTOES: (f32, f32, f32) = (28.0, 90.0, 98.0);

/// Placa preta: listras no topo que somem para baixo, entortadas por uma gota. Cor, só a do prisma.
pub fn placa(e: f32, alt: f32) -> Pincel {
    let mut p = Pincel::novo(L, alt, e); p.memoria = true; const S: f32 = 104.0; const CY: f32 = 104.0;
    let cena = |x: f32, y: f32, k: f32| { let some = suave(0.95, -0.25, y); let base = 0.066 + 0.03 * suave(0.6, 4.0, y); base + (0.055 + 0.90 * listra(x, y, 0.36, k) - base) * some };
    p.forma_cor(L / 2.0, alt / 2.0, L / 2.0, alt / 2.0, |a, b| {
        let d = ret(a, b, L / 2.0, alt / 2.0, RAIO); let (x, y) = (a / S, (b + alt / 2.0 - CY) / S);
        let g = gota(x, y); let cob = (0.5 - g * S * e).clamp(0.0, 1.0);
        let som = 0.62 * (-(gota(x - 0.035, y - 0.075).max(0.0)) / 0.10).exp(); let foco = 0.45 * (-(((x - 0.16) / 0.20).powi(2) + ((y - 0.70) / 0.07).powi(2))).exp();
        let v = cena(x, y, 0.006); let mut c = [v * (1.0 - som) + foco * som; 3];
        if cob > 0.0 {
            let h = 0.004; let (gx, gy) = (gota(x + h, y) - gota(x - h, y), gota(x, y + h) - gota(x, y - h)); let m = gx.hypot(gy) + 1e-9; let (gx, gy) = (gx / m, gy / m);
            let q = (-g).max(0.0); let w = (-gota(0.0, y)).clamp(0.03, 0.40); let k = (1.0 - q / w).clamp(0.0, 1.0); let altura = (1.0 - k.powi(4)).max(1e-4).powf(0.25);
            let inc = k.powf(2.2) / altura.powi(3).max(0.05); let sn = inc / (1.0 + inc * inc).sqrt(); let prof = w * (1.0 + 0.95 * altura);
            let l = gx * 0.55 + gy * 0.83; let (a1, a2) = ((-l).max(0.0).powi(2), l.max(0.0).powf(2.2)); let f = (q - 0.012) / 0.12;
            let (u, z) = ((x + 0.17) * 0.8776 + (y - 0.06) * 0.4794, ((y - 0.06) * 0.8776 - (x + 0.17) * 0.4794) * 0.5); let br = suave(1.0, 0.55, u.hypot(z) / 0.088);
            for (i, (n, cor)) in [(1.31f32, 0.14f32), (1.42, 0.47), (1.56, 0.80)].into_iter().enumerate() {
                let z = (sn.asin() - (sn / n).asin()).tan() * prof; let mut v = cena(x - gx * z, y - gy * z, 0.012) * 0.93 + 0.05;
                v *= 1.0 - 0.50 * (-q / 0.05).exp() * (1.0 - 0.9 * a2);
                v += (-((f - cor) / 0.21).powi(2)).exp() * (a2 * 0.75 + a1 * 0.12) + (-(q / 0.011).powi(2)).exp() * (0.25 + 0.7 * a2 + 0.6 * a1) + (-q / 0.10).exp() * 0.30 * a2 + br;
                c[i] = c[i] * (1.0 - cob) + v.clamp(0.0, 1.0) * cob;
            }
        }
        moldura(a, b, L / 2.0, alt / 2.0, RAIO, &mut c);
        (d, [c[0], c[1], c[2], 1.0])
    });
    p
}

impl Janela {
    fn nova(remover: bool, e: f32) -> Self {
        let m = |x| Mola::nova(x, 0.32, 0.86);
        Self { remover, fase: Fase::Inicio, tema: LIQUID, sel: std::array::from_fn(|i| m((i == 0) as u8 as f32)), auto: m(1.0), mesa: m(0.0), prog: Mola::nova(0.0, 0.9, 1.0), aperto: Mola::nova(0.0, 0.22, 1.0), apertado: None, sobre: None,
            bolhas: Bolhas::nova(77), fundo: placa(e, A), e, ult: Instant::now() }
    }
    fn escolhe(&mut self, t: u8) { self.tema = t; for (i, m) in self.sel.iter_mut().enumerate() { m.alvo = (i as u8 == t) as u8 as f32; } }
    fn alvo(&self, x: f32, y: f32) -> Option<Alvo> {
        let em = |x0: f32, y0: f32, w: f32, h: f32| x >= x0 && x <= x0 + w && y >= y0 && y <= y0 + h;
        if em(L - 58.0, 14.0, 44.0, 44.0) { return Some(Alvo::Fechar); }
        if self.fase == Fase::Fazendo { return None; }
        if em(32.0, 466.0, L - 64.0, 50.0) { return Some(Alvo::Botao); }
        if self.segundo().is_some() && em(32.0, 408.0, L - 64.0, 48.0) { return Some(Alvo::Segundo); }
        if self.remover || !matches!(self.fase, Fase::Inicio | Fase::Erro(_)) { return None; }
        for i in 0..NT as u8 { if em(CARTOES.0 + CARTOES.2 * i as f32, 252.0, CARTOES.1, 100.0) { return Some(Alvo::Tema(i)); } }
        if em(32.0, 366.0, L - 64.0, 42.0) { return Some(Alvo::Auto); } if em(32.0, 410.0, L - 64.0, 42.0) { return Some(Alvo::Mesa); }
        None
    }
    fn segundo(&self) -> Option<&'static str> { match (&self.fase, self.remover) { (Fase::Inicio, true) => Some("Manter instalado"), (Fase::Pronto, false) => Some("Personalizar agora"), _ => None } }
    fn passo(&mut self) {
        let dt = self.ult.elapsed().as_secs_f32().min(0.05); self.ult = Instant::now();
        for m in [&mut self.auto, &mut self.mesa, &mut self.prog, &mut self.aperto].into_iter().chain(&mut self.sel) { m.passo(dt); }
        let e = self.e; self.bolhas.ambiente(dt, &[(L / 2.0 * e, (A - 60.0) * e, L / 2.0 * e, 30.0 * e, e)]); self.bolhas.passo(dt);
    }
    fn desenha(&self) -> Pincel {
        let e = self.e; let mut p = self.fundo.clone();
        for b in &self.bolhas.v {
            let (x, y, r) = (b.x / e, b.y / e, b.r / e); if r < 0.6 { continue; }
            p.forma_cor(x, y, r, r, |a, c| { let q = a.hypot(c) / r; let l = ((a * 0.55 + c * 0.83) / r).max(0.0); let br = (-((a + r * 0.36).powi(2) + (c + r * 0.42).powi(2)) / (r * r * 0.03)).exp();
                (a.hypot(c) - r, [1.0, 1.0, 1.0, (0.04 + 0.34 * q.powi(6) + 0.30 * l * q.powi(3) + 0.75 * br).min(0.9)]) });
        }
        fechar(&mut p, L - 36.0, 36.0, self.sobre == Some(Alvo::Fechar));
        let (tit, sub) = match (&self.fase, self.remover) {
            (Fase::Inicio, false) => ("Gota".to_string(), "Widgets de vidro na sua área de trabalho".to_string()), (Fase::Inicio, true) => ("Remover o Gota?".into(), "Os widgets e os seus ajustes serão apagados.".into()),
            (Fase::Fazendo, false) => ("Instalando".into(), "Leva só um instante".into()), (Fase::Fazendo, true) => ("Removendo".into(), "Leva só um instante".into()),
            (Fase::Pronto, false) => ("Tudo pronto".into(), "O Gota já está na sua área de trabalho".into()), (Fase::Pronto, true) => ("Gota removido".into(), "Até a próxima!".into()),
            (Fase::Erro(m), _) => ("Não deu certo".into(), m.clone()),
        };
        p.texto(&tit, L / 2.0, 208.0, 32.0, Forte, Meio, BRANCO, L - 40.0); p.texto(&sub, L / 2.0, 233.0, 15.0, Normal, Meio, SUAVE, L - 48.0);
        if !self.remover && matches!(self.fase, Fase::Inicio | Fase::Erro(_)) { for i in 0..NT { self.cartao(&mut p, i); } self.chave(&mut p, 387.0, "Iniciar com o Windows", self.auto.x); self.chave(&mut p, 431.0, "Atalho na área de trabalho", self.mesa.x); }
        if !self.remover && self.fase == Fase::Pronto {
            for (i, t) in ["Arraste os widgets para onde quiser", "Clique neles para soltar bolhas", "Botão direito abre a personalização"].iter().enumerate() {
                let y = 290.0 + i as f32 * 38.0; p.circulo(66.0, y - 5.0, 12.0, rgb(0xffffff, 0.16)); p.texto(&(i + 1).to_string(), 66.0, y, 13.0, Semi, Meio, BRANCO, 0.0); p.texto(t, 92.0, y, 15.0, Normal, Esq, BRANCO, 320.0);
            }
        }
        // botões
        let k = if self.apertado == Some(Alvo::Botao) { self.aperto.x * 3.0 } else { 0.0 }; let (bx, by, bw, bh) = (32.0 + k, 466.0 + k * 0.4, L - 64.0 - 2.0 * k, 50.0 - k * 0.8);
        if self.fase == Fase::Fazendo {
            p.barra(32.0, 488.0, L - 64.0, 6.0, 3.0, rgb(0xffffff, 0.20)); p.barra(32.0, 488.0, ((L - 64.0) * self.prog.x.clamp(0.0, 1.0)).max(6.0), 6.0, 3.0, BRANCO);
        } else {
            let perigo = self.remover && self.fase == Fase::Inicio; let q = (self.sobre == Some(Alvo::Botao)) as u8 as f32;
            p.barra(bx, by, bw, bh, bh / 2.0, if perigo { rgb(0xff453a, 0.92 + 0.08 * q) } else { rgb(0xffffff, 0.92 + 0.08 * q) });
            let r = match (&self.fase, self.remover) { (Fase::Inicio, false) => "Instalar", (Fase::Inicio, true) => "Remover", (Fase::Erro(_), _) => "Tentar de novo", _ => "Concluir" };
            p.texto(r, L / 2.0, 497.0, 17.0, Semi, Meio, if perigo { BRANCO } else { rgb(0x1d1d1f, 1.0) }, 0.0);
            if let Some(t) = self.segundo() { let q = (self.sobre == Some(Alvo::Segundo)) as u8 as f32; p.barra(32.0, 408.0, L - 64.0, 48.0, 24.0, rgb(0xffffff, 0.14 + 0.08 * q)); p.texto(t, L / 2.0, 438.0, 16.0, Semi, Meio, BRANCO, 0.0); }
        }
        // recorta pela forma da placa (bolhas não vazam pela quina)
        for (o, f) in p.px.chunks_mut(4).zip(self.fundo.px.chunks(4)) { let a = f[3] as u32; if a < 255 { for v in o.iter_mut() { *v = (*v as u32 * a / 255) as u8; } o[3] = a as u8; } }
        p
    }
    fn cartao(&self, p: &mut Pincel, i: usize) {
        let x = CARTOES.0 + CARTOES.2 * i as f32; let sel = self.sel[i].x.clamp(0.0, 1.0); let (w, h) = (CARTOES.1, 100.0); let (cx, cy) = (x + w / 2.0, 252.0 + h / 2.0);
        p.barra(x - 3.0, 249.0, w + 6.0, h + 6.0, 21.0, rgb(0xffffff, 0.95 * sel));
        let (gw, gh) = (68.0, 38.0); let dy = 286.0 - cy;
        if i == W98 as usize {      // área de trabalho verde-água e uma janela
            let c = c3(0x008080); p.forma_cor(cx, cy, w / 2.0, h / 2.0, |a, b| (ret(a, b, w / 2.0, h / 2.0, 18.0), [c[0], c[1], c[2], 1.0])); crate::retro::exemplo(p, cx - 36.0, 262.0, 72.0, 50.0, "10:09");
        } else if i == PAINEL as usize {      // um conta-giros aceso no escuro
            p.forma_cor(cx, cy, w / 2.0, h / 2.0, |a, b| { let c = crate::carro::tunel(a, b + 6.0); (ret(a, b, w / 2.0, h / 2.0, 18.0), [c[0], c[1], c[2], 1.0]) }); let mut c = Config::padrao(); c.tema = PAINEL; crate::carro::giros(p, cx, 288.0, 30.0, &c, "", "", Some(0.62));
        } else if i == VISTA as usize {      // céu, colina e uma placa Aero
            let ceu = |a: f32, b: f32| { let c = mix(c3(0x3f86c6), c3(0xcfe6f2), (b / h + 0.55).clamp(0.0, 1.0)); let m = b - 16.0 + 14.0 * (a * 0.022 + 0.6).sin(); if m > 0.0 { mix(c3(0x7fae3e), c3(0x33621d), (m / 46.0).min(1.0)) } else { c } };
            p.forma_cor(cx, cy, w / 2.0, h / 2.0, |a, b| { let c = ceu(a, b); (ret(a, b, w / 2.0, h / 2.0, 18.0), [c[0], c[1], c[2], 1.0]) });
            p.forma_cor(cx, 286.0, gw / 2.0, gh / 2.0, |a, b| { let d = ret(a, b, gw / 2.0, gh / 2.0, 4.0); let v = b / gh + 0.5; let corte = v < 0.46 - 0.10 * (a / gw * 2.0).powi(2);
                let c = if -d < 1.3 { rgb(0xffffff, 0.80) } else if corte { rgb(0xffffff, 0.55 - 0.40 * v) } else { let g = (-((v - 0.88) / 0.22).powi(2)).exp(); [0.05 + 0.25 * g, 0.20 + 0.50 * g, 0.24 + 0.38 * g, 0.66] }; (d, c) });
        } else {        // listras entortadas por uma pílula de vidro
            p.forma_cor(cx, cy, w / 2.0, h / 2.0, |a, b| { let v = 0.055 + 0.90 * listra(a, b, 24.0, 0.5); (ret(a, b, w / 2.0, h / 2.0, 18.0), [v, v, v, 1.0]) });
            p.forma_cor(cx, 286.0, gw / 2.0, gh / 2.0, |a, b| {
                let r = gh / 2.0; let px = a.abs() - gw / 2.0 + r; let (gx, gy) = if px > 0.0 { let q = px.hypot(b).max(1e-3); (px / q * a.signum(), b / q) } else { (0.0, b.signum()) };
                let d = ret(a, b, gw / 2.0, gh / 2.0, r); let t = -d; let k = (1.0 - t / 16.0).clamp(0.0, 1.0); let l = gx * 0.55 + gy * 0.83;
                let c: [f32; 3] = std::array::from_fn(|i| { let z = k.powf(1.8) * [21.0, 24.0, 27.5][i]; (0.055 + 0.90 * listra(a - gx * z, b - gy * z + dy, 24.0, 0.8)) * 0.90 + 0.08 + (-(t / 1.1).powi(2)).exp() * (0.25 + 0.55 * l.abs()) });
                (d, [c[0].min(1.0), c[1].min(1.0), c[2].min(1.0), 1.0]) });
        }
        // rótulo sobre uma faixa escura, para ler em cima de qualquer prévia
        p.forma_cor(cx, 338.0, w / 2.0, 14.0, |a, b| (ret(a, b + 338.0 - cy, w / 2.0, h / 2.0, 18.0).max(-b - 14.0), [0.04, 0.04, 0.045, 0.86]));
        p.texto(NOMES_CURTOS[i], cx, 343.0, 13.5, Semi, Meio, BRANCO, 0.0);
    }
    fn chave(&self, p: &mut Pincel, y: f32, t: &str, v: f32) { p.texto(t, 34.0, y + 5.0, 16.0, Normal, Esq, BRANCO, 300.0); chave(p, L - 82.0, y, v); }
}

static mut J: *mut Janela = std::ptr::null_mut();
const WM_FIM: u32 = WM_APP + 9;
static FIM: std::sync::Mutex<Option<Res<()>>> = std::sync::Mutex::new(None);

unsafe fn comeca(h: HWND, j: &mut Janela) {
    j.fase = Fase::Fazendo; j.prog.fixa(0.0); j.prog.alvo = 0.92;
    let (o, rem, hw) = (Escolhas { tema: j.tema, auto: j.auto.alvo > 0.5, mesa: j.mesa.alvo > 0.5 }, j.remover, h.0 as isize);
    std::thread::spawn(move || { let t = Instant::now(); let r = if rem { desinstala() } else { instala(&o) };
        std::thread::sleep(std::time::Duration::from_millis(900).saturating_sub(t.elapsed()));      // a barra precisa ser vista para ser entendida
        *FIM.lock().unwrap() = Some(r); let _ = PostMessageW(Some(HWND(hw as _)), WM_FIM, WPARAM(0), LPARAM(0)); });
}
unsafe fn aciona(h: HWND, j: &mut Janela, a: Alvo) {
    let vira = |m: &mut Mola| m.alvo = 1.0 - m.alvo.round();
    match a {
        // abrir o Gota de novo faz o que já está rodando mostrar o painel
        Alvo::Segundo if !j.remover => { if let Ok(l) = Locais::acha() { let _ = std::process::Command::new(l.exe()).spawn(); } PostQuitMessage(0); }
        Alvo::Fechar | Alvo::Segundo => { if j.fase != Fase::Fazendo { PostQuitMessage(0); } }
        Alvo::Tema(t) => j.escolhe(t), Alvo::Auto => vira(&mut j.auto), Alvo::Mesa => vira(&mut j.mesa),
        Alvo::Botao => match j.fase { Fase::Inicio | Fase::Erro(_) => comeca(h, j), Fase::Pronto => PostQuitMessage(0), _ => {} },
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    let Some(j) = J.as_mut() else { return DefWindowProcW(h, m, wp, l) };
    let xy = || ((l.0 & 0xffff) as i16 as f32 / j.e, ((l.0 >> 16) & 0xffff) as i16 as f32 / j.e);
    match m {
        WM_TIMER => { j.passo(); mostra(h, &j.desenha()); }
        WM_NCHITTEST => { let mut p = POINT { x: (l.0 & 0xffff) as i16 as i32, y: ((l.0 >> 16) & 0xffff) as i16 as i32 }; let _ = ScreenToClient(h, &mut p); return LRESULT(if j.alvo(p.x as f32 / j.e, p.y as f32 / j.e).is_some() { HTCLIENT } else { HTCAPTION } as isize); }
        WM_SETCURSOR => { SetCursor(LoadCursorW(None, IDC_ARROW).ok()); return LRESULT(1); }
        WM_MOUSEMOVE => { let (x, y) = xy(); j.sobre = j.alvo(x, y); let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); }
        0x02A3 => j.sobre = None,
        WM_LBUTTONDOWN => { let (x, y) = xy(); j.apertado = j.alvo(x, y); j.aperto.alvo = 1.0; SetCapture(h); }
        WM_LBUTTONUP => { let _ = ReleaseCapture(); j.aperto.alvo = 0.0; let (x, y) = xy(); if let Some(a) = j.apertado { if j.alvo(x, y) == Some(a) { aciona(h, j, a); } } }
        WM_KEYDOWN => match VIRTUAL_KEY(wp.0 as u16) { VK_RETURN => aciona(h, j, Alvo::Botao), VK_ESCAPE => aciona(h, j, Alvo::Fechar), _ => {} },
        WM_FIM => if let Some(r) = FIM.lock().unwrap().take() { match r { Ok(()) => { j.fase = Fase::Pronto; let e = j.e; for i in 0..14 { let x = L * e * (0.12 + 0.76 * i as f32 / 13.0); let r = j.bolhas.sorte.entre(4.0, 13.0) * e; let v = j.bolhas.sorte.entre(-160.0, -60.0) * e; j.bolhas.solta(x, (A - 40.0) * e, 0.0, v, r, e); } } Err(t) => j.fase = Fase::Erro(t) } },
        WM_CLOSE => aciona(h, j, Alvo::Fechar),
        _ => return DefWindowProcW(h, m, wp, l),
    }
    LRESULT(0)
}

pub fn janela(remover: bool) -> windows::core::Result<()> { unsafe {
    let t = crate::tela::do_mouse(); let e = t.janela(A); J = Box::leak(Box::new(Janela::nova(remover, e)));
    if let (Some(j), Ok(l)) = (J.as_mut(), Locais::acha()) { j.escolhe(tema_atual(&l)); for m in &mut j.sel { m.fixa(m.alvo); } }
    let inst: HINSTANCE = GetModuleHandleW(None)?.into(); let ic = LoadIconW(Some(inst), PCWSTR(1 as _)).unwrap_or_default();
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, hIcon: ic, lpszClassName: w!("GotaInstalador"), ..Default::default() });
    let (w, h) = ((L * e) as i32, (A * e) as i32); let (x, y) = t.centro(w, h);
    let hw = CreateWindowExW(WS_EX_LAYERED | WS_EX_APPWINDOW, w!("GotaInstalador"), if remover { w!("Remover o Gota") } else { w!("Instalar o Gota") }, WS_POPUP, x, y, w, h, None, None, Some(inst), None)?;
    if let Some(j) = J.as_ref() { mostra(hw, &j.desenha()); }
    let _ = ShowWindow(hw, SW_SHOW); let _ = SetForegroundWindow(hw); SetTimer(Some(hw), 1, 16, None);
    let mut m = MSG::default(); while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
    Ok(())
} }

/// Grava cada tela do instalador em BMP, sem abrir janela.
pub fn fotos(pasta: &str) {
    for (n, rem, fase, tema, prog) in [("inicio", false, Fase::Inicio, 0, 0.0), ("vista", false, Fase::Inicio, 1, 0.0), ("98", false, Fase::Inicio, 2, 0.0), ("fazendo", false, Fase::Fazendo, 0, 0.6), ("pronto", false, Fase::Pronto, 0, 0.0), ("remover", true, Fase::Inicio, 0, 0.0), ("erro", false, Fase::Erro("Não deu para copiar o Gota: acesso negado".into()), 0, 0.0)] {
        let mut j = Janela::nova(rem, 1.0); j.fase = fase; j.escolhe(tema); j.prog.fixa(prog);
        for _ in 0..260 { j.ult = Instant::now() - std::time::Duration::from_millis(30); j.passo(); }
        let o = bmp(&j.desenha());
        let _ = std::fs::write(format!("{pasta}/inst_{n}.bmp"), o);
    }
}
