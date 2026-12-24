//! Peças que o painel e o instalador dividem: placa preta com luz na moldura, listras, gota, vidro e controles.
use crate::config::{self, Config};
use crate::pincel::{ret, rgb, Cor, Lado::*, Peso::*, Pincel};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const BRANCO: Cor = rgb(0xffffff, 1.0);
pub const SUAVE: Cor = rgb(0xffffff, 0.66);
pub const VERDE: u32 = 0x34c759;

pub fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) }
pub fn c3(h: u32) -> [f32; 3] { let c = rgb(h, 1.0); [c[0], c[1], c[2]] }

pub fn suave(a: f32, b: f32, v: f32) -> f32 { let t = ((v - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// Listras diagonais do ícone (0 = preto, 1 = branco), com borda macia.
pub fn listra(x: f32, y: f32, per: f32, k: f32) -> f32 {
    let u = y * 0.9359 + x * 0.3523; let v = ((u / per + 0.02).rem_euclid(1.0) - 0.5).abs() * per; let m = per * 0.2556; 1.0 - suave(m + k, m - k, v)
}
/// Distância até a gota do ícone, em unidades dela.
pub fn gota(x: f32, y: f32) -> f32 {
    let (r1, r2, h) = (0.43f32, 0.035f32, 0.80f32); let (px, py) = (x.abs(), 0.20 - y); let b = (r1 - r2) / h; let a = (1.0 - b * b).sqrt(); let k = -px * b + py * a;
    if k < 0.0 { px.hypot(py) - r1 } else if k > a * h { px.hypot(py - h) - r2 } else { px * a + py * b - r1 }
}
/// Fio de luz na moldura, com o prisma só nas quinas.
pub fn moldura(a: f32, b: f32, hx: f32, hy: f32, r: f32, c: &mut [f32; 3]) {
    let t = -ret(a, b, hx, hy, r);
    let (qx, qy) = ((a.abs() - hx + r).max(0.0), (b.abs() - hy + r).max(0.0)); let q = qx.hypot(qy);
    let (gx, gy) = if q > 0.01 { (qx / q * a.signum(), qy / q * b.signum()) } else if a.abs() - hx > b.abs() - hy { (a.signum(), 0.0) } else { (0.0, b.signum()) };
    let luz = -(gx * 0.55 + gy * 0.83); let (l1, l2) = (luz.max(0.0).powf(2.2), (-luz).max(0.0).powf(2.6));
    let fio = (-(t / 1.2).powi(2)).exp() * (0.16 + 0.60 * l1 + 0.50 * l2) + (-t / 9.0).exp() * (0.02 + 0.06 * l1 + 0.10 * l2);
    let canto = (2.0 * (gx * gy).abs()).powf(1.4); let f = (t - 0.8) / 11.0;
    for i in 0..3 { let s = (-((f - [0.14, 0.47, 0.80][i]) / 0.21).powi(2)).exp() * (f / 0.12).clamp(0.0, 1.0); c[i] = (c[i] + fio + s * canto * (0.02 + 0.13 * l1 + 0.20 * l2)).min(1.0); }
}
/// Mostra o desenho numa janela em camadas, com transparência por pixel.
pub unsafe fn mostra(h: HWND, p: &Pincel) {
    let tela = GetDC(None); let dc = CreateCompatibleDC(Some(tela));
    let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: p.w as i32, biHeight: -(p.h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut bits = std::ptr::null_mut();
    if let Ok(b) = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0) {
        std::ptr::copy_nonoverlapping(p.px.as_ptr(), bits as *mut u8, p.px.len()); let a = SelectObject(dc, b.into());
        let _ = UpdateLayeredWindow(h, Some(tela), None, Some(&SIZE { cx: p.w as i32, cy: p.h as i32 }), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() }), ULW_ALPHA);
        SelectObject(dc, a); let _ = DeleteObject(b.into());
    }
    let _ = DeleteDC(dc); ReleaseDC(None, tela);
}
pub fn chave(p: &mut Pincel, x: f32, y: f32, v: f32) {
    let v = v.clamp(0.0, 1.0); p.barra(x, y - 14.0, 48.0, 28.0, 14.0, rgb(0xffffff, 0.20)); p.barra(x, y - 14.0, 48.0, 28.0, 14.0, rgb(VERDE, v)); p.circulo(x + 14.0 + 20.0 * v, y, 11.5, BRANCO);
}
pub fn fechar(p: &mut Pincel, x: f32, y: f32, sobre: bool) {
    p.circulo(x, y, 15.0, rgb(0x1d1d1f, 0.92)); p.circulo(x, y, 15.0, rgb(0xffffff, if sobre { 0.26 } else { 0.10 }));
    for s in [-1.0, 1.0] { p.risco(x - 4.5, y - 4.5 * s, x + 4.5, y + 4.5 * s, 0.9, BRANCO); }
}
/// Escolha entre poucas opções; `pos` é a posição (animada) da pílula.
pub fn seletor(p: &mut Pincel, x: f32, y: f32, w: f32, h: f32, nomes: &[&str], pos: f32) {
    let l = (w - 4.0) / nomes.len() as f32; p.barra(x, y, w, h, h / 2.0, rgb(0xffffff, 0.10)); p.barra(x + 2.0 + l * pos, y + 2.0, l, h - 4.0, h / 2.0 - 2.0, rgb(0xffffff, 0.94));
    for (i, n) in nomes.iter().enumerate() {
        let k = (1.0 - (pos - i as f32).abs()).clamp(0.0, 1.0); let c = 1.0 - 0.886 * k;
        p.texto(n, x + 2.0 + l * (i as f32 + 0.5), y + h / 2.0 + 4.8, 13.5, Semi, Meio, [c, c, c, 0.80 + 0.2 * k], l - 8.0);
    }
}

pub struct Forma<'a> { pub hx: f32, pub hy: f32, pub bisel: f32, pub claro: f32, pub d: &'a (dyn Fn(f32, f32) -> f32 + Sync) }

