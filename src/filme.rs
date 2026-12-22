//! Filma o app de verdade, quadro a quadro e fora da tela, seguindo um roteiro de mouse.
//! gota --demo --filme saida.mp4 --roteiro arq.txt --fundo arq.raw [--tam 2880x1620] [--aumento 1.22]
//! Roteiro: uma ação por linha, "segundo ação argumentos", em coordenadas de 1920x1080.
use crate::{config::*, painel, widgets::*, App};
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use windows::core::Result;
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

pub struct Filme { pub dt: f32, pub t: f32, pub w: f32, pub h: f32, pub cursor: (f32, f32) }
static ESCALA: AtomicU32 = AtomicU32::new(0);
static PAINEL: AtomicU32 = AtomicU32::new(0);
static SEG: AtomicU32 = AtomicU32::new(0);
fn le(a: &AtomicU32) -> Option<f32> { Some(f32::from_bits(a.load(Relaxed))).filter(|v| *v > 0.0) }
pub fn escala() -> Option<f32> { le(&ESCALA) }
pub fn escala_painel() -> Option<f32> { le(&PAINEL) }
pub fn passo() -> Option<f32> { le(&ESCALA).map(|_| 1.0 / 60.0) }
pub fn segundos() -> u16 { SEG.load(Relaxed) as u16 }

fn arg(args: &[String], n: &str) -> Option<String> { args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned() }
fn tamanho(args: &[String]) -> (i32, i32) { arg(args, "--tam").and_then(|t| t.split_once('x').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap()))).unwrap_or((2880, 1620)) }
/// Área filmada; também fixa a escala dos widgets e do painel.
pub fn quadro(args: &[String]) -> Option<RECT> {
    arg(args, "--filme")?; let (w, h) = tamanho(args); let k = w as f32 / 1920.0; let n = |a: &str, p: f32| arg(args, a).and_then(|s| s.parse().ok()).unwrap_or(p);
    ESCALA.store((k * n("--aumento", 1.22)).to_bits(), Relaxed); PAINEL.store((k * 1.22).to_bits(), Relaxed);
    Some(RECT { left: 0, top: 0, right: w, bottom: h })
}
pub fn novo(args: &[String]) -> Option<Filme> { arg(args, "--filme").map(|_| { let (w, h) = tamanho(args); Filme { dt: 1.0 / 60.0, t: 0.0, w: w as f32, h: h as f32, cursor: (-100.0, -100.0) } }) }

