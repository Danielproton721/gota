//! Leituras do computador: processador, memória, discos, placa de vídeo e temperaturas, sem pedir administrador.
//! Tudo roda numa tarefa própria: um disco dormindo ou um driver lento nunca segura a tela.
use crate::widgets::{Disco, Sis};
use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Wdk::Graphics::Direct3D::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::{Diagnostics::Debug::*, Memory::*, Performance::*, SystemInformation::*, Threading::GetSystemTimes};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_SIS: u32 = WM_APP + 7;
/// O que ler desta vez. `discos` tem um bit por letra (A = 1); `nomes` pede a lista de discos para o painel.
#[derive(Clone, Copy, Default)]
pub struct Pedido { pub video: bool, pub graus: bool, pub discos: u32, pub nomes: bool }
static ESTADO: Mutex<Option<Sis>> = Mutex::new(None);
/// Discos que existem agora: letra e nome.
static PRESENTES: Mutex<Vec<(u8, String)>> = Mutex::new(Vec::new());
pub fn estado() -> Option<Sis> { ESTADO.lock().unwrap().clone() }
pub fn presentes() -> Vec<(u8, String)> { if crate::widgets::demo() { return vec![(b'C', String::new()), (b'D', "Jogos".into()), (b'E', "Arquivos".into())]; } PRESENTES.lock().unwrap().clone() }
/// Letra do disco onde o Windows está.
pub fn principal() -> u8 { std::env::var("SystemDrive").ok().and_then(|s| s.bytes().next()).filter(u8::is_ascii_alphabetic).map_or(b'C', |b| b.to_ascii_uppercase()) }

/// Uma consulta aos contadores de desempenho do Windows (os mesmos do Gerenciador de Tarefas).
struct Contador { q: PDH_HQUERY, c: PDH_HCOUNTER, b: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> }
impl Contador {
    fn novo(caminho: PCWSTR) -> Option<Self> { unsafe {
        let mut s = Self { q: Default::default(), c: Default::default(), b: vec![] }; if PdhOpenQueryW(PCWSTR::null(), 0, &mut s.q) != 0 { s.q = Default::default(); return None; }
        if PdhAddEnglishCounterW(s.q, caminho, 0, &mut s.c) != 0 { return None; } PdhCollectQueryData(s.q); Some(s)
    } }
    /// Chama `f` com cada instância (nome e valor) desta leitura.
    fn le(&mut self, mut f: impl FnMut(&str, f64)) { unsafe {
        if PdhCollectQueryData(self.q) != 0 { return; }
        for _ in 0..3 {
            let t = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>(); let (mut tam, mut n) = ((self.b.len() * t) as u32, 0u32);
            match PdhGetFormattedCounterArrayW(self.c, PDH_FMT_DOUBLE, &mut tam, &mut n, Some(self.b.as_mut_ptr())) {
                0 => { for i in &self.b[..n as usize] { if i.FmtValue.CStatus <= 1 { if let Ok(s) = i.szName.to_string() { f(&s, i.FmtValue.Anonymous.doubleValue); } } } return; }
                PDH_MORE_DATA => self.b = vec![Default::default(); (tam as usize + 4096).div_ceil(t)],     // folga para programas que abrirem no meio
                _ => return,
            }
        }
    } }
}
impl Drop for Contador { fn drop(&mut self) { if !self.q.0.is_null() { unsafe { PdhCloseQuery(self.q); } } } }

/// O nome da placa de vídeo, para o relato de bug.
pub fn placa() -> String { Video::desc().map(|d| String::from_utf16_lossy(&d.Description).trim_end_matches('\0').trim().to_string()).unwrap_or_default() }