/// O papel de parede das prévias: listras no Liquid Glass, céu e colina no Vista, verde-água no Windows 98. `borra` vai de 0 a 1.
pub fn cenario(tema: u8, a: f32, b: f32, h: f32, borra: f32) -> [f32; 3] {
    if tema == config::W98 { c3(0x008080) } else if tema == config::PAINEL { crate::carro::tunel(a, b) } else if tema == config::VISTA {
        let c = mix(c3(0x3f86c6), c3(0xcfe6f2), (b / h + 0.55).clamp(0.0, 1.0)); let m = b - h * 0.14 + h * 0.13 * (a * 0.020 + 0.6).sin();
        mix(c, mix(c3(0x7fae3e), c3(0x33621d), (m / (h * 0.45)).clamp(0.0, 1.0)), suave(-0.6 - 20.0 * borra, 0.6 + 20.0 * borra, m))
    } else { [0.055 + 0.90 * listra(a, b, 30.0, 0.5 + 15.0 * borra); 3] }
}
/// A mesma óptica do shader, feita na CPU para uma prévia pequena.
pub fn vidro(p: &mut Pincel, cx: f32, cy: f32, desl: (f32, f32), alt: f32, f: &Forma, c: &Config) {
    let (desf, opaco, forca, prisma, luz) = (c.f(config::DESFOQUE), c.f(config::OPACO), c.f(config::REFRACAO), c.f(config::PRISMA), c.f(config::LUZ)); let v = c.vista(); let (hx, hy) = (f.hx, f.hy);
    if c.e(config::SOMBRA) == 1 { p.forma_cor(cx, cy + 5.0, hx + 16.0, hy + 16.0, |a, b| { let d = (f.d)(a, b - 0.0).max(0.0); (-9.0, [0.0, 0.0, 0.0, 0.42 * (-d / 6.0).exp()]) }); }
    p.forma_cor(cx, cy, hx, hy, |a, b| {
        let d = (f.d)(a, b); if d > 1.0 { return (d, [0.0; 4]); }
        let (gx, gy) = ((f.d)(a + 0.7, b) - (f.d)(a - 0.7, b), (f.d)(a, b + 0.7) - (f.d)(a, b - 0.7)); let m = gx.hypot(gy) + 1e-6; let (gx, gy) = (gx / m, gy / m);
        let t = (-d).max(0.0); let x = (t / f.bisel).min(1.0); let k = 1.0 - x; let h = (1.0 - k.powi(4)).max(1e-4).powf(0.25); let inc = k.powi(3) / h.powi(3).max(0.05); let sn = inc / (1.0 + inc * inc).sqrt();
        let prof = f.bisel * (0.70 + 0.85 * h) * forca; let canto = 2.0 * (gx * gy).abs(); let disp = (0.20 + 0.46 * canto) * prisma; let l = -(gx * 0.55 + gy * 0.83); let (l1, l2) = (l.max(0.0).powf(2.2), (-l).max(0.0).powf(2.6));
        let fx = (t - 0.8) / (f.bisel * 0.36); let mut cor: [f32; 3] = std::array::from_fn(|i| {
            let n = 1.38 + disp * [-0.24, 0.10, 0.45][i]; let z = (sn.asin() - (sn / n).asin()).tan() * prof; cenario(c.tema, a - gx * z + desl.0, b - gy * z + desl.1, alt, desf * (0.35 + 0.65 * x))[i] });
        if v {
            let lum = cor[0] * 0.3 + cor[1] * 0.59 + cor[2] * 0.11; for z in &mut cor { *z = lum + (*z - lum) * 1.35; }
            cor = mix(mix(cor, [0.05, 0.15, 0.23], 0.46), [0.045, 0.12, 0.17], opaco); cor = mix(cor, [1.0; 3], f.claro * 0.42);
            let (u, w) = (a / hx, b / hy); let g = (-((w * 0.5 + 0.5 - 0.80) / 0.18).powi(2)).exp(); cor[1] += 0.22 * g; cor[2] += 0.20 * g;
            let corte = -0.06 - 0.13 * u * u; if w < corte { cor = mix(cor, [1.0; 3], luz * (0.10 + 0.28 * (corte - w) / (1.0 + corte))); }
            cor = mix(cor, [0.02, 0.05, 0.08], 0.62 * (1.0 - suave(0.5, 1.9, t))); cor = mix(cor, [1.0; 3], luz * 0.5 * suave(0.7, 2.0, t) * (1.0 - suave(2.0, 3.4, t)));
        } else {
            cor = mix(cor, [0.07, 0.07, 0.09], 0.34 * (0.40 + 0.60 * x) * (1.0 - f.claro)); cor = mix(cor, [1.0; 3], f.claro * (0.06 + 0.20 * x));
            cor = mix(cor, mix([0.105, 0.105, 0.115], [0.95; 3], f.claro), opaco);
            let fio = luz * ((-(t / 1.2).powi(2)).exp() * (0.22 + 0.9 * l1 + 0.7 * l2) + (-t / 7.0).exp() * (0.04 + 0.12 * l1 + 0.16 * l2)); for z in &mut cor { *z += fio; }
        }
        for i in 0..3 { let s = (-((fx - [0.14, 0.47, 0.80][i]) / 0.21).powi(2)).exp() * (fx / 0.12).clamp(0.0, 1.0); cor[i] = (cor[i] + prisma * s * (0.06 + canto.powf(1.4) * (0.30 + 0.5 * l1 + 0.6 * l2))).clamp(0.0, 1.0); }
        (d, [cor[0], cor[1], cor[2], 1.0])
    });
}
/// Para conferência: o desenho em BMP de 32 bits.
pub fn bmp(p: &Pincel) -> Vec<u8> {
    let (w, h) = (p.w as u32, p.h as u32); let mut o = Vec::new();
    o.extend(b"BM"); o.extend((54 + w * h * 4).to_le_bytes()); o.extend([0; 4]); o.extend(54u32.to_le_bytes()); o.extend(40u32.to_le_bytes()); o.extend(w.to_le_bytes()); o.extend((-(h as i32)).to_le_bytes()); o.extend(1u16.to_le_bytes()); o.extend(32u16.to_le_bytes()); o.extend([0; 24]); o.extend(&p.px); o
}
