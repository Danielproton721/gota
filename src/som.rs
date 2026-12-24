//! O som do computador, para o tema Painel: o volume geral e as barras no ritmo do que está tocando.
//! As barras vêm da mesma mistura que vai para a caixa de som. Ela é medida na hora e jogada fora: nada é gravado nem sai do PC,
//! e a leitura só acontece com música tocando e o som do carro à vista.
use std::sync::{mpsc::*, Mutex};
use std::time::{Duration, Instant};
use windows::core::{Result, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::{Endpoints::*, *};
use windows::Win32::System::{Com::*, WinRT::*};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const NB: usize = 24;
pub const WM_SOM: u32 = WM_APP + 9;
#[derive(Clone, Copy, PartialEq)]
pub enum Pedido { /** O que ler: o volume, as barras. */ Olha(bool, bool), Volume(f32) }
static VOLUME: Mutex<Option<f32>> = Mutex::new(None);
static NIVEIS: Mutex<[f32; NB]> = Mutex::new([0.0; NB]);
pub fn volume() -> Option<f32> { *VOLUME.lock().unwrap() }
pub fn niveis() -> [f32; NB] { *NIVEIS.lock().unwrap() }
/// Barras de exemplo, para imagens sem som nenhum tocando.
pub fn demo() -> [f32; NB] { std::array::from_fn(|i| { let i = i as f32; let s = ((i * 12.9898).sin() * 43758.547).fract().abs(); (((i * 0.62 + 1.0).sin() * 0.32 + 0.52 + s * 0.32) * (1.0 - i / 52.0)).clamp(0.08, 1.0) }) }

struct Saida { nome: HSTRING, vol: Option<IAudioEndpointVolume>, disp: IMMDevice }
unsafe fn nome(d: &IMMDevice) -> HSTRING { d.GetId().map(|p| { let s = p.to_hstring(); CoTaskMemFree(Some(p.0 as _)); s }).unwrap_or_default() }
impl Saida { unsafe fn nova(e: &IMMDeviceEnumerator) -> Result<Self> { let disp = e.GetDefaultAudioEndpoint(eRender, eMultimedia)?; Ok(Self { nome: nome(&disp), vol: disp.Activate(CLSCTX_ALL, None).ok(), disp }) } }

struct Captura { cli: IAudioClient, cap: IAudioCaptureClient, canais: usize, taxa: f32, anel: Vec<f32>, teto: f32, ultimo: Instant, janela: Vec<f32> }
const PONTOS: usize = 2048;
impl Captura {
    unsafe fn nova(d: &IMMDevice) -> Result<Self> {
        let cli: IAudioClient = d.Activate(CLSCTX_ALL, None)?; let f = cli.GetMixFormat()?; let (tag, bits, canais, taxa) = ((*f).wFormatTag, (*f).wBitsPerSample, (*f).nChannels as usize, (*f).nSamplesPerSec as f32);
        // no modo compartilhado o Windows mistura em ponto flutuante de 32 bits; qualquer outra coisa fica sem barras
        let certo = bits == 32 && canais > 0 && (tag == 3 || tag == 0xfffe); let r = if certo { cli.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 1_000_000, 0, f, None) } else { Err(E_FAIL.into()) }; CoTaskMemFree(Some(f as _)); r?;
        let cap = cli.GetService()?; cli.Start()?; Ok(Self { cli, cap, canais, taxa, anel: vec![0.0; PONTOS], teto: -40.0, ultimo: Instant::now(), janela: (0..PONTOS).map(|i| 0.5 - 0.5 * (i as f32 / PONTOS as f32 * std::f32::consts::TAU).cos()).collect() })
    }
    unsafe fn le(&mut self) -> Result<()> {
        let mut novas = vec![];
        while self.cap.GetNextPacketSize()? > 0 {
            let (mut p, mut n, mut f) = (std::ptr::null_mut(), 0, 0); self.cap.GetBuffer(&mut p, &mut n, &mut f, None, None)?;
            if f & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null() { novas.resize(novas.len() + n as usize, 0.0); } else { let s = std::slice::from_raw_parts(p as *const f32, n as usize * self.canais); novas.extend(s.chunks(self.canais).map(|c| c.iter().sum::<f32>() / self.canais as f32)); }
            self.cap.ReleaseBuffer(n)?;
        }
        // sem nada tocando não chega pacote nenhum: completa com silêncio
        if novas.is_empty() && self.ultimo.elapsed().as_millis() > 80 { novas.resize(PONTOS / 4, 0.0); } if novas.is_empty() { return Ok(()); } self.ultimo = Instant::now();
        let n = novas.len().min(PONTOS); self.anel.drain(..n); self.anel.extend_from_slice(&novas[novas.len() - n..]); Ok(())
    }
    /// Força de cada faixa, de 45 Hz a 15 kHz, de 0 a 1. O ganho se ajusta sozinho: música baixinha também mexe as barras.
    fn faixas(&mut self) -> [f32; NB] {
        let mut re: Vec<f32> = self.anel.iter().zip(&self.janela).map(|(a, j)| a * j).collect(); let mut im = vec![0.0; PONTOS]; fft(&mut re, &mut im); let hz = self.taxa / PONTOS as f32; let corte = |i: usize| 45.0 * (15_000.0f32 / 45.0).powf(i as f32 / NB as f32);
        let db: [f32; NB] = std::array::from_fn(|i| { let (a, b) = (corte(i), corte(i + 1)); let (i0, i1) = ((a / hz).floor().max(1.0) as usize, ((b / hz).ceil() as usize).min(PONTOS / 2)); let m = (i0..i1.max(i0 + 1)).map(|k| re[k].hypot(im[k])).fold(0.0f32, f32::max) * 4.0 / PONTOS as f32; 20.0 * m.max(1e-6).log10() + 3.0 * (a / 1000.0).log2() });
        let topo = db.iter().copied().fold(-90.0, f32::max); self.teto = if topo > self.teto { topo } else { (self.teto - 0.05).max(-52.0) }; db.map(|d| ((d - self.teto + 38.0) / 38.0).clamp(0.0, 1.0))
    }
}
impl Drop for Captura { fn drop(&mut self) { unsafe { let _ = self.cli.Stop(); } } }
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len(); let mut j = 0; for i in 1..n { let mut b = n >> 1; while j & b != 0 { j ^= b; b >>= 1; } j |= b; if i < j { re.swap(i, j); im.swap(i, j); } }
    let mut l = 2; while l <= n { let (ws, wc) = (-std::f32::consts::TAU / l as f32).sin_cos(); for i in (0..n).step_by(l) { let (mut c, mut s) = (1.0f32, 0.0f32); for k in i..i + l / 2 { let q = k + l / 2; let (a, b) = (re[q] * c - im[q] * s, re[q] * s + im[q] * c); re[q] = re[k] - a; im[q] = im[k] - b; re[k] += a; im[k] += b; let t = c * wc - s * ws; s = c * ws + s * wc; c = t; } } l <<= 1; }
}

