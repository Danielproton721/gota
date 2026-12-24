//! Música tocando agora, pelos controles de mídia do Windows (Spotify, Rustify, navegador...).
use std::sync::{mpsc::*, Mutex};
use std::time::{Duration, Instant};
use windows::core::{Interface, Result};
use windows::Media::{Control::*, MediaPlaybackAutoRepeatMode as Repete};
use windows::Storage::Streams::IRandomAccessStreamReference;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::{Com::*, WinRT::*};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CAPA: usize = 256;
pub const WM_MUSICA: u32 = WM_APP + 1;

#[derive(Clone, Copy, PartialEq)]
pub enum Cmd { Anterior, Alterna, Proxima, /** Nada, a lista, a faixa, nada... */ Repete, Mistura }

#[derive(Default, Clone)]
pub struct Tocando { pub ativo: bool, pub titulo: String, pub artista: String, pub capa: Vec<u8>, pub tocando: bool, pub pos: f32, pub dur: f32, pub lido: Option<Instant>,
    /// Número da faixa (0 = o player não diz), repetição (0 = não, 1 = a faixa, 2 = a lista), ordem aleatória, e se dá para mudar cada uma.
    pub faixa: i32, pub repete: u8, pub mistura: bool, pub pode: [bool; 2] }
impl Tocando { pub fn agora(&self) -> f32 { (self.pos + if self.tocando { self.lido.map_or(0.0, |t| t.elapsed().as_secs_f32()) } else { 0.0 }).min(self.dur) } }

pub static ESTADO: Mutex<Option<Tocando>> = Mutex::new(None);

