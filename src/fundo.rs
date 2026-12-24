//! Captura ao vivo da área de trabalho (papel de parede + ícones), sem as janelas e sem os próprios widgets.
//! O Windows não deixa capturar Progman/WorkerW direto; então uma janela auxiliar fora da tela recebe
//! miniaturas vivas do DWM dessas camadas e é ela que é capturada. Funciona com Wallpaper Engine.
use windows::core::{w, Interface, Result, BOOL};
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::*;
use windows::Graphics::DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Direct3D11::*, Dwm::*, Dxgi::IDXGIDevice};
use windows::Win32::System::Threading::SetEvent;
use windows::Win32::System::WinRT::{Direct3D11::*, Graphics::Capture::IGraphicsCaptureItemInterop};
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn classe(h: HWND) -> String { let mut c = [0u16; 64]; let n = unsafe { GetClassNameW(h, &mut c) } as usize; String::from_utf16_lossy(&c[..n]) }

unsafe extern "system" fn junta(h: HWND, l: LPARAM) -> BOOL {
    let v = &mut *(l.0 as *mut Vec<HWND>);
    if IsWindowVisible(h).as_bool() { let c = classe(h); if c == "Progman" || (c == "WorkerW" && GetWindow(h, GW_CHILD).is_ok()) { v.push(h); } }
    true.into()
}
/// Camadas da área de trabalho, de trás para a frente.
fn camadas() -> Vec<HWND> { let mut v: Vec<HWND> = vec![]; unsafe { let _ = EnumWindows(Some(junta), LPARAM(&mut v as *mut _ as isize)); } v.reverse(); v }

/// Janela que contém os ícones da área de trabalho; os widgets ficam logo acima dela.
/// Ela nunca pode ser "dona" (owner) das nossas janelas: esse vínculo entre processos une a fila de mouse do
/// Explorer à nossa, e qualquer demora ou captura aqui deixaria a tela inteira sem clique.
pub fn mesa() -> Option<HWND> {
    camadas().into_iter().find(|&h| unsafe { FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None) }.is_ok())
}