pub fn inicia(janela: HWND) -> Sender<Pedido> {
    let (tx, rx) = channel(); let j = janela.0 as isize;
    let _ = std::thread::Builder::new().stack_size(256 * 1024).spawn(move || unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED); let Ok(e) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return }; let teste = std::env::var_os("GOTA_TESTE").is_some();
        let (mut olha, mut saida, mut cap, mut ve, mut falhou) = ((false, false), None::<Saida>, None::<Captura>, Instant::now(), None::<Instant>); let mut barras = [0.0f32; NB];
        loop {
            let r = if olha.1 { rx.recv_timeout(Duration::from_millis(33)) } else if olha.0 { rx.recv_timeout(Duration::from_millis(400)) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
            let mut pede = None; let mut r = r; loop { match r { Ok(Pedido::Olha(a, b)) => olha = (a, b), Ok(Pedido::Volume(v)) => pede = Some(v), Err(RecvTimeoutError::Timeout) => break, Err(_) => return } match rx.try_recv() { Ok(p) => r = Ok(p), Err(_) => break } }
            if !olha.0 && !olha.1 { (saida, cap) = (None, None); barras = [0.0; NB]; *NIVEIS.lock().unwrap() = barras; continue; }
            // trocou de fone para caixa de som? segue o novo
            if saida.is_none() || ve.elapsed().as_secs() >= 2 { ve = Instant::now(); let atual = e.GetDefaultAudioEndpoint(eRender, eMultimedia).map(|d| nome(&d)).unwrap_or_default(); if saida.as_ref().is_none_or(|s| s.nome != atual) { cap = None; falhou = None; saida = Saida::nova(&e).ok(); } }
            let vol = saida.as_ref().and_then(|s| s.vol.as_ref());
            if let (Some(v), Some(q)) = (vol, pede) { if !teste { let _ = v.SetMasterVolumeLevelScalar(q.clamp(0.0, 1.0), std::ptr::null()); if q > 0.0 { let _ = v.SetMute(false, std::ptr::null()); } } }
            let agora = vol.and_then(|v| Some(if v.GetMute().ok()?.as_bool() { 0.0 } else { v.GetMasterVolumeLevelScalar().ok()? })); let agora = if teste && pede.is_some() { pede } else { agora };
            { let mut g = VOLUME.lock().unwrap(); let r = |v: Option<f32>| v.map(|v| (v * 100.0).round() as i32); if r(*g) != r(agora) && !(teste && pede.is_none() && g.is_some()) { *g = agora; let _ = PostMessageW(Some(HWND(j as _)), WM_SOM, WPARAM(0), LPARAM(0)); } }
            if olha.1 {
                if cap.is_none() && falhou.is_none_or(|t| t.elapsed().as_secs() > 5) { cap = saida.as_ref().and_then(|s| Captura::nova(&s.disp).ok()); if cap.is_none() { falhou = Some(Instant::now()); } }
                let alvo = match &mut cap { Some(c) => if c.le().is_ok() { c.faixas() } else { cap = None; [0.0; NB] }, None => [0.0; NB] };
                for (b, a) in barras.iter_mut().zip(alvo) { *b = if a > *b { *b + (a - *b) * 0.72 } else { (*b - 0.055).max(a) }; } *NIVEIS.lock().unwrap() = barras;
            } else if cap.is_some() || barras[0] > 0.0 { cap = None; barras = [0.0; NB]; *NIVEIS.lock().unwrap() = barras; }
        }
    });
    tx
}
/// `--som`: mostra no terminal o volume e as barras por alguns segundos.
pub fn mostra() { let tx = inicia(HWND::default()); let _ = tx.send(Pedido::Olha(true, true)); for _ in 0..30 { std::thread::sleep(Duration::from_millis(100)); println!("{:>5} {}", volume().map_or("-".into(), |v| format!("{:.0}%", v * 100.0)), niveis().map(|v| [' ', '.', ':', '|', '#'][(v * 4.0) as usize]).iter().collect::<String>()); } }

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn nota_certa() { let n = PONTOS; let mut re: Vec<f32> = (0..n).map(|i| (i as f32 * 100.0 / n as f32 * std::f32::consts::TAU).sin()).collect(); let mut im = vec![0.0; n]; fft(&mut re, &mut im); let m: Vec<f32> = re.iter().zip(&im).map(|(a, b)| a.hypot(*b)).collect(); let i = (0..n / 2).max_by(|a, b| m[*a].total_cmp(&m[*b])).unwrap(); assert_eq!(i, 100); assert!((m[100] / (n as f32 / 2.0) - 1.0).abs() < 0.01 && m[300] < 0.5); }
    #[test] fn exemplo_no_limite() { assert!(demo().iter().all(|v| (0.0..=1.0).contains(v))); }
}
