//! O cartão que aparece no canto da tela quando o fone conecta ou cai: o mesmo desenho do widget, por cima dos programas,
//! sem roubar o foco. Some sozinho em poucos segundos, ou com um clique.
use crate::config::{Config, LIQUID, VISTA, W98};
use crate::estojo::Cena;
use crate::fisica::Mola;
use crate::fone::Fone;
use crate::pele::Pele;
use crate::pincel::Pincel;
use crate::ui::mostra;
use crate::widgets::{self, FONE};
use std::time::Instant;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

/// Tempo na tela, contando a animação.
const DURA: f32 = 5.2;
struct Cartao { hwnd: HWND, cfg: Config, fone: Fone, cena: Cena, fundo: Pincel, entra: Mola, vida: f32, ult: Instant, visto: [i32; 5], sobre: bool, mudo: bool, tela: crate::tela::Tela }
static mut C: *mut Cartao = std::ptr::null_mut();

/// O fundo de cada tema: no vidro a placa preta do painel, no Vista um vidro escuro. No 98 e no Painel o próprio widget já é a peça.
fn fundo(c: &Config, e: f32) -> Pincel {
    let (l, a) = widgets::tam(FONE, c);
    match c.tema { LIQUID => Pele::de(c).lisa(l, a, e, 34.0), VISTA => Pele::de(c).escura(l, a, e), W98 => { let mut p = Pincel::novo(l, a, e); p.dura = true; let q = crate::retro::r(&p, 0.0, 0.0, l, a); crate::retro::cheio(&mut p, q, crate::retro::FACE); p } _ => Pincel::novo(l, a, e) }
}
fn quadro(fundo: &Pincel, f: &Fone, n: &Cena, c: &Config) -> Pincel { let mut p = fundo.clone(); p.memoria = true; if c.w98() { crate::retro::fone(&mut p, f, n, c); } else if c.carro() { crate::carro::fone(&mut p, f, n, c, true); } else { widgets::fone(&mut p, f, n, c); } p }
/// As preferências, com o widget no formato largo: o cartão é sempre assim.
fn largo(c: &Config) -> Config { let mut c = c.clone(); c.formato[FONE] = 0; c }