unsafe fn nossa(h: HWND) -> bool { let mut p = 0; GetWindowThreadProcessId(h, Some(&mut p)); p == std::process::id() }
unsafe fn atras_de(h: HWND, apos: HWND, mais: SET_WINDOW_POS_FLAGS) -> bool { SetWindowPos(h, Some(apos), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING | mais).is_ok() }
/// Essa janela ainda guarda os ícones? O Wallpaper Engine e as docas trocam os ícones de janela com tudo aberto.
pub fn vale(mesa: HWND) -> bool { unsafe { IsWindow(Some(mesa)).as_bool() && FindWindowExW(Some(mesa), None, w!("SHELLDLL_DefView"), None).is_ok() } }
/// A mesa está na frente de alguma das janelas? É assim no Win+D e, por um instante, em alguns cliques nela.
pub fn cobre(mesa: HWND, janelas: &[HWND]) -> bool { unsafe {
    let mut p = GetWindow(mesa, GW_HWNDNEXT).unwrap_or_default();
    while !p.is_invalid() { if janelas.contains(&p) { return true; } p = GetWindow(p, GW_HWNDNEXT).unwrap_or_default(); }
    false
} }
/// Põe as janelas logo acima da mesa, sem mexer no foco. Vale também quando o Win+D traz a mesa para a frente.
pub fn encaixa(mesa: HWND, janelas: &[HWND]) { unsafe {
    if mesa.is_invalid() || janelas.is_empty() { return; }
    let (mut p, mut achei) = (GetWindow(mesa, GW_HWNDPREV).unwrap_or_default(), 0);
    while !p.is_invalid() && nossa(p) { if janelas.contains(&p) { achei += 1; } p = GetWindow(p, GW_HWNDPREV).unwrap_or_default(); }
    if achei == janelas.len() { return; }
    // depois de uma janela "sempre visível" viraríamos uma também; HWND_TOP é o alto da camada comum
    let apos = if p.is_invalid() || GetWindowLongPtrW(p, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 { HWND_TOP } else { p };
    if janelas.iter().all(|h| atras_de(*h, apos, Default::default())) { return; }
    // O Windows não deixa um programa comum se encaixar atrás da janela de um que roda como administrador (o
    // MyDockFinder, por exemplo), e as nossas ficariam presas na frente de tudo. Então elas vão para trás da mesa e
    // a mesa desce para trás delas: dá na mesma ordem, sem tocar no vizinho.
    for h in janelas { atras_de(*h, mesa, Default::default()); }
    if atras_de(mesa, janelas[0], SWP_ASYNCWINDOWPOS) { return; }
    while !p.is_invalid() && !janelas.iter().all(|h| atras_de(*h, p, Default::default())) { p = GetWindow(p, GW_HWNDPREV).unwrap_or_default(); }
} }

pub struct Fundo {
    aux: HWND, org: (i32, i32), esc: i32, lista: Vec<HWND>, minis: Vec<isize>, item: GraphicsCaptureItem, wd: IDirect3DDevice, evento: HANDLE,
    sessao: Option<(Direct3D11CaptureFramePool, GraphicsCaptureSession)>, quadro: Option<Direct3D11CaptureFrame>,
}

impl Fundo {
    pub fn novo(dev: &ID3D11Device, r: RECT, esc: u32, evento: HANDLE) -> Result<Self> { unsafe {
        unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { DefWindowProcW(h, m, w, l) }
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wp), lpszClassName: w!("GotaEspelho"), ..Default::default() });
        // A captura só aceita janelas "de aplicativo". Para docks e barra de tarefas nunca a verem, ela nasce e
        // aparece como ferramenta e só tira o disfarce no instante de criar a captura. Com o PC ocupado (logo
        // após ligar) o Windows pode recusar, então insiste por até 10 s.
        let esc = esc as i32; let oculto = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let aux = CreateWindowExW(oculto, w!("GotaEspelho"), None, WS_POPUP, -20000, -20000, (r.right - r.left) / esc, (r.bottom - r.top) / esc, None, None, None, None)?;
        let _ = ShowWindow(aux, SW_SHOWNOACTIVATE);
        let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        let tenta = || { SetWindowLongPtrW(aux, GWL_EXSTYLE, WS_EX_NOREDIRECTIONBITMAP.0 as isize); let i = interop.CreateForWindow::<GraphicsCaptureItem>(aux); SetWindowLongPtrW(aux, GWL_EXSTYLE, oculto.0 as isize); i };
        let mut item = tenta();
        for _ in 0..200 {
            if item.is_ok() { break; }
            std::thread::sleep(std::time::Duration::from_millis(50));
            let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
            item = tenta();
        }
        let item = item?;
        let wd: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dev.cast::<IDXGIDevice>()?)?.cast()?;
        let mut f = Self { aux, org: (r.left, r.top), esc, lista: vec![], minis: vec![], item, wd, evento, sessao: None, quadro: None };
        f.confere(); f.retoma()?; Ok(f)
    } }
    /// Refaz as miniaturas se as camadas mudaram (Wallpaper Engine abriu, fechou etc.).
    pub fn confere(&mut self) { unsafe {
        let l = camadas(); if l == self.lista { return; }
        for t in self.minis.drain(..) { let _ = DwmUnregisterThumbnail(t); }
        for &h in &l {
            let Ok(t) = DwmRegisterThumbnail(self.aux, h) else { continue };
            let (mut r, z) = (RECT::default(), DwmQueryThumbnailSourceSize(t).unwrap_or_default());
            let _ = GetWindowRect(h, &mut r); let (x, y) = (r.left - self.org.0, r.top - self.org.1);
            let _ = DwmUpdateThumbnailProperties(t, &DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_OPACITY, fVisible: true.into(), opacity: 255,
                rcDestination: RECT { left: x / self.esc, top: y / self.esc, right: (x + z.cx) / self.esc, bottom: (y + z.cy) / self.esc }, ..Default::default() });
            self.minis.push(t);
        }
        if std::env::var_os("GOTA_LOG").is_some() { for h in &l { let mut r = RECT::default(); let _ = GetWindowRect(*h, &mut r); eprintln!("camada {:?} {} {:?}", h.0, classe(*h), r); } }
        self.lista = l;
    } }
    pub fn retoma(&mut self) -> Result<()> {
        if self.sessao.is_some() { return Ok(()); }
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&self.wd, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, self.item.Size()?)?;
        let ev = self.evento.0 as isize;
        pool.FrameArrived(&TypedEventHandler::new(move |_, _| { unsafe { let _ = SetEvent(HANDLE(ev as _)); } Ok(()) }))?;
        let s = pool.CreateCaptureSession(&self.item)?;
        let _ = s.SetIsBorderRequired(false); let _ = s.SetIsCursorCaptureEnabled(false);
        s.StartCapture()?; self.sessao = Some((pool, s)); Ok(())
    }
    pub fn pausa(&mut self) { self.quadro = None; if let Some((p, s)) = self.sessao.take() { let _ = s.Close(); let _ = p.Close(); } }
    /// Quadro mais recente, se chegou algum. A textura é usada direto, sem cópia.
    pub fn quadro_novo(&mut self) -> Option<ID3D11Texture2D> {
        let mut novo = None;
        while let Ok(f) = self.sessao.as_ref()?.0.TryGetNextFrame() { if let Some(q) = self.quadro.replace(f) { let _ = q.Close(); } novo = self.textura(); }
        novo
    }
    pub fn textura(&self) -> Option<ID3D11Texture2D> { unsafe { self.quadro.as_ref()?.Surface().ok()?.cast::<IDirect3DDxgiInterfaceAccess>().ok()?.GetInterface().ok() } }
}
