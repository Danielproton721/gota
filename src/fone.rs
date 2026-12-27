//! O fone Bluetooth: qual é, se está conectado e quanta bateria tem.
//! O Windows já sabe do fone inteiro (é o número de Configurações > Bluetooth). Os AirPods e muitos parecidos também anunciam
//! no ar a carga de cada lado e do estojo; esse anúncio é aberto, e o Gota só o escuta com o fone conectado e o widget à vista.
//! Nada é enviado: nem ao fone, nem à internet.
use std::sync::{atomic::{AtomicBool, Ordering::Relaxed}, mpsc::*, Mutex};
use std::time::{Duration, Instant};
use windows::core::{Result, GUID, PCWSTR};
use windows::Devices::Bluetooth::Advertisement::*;
use windows::Foundation::TypedEventHandler;
use windows::Storage::Streams::DataReader;
use windows::Win32::Devices::{DeviceAndDriverInstallation::*, Properties::*};
use windows::Win32::Foundation::*;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_FONE: u32 = WM_APP + 10;
pub const ESQ: usize = 0;
pub const DIR: usize = 1;
pub const ESTOJO: usize = 2;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Fone {
    pub nome: String, pub conectado: bool,
    /// Headphone, de arco (ou fone de ouvido, com estojo)? E um número que distingue este aparelho dos outros nas preferências.
    pub arco: bool, pub id: u32,
    /// O número do Windows, para o fone inteiro. Desconectado, é o último que ele deu.
    pub geral: Option<u8>,
    /// Lado esquerdo, direito e estojo, quando o fone anuncia; e quais estão carregando.
    pub partes: [Option<u8>; 3], pub carga: [bool; 3],
}
impl Fone {
    /// Do jeito que vai para a tela: o tipo que a pessoa escolheu para este aparelho vale mais que o reconhecido. Headphone não tem lados nem estojo.
    pub fn veste(mut self, c: &crate::config::Config) -> Self { if let Some(t) = c.fones.iter().find(|x| x.0 == self.id) { self.arco = t.1 == 2; } if self.arco { self.geral = self.carga_geral(); self.partes = [None; 3]; self.carga = [false; 3]; } self }
    /// O fone diz a carga de cada lado?
    pub fn lados(&self) -> bool { self.partes[ESQ].is_some() || self.partes[DIR].is_some() }
    /// A carga do conjunto: o número do Windows ou, sem ele, o lado mais vazio.
    pub fn carga_geral(&self) -> Option<u8> { self.geral.or_else(|| self.partes[..ESTOJO].iter().flatten().min().copied()) }
    pub fn baixa(&self) -> bool { self.partes[..ESTOJO].iter().flatten().chain(self.geral.iter().filter(|_| !self.lados())).any(|v| *v <= BAIXA) }
}
/// Daqui para baixo a carga aparece em âmbar.
pub const BAIXA: u8 = 20;
static FONE: Mutex<Option<Fone>> = Mutex::new(None);
/// Num ensaio com fone de mentira, o de verdade não se mete.
static FINGE: AtomicBool = AtomicBool::new(false);
pub fn estado() -> Option<Fone> { FONE.lock().unwrap().clone() }
/// Há algum fone pareado neste PC? Decide se o widget já nasce ligado.
pub fn tem() -> bool { static T: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *T.get_or_init(|| unsafe { !pares().is_empty() }) }
/// Fone de exemplo, para imagens sem o aparelho de ninguém.
pub fn demo() -> Fone { Fone { nome: "Meu fone".into(), conectado: true, arco: false, id: 0, geral: None, partes: [Some(90), Some(80), Some(60)], carga: [false, false, true] } }
/// Nos ensaios: "nome,1,80" ou "nome,1,,90,80,60". O tipo sai do nome, como nos de verdade.
pub fn finge(t: &str) { FINGE.store(true, Relaxed); let v: Vec<&str> = t.split(',').collect(); let n = |i: usize| v.get(i).and_then(|x| x.trim().parse().ok()); *FONE.lock().unwrap() = Some(Fone { nome: v[0].into(), conectado: n(1) == Some(1), arco: de_arco(v[0], None), id: numero(v[0]), geral: n(2), partes: [n(3), n(4), n(5)], carga: [false, false, v.get(6) == Some(&"c")] }); }