impl Cartao {
    fn passo(&mut self) -> bool {
        let dt = self.ult.elapsed().as_secs_f32().min(0.05); self.ult = Instant::now(); if !self.sobre || self.vida < DURA - 1.0 { self.vida += dt; } if self.vida > DURA { self.entra.alvo = 0.0; }
        let entra = !self.entra.parada(); let anda = !self.cena.parada(); self.entra.passo(dt); self.cena.passo(dt); let d = self.cena.degrau(crate::carro::PULOS); let outro = d != self.visto; self.visto = d; entra || anda && (outro || !self.cfg.solido())
    }
    fn desenha(&self) -> Pincel { let mut p = quadro(&self.fundo, &self.fone, &self.cena, &self.cfg); let k = self.entra.x.clamp(0.0, 1.0); if k < 0.998 { let k = (k * 256.0) as u32; for v in &mut p.px { *v = (*v as u32 * k >> 8) as u8; } } p }
    /// No canto de baixo, à direita; com o aviso de atualização aberto ali, fica ao lado dele.
    unsafe fn lugar(&self) {
        let (a, e) = (self.tela.trab, self.fundo.e); let (w, h, m) = (self.fundo.w as i32, self.fundo.h as i32, (18.0 * e) as i32); let lado = if crate::novidades::aberta().is_some() { (crate::painel::L * e) as i32 + m } else { 0 };
        let (x, y) = if self.mudo { (-20000, 0) } else { (a.right - w - m - lado, a.bottom - h - m + ((1.0 - self.entra.x) * 34.0 * e) as i32) }; let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_NOOWNERZORDER);
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    let Some(j) = C.as_mut() else { return DefWindowProcW(h, m, wp, l) };
    match m {
        WM_TIMER => { let anda = j.passo(); if j.entra.alvo == 0.0 && j.entra.x < 0.01 { let _ = DestroyWindow(h); return LRESULT(0); } if anda { j.lugar(); mostra(h, &j.desenha()); } }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_SETCURSOR => { SetCursor(LoadCursorW(None, IDC_ARROW).ok()); return LRESULT(1); }
        WM_MOUSEMOVE => { j.sobre = true; let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); }
        0x02A3 => j.sobre = false,
        WM_LBUTTONUP => { j.sobre = false; j.vida = DURA + 1.0; }
        WM_CLOSE => { let _ = DestroyWindow(h); }
        WM_DESTROY => { let _ = KillTimer(Some(h), 1); drop(Box::from_raw(std::mem::replace(&mut *std::ptr::addr_of_mut!(C), std::ptr::null_mut()))); }
        _ => return DefWindowProcW(h, m, wp, l),
    }
    LRESULT(0)
}
/// O estado do fone mudou com o cartão aberto: a carga nova entra nele.
pub fn atualiza(f: &Fone) { unsafe { if let Some(j) = C.as_mut() { if j.fone.nome == f.nome && j.fone.conectado == f.conectado { j.fone = f.clone(); j.cena.mira(f); } } } }
pub fn aberto() -> bool { unsafe { !(*std::ptr::addr_of!(C)).is_null() } }
/// Conta que `f` acabou de conectar ou de cair. `parado`: as animações do Windows estão desligadas.
pub fn abre(f: &Fone, c: &Config, parado: bool, mudo: bool) { unsafe {
    let c = largo(c); if let Some(j) = C.as_mut() { if j.cfg.tema != c.tema { j.fundo = fundo(&c, j.fundo.e); } j.cfg = c; j.fone = f.clone(); j.cena.mira(f); if parado { j.cena.pula(); } j.vida = 0.0; j.entra.alvo = 1.0; return; }
    let Ok(inst) = GetModuleHandleW(None).map(HINSTANCE::from) else { return };
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: w!("GotaCartao"), ..Default::default() });
    let mut cena = Cena::nova(); if !f.conectado { cena.mira(&Fone { conectado: true, ..f.clone() }); cena.pula(); } cena.mira(f); if parado { cena.pula(); }
    let tela = crate::tela::principal(); let mut entra = Mola::nova(0.0, 0.42, 1.0); entra.alvo = 1.0; let fundo = fundo(&c, tela.janela(300.0));
    let Ok(h) = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("GotaCartao"), w!("Fone"), WS_POPUP, -20000, 0, 10, 10, None, None, Some(inst), None) else { return };
    let j = Box::new(Cartao { hwnd: h, cfg: c, fone: f.clone(), cena, fundo, entra, vida: 0.0, ult: Instant::now(), visto: [0; 5], sobre: false, mudo, tela }); j.lugar(); mostra(h, &j.desenha()); C = Box::into_raw(j);
    let _ = ShowWindow(h, SW_SHOWNOACTIVATE); SetTimer(Some(h), 1, 16, None);
} }
/// O cartão em cada tema e em cada estado, em BMP, sem abrir janela.
pub fn fotos(pasta: &str) {
    let f = |conectado, geral, partes| Fone { nome: "Meu fone".into(), conectado, arco: false, id: 0, geral, partes, carga: [false, false, partes != [None; 3]] };
    for (k, f) in [("lados", f(true, None, [Some(90), Some(80), Some(60)])), ("geral", f(true, Some(100), [None; 3])), ("baixa", f(true, Some(15), [None; 3])), ("caiu", f(false, Some(80), [None; 3])), ("arco", Fone { arco: true, ..f(true, Some(80), [None; 3]) }), ("arco_caiu", Fone { arco: true, ..f(false, Some(80), [None; 3]) })] {
        for t in 0..crate::config::NT as u8 { let mut c = largo(&Config::padrao()); c.tema = t; let mut n = Cena::nova(); n.mira(&f); n.pula(); let _ = std::fs::write(format!("{pasta}/cartao_{k}_{t}.bmp"), crate::ui::bmp(&quadro(&fundo(&c, 1.0), &f, &n, &c))); }
    }
    // quanto custa cada quadro da animação, do estojo fechado à carga cheia
    for (e, arco) in [(1.0, false), (1.0, true), (1.22, true), (2.0, false), (2.0, true)] { for t in 0..crate::config::NT as u8 { let mut c = largo(&Config::padrao()); c.tema = t; let f = Fone { arco, ..f(true, Some(80), [None; 3]) }; let b = fundo(&c, e); let mut n = Cena::nova(); n.mira(&f); let (mut soma, mut pior, mut q) = (0.0f32, 0.0f32, 0);
        while !n.parada() { n.passo(1.0 / 60.0); let i = Instant::now(); std::hint::black_box(quadro(&b, &f, &n, &c)); let d = i.elapsed().as_secs_f32() * 1000.0; soma += d; pior = pior.max(d); q += 1; } println!("tema {t}, zoom {e}, headphone {arco}: {q} quadros, média {:.1} ms, pior {pior:.1} ms", soma / q as f32); } }
}
/// `--filma-fone pasta`: o cartão do Liquid Glass, do fone conectando à queda, a 30 quadros por segundo, num arquivo só (BGRA, 760 por 336).
pub fn filma(pasta: &str) {
    let mut c = largo(&Config::padrao()); c.tema = LIQUID; let b = fundo(&c, 2.0); let on = crate::fone::demo(); let off = Fone { conectado: false, geral: Some(80), partes: [None; 3], carga: [false; 3], ..on.clone() };
    let mut n = Cena::nova(); let mut o = vec![]; for (f, q) in [(&off, 18), (&on, 118), (&off, 58)] { n.mira(f); for _ in 0..q { n.passo(1.0 / 30.0); o.extend_from_slice(&quadro(&b, f, &n, &c).px); } } let _ = std::fs::write(format!("{pasta}/cartao.raw"), o);
}