pub fn inicia(janela: HWND) -> Sender<Cmd> {
    let (tx, rx) = channel(); let j = janela.0 as isize;
    let _ = std::thread::Builder::new().stack_size(256 * 1024).spawn(move || unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
        let Ok(ger) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().and_then(|a| a.join()) else { return };
        let mut chave = String::new();
        loop {
            let ses = escolhe(&ger);
            let mudou = le(ses.as_ref(), &mut chave).unwrap_or(false);
            if mudou { let _ = PostMessageW(Some(HWND(j as _)), WM_MUSICA, WPARAM(0), LPARAM(0)); }
            let espera = if ses.is_some() { 1000 } else { 3000 };
            match rx.recv_timeout(Duration::from_millis(espera)) {
                Ok(c) => if let Some(s) = &ses {
                    let r = match c { Cmd::Anterior => s.TrySkipPreviousAsync(), Cmd::Alterna => s.TryTogglePlayPauseAsync(), Cmd::Proxima => s.TrySkipNextAsync(),
                        Cmd::Repete => s.TryChangeAutoRepeatModeAsync(match repeticao(s) { 0 => Repete::List, 2 => Repete::Track, _ => Repete::None }), Cmd::Mistura => s.TryChangeShuffleActiveAsync(!aleatoria(s)) };
                    let _ = r.and_then(|a| a.join()); std::thread::sleep(Duration::from_millis(120));
                },
                Err(RecvTimeoutError::Timeout) => {}
                Err(_) => return,
            }
        }
    });
    tx
}
type Sessao = GlobalSystemMediaTransportControlsSession;
fn repeticao(s: &Sessao) -> u8 { match s.GetPlaybackInfo().and_then(|i| i.AutoRepeatMode()).and_then(|v| v.Value()) { Ok(Repete::Track) => 1, Ok(Repete::List) => 2, _ => 0 } }
fn aleatoria(s: &Sessao) -> bool { s.GetPlaybackInfo().and_then(|i| i.IsShuffleActive()).and_then(|v| v.Value()).unwrap_or(false) }
fn toca(s: &Sessao) -> bool { s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|p| p == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing) }
fn escolhe(g: &GlobalSystemMediaTransportControlsSessionManager) -> Option<Sessao> {
    let atual = g.GetCurrentSession().ok();
    if atual.as_ref().is_some_and(toca) { return atual; }
    g.GetSessions().ok().and_then(|v| v.into_iter().find(toca)).or(atual)
}
fn le(s: Option<&Sessao>, chave: &mut String) -> Result<bool> {
    let Some(s) = s else {
        let mut e = ESTADO.lock().unwrap(); let tinha = e.as_ref().is_none_or(|t| t.ativo);
        *e = Some(Tocando::default()); chave.clear(); return Ok(tinha);
    };
    let p = s.TryGetMediaPropertiesAsync()?.join()?; let l = s.GetTimelineProperties()?; let tocando = toca(s);
    let (titulo, artista) = (p.Title()?.to_string_lossy(), p.Artist()?.to_string_lossy());
    let seg = |t: windows::Foundation::TimeSpan| t.duration as f32 / 1e7;
    let (mut pos, dur) = (seg(l.Position()?), seg(l.EndTime()?));
    if tocando { // a posição é a do último aviso do player: soma o tempo que passou desde então
        let ft = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() };
        let agora = ((ft.dwHighDateTime as i64) << 32) | ft.dwLowDateTime as i64;
        let d = (agora - l.LastUpdatedTime()?.universal_time) as f32 / 1e7; if (0.0..36000.0).contains(&d) { pos += d; }
    }
    let k = format!("{titulo}\u{1}{artista}");
    let nova = k != *chave;
    let capa = if nova { p.Thumbnail().ok().and_then(|t| imagem(&t).ok()) } else { None };
    let (repete, mistura) = (repeticao(s), aleatoria(s)); let pode = s.GetPlaybackInfo().and_then(|i| i.Controls()).map_or([false; 2], |c| [c.IsRepeatEnabled().unwrap_or(false), c.IsShuffleEnabled().unwrap_or(false)]); let faixa = p.TrackNumber().unwrap_or(0).max(0);
    let mut e = ESTADO.lock().unwrap(); let t = e.get_or_insert_with(Default::default);
    let mudou = nova || t.tocando != tocando || !t.ativo || (t.agora() - pos).abs() > 2.0 || (t.repete, t.mistura, t.pode, t.faixa) != (repete, mistura, pode, faixa);
    // capa que ainda não chegou: tenta de novo na próxima volta
    if nova { t.capa = capa.unwrap_or_default(); *chave = if t.capa.is_empty() && !chave.starts_with('\u{2}') { format!("\u{2}{k}") } else { k }; }
    (t.ativo, t.titulo, t.artista, t.tocando, t.pos, t.dur, t.lido) = (true, titulo, artista, tocando, pos, dur, Some(Instant::now()));
    (t.repete, t.mistura, t.pode, t.faixa) = (repete, mistura, pode, faixa); Ok(mudou)
}
fn imagem(r: &IRandomAccessStreamReference) -> Result<Vec<u8>> { unsafe {
    let st: IStream = CreateStreamOverRandomAccessStream(&r.OpenReadAsync()?.join()?)?;
    let fab: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
    let q = fab.CreateDecoderFromStream(&st, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
    let (mut w, mut h) = (0, 0); q.GetSize(&mut w, &mut h)?; let l = w.min(h);
    let corte = fab.CreateBitmapClipper()?; corte.Initialize(&q, &WICRect { X: ((w - l) / 2) as i32, Y: ((h - l) / 2) as i32, Width: l as i32, Height: l as i32 })?;
    let esc = fab.CreateBitmapScaler()?; esc.Initialize(&corte, CAPA as u32, CAPA as u32, WICBitmapInterpolationModeFant)?;
    let cv = fab.CreateFormatConverter()?; cv.Initialize(&esc, &GUID_WICPixelFormat32bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
    let mut v = vec![0u8; CAPA * CAPA * 4]; cv.cast::<IWICBitmapSource>()?.CopyPixels(std::ptr::null(), CAPA as u32 * 4, &mut v)?; Ok(v)
} }