fn ffmpeg(arq: &str, w: u32, h: u32) -> Child {
    Command::new("ffmpeg").args(["-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "bgra", "-s", &format!("{w}x{h}"), "-r", "60", "-i", "-", "-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2,scale=out_color_matrix=bt709:out_range=tv,format=yuv420p",
        "-c:v", "h264_nvenc", "-preset", "p5", "-rc", "constqp", "-qp", "13", "-g", "30", "-bf", "0", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-movflags", "+faststart", arq]).stdin(Stdio::piped()).creation_flags(0x0800_0000).spawn().expect("ffmpeg")
}
fn suave(t: f32) -> f32 { t * t * t * (t * (6.0 * t - 15.0) + 10.0) }

pub fn roda(a: &mut App, args: &[String]) -> Result<()> { unsafe {
    let saida = arg(args, "--filme").unwrap(); let rot = std::fs::read_to_string(arg(args, "--roteiro").unwrap()).unwrap();
    let mut passos: Vec<(f32, Vec<String>)> = rot.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).map(|l| { let mut p = l.split_whitespace().map(str::to_string); (p.next().unwrap().parse().unwrap(), p.collect()) }).collect();
    passos.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (w, h) = (a.gpu.w, a.gpu.h); let k = w as f32 / 1920.0; let papel = |f: &str| { let v = std::fs::read(f).unwrap(); assert_eq!(v.len(), (w * h * 4) as usize); v };
    let mut fundo = papel(&arg(args, "--fundo").unwrap()); a.fixo = true; let t = a.gpu.textura(&fundo, w as usize, h as usize)?; a.gpu.fundo(&t)?;
    let chaves: Vec<(f32, f32, f32)> = passos.iter().filter(|p| p.1[0] == "cursor").map(|p| (p.0, p.1[1].parse::<f32>().unwrap() * k, p.1[2].parse::<f32>().unwrap() * k)).collect();
    let onde = |t: f32| { let i = chaves.partition_point(|c| c.0 <= t); if i == 0 { return chaves.first().map_or((-99.0, -99.0), |c| (c.1, c.2)); } if i == chaves.len() { let c = chaves[i - 1]; return (c.1, c.2); }
        let (p, q) = (chaves[i - 1], chaves[i]); let s = suave((t - p.0) / (q.0 - p.0)); let (dx, dy) = (q.1 - p.1, q.2 - p.2); let arco = (s * std::f32::consts::PI).sin() * 0.06; (p.1 + dx * s - dy * arco, p.2 + dy * s + dx * arco) };
    let fim = passos.iter().find(|p| p.1[0] == "fim").unwrap().0; let mut prox = 0; let mut video = ffmpeg(&saida, w, h); let mut lado: Option<Child> = None; let mut lugar = (0.0, 0.0); let mut baixo = false; let mut preso: Option<Option<usize>> = None;
    let (mut v, mut trilha, mut antes) = (Vec::new(), String::from("["), (0.0, 0.0)); let ep = le(&PAINEL).unwrap();
    for n in 0..(fim * 60.0) as u32 {
        // atende as mensagens do Windows, menos o relógio do painel: aqui quem conta o tempo é o quadro
        let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { if m.message != WM_TIMER { DispatchMessageW(&m); } }
        let t = n as f32 / 60.0; a.filme.as_mut().unwrap().t = t; a.ocultos = false; let c = onde(t); a.filme.as_mut().unwrap().cursor = c;
        let mut acoes = vec![]; while prox < passos.len() && passos[prox].0 <= t { acoes.push(passos[prox].1.clone()); prox += 1; }
        // o mesmo caminho do mouse de verdade: a janelinha do widget ou o painel recebem as mensagens
        let onde_painel = lugar; let no_painel = |c: (f32, f32)| ((c.0 - onde_painel.0) / ep, (c.1 - onde_painel.1) / ep);
        let acha = |a: &App, lugar: (f32, f32)| { let q = ((c.0 - lugar.0) / ep, (c.1 - lugar.1) / ep); if painel::aberto() && q.0 > 0.0 && q.1 > 0.0 && q.0 < painel::L && q.1 < painel::A { return Some(None); }
            (0..N).rev().find(|&i| a.w[i].ligado && (c.0 - a.w[i].x.x).abs() < a.meia(i).0 && (c.1 - a.w[i].y.x).abs() < a.meia(i).1).map(Some) };
        if c != antes || baixo { match preso.or_else(|| acha(a, lugar)) { Some(None) => { let q = no_painel(c); painel::rato(WM_MOUSEMOVE, q.0, q.1); if a.sobre.is_some() && preso.is_none() { let h = a.w[a.sobre.unwrap()].hwnd; SendMessageW(h, 0x02A3, None, None); } }
            Some(Some(i)) => { if let Some(s) = a.sobre.filter(|s| *s != i && preso.is_none()) { SendMessageW(a.w[s].hwnd, 0x02A3, None, None); } SendMessageW(a.w[i].hwnd, WM_MOUSEMOVE, None, None); }
            None => if let Some(s) = a.sobre { SendMessageW(a.w[s].hwnd, 0x02A3, None, None); } } } antes = c;
        for p in acoes { let f = |i: usize| p[i].parse::<f32>().unwrap(); match p[0].as_str() {
            "aperta" => { baixo = true; preso = acha(a, lugar); match preso { Some(None) => { let q = no_painel(c); painel::rato(WM_LBUTTONDOWN, q.0, q.1); } Some(Some(i)) => { SendMessageW(a.w[i].hwnd, WM_LBUTTONDOWN, None, None); } None => {} } }
            "solta" => { baixo = false; match preso.take() { Some(None) => { let q = no_painel(c); painel::rato(WM_LBUTTONUP, q.0, q.1); } Some(Some(i)) => { SendMessageW(a.w[i].hwnd, WM_LBUTTONUP, None, None); } None => {} } }
            "ajuste" => { let mut c = a.cfg.clone(); c.aplica(&p[1].replace(';', "\n")); a.muda(c, false); }
            "painel" => { lugar = (f(1) * k, f(2) * k); painel::abre(a.cfg.clone(), true, true)?; }
            "fecha" => painel::fecha(),
            "jorro" => a.jorro(f(1) * k, f(2) * k, f(3) as usize),
            "fundo" => { fundo = papel(&p[1]); let t = a.gpu.textura(&fundo, w as usize, h as usize)?; a.gpu.fundo(&t)?; }
            _ => {}
        } }
        if n % 60 == 59 { SEG.fetch_add(1, Relaxed); if a.cfg.e(ROSTO) == 2 { a.pinta(RELOGIO, false); } if let Some(m) = crate::musica::ESTADO.lock().unwrap().as_mut() { m.pos += 1.0; } a.pinta(MUSICA, false); }
        a.amostras = 12.0; a.sem_ambiente = false; a.passo(); a.desenha(false); a.gpu.le(&mut v)?;
        let fatia = v.len() / 4 / 6 * 4; let fatia = fatia - fatia % 4 + 4; std::thread::scope(|s| for (p, q) in v.chunks_mut(fatia).zip(fundo.chunks(fatia)) { s.spawn(move || for (a, b) in p.chunks_exact_mut(4).zip(q.chunks_exact(4)) { let k = 255 - a[3] as u32; if k == 255 { a.copy_from_slice(b); } else { for i in 0..3 { a[i] = (a[i] as u32 + (b[i] as u32 * k + 127) / 255).min(255) as u8; } a[3] = 255; } }); });
        video.stdin.as_mut().unwrap().write_all(&v).unwrap();
        // o painel sai num arquivo próprio, para flutuar sobre a tela na montagem
        if let Some(p) = painel::proximo() { let l = lado.get_or_insert_with(|| { println!("painel desde o quadro {n}, {}x{}", p.w, p.h); ffmpeg(&saida.replace(".mp4", "_painel.mp4"), p.w as u32, p.h as u32) }); l.stdin.as_mut().unwrap().write_all(&p.px).unwrap(); }
        trilha += &format!("{}[{:.1},{:.1},{}]", if n > 0 { "," } else { "" }, c.0 / k, c.1 / k, baixo as u8);
    }
    std::fs::write(saida.replace(".mp4", ".json"), trilha + "]").unwrap(); drop(video.stdin.take()); let _ = video.wait(); if let Some(mut l) = lado { drop(l.stdin.take()); let _ = l.wait(); } Ok(())
} }