/// Placa de vídeo. O caminho é do Windows, não do fabricante: vale para NVIDIA, AMD e Intel.
struct Video { h: u32, luid: String, c: Option<Contador> }
impl Video {
    /// A placa com mais memória própria (num notebook, a dedicada).
    fn desc() -> Option<DXGI_ADAPTER_DESC1> { unsafe {
        let f: IDXGIFactory1 = CreateDXGIFactory1().ok()?; let mut melhor: Option<DXGI_ADAPTER_DESC1> = None;
        for i in 0..16 { let Ok(a) = f.EnumAdapters1(i) else { break }; let Ok(d) = a.GetDesc1() else { continue };
            if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0 && melhor.is_none_or(|m| d.DedicatedVideoMemory > m.DedicatedVideoMemory) { melhor = Some(d); } }
        melhor
    } }
    fn acha() -> Option<Self> { unsafe {
        let l = Self::desc()?.AdapterLuid; let mut o = D3DKMT_OPENADAPTERFROMLUID { AdapterLuid: l, hAdapter: 0 }; if D3DKMTOpenAdapterFromLuid(&mut o).is_err() { return None; }
        Some(Self { h: o.hAdapter, luid: format!("luid_0x{:08x}_0x{:08x}_", l.HighPart, l.LowPart), c: Contador::novo(w!("\\GPU Engine(*)\\Utilization Percentage")) })
    } }
    /// De 0 a 1: o motor mais ocupado (3D, vídeo, cópia...), somando todos os programas.
    fn uso(&mut self) -> Option<f32> {
        let mut motor: Vec<(String, f64)> = vec![]; let luid = &self.luid;
        self.c.as_mut()?.le(|n, v| { let n = n.to_ascii_lowercase(); let Some((_, m)) = n.split_once(luid.as_str()) else { return }; let m = m.split("_engtype").next().unwrap_or(m); match motor.iter_mut().find(|x| x.0 == m) { Some(x) => x.1 += v, None => motor.push((m.into(), v)) } });
        if motor.is_empty() { None } else { Some((motor.iter().fold(0.0, |a: f64, m| a.max(m.1)) / 100.0).clamp(0.0, 1.0) as f32) }
    }
    fn grau(&self) -> Option<f32> { unsafe {
        let mut d = D3DKMT_ADAPTER_PERFDATA::default(); let mut q = D3DKMT_QUERYADAPTERINFO { hAdapter: self.h, Type: KMTQAITYPE_ADAPTERPERFDATA, pPrivateDriverData: &mut d as *mut _ as _, PrivateDriverDataSize: size_of_val(&d) as u32 };
        if D3DKMTQueryAdapterInfo(&mut q).is_err() { return None; } plausivel(d.Temperature as f32 / 10.0)
    } }
}
impl Drop for Video { fn drop(&mut self) { unsafe { let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: self.h }); } } }

fn plausivel(g: f32) -> Option<f32> { (g > 1.0 && g < 125.0).then_some(g) }

/// Copia uma memória que outro programa compartilha para leitura, no máximo `teto` bytes.
fn compartilhada(nome: &str, teto: usize) -> Option<Vec<u8>> { unsafe {
    let h = OpenFileMappingW(FILE_MAP_READ.0, false, &HSTRING::from(nome)).ok()?; let v = MapViewOfFile(h, FILE_MAP_READ, 0, 0, 0); let mut r = None;
    if !v.Value.is_null() {
        let mut m = MEMORY_BASIC_INFORMATION::default();
        if VirtualQuery(Some(v.Value), &mut m, size_of_val(&m)) > 0 { let n = m.RegionSize.min(teto); let mut b = vec![0u8; n]; std::ptr::copy_nonoverlapping(v.Value as *const u8, b.as_mut_ptr(), n); r = Some(b); }
        let _ = UnmapViewOfFile(v);
    }
    let _ = CloseHandle(h); r
} }
fn u32_em(b: &[u8], i: usize) -> Option<u32> { Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?)) }
fn f32_em(b: &[u8], i: usize) -> Option<f32> { u32_em(b, i).map(f32::from_bits) }