const BATERIA: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5), pid: 2 };
const LIGADO: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x83DA6326_97A6_4088_9453_A1923F573B29), pid: 15 };
const CLASSE: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x2BD67D8B_8BEB_48D5_87E0_6CDA3428040A), pid: 10 };
const QUANDO: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x2BD67D8B_8BEB_48D5_87E0_6CDA3428040A), pid: 11 };
const NOME: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0xA45C254E_DF1C_4EFD_8020_67D146A850E0), pid: 14 };

unsafe fn le(no: u32, k: &DEVPROPKEY) -> Option<Vec<u8>> {
    let (mut t, mut v, mut n) = (DEVPROPTYPE::default(), vec![0u8; 512], 512u32);
    (CM_Get_DevNode_PropertyW(no, k, &mut t, Some(v.as_mut_ptr()), &mut n, 0) == CR_SUCCESS).then(|| { v.truncate(n as usize); v })
}
unsafe fn no(id: &str) -> Option<u32> { let w: Vec<u16> = id.encode_utf16().chain([0]).collect(); let mut n = 0; (CM_Locate_DevNodeW(&mut n, PCWSTR(w.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) == CR_SUCCESS).then_some(n) }
/// Tudo o que está pareado, uma linha para o aparelho e uma para cada serviço dele.
unsafe fn ids() -> Vec<String> {
    let f = windows::core::w!("BTHENUM"); let m = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT; let mut n = 0;
    if CM_Get_Device_ID_List_SizeW(&mut n, f, m) != CR_SUCCESS || n == 0 { return vec![]; }
    let mut b = vec![0u16; n as usize + 64]; if CM_Get_Device_ID_ListW(f, &mut b, m) != CR_SUCCESS { return vec![]; }
    b.split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
}

/// Um aparelho de som pareado. `modelo` só existe nos da Apple, e é igual ao que eles anunciam no ar.
struct Par { ender: String, no: u32, maos: Option<u32>, modelo: Option<u16> }
unsafe fn pares() -> Vec<Par> {
    let v: Vec<String> = ids().iter().map(|s| s.to_uppercase()).collect();
    v.iter().filter_map(|s| {
        let ender = s.strip_prefix("BTHENUM\\DEV_")?.get(..12)?; let n = no(s)?;
        // só fones: som na classe principal e nada de caixa (5), aparelho de som (10) ou carro (8)
        let c = u32::from_le_bytes(le(n, &CLASSE)?.get(..4)?.try_into().ok()?); if c >> 8 & 31 != 4 || matches!(c >> 2 & 63, 5 | 8 | 10) { return None; }
        let serv = |g: &str| v.iter().find(|x| x.starts_with(&format!("BTHENUM\\{{{g}")) && x.contains(ender));
        let modelo = v.iter().filter(|x| x.contains(ender)).find_map(|x| u16::from_str_radix(x.split("_VID&0001004C_PID&").nth(1)?.get(..4)?, 16).ok());
        Some(Par { ender: ender.into(), no: n, maos: serv("0000111E").and_then(|x| no(x)), modelo })
    }).collect()
}
unsafe fn ligado(p: &Par) -> bool { le(p.no, &LIGADO).is_some_and(|v| v.first().is_some_and(|b| *b != 0)) }
unsafe fn bateria(p: &Par) -> Option<u8> { [p.maos, Some(p.no)].into_iter().flatten().find_map(|n| le(n, &BATERIA)?.first().copied().filter(|b| *b <= 100)) }
unsafe fn chamado(p: &Par) -> String { le(p.no, &NOME).map(|v| String::from_utf16_lossy(&v.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect::<Vec<_>>())).unwrap_or_default() }
unsafe fn ultima(p: &Par) -> u64 { le(p.no, &QUANDO).and_then(|v| Some(u64::from_le_bytes(v.get(..8)?.try_into().ok()?))).unwrap_or(0) }

/// Um número para o aparelho, para lembrar a escolha da pessoa sem guardar o endereço dele.
fn numero(s: &str) -> u32 { s.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)) }
/// Headphone (de arco) ou fone de ouvido? O Bluetooth não conta: os dois se apresentam como "headset" ou "headphones", sem regra.
/// Nos da Apple e da Beats o modelo decide; nos outros, o nome. Sem pista nenhuma, é fone de ouvido, o mais comum.
fn de_arco(nome: &str, modelo: Option<u16>) -> bool {
    if let Some(m) = modelo { return matches!(m, 0x2006 | 0x2009 | 0x200A | 0x200C | 0x2017 | 0x201F | 0x2025); }      // Solo3, Studio3, AirPods Max, Solo Pro, Studio Pro, Max USB-C, Solo 4
    let n = nome.to_lowercase(); let v: Vec<&str> = n.split(|c: char| !c.is_alphanumeric()).filter(|s| !s.is_empty()).collect(); let n = format!(" {} ", v.join(" ")); let tem = |l: &[&str]| l.iter().any(|x| n.contains(x));
    // o número logo depois de uma palavra, junto ("tune510bt") ou separado ("tune 510")
    let num = |w: &str| v.iter().enumerate().find_map(|(i, s)| { let r = s.strip_prefix(w)?; let r = if r.is_empty() { v.get(i + 1)? } else { r }; r.chars().take_while(char::is_ascii_digit).collect::<String>().parse::<u32>().ok() });
    if tem(&["headphone", "over ear", "on ear", "pods max", " air max ", " p9 max"]) { return true; }
    if tem(&["buds", "pods", "dots", "earphone", "earbud", "tws", "in ear", "true wireless", "fone de ouvido", " wf ", "freeclip", "liberty", "enco "]) { return false; }
    tem(&["headset", " wh ", " whch", "quietcomfort", "bose qc", "bose nc", "noise cancelling 7", "beats solo", "beats studio", "momentum", "marshall major", "marshall monitor", "arctis", "blackshark", "barracuda", "kraken", "hyperx", "cloud ii", "cloud iii", "life q", "space q", "space one", "p47", "crusher", "hesh"])
        || ["tune", "live", "t", "e"].iter().any(|w| n.contains(" jbl ") && num(w).is_some_and(|x| (400..800).contains(&x) || *w == "e" && matches!(x, 35 | 45 | 55 | 65))) || num("tune").is_some_and(|x| (500..800).contains(&x)) || num("hd").is_some_and(|x| (200..900).contains(&x)) || n.contains(" edifier ") && num("w").is_some_and(|x| (600..900).contains(&x))
}

