//! Monitores: área livre, zoom de cada um e o tamanho de texto escolhido no Windows.
use std::sync::Mutex;
use windows::core::{w, BOOL};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::{HiDpi::*, WindowsAndMessaging::GetCursorPos};

/// Um monitor: identificador, área sem a barra de tarefas e zoom (1 = 100%).
#[derive(Clone, Copy)]
pub struct Tela { pub id: isize, pub trab: RECT, pub e: f32 }

impl Tela {
    fn de(h: HMONITOR) -> Self { unsafe {
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; let _ = GetMonitorInfoW(h, &mut m);
        let (mut x, mut y) = (96, 96); let _ = GetDpiForMonitor(h, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        // nos ensaios, GOTA_ZOOM=1,1.5 finge o zoom de cada monitor, da esquerda para a direita
        let e = ensaio("GOTA_ZOOM").and_then(|v| { let i = ids().iter().position(|t| *t == h.0 as isize)?; v.split(',').nth(i)?.parse().ok() }).unwrap_or(x.max(y) as f32 / 96.0);
        Self { id: h.0 as isize, trab: m.rcWork, e }
    } }
    fn meia(&self) -> (f32, f32) { ((self.trab.right - self.trab.left) as f32, (self.trab.bottom - self.trab.top) as f32) }
    /// Escala dos widgets: o zoom do monitor vezes o tamanho do texto, sem o relógio passar de meia tela nem a coluna sair dela.
    pub fn widgets(&self) -> f32 { let (l, a) = self.meia(); (self.e * texto()).min(self.e.max((l / 1040.0).min(a / 620.0))) }
    /// O Painel tem peças maiores: em tela pequena ele encolhe por igual, para tudo caber sem encobrir nada.
    pub fn painel(&self) -> f32 { let ((l, a), e) = (self.meia(), self.widgets()); (l / e / 1800.0).min(a / e / 980.0).clamp(0.7, 1.0) }
    /// Escala de uma janela do app com `alt` de altura: do tamanho que o texto pede, desde que caiba inteira.
    pub fn janela(&self, alt: f32) -> f32 { (self.e * texto()).min(self.meia().1 / (alt + 24.0)) }
    /// Canto de uma janela de `w` por `h` pixels no meio do monitor.
    pub fn centro(&self, w: i32, h: i32) -> (i32, i32) { ((self.trab.left + self.trab.right - w) / 2, (self.trab.top + self.trab.bottom - h) / 2) }
}

fn ensaio(n: &str) -> Option<String> { std::env::var("GOTA_TESTE").and(std::env::var(n)).ok() }
unsafe extern "system" fn anota(h: HMONITOR, _: HDC, r: *mut RECT, l: LPARAM) -> BOOL { (*(l.0 as *mut Vec<(i32, isize)>)).push(((*r).left, h.0 as isize)); true.into() }
/// Monitores ligados, da esquerda para a direita.
fn ids() -> Vec<isize> { let mut v: Vec<(i32, isize)> = vec![]; unsafe { let _ = EnumDisplayMonitors(None, None, Some(anota), LPARAM(&mut v as *mut _ as isize)); } v.sort(); v.into_iter().map(|t| t.1).collect() }

pub fn id(x: i32, y: i32) -> isize { unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST).0 as isize } }
/// O monitor em (x, y), ou o mais próximo.
pub fn em(x: i32, y: i32) -> Tela { Tela::de(HMONITOR(id(x, y) as _)) }
pub fn da_janela(h: HWND) -> Tela { Tela::de(unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) }) }
pub fn principal() -> Tela { em(0, 0) }
pub fn todas() -> Vec<Tela> { ids().into_iter().map(|h| Tela::de(HMONITOR(h as _))).collect() }
static FINGIDO: Mutex<Option<(i32, i32)>> = Mutex::new(None);
/// Nos ensaios, o mouse fica onde o roteiro mandar.
pub fn finge(x: i32, y: i32) { *FINGIDO.lock().unwrap() = Some((x, y)); }
pub fn mouse() -> (i32, i32) { if let Some(p) = *FINGIDO.lock().unwrap() { return p; } let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); } (p.x, p.y) }
/// O monitor em que o usuário acabou de clicar.
pub fn do_mouse() -> Tela { let (x, y) = mouse(); em(x, y) }
/// "Tamanho do texto", em Configurações > Acessibilidade: de 1 a 2,25.
pub fn texto() -> f32 { unsafe {
    if let Some(v) = ensaio("GOTA_TEXTO").and_then(|v| v.parse().ok()) { return v; }
    let (mut v, mut n) = (100u32, 4u32); let _ = RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Accessibility"), w!("TextScaleFactor"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n));
    (v as f32 / 100.0).clamp(1.0, 2.25)
} }