/// Core Temp: https://alcpu.com/CoreTemp/developers.html. Devolve o núcleo mais quente.
fn core_temp(b: &[u8]) -> Option<f32> {
    let n = (u32_em(b, 1536)?.checked_mul(u32_em(b, 1540)?.max(1))? as usize).min(256); let (fahr, delta) = (*b.get(2684)? != 0, *b.get(2685)? != 0); let por = (n / u32_em(b, 1540)?.max(1) as usize).max(1);
    (0..n).filter_map(|i| { let t = f32_em(b, 1544 + i * 4)?; let t = if delta { u32_em(b, 1024 + (i / por).min(127) * 4)? as f32 - t } else { t }; plausivel(if fahr && !delta { (t - 32.0) / 1.8 } else { t }) }).reduce(f32::max)
}
/// MSI Afterburner: a leitura marcada como temperatura do processador (0x80).
fn afterburner(b: &[u8]) -> Option<f32> {
    if u32_em(b, 0)? != 0x4D41_484D { return None; } let (ini, n, tam) = (u32_em(b, 8)? as usize, u32_em(b, 12)? as usize, u32_em(b, 16)? as usize); if tam < 1324 { return None; }
    (0..n.min(1024)).find_map(|i| { let e = ini.checked_add(i.checked_mul(tam)?)?; if u32_em(b, e.checked_add(1320)?)? != 0x80 { return None; } let c = b.get(e + 260..e + 520)?.iter().any(|c| *c == b'F'); let t = f32_em(b, e + 1300)?; plausivel(if c { (t - 32.0) / 1.8 } else { t }) })
}
/// Temperatura do processador. O Windows não a entrega a programas comuns, então vale o que houver:
/// um monitor aberto (Core Temp, MSI Afterburner) ou a zona térmica da placa-mãe, comum em notebooks.
struct Calor { zona: Option<Contador>, visto: Option<f32>, viva: bool }
impl Calor {
    fn grau(&mut self) -> Option<f32> {
        if let Some(g) = compartilhada("CoreTempMappingObjectEx", 8192).or_else(|| compartilhada("CoreTempMappingObject", 8192)).and_then(|b| core_temp(&b)) { return Some(g); }
        if let Some(g) = compartilhada("MAHMSharedMemory", 4 << 20).and_then(|b| afterburner(&b)) { return Some(g); }
        let mut m = 0.0f64; self.zona.as_mut()?.le(|_, v| m = m.max(v)); let g = plausivel(m as f32 / 10.0 - 273.15)?;
        // muita placa-mãe devolve um número fixo, que não é temperatura: só vale depois de mudar
        if self.visto.is_some_and(|v| (v - g).abs() > 0.05) { self.viva = true; } self.visto = Some(g); self.viva.then_some(g)
    }
}

fn raiz(l: u8) -> HSTRING { HSTRING::from(format!("{}:\\", l as char)) }
/// Discos internos, externos e pendrives; rede e CD ficam de fora.
fn existentes() -> Vec<u8> { unsafe { let m = GetLogicalDrives(); (0..26u8).filter(|i| m >> i & 1 == 1).map(|i| b'A' + i).filter(|l| matches!(GetDriveTypeW(&raiz(*l)), 2 | 3)).collect() } }
fn nome(l: u8) -> Option<String> { unsafe { let mut b = [0u16; 64]; GetVolumeInformationW(&raiz(l), Some(&mut b), None, None, None, None).ok()?; Some(String::from_utf16_lossy(&b).trim_end_matches('\0').trim().to_string()) } }

struct Leitor { cpu: (u64, u64), video: Option<Video>, sem_video: u32, calor: Option<Calor>, sis: Sis, discos: u32, lido: Option<Instant> }
impl Leitor {
    fn novo() -> Self { Self { cpu: (0, 0), video: None, sem_video: 0, calor: None, sis: Sis::default(), discos: 0, lido: None } }
    fn le(&mut self, p: Pedido) { unsafe {
        let (mut a, mut b, mut c) = (FILETIME::default(), FILETIME::default(), FILETIME::default()); let q = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
        if GetSystemTimes(Some(&mut a), Some(&mut b), Some(&mut c)).is_ok() {
            let (oc, tot) = (q(a), q(b) + q(c)); let (d, dt) = (oc.saturating_sub(self.cpu.0), tot.saturating_sub(self.cpu.1));
            if self.cpu.1 > 0 && dt > 0 { self.sis.cpu = (1.0 - d as f32 / dt as f32).clamp(0.0, 1.0); } self.cpu = (oc, tot);
        }
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        if GlobalMemoryStatusEx(&mut m).is_ok() { let us = (m.ullTotalPhys - m.ullAvailPhys) as f32; self.sis.ram = us / m.ullTotalPhys as f32; self.sis.ram_gb = us / 1073741824.0; }
        if p.video {
            // sem placa, ou placa trocada/driver reiniciado: procura de novo, sem insistir a cada leitura
            if self.video.is_none() { if self.sem_video == 0 { self.video = Video::acha(); self.sem_video = 15; } else { self.sem_video -= 1; } }
            self.sis.gpu = self.video.as_mut().and_then(Video::uso); self.sis.gpu_c = if p.graus { self.video.as_ref().and_then(Video::grau) } else { None };
            if self.sis.gpu.is_none() && self.sis.gpu_c.is_none() { self.video = None; }
        } else { self.video = None; self.sem_video = 0; }
        if p.graus { self.sis.cpu_c = self.calor.get_or_insert_with(|| Calor { zona: Contador::novo(w!("\\Thermal Zone Information(*)\\High Precision Temperature")), visto: None, viva: false }).grau(); } else { self.calor = None; self.sis.cpu_c = None; }
        let ha = existentes();
        if p.discos != self.discos || self.lido.is_none_or(|t| t.elapsed() > Duration::from_secs(30)) || self.sis.discos.iter().any(|d| d.la != ha.contains(&d.letra)) {
            self.discos = p.discos; self.lido = Some(Instant::now());
            self.sis.discos = (0..26u8).filter(|i| p.discos >> i & 1 == 1).map(|i| b'A' + i).map(|l| {
                let (mut livre, mut total) = (0u64, 0u64); let la = ha.contains(&l) && GetDiskFreeSpaceExW(&raiz(l), Some(&mut livre), Some(&mut total), None).is_ok() && total > 0;
                Disco { letra: l, la, nome: if la { nome(l).unwrap_or_default() } else { String::new() }, uso: if la { 1.0 - livre as f32 / total as f32 } else { 0.0 }, livre_gb: livre as f32 / 1073741824.0 }
            }).collect();
        }
        if p.nomes { let v = ha.iter().filter_map(|l| nome(*l).map(|n| (*l, n))).collect(); *PRESENTES.lock().unwrap() = v; }
    } }
}
/// Começa a tarefa de leitura; cada pedido responde com WM_SIS em `msg`.
pub fn inicia(msg: HWND) -> mpsc::Sender<Pedido> {
    let (tx, rx) = mpsc::channel::<Pedido>(); let h = msg.0 as isize;
    std::thread::spawn(move || {
        unsafe { let _ = SetThreadErrorMode(SEM_FAILCRITICALERRORS, None); }      // leitor de cartão vazio não abre aviso
        let mut l = Leitor::novo();
        while let Ok(mut p) = rx.recv() { while let Ok(q) = rx.try_recv() { p = Pedido { nomes: p.nomes || q.nomes, ..q }; } l.le(p); *ESTADO.lock().unwrap() = Some(l.sis.clone()); unsafe { let _ = PostMessageW(Some(HWND(h as _)), WM_SIS, WPARAM(0), LPARAM(0)); } }
    }); tx
}