/// O que um fone anunciou: modelo, partes, quais carregam e a força do sinal.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Anuncio { modelo: u16, partes: [Option<u8>; 3], carga: [bool; 3], forca: i16 }
/// Mensagem de proximidade da Apple (tipo 7, 25 bytes): a carga vem de dez em dez, e 15 quer dizer que a parte não está ao alcance.
fn anuncio(d: &[u8], forca: i16) -> Option<Anuncio> {
    if d.len() < 9 || d[0] != 0x07 || d[1] != 0x19 { return None; }
    let v = |n: u8| (n <= 10).then_some(n * 10); let vira = d[5] & 0x20 == 0;      // quem fala é um dos lados, e conta a si mesmo primeiro
    let (a, b, c) = (d[6] >> 4, d[6] & 15, d[7] >> 4); let (e, r) = if vira { (a, b) } else { (b, a) }; let (ce, cr) = if vira { (c & 2 != 0, c & 1 != 0) } else { (c & 1 != 0, c & 2 != 0) };
    Some(Anuncio { modelo: u16::from_le_bytes([d[3], d[4]]), partes: [v(e), v(r), v(d[7] & 15)], carga: [ce && v(e).is_some(), cr && v(r).is_some(), c & 4 != 0 && v(d[7] & 15).is_some()], forca })
}
/// O anúncio não diz de quem é. Pode ser do fone de um vizinho, então precisa vir de perto e combinar com o que o Windows sabe deste.
fn e_deste(a: &Anuncio, modelo: Option<u16>, geral: Option<u8>) -> bool {
    a.forca >= -65 && modelo.is_none_or(|m| m == a.modelo) && (modelo.is_some() || geral.is_some_and(|g| a.partes[..2].iter().flatten().any(|p| p.abs_diff(g) <= 10)))
}

struct Escuta(BluetoothLEAdvertisementWatcher);
impl Escuta {
    fn nova(tx: Sender<Pedido>, cru: bool) -> Result<Self> {
        let w = BluetoothLEAdvertisementWatcher::new()?; w.SetScanningMode(BluetoothLEScanningMode::Passive)?;
        w.Received(&TypedEventHandler::new(move |_, a: windows::core::Ref<BluetoothLEAdvertisementReceivedEventArgs>| {
            let a = a.ok()?; let f = a.RawSignalStrengthInDBm()?;
            if cru { let l = a.Advertisement()?.ManufacturerData()?.into_iter().map(|m| Ok(format!("{:04x}", m.CompanyId()?))).collect::<Result<Vec<_>>>()?; println!("  sinal, fabricante {l:?}"); }
            for m in a.Advertisement()?.GetManufacturerDataByCompanyId(0x004C)? {
                let b = m.Data()?; let mut d = vec![0u8; b.Length()? as usize]; DataReader::FromBuffer(&b)?.ReadBytes(&mut d)?;
                if cru { println!("  anúncio tipo {:02x}, {} bytes, {f} dBm {}", d.first().copied().unwrap_or(0), d.len(), anuncio(&d, f).map_or(String::new(), |a| format!("{a:?}"))); }
                if let Some(n) = anuncio(&d, f) { let _ = tx.send(Pedido::Ouviu(n)); }
            } Ok(())
        }))?;
        w.Start()?; Ok(Self(w))
    }
}
impl Drop for Escuta { fn drop(&mut self) { let _ = self.0.Stop(); } }