/// `--sensores`: mostra no terminal o que este PC entrega e confere a leitura dos outros programas.
pub fn mostra() {
    let mut b = vec![0u8; 4740]; let poe = |b: &mut Vec<u8>, i: usize, v: [u8; 4]| b[i..i + 4].copy_from_slice(&v);
    poe(&mut b, 1536, 2u32.to_le_bytes()); poe(&mut b, 1540, 1u32.to_le_bytes()); poe(&mut b, 1024, 95u32.to_le_bytes()); poe(&mut b, 1544, 41.0f32.to_le_bytes()); poe(&mut b, 1548, 47.5f32.to_le_bytes());
    assert_eq!(core_temp(&b), Some(47.5)); b[2685] = 1; assert_eq!(core_temp(&b), Some(54.0)); b[2685] = 0; b[2684] = 1; poe(&mut b, 1548, 122.0f32.to_le_bytes()); assert_eq!(core_temp(&b), Some(50.0)); assert_eq!(core_temp(&b[..1600]), None); assert_eq!(core_temp(&[]), None);
    let mut b = vec![0u8; 32 + 2 * 1324]; for (i, v) in [(0, 0x4D41_484Du32), (8, 32), (12, 2), (16, 1324), (32 + 1320, 0), (32 + 1324 + 1320, 0x80)] { poe(&mut b, i, v.to_le_bytes()); } poe(&mut b, 32 + 1300, 70.0f32.to_le_bytes()); poe(&mut b, 32 + 1324 + 1300, 53.0f32.to_le_bytes());
    assert_eq!(afterburner(&b), Some(53.0)); poe(&mut b, 12, u32::MAX.to_le_bytes()); poe(&mut b, 8, u32::MAX.to_le_bytes()); assert_eq!(afterburner(&b), None); assert_eq!(afterburner(&b[..10]), None); println!("formatos ok");
    let mut l = Leitor::novo(); let p = Pedido { video: true, graus: true, discos: u32::MAX >> 6, nomes: true };
    for _ in 0..4 { let t = Instant::now(); l.le(p); let s = &l.sis; println!("cpu {:.0}% {:?} | vídeo {:?} {:?} | ram {:.0}% {:.1} GB | {:?}", s.cpu * 100.0, s.cpu_c, s.gpu, s.gpu_c, s.ram * 100.0, s.ram_gb, t.elapsed()); std::thread::sleep(Duration::from_millis(1500)); }
    for d in l.sis.discos.iter().filter(|d| d.la) { println!("{}: {:?} {:.0}% livre {:.0} GB", d.letra as char, d.nome, d.uso * 100.0, d.livre_gb); } println!("presentes {:?}", presentes());
}