#[allow(private_interfaces)]
pub enum Pedido { /** O widget está ligado? E à vista? */ Olha(bool, bool), Ouviu(Anuncio) }
/// De quanto em quanto tempo o rádio escuta os anúncios, e por quanto. Sem resposta, as tentativas se espaçam: há fone que não anuncia nada.
const ESCUTA: Duration = Duration::from_secs(6);
fn descanso(vazias: u32) -> Duration { Duration::from_secs(if vazias < 3 { 24 } else { 300 }) }
/// Olha o fone uma vez por segundo enquanto o widget estiver ligado, mesmo atrás de outras janelas: é o que permite avisar quando ele cai.
/// Cada olhada lê duas propriedades que o Windows já tem prontas, e leva um décimo de milésimo de segundo.
pub fn inicia(janela: HWND) -> Sender<Pedido> {
    let (tx, rx) = channel(); let (j, eco) = (janela.0 as isize, tx.clone());
    let _ = std::thread::Builder::new().stack_size(512 * 1024).spawn(move || unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED); let (mut olha, mut prox) = ((false, false), Instant::now());
        let (mut lista, mut lida): (Vec<Par>, Option<Instant>) = (vec![], None); let mut atual = String::new(); let mut caiu = 0;
        let (mut escuta, mut vira, mut vazias, mut chegou): (Option<Escuta>, Instant, u32, bool) = (None, Instant::now(), 0, false); let mut ouvido: Option<(Anuncio, Instant)> = None; let (mut modelo, mut geral) = (None, None);
        loop {
            let r = if olha.0 { rx.recv_timeout(prox.saturating_duration_since(Instant::now())) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
            match r { Ok(Pedido::Olha(a, b)) => { if a && !olha.0 { prox = Instant::now(); } olha = (a, b); if !a { escuta = None; } continue; } Ok(Pedido::Ouviu(a)) => { if e_deste(&a, modelo, geral) { ouvido = Some((a, Instant::now())); chegou = true; } continue; } Err(RecvTimeoutError::Timeout) => {} Err(_) => return }
            prox = Instant::now() + Duration::from_secs(1);
            if lida.is_none_or(|t| t.elapsed().as_secs() >= 10) { lista = pares(); lida = Some(Instant::now()); }
            let velho = estado(); let era = velho.as_ref().is_some_and(|f| f.conectado);
            // fica com o de agora enquanto ele estiver ligado; senão, com outro que esteja; sem nenhum, com o último que foi usado
            let ligados: Vec<bool> = lista.iter().map(|p| ligado(p)).collect(); let dele = lista.iter().position(|p| p.ender == atual);
            let qual = dele.filter(|i| ligados[*i]).or_else(|| ligados.iter().position(|l| *l)).or(dele).or_else(|| (0..lista.len()).max_by_key(|i| ultima(&lista[*i])));
            let Some(p) = qual.map(|i| &lista[i]) else {      // nenhum pareado, ou o Bluetooth foi desligado
                let mut f = velho.clone().unwrap_or_default(); f.geral = f.carga_geral(); (f.conectado, f.partes, f.carga) = (false, [None; 3], [false; 3]); escuta = None; ouvido = None; if velho.as_ref() != Some(&f) { avisa(f, j); } continue;
            };
            let lig = ligados[qual.unwrap_or(0)]; let mesmo = p.ender == atual;
            // uma queda de um segundo só não é despedida
            if mesmo && era && !lig { caiu += 1; if caiu < 2 { continue; } } caiu = 0;
            if !mesmo || lig != era { ouvido = None; vazias = 0; chegou = false; escuta = None; vira = Instant::now(); } atual.clone_from(&p.ender); modelo = p.modelo; geral = bateria(p);
            if !(lig && olha.1) { escuta = None; vira = vira.max(Instant::now()); }
            else if Instant::now() >= vira { if escuta.take().is_some() { vazias = if chegou { 0 } else { vazias + 1 }; vira = Instant::now() + descanso(vazias); } else { chegou = false; escuta = Escuta::nova(eco.clone(), false).ok(); vira = Instant::now() + if escuta.is_some() { ESCUTA } else { descanso(9) }; } }
            if ouvido.is_some_and(|o| o.1.elapsed().as_secs() > 900) { ouvido = None; }
            let mut n = Fone { nome: chamado(p), conectado: lig, arco: false, id: numero(&p.ender), geral, partes: [None; 3], carga: [false; 3] }; n.arco = de_arco(&n.nome, p.modelo); if n.nome.is_empty() { n.nome = "Fone Bluetooth".into(); }
            if lig { if let Some((a, _)) = ouvido { n.partes = a.partes; n.carga = a.carga; } } else if geral.is_none() { n.geral = velho.as_ref().filter(|_| mesmo).and_then(Fone::carga_geral); }
            if velho.as_ref() != Some(&n) { avisa(n, j); }
        }
    });
    tx
}
fn avisa(f: Fone, j: isize) { if FINGE.load(Relaxed) { return; } *FONE.lock().unwrap() = Some(f); unsafe { let _ = PostMessageW(Some(HWND(j as _)), WM_FONE, WPARAM(0), LPARAM(0)); } }
/// `--fone`: mostra o que está pareado, o estado do fone e o que ele anuncia, por vinte segundos. Sem endereços.
pub fn mostra() { unsafe {
    let _ = RoInitialize(RO_INIT_MULTITHREADED); let t = Instant::now(); let v = pares(); println!("{} fones pareados, lidos em {:.1} ms", v.len(), t.elapsed().as_secs_f32() * 1000.0);
    for p in &v { let t = Instant::now(); let (l, b) = (ligado(p), bateria(p)); println!("  {} {} conectado={l} bateria={b:?} modelo={:04x?} última={} ({:.2} ms)", chamado(p), if de_arco(&chamado(p), p.modelo) { "(headphone)" } else { "(fone de ouvido)" }, p.modelo, ultima(p) / 10_000_000, t.elapsed().as_secs_f32() * 1000.0); }
    let (tx, rx) = channel(); match Escuta::nova(tx, true) { Ok(e) => { std::thread::sleep(Duration::from_secs(20)); println!("escuta: {:?}", e.0.Status()); } Err(e) => println!("sem escuta: {e}") } println!("{} anúncios de fone", rx.try_iter().count());
} }

#[cfg(test)]
mod testes {
    use super::*;
    const A: [u8; 27] = [0x07, 0x19, 0x01, 0x0E, 0x20, 0x20, 0x98, 0x15, 0x31, 0x00, 0x00, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    #[test] fn le_o_anuncio() {
        let a = anuncio(&A, -40).unwrap(); assert_eq!((a.modelo, a.partes, a.carga), (0x200E, [Some(80), Some(90), Some(50)], [true, false, false]));
        let mut b = A; b[5] = 0; b[7] = 0x4F; let b = anuncio(&b, -40).unwrap(); assert_eq!((b.partes, b.carga), ([Some(90), Some(80), None], [false; 3]));      // o outro lado falando, sem estojo
        assert!(anuncio(&A[..6], -40).is_none() && anuncio(&[0x10, 0x05, 1, 2, 3, 4, 5, 6, 7], -40).is_none());
    }
    #[test] fn separa_headphone_de_fone_de_ouvido() {
        for n in ["WH-1000XM4", "WH-CH520", "JBL TUNE510BT", "JBL Tune 720BT", "JBL LIVE660NC", "JBL T450BT", "JBL E55BT", "Bose QuietComfort 45", "Bose QC35 II", "Beats Studio Pro", "AirPods Max", "Air Max", "HD 450BT", "MOMENTUM 4", "Soundcore Life Q30", "EDIFIER W820NB", "Arctis Nova 7", "HyperX Cloud II", "P47", "Bluetooth Headphone", "Galaxy Over-Ear"] { assert!(de_arco(n, None), "{n}"); }
        for n in ["", "X15", "AirPods Pro", "WF-1000XM5", "Galaxy Buds2 Pro", "Redmi Buds 4", "JBL TUNE 225TWS", "JBL TUNE215BT", "JBL Wave Buds", "JBL TUNE FLEX", "Bose QuietComfort Earbuds", "MOMENTUM True Wireless 3", "Beats Studio Buds", "Soundcore Liberty 4", "Nothing Ear (2)", "Mi AirDots", "FreeBuds 5i", "i12", "QCY T13", "Moto Buds", "Edifier X3", "E6S", "Pro 6"] { assert!(!de_arco(n, None), "{n}"); }
        assert!(de_arco("Fone da sala", Some(0x200A)) && !de_arco("Headphone", Some(0x200E)));      // o modelo vale mais que o nome, que a pessoa pode trocar
    }
    #[test] fn o_tipo_escolhido_vale_mais() {
        let mut c = crate::config::Config::padrao(); let f = Fone { id: 7, ..demo() }; let v = f.clone().veste(&c); assert!(!v.arco && v.lados());
        c.fones = vec![(7, 2)]; let v = f.clone().veste(&c); assert!(v.arco && !v.lados() && v.geral == Some(80)); c.fones = vec![(8, 2)]; assert!(!f.veste(&c).arco);
    }
    #[test] fn nao_confunde_com_o_vizinho() {
        let a = anuncio(&A, -50).unwrap(); assert!(e_deste(&a, None, Some(80)) && e_deste(&a, Some(0x200E), None));
        assert!(!e_deste(&a, None, Some(40)) && !e_deste(&a, None, None) && !e_deste(&a, Some(0x2002), Some(80)) && !e_deste(&Anuncio { forca: -80, ..a }, Some(0x200E), Some(80)));
    }
}
