#![windows_subsystem = "windows"]
//! Gota: widgets de vidro na área de trabalho. Uma camada transparente desenha tudo na GPU;
//! cada widget tem uma janelinha invisível só para receber o mouse.
#[cfg(feature = "filme")] mod filme;
mod carro; mod cartao; mod claude; mod estojo; mod fone; mod som; mod ia; mod novidades; mod sensores; mod tela; mod config; mod fisica; mod fundo; mod gpu; mod instalador; mod musica; mod painel; mod pele; mod pincel; mod retro; mod ui; mod widgets;

use config::*;
use fisica::{projeta, Bolhas, Mola};
use gpu::{Cena, Gpu, Regiao, MAX_W};
use pincel::Pincel;
use std::time::Instant;
use widgets::*;
use windows::core::{w, Result, BOOL, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::{LibraryLoader::*, Registry::*, SystemInformation::*, Power::*, Threading::*, WinRT::*};
use windows::Win32::UI::{Accessibility::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*};

const WM_BANDEJA: u32 = WM_APP + 2;
const WM_REVE: u32 = WM_APP + 3;
const REVER: std::time::Duration = std::time::Duration::from_millis(120);
const WM_OLA: u32 = WM_APP + 4;

struct Widget { hwnd: HWND, ligado: bool, x: Mola, y: Mola, escala: Mola, opac: Mola, foco: Mola, lx: Mola, ly: Mola, mistura: Mola, ex: Mola, ey: Mola,
    /// Escala do widget (zoom do monitor, tamanho do texto e tamanho escolhido) e o monitor em que ele está.
    z: Mola, tela: isize,
    /// De onde vem a luz no vidro dele: acompanha o mouse em cima do widget e volta ao lugar (`REPOUSO`) quando ele sai.
    luz: (Mola, Mola) }
/// A luz em repouso: do alto, um pouco à esquerda.
const REPOUSO: (f32, f32) = (-0.55, -0.83);
struct Arrasto { i: usize, dx: f32, dy: f32, inicio: (f32, f32), vx: f32, vy: f32, quando: Instant, andou: f32, moveu: bool, /** Escala no último movimento. */ z: f32 }

struct App {
    /// Camada de vidro e a janela dos ícones do Explorer, que fica logo abaixo dela.
    camada: HWND, mesa: HWND,
    /// Quando conferir a ordem das janelas de novo, logo depois de um clique ou troca de programa.
    rever: Option<Instant>,
    #[cfg(feature = "filme")] filme: Option<filme::Filme>,
    cfg: Config, gpu: Gpu, fundo: fundo::Fundo, w: Vec<Widget>, bolhas: Bolhas,
    /// A maior escala entre widgets e monitores: é dela que sai o tamanho das texturas.
    e: f32, org: (i32, i32),
    /// Onde cada widget foi deixado. Quem se afasta de um vizinho que cresceu volta para cá quando ele encolhe.
    casa: [(f32, f32); N],
    /// Pares que a pessoa deixou encostados de propósito: esses não se afastam.
    juntos: [[bool; N]; N],
    /// Aparência, sempre a caminho do que o painel pede: refração, prisma, opacidade, luz, sombra, disco, placa e raio dos cantos.
    est: [Mola; 8],
    /// Entre os dois vidros; `retro` é quanto do Windows 98 já entrou.
    tema: Mola, retro: Mola, uniao: Mola, fosco: Mola, sdf_mix: Mola, arrasto: Option<Arrasto>, sobre: Option<usize>, ocultos: bool,
    ini: Instant, ult: Instant, minuto: u16, dia: u16, sis: Sis, sens: std::sync::mpsc::Sender<sensores::Pedido>, mus: std::sync::mpsc::Sender<musica::Cmd>,
    /// Os limites de cada IA, e os anéis: o de fora, girando (trabalha), pulsando (espera a pessoa), o de dentro e o âmbar dos dois. `volta` é o passo do giro no 98.
    ias: ia::Leitura, iat: std::sync::mpsc::Sender<ia::Pedido>, anel: [[Mola; 6]; NANEL], volta: u32,
    /// Tema Painel: quanto já entrou, os ponteiros (widget, desenho e mola), a hora em que deu a partida e se ainda vai dar. `antiga` e `antes`: como eram as preferências e as escalas antes da última troca.
    carro: Mola, pont: Vec<(usize, carro::Ponteiro, Mola)>, partida: Option<f32>, espera: bool, parte: bool, antiga: Config, antes: [f32; N],
    /// Som do carro: volume, giro do botão (ângulo do mouse), até quando mostrar "VOLUME", o que se pediu para ouvir, passo do letreiro e se falta redesenhar.
    som: std::sync::mpsc::Sender<som::Pedido>, vol: Option<f32>, giro: Option<f32>, diz_vol: f32, olha: (bool, bool), letreiro: usize, deve: bool,
    /// O fone (None até a primeira leitura), a animação dele e o que se pediu para olhar.
    fone: Option<fone::Fone>, cena: estojo::Cena, radio: std::sync::mpsc::Sender<fone::Pedido>, espia: (bool, bool),
    msg: HWND, taskbar: u32, sujo: bool, tiques: u32,
    /// Só para medir desempenho: GOTA_SEMPRE=1 desliga a pausa automática.
    /// `mudo`: conferência sem mostrar nada na tela nem gravar preferências.
    /// Versão nova encontrada e a hora da próxima consulta.
    nova: Option<novidades::Nova>, busca: Instant,
    sempre: bool, mudo: bool, fixo: bool, log: bool, conta: (u32, u32),
    /// Economia: na bateria, em vídeo integrado ou se os quadros atrasarem, desenha menos e com menos amostras.
    calmo: u32, amostras: f32, lentos: u32, sem_ambiente: bool, na_bateria: bool, andava: bool,
}

static mut APP: *mut App = std::ptr::null_mut();
fn app() -> Option<&'static mut App> { unsafe { APP.as_mut() } }

impl App {
    fn slot_y(&self, i: usize) -> u32 { slot(i, self.e) }
    fn meia(&self, i: usize) -> (f32, f32) { let (t, e) = (tam(i, &self.cfg), self.w[i].z.alvo); (t.0 * e / 2.0, t.1 * e / 2.0) }
    fn zoom_em(&self, i: usize, x: f32, y: f32) -> f32 { escala(&self.cfg, i, &tela::em(x as i32 + self.org.0, y as i32 + self.org.1)) }

    /// Acerta a escala de um widget pelo monitor em (x, y). Devolve se mudou.
    fn zoom(&mut self, i: usize, x: f32, y: f32) -> bool {
        let z = self.zoom_em(i, x, y); let velho = self.cfg.solido(); let w = &mut self.w[i]; w.tela = tela::id(x as i32 + self.org.0, y as i32 + self.org.1);
        if (z - w.z.alvo).abs() < 1e-3 { return false; }
        if velho { w.z.fixa(z); } else { w.z.alvo = z; }
        true
    }
    /// Acerta a escala de todos e o tamanho das texturas. Devolve quem mudou de tamanho e se as texturas são outras (aí todos se redesenham).
    fn afere(&mut self) -> ([bool; N], bool) {
        let v: [bool; N] = std::array::from_fn(|i| { let (x, y) = (self.w[i].x.alvo, self.w[i].y.alvo); self.zoom(i, x, y) });
        let m = maior_escala(&self.cfg); let novas = m != self.e; self.e = m;
        if novas || v.contains(&true) { self.texturas(); } (v, novas)
    }
    fn texturas(&mut self) { let (at, sd) = texturas(self.e, self.w[RELOGIO].z.alvo); if self.gpu.escala(at, sd).is_err() { self.cfg.grava(); reinicia(); } }
    /// Tamanho novo: limpa a faixa inteira antes, para a transição não mostrar o desenho antigo cortado.
    fn limpa(&mut self, i: usize) { let (l, a) = MAX[i]; let vazio = Pincel::novo(l, a, self.w[i].z.alvo); self.gpu.conteudo(self.slot_y(i), vazio.w as u32, vazio.h as u32, &vazio.px, true); }
    fn refaz(&mut self, i: usize) { self.limpa(i); if i == RELOGIO { self.hora(false); } self.pinta(i, true); self.recorta(i); self.janela_no_lugar(i); self.sujo = true; }
    /// O zoom de um monitor ou o tamanho do texto mudou nas configurações do Windows?
    fn confere(&mut self) {
        if self.arrasto.is_some() { return; }
        let (v, novas) = self.afere(); if !novas && !v.contains(&true) { return; }
        for i in 0..N { if v[i] { self.refaz(i); } else if novas { self.pinta(i, false); } } self.arruma(); self.guarda();
    }
    /// Anota onde a pessoa deixou cada widget e quais ficaram encostados, com as escalas `e` e as alturas `alt` daquela hora.
    fn assenta(&mut self, e: [f32; N], alt: [f32; N]) {
        self.casa = std::array::from_fn(|i| (self.w[i].x.alvo, self.w[i].y.alvo)); let m: [(f32, f32); N] = std::array::from_fn(|i| { let t = tam(i, &self.cfg); (t.0 * e[i] / 2.0, alt[i] * e[i] / 2.0) }); let topo = |i: usize| self.casa[i].1 - (tam(i, &self.cfg).1 - alt[i]) * e[i] / 2.0;
        self.juntos = std::array::from_fn(|i| std::array::from_fn(|j| { let (a, b) = (self.casa[i], self.casa[j]); let g = 10.0 * e[i].min(e[j]) - 1.0; self.w[i].ligado && self.w[j].ligado && (a.0 - b.0).abs() < m[i].0 + m[j].0 + g && (topo(i) - topo(j)).abs() < m[i].1 + m[j].1 + g }));
    }
    /// Quando alguém muda de tamanho ou aparece, quem ficou em cima do vizinho vai para o lugar livre mais próximo.
    fn arruma(&mut self) {
        for (w, c) in self.w.iter_mut().zip(self.casa) { w.x.alvo = c.0; w.y.alvo = c.1; }
        // quem está mais perto de um canto da tela fica; os outros se afastam dele
        let canto = |i: usize| { let (x, y) = (self.w[i].x.alvo, self.w[i].y.alvo); let (x0, x1, y0, y1) = self.limites(i, x, y); (x - x0).min(x1 - x).max(0.0).hypot((y - y0).min(y1 - y).max(0.0)) };
        let mut ordem: Vec<(f32, usize)> = (0..N).filter(|i| self.cfg.ligado[*i]).map(|i| (if self.cfg.pos[i].is_none() { let m = self.meia(i); 1e9 - m.0 * m.1 } else { canto(i) }, i)).collect(); ordem.sort_by(|a, b| a.0.total_cmp(&b.0));      // quem acabou de chegar não tira ninguém do lugar, e os maiores escolhem antes
        let mut postos: Vec<(f32, f32, f32, f32, usize)> = vec![]; let juntos = self.juntos;
        for (_, i) in ordem {
            self.prende(i); let (x, y) = (self.w[i].x.alvo, self.w[i].y.alvo); let (hx, hy) = self.meia(i); let (x0, x1, y0, y1) = self.limites(i, x, y); let g = 20.0 * self.w[i].z.alvo;
            let livre = |x: f32, y: f32, g: f32| postos.iter().all(|p| juntos[i][p.4] || (x - p.0).abs() > hx + p.2 + g || (y - p.1).abs() > hy + p.3 + g);
            if !livre(x, y, g * 0.5) {
                let (mut xs, mut ys) = (vec![x, x0, x1], vec![y, y0, y1]);
                for p in &postos { xs.extend([p.0 - p.2 - hx - g, p.0 + p.2 + hx + g, p.0, p.0 - p.2 + hx, p.0 + p.2 - hx]); ys.extend([p.1 - p.3 - hy - g, p.1 + p.3 + hy + g, p.1, p.1 - p.3 + hy, p.1 + p.3 - hy]); }
                let vaga = xs.iter().flat_map(|a| ys.iter().map(move |b| (*a, *b))).filter(|(a, b)| *a >= x0 && *a <= x1 && *b >= y0 && *b <= y1 && livre(*a, *b, g - 1.0)).min_by(|a, b| (a.0 - x).hypot(a.1 - y).total_cmp(&(b.0 - x).hypot(b.1 - y)));
                // sem vaga em lugar nenhum, o ponto que encobre menos
                let encobre = |x: f32, y: f32| postos.iter().map(|p| (hx + p.2 - (x - p.0).abs()).max(0.0) * (hy + p.3 - (y - p.1).abs()).max(0.0)).sum::<f32>();
                let vaga = vaga.or_else(|| xs.iter().flat_map(|a| ys.iter().map(move |b| (*a, *b))).filter(|(a, b)| *a >= x0 && *a <= x1 && *b >= y0 && *b <= y1).min_by(|a, b| encobre(a.0, a.1).total_cmp(&encobre(b.0, b.1))));
                if let Some((a, b)) = vaga { self.w[i].x.alvo = a; self.w[i].y.alvo = b; }
            }
            self.janela_no_lugar(i); postos.push((self.w[i].x.alvo, self.w[i].y.alvo, hx, hy, i));
        }
        self.sujo = true;
    }

    /// Redesenha o conteúdo de um widget. `anima` faz a troca suave (música nova, dia novo, tema).
    fn pinta(&mut self, i: usize, anima: bool) {
        if !self.w[i].ligado { return; }
        if self.cfg.carro() { return self.pinta_carro(i); }
        let t = agora(); let c = &self.cfg; let velho = c.w98();
        let (l, a) = tam(i, c); let mut p = Pincel::novo(l, a, self.w[i].z.alvo);
        if i != RELOGIO || c.e(ROSTO) == 1 { let k = folga(c); p.e *= k; p.ox = (p.w as f32 * (1.0 - k) / 2.0).round() as i32; p.oy = (p.h as f32 * (1.0 - k) / 2.0).round() as i32; }
        match i {
            RELOGIO if velho => retro::relogio(&mut p, &t, c, false),
            CALENDARIO if velho => retro::calendario(&mut p, &t, c),
            SISTEMA if velho => retro::sistema(&mut p, &self.sis, c),
            FONE => { let f = self.fone.clone().unwrap_or_default(); if velho { retro::fone(&mut p, &f, &self.cena, c) } else { widgets::fone(&mut p, &f, &self.cena, c) } }
            CLAUDE if velho => retro::limites(&mut p, &self.ias, c),
            CLAUDE => widgets::limites(&mut p, &self.ias, c),
            RELOGIO => relogio(&mut p, &t, c),
            CALENDARIO => calendario(&mut p, &t, c),
            SISTEMA => sistema(&mut p, &self.sis, c),
            _ => { let m = musica::ESTADO.lock().unwrap().clone().unwrap_or_default(); if velho { retro::musica(&mut p, &m, c) } else { musica(&mut p, &m, c) } }
        }
        self.poe(i, &p);
        if anima { self.w[i].mistura.fixa(0.0); self.w[i].mistura.alvo = 1.0; }
        self.sujo = true;
    }
    /// Entrega o desenho de um widget à placa de vídeo. No meio da troca com o Painel, o desenho guardado é o do tema de saída e não pode mudar.
    fn poe(&self, i: usize, p: &Pincel) { let guarda = if self.cfg.carro() { self.carro.x > 0.985 } else { self.carro.x < 0.001 }; self.gpu.conteudo(self.slot_y(i), p.w as u32, p.h as u32, &p.px, guarda); }
    /// O mesmo que `pinta`, no Painel. Antes da partida tudo está apagado; enquanto a luz pisca, a placa de vídeo precisa das duas versões.
    fn pinta_carro(&mut self, i: usize) {
        let t = agora(); let c = &self.cfg; let (l, a) = tam(i, c); let pisca = self.partida.is_some_and(|p| self.tempo() - p < 0.9);
        for lig in [false, true] {
            if if lig { self.espera } else { !self.espera && !pisca } { continue; }
            let mut p = Pincel::novo(l, a, self.w[i].z.alvo);
            match i {
                RELOGIO => carro::relogio(&mut p, &t, c, lig), CALENDARIO => carro::calendario(&mut p, &t, c, lig), SISTEMA => carro::sistema(&mut p, &self.sis, c, lig), CLAUDE => carro::limites(&mut p, &self.ias, c, lig), FONE => carro::fone(&mut p, &self.fone.clone().unwrap_or_default(), &self.cena, c, lig),
                _ => { let m = musica::ESTADO.lock().unwrap().clone().unwrap_or_default(); carro::musica(&mut p, &m, c, self.vol, self.giro.is_some() || self.diz_vol > 0.0, lig) }
            }
            self.poe(i, &p);
        }
        self.w[i].mistura.fixa(1.0); self.aponteira(); self.sujo = true;
    }
    /// Leva cada ponteiro do Painel ao valor de agora; na partida, todos varrem a escala inteira antes.
    fn aponteira(&mut self) {
        if !self.cfg.carro() { return; } let t = agora(); let fase = if self.espera { -1.0 } else { self.partida.map_or(99.0, |p| self.tempo() - p) }; let mut v = vec![];
        for i in [RELOGIO, SISTEMA, CLAUDE] { if !self.w[i].ligado { continue; }
            for (n, p) in carro::ponteiros(i, &self.cfg, &self.sis, &self.ias, &t).into_iter().enumerate() {
                let alvo = if fase < carro::VARRE.0 { 0.0 } else if fase < carro::VARRE.1 && !p.volta() { 1.0 } else { p.v }; let velha = self.pont.iter().filter(|q| q.0 == i).nth(n).map(|q| q.2.clone());
                let mut m = velha.unwrap_or_else(|| Mola::nova(alvo, 0.5, 0.74)); m.alvo = if p.volta() { alvo + (m.alvo - alvo).round() } else { alvo }; if p.volta() { let (r, a) = if p.larg < 1.0 && fase > 90.0 { (0.16, 0.5) } else { (0.6, 0.8) }; m.ajusta(r, a); } v.push((i, p, m)); } }
        self.pont = v;
    }
    /// O ponteiro `n` está na faixa vermelha e deve tremer?
    fn treme(&self, p: &carro::Ponteiro, m: &Mola) -> bool { p.alerta <= 1.0 && m.x >= p.alerta && p.v >= p.alerta && self.partida.is_none() && !self.sem_ambiente && self.cfg.carro() && self.cfg.e(TREME) == 1 }
    fn barras(&self) -> [f32; som::NB] { if demo() { som::demo() } else { som::niveis() } }
    /// No Painel, algo se mexe sem parar: barras do som ou ponteiro tremendo.
    fn vivo(&self) -> bool { self.cfg.carro() && (self.w[MUSICA].ligado && !demo() && (self.olha.1 || self.barras().iter().any(|v| *v > 0.01)) || self.pont.iter().any(|(_, p, m)| self.treme(p, m))) }
    /// Volume e barras só são lidos enquanto o som do carro está à vista (e as barras, só com música tocando).
    fn ouve(&mut self) {
        let f = (self.w[FONE].ligado && !demo(), !self.ocultos); if f != self.espia { self.espia = f; let _ = self.radio.send(fone::Pedido::Olha(f.0, f.1)); }
        let v = self.cfg.carro() && self.w[MUSICA].ligado && !self.ocultos && !demo() && !self.mudo; let toca = musica::ESTADO.lock().unwrap().as_ref().is_some_and(|m| m.ativo && m.tocando); let q = (v && carro::tem_volume(&self.cfg), v && toca);
        if q != self.olha { self.olha = q; let _ = self.som.send(som::Pedido::Olha(q.0, q.1)); }
    }
    /// Muda o volume do computador pelo botão do som do carro.
    fn volume(&mut self, d: f32) { let Some(v) = self.vol else { return }; let v = (v + d).clamp(0.0, 1.0); self.vol = Some(v); self.diz_vol = self.tempo() + 1.2; self.deve = true; let _ = self.som.send(som::Pedido::Volume(v)); }
    /// O que o Painel faz entre um quadro e outro: dá a partida, anda o letreiro e atualiza o som.
    fn conduz(&mut self) {
        if !self.cfg.carro() { return; } let t = self.tempo();
        if self.espera && self.carro.x > 0.985 && self.gpu.tem_fundo() && self.w.iter().all(|w| (w.opac.x - w.opac.alvo).abs() < 0.1) { self.espera = false; for i in 0..N { self.pinta(i, false); } self.partida = Some(self.tempo()); }
        if self.partida.is_some_and(|p| t - p > carro::PARTIU) { self.partida = None; self.aponteira(); } else if self.partida.is_some() { self.aponteira(); }
        if self.diz_vol > 0.0 && t > self.diz_vol && self.giro.is_none() { self.diz_vol = 0.0; self.deve = true; }
        if self.olha.1 { let m = musica::ESTADO.lock().unwrap().clone().unwrap_or_default(); let k = carro::letreiro(&m, &self.cfg); if k != self.letreiro { self.letreiro = k; self.deve = true; } }
        if std::mem::take(&mut self.deve) { self.pinta(MUSICA, false); }
    }
    fn hora(&mut self, anima: bool) {
        let t = agora(); let (w, h) = self.gpu.sdf_tam;
        let c = &self.cfg;
        self.gpu.hora(&pincel::sdf_hora(&widgets::hora(&t, c), w as usize, h as usize, 176.0 * self.w[RELOGIO].z.alvo, TRACOS[c.ger[TRACO] as usize], macio(c)));
        if anima { self.sdf_mix.fixa(0.0); self.sdf_mix.alvo = 1.0; }
        self.sujo = true;
    }

    /// O usuário pediu para procurar versão nova, no menu ou no painel.
    fn verifica(&self) { novidades::mostra_aviso(novidades::Fase::Procurando, self.mudo); novidades::procura(self.msg, true); }
    fn daqui(&mut self, horas: f32) { self.busca = Instant::now() + std::time::Duration::from_secs_f32(horas * 3600.0); }
    /// Chegou a resposta do site. Sozinho, o app só fala se houver versão nova que não foi pulada.
    fn novidade(&mut self, manual: bool) {
        use novidades::{aberta, mostra_aviso, Fase}; let Some(r) = novidades::resposta() else { return }; let manual = manual || aberta() == Some(Fase::Procurando);
        if self.log { eprintln!("versão: {r:?} ocupado={}", novidades::ocupado()); }
        match r {
            Ok(Some(n)) => { self.nova = Some(n.clone()); if manual || n.versao != self.cfg.pula { if !manual && novidades::ocupado() { self.daqui(0.2); } else { mostra_aviso(Fase::Nova(n), self.mudo); } } }
            Ok(None) => { self.nova = None; if manual { mostra_aviso(Fase::EmDia, self.mudo); } }
            Err(e) => { if manual { mostra_aviso(Fase::Erro(e, None), self.mudo); } else { self.daqui(1.0); } }
        }
        painel::repinta();
    }
    fn tique(&mut self) {
        self.tiques += 1;
        if self.log { eprintln!("tique {} pausado={} quadros do fundo={} desenhos={} bolhas={}", self.tiques, self.ocultos, self.conta.0, self.conta.1, self.bolhas.v.len()); self.conta = (0, 0); }
        self.encaixa(false); if !self.mudo { self.confere(); painel::confere(); } if self.rever.is_none() { self.ve_se_aparece(); }
        if self.tiques % 5 == 0 { self.fundo.confere(); self.energia(); }
        if self.cfg.ger[AVISOS] == 1 && !self.mudo && !demo() && Instant::now() >= self.busca { self.daqui(12.0); novidades::procura(self.msg, false); }
        if self.tiques % 2 == 0 && (painel::aberto() || self.w[SISTEMA].ligado && !self.ocultos) { self.mede(painel::aberto()); }
        if self.ocultos { return; }
        if self.precisa_fundo() { let _ = self.fundo.retoma(); } else { self.fundo.pausa(); }
        if self.w[CLAUDE].ligado { self.pede_ias(); }
        let t = agora();
        if t.wMinute != self.minuto {
            let vidro = self.cfg.digitos(); self.minuto = t.wMinute; if self.w[RELOGIO].ligado { if vidro { self.hora(true); } self.pinta(RELOGIO, false); }
            if self.cfg.ger[BOLHAS] < 2 && self.w[RELOGIO].ligado && vidro { self.jorro(self.w[RELOGIO].x.x, self.w[RELOGIO].y.x + 40.0 * self.w[RELOGIO].z.x, 5); }
        }
        if retro::desfolha(self.tiques) { self.pinta(CALENDARIO, false); }
        if t.wDay != self.dia { self.dia = t.wDay; self.pinta(CALENDARIO, true); self.pinta(RELOGIO, true); }
        else if self.cfg.carro() && self.cfg.e(ROSTO) == 2 { self.aponteira(); self.sujo = true; } else if self.cfg.carro() || self.cfg.e(ROSTO) == 2 { self.pinta(RELOGIO, false); }
        self.ouve();
        if self.w[MUSICA].ligado && musica::ESTADO.lock().unwrap().as_ref().is_some_and(|m| m.tocando) { self.pinta(MUSICA, false); }
    }
    /// Bolhas espontâneas ligadas? O usuário manda; bateria no fim e "efeitos de animação" desligados no Windows também.
    fn ambiente(&self) -> bool { self.cfg.ger[BOLHAS] == 0 && !self.sem_ambiente && !self.cfg.solido() }
    /// A janela opaca do Windows 98 e as peças do Painel não mostram nada do papel de parede: a captura pode parar.
    fn precisa_fundo(&self) -> bool { let o = &self.est[2]; self.sempre || !self.gpu.tem_fundo() || !(self.cfg.carro() && self.carro.parada() || self.cfg.w98() && self.retro.parada() && o.alvo > 0.999 && o.parada()) }
    fn energia(&mut self) { unsafe {
        let mut p = SYSTEM_POWER_STATUS::default(); let _ = GetSystemPowerStatus(&mut p); let mut anima = BOOL(1);
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut anima as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        self.na_bateria = p.ACLineStatus == 0; let poupando = p.SystemStatusFlag == 1;
        self.sem_ambiente = poupando || !anima.as_bool(); self.aponta();
        self.calmo = if poupando { 90 } else if self.na_bateria || self.gpu.fraca { 45 } else { PASSO_CALMO };
        self.amostras = self.amostras.min(if self.na_bateria || self.gpu.fraca { 7.0 } else { 12.0 });
    } }
    /// PC não acompanhou a animação? Baixa a qualidade um degrau, de 12 para 8 e 5 amostras.
    fn vigia(&mut self, dt: f32) {
        self.lentos = if dt > 0.026 { self.lentos + 1 } else { self.lentos.saturating_sub(1) };
        if self.lentos > 24 && self.amostras > 5.0 { self.lentos = 0; self.amostras = if self.amostras > 8.0 { 8.0 } else { 5.0 }; }
    }
    /// Pede uma leitura; a resposta chega em WM_SIS.
    fn mede(&self, nomes: bool) { let g = &self.cfg.ger; if !demo() { let _ = self.sens.send(sensores::Pedido { video: g[VIDEO] == 1, graus: g[GRAUS] == 1, discos: self.cfg.discos, nomes }); } }
    fn leitura(&mut self) {
        let Some(s) = sensores::estado() else { return }; let muda = s.visivel() != self.sis.visivel(); self.sis = s;
        if muda { self.pinta(SISTEMA, false); } painel::acorda();
    }
    fn das_ias(&mut self) { let Some(l) = ia::estado() else { return }; let anima = l.ias.iter().any(|n| self.ias.de(n.qual).is_some_and(|v| !v.estado.is_empty() && acao_ia(v) != acao_ia(n))); self.ias = l; self.aponta(); self.pinta(CLAUDE, anima); }
    /// Chegou notícia do fone: a animação vai atrás dela e, se ele conectou ou caiu, um cartão conta. A primeira leitura não é novidade.
    fn do_fone(&mut self) {
        let Some(n) = fone::estado().map(|f| f.veste(&self.cfg)) else { return }; let v = self.fone.replace(n.clone()); let outro = v.as_ref().is_some_and(|v| v.conectado != n.conectado || n.conectado && v.nome != n.nome);
        if outro && n.conectado && v.is_some_and(|v| v.conectado) { self.cena.repete(); } self.cena.mira(&n); if self.sem_ambiente { self.cena.pula(); }
        if self.w[FONE].ligado && outro && self.cfg.ger[AVISA_FONE] == 1 && !novidades::ocupado() { cartao::abre(&n, &self.cfg, self.sem_ambiente, self.mudo); } else { cartao::atualiza(&n); }
        if self.log { eprintln!("fone: conectado={} geral={:?} partes={:?} cartão={}", n.conectado, n.geral, n.partes, cartao::aberto()); } self.pinta(FONE, false);
    }
    /// Pede uma leitura das IAs já, sem esperar o próximo segundo.
    fn pede_ias(&self) { if !demo() { let _ = self.iat.send(ia::Pedido::de(&self.cfg)); } }
    /// Falta entrar no Claude Code para ver o limite?
    fn entrar(&self) -> bool { self.ias.de(0).is_some_and(|i| i.entrar) }
    /// Leva os anéis ao estado atual; com as animações do Windows desligadas eles ficam parados, e a pessoa pode tirar o pulso ou os dois.
    fn aponta(&mut self) {
        let anda = !self.sem_ambiente; let efeito = self.cfg.ger[ANEL]; let sim = |b: bool| b as u8 as f32;
        for (k, a) in self.anel.iter_mut().enumerate() { let Some(i) = self.ias.de(k) else { continue }; let v = [i.anel[0].unwrap_or(0.0), sim(anda && efeito < 2 && i.modo == ia::Modo::Trabalha), sim(anda && efeito == 0 && i.modo == ia::Modo::Espera), i.anel[1].unwrap_or(0.0), sim(i.alerta[0]), sim(i.alerta[1])]; for (m, v) in a.iter_mut().zip(v) { m.alvo = v; } }
    }
    /// Algum anel está girando ou pulsando? No 98 ele anda aos pulos, oito por segundo, e só esses quadros contam.
    fn gira(&self) -> bool { self.w[CLAUDE].ligado && self.anel.iter().any(|a| a[1].x > 0.01 || a[2].x > 0.01) }
    fn passo98(&self) -> u32 { (self.tempo() * 8.0) as u32 }

    /// Se janelas cobrem todos os widgets, para tudo: captura, desenho e bolhas.
    fn ve_se_aparece(&mut self) {
        let mut visivel = self.arrasto.is_some() || self.sempre;
        for (i, w) in self.w.iter().enumerate() {
            if !w.ligado || visivel { continue; }
            let (hx, hy) = self.meia(i);
            let mut pontos = vec![(0.0, 0.0), (-0.75, -0.7), (0.75, -0.7), (-0.75, 0.7), (0.75, 0.7), (0.0, -0.7), (0.0, 0.7)]; if self.cfg.carro() { let (l, a) = tam(i, &self.cfg); pontos.extend(carro::formas(i, &self.cfg).iter().map(|f| (2.0 * f[0] / l - 1.0, 2.0 * f[1] / a - 1.0))); }
            for (a, b) in pontos {
                let p = POINT { x: (w.x.alvo + a * hx) as i32 + self.org.0, y: (w.y.alvo + b * hy) as i32 + self.org.1 };
                let h = unsafe { WindowFromPoint(p) };
                if h == w.hwnd || self.w.iter().any(|o| o.hwnd == h) || (i == RELOGIO && self.cfg.disco() && unsafe { GetAncestor(h, GA_ROOT) } == self.mesa) { visivel = true; break; }
            }
        }
        if visivel == self.ocultos {
            self.ocultos = !visivel;
            if visivel { if self.precisa_fundo() { let _ = self.fundo.retoma(); } self.ult = Instant::now(); self.minuto = 99; self.pinta(MUSICA, false); self.sujo = true; } else { self.fundo.pausa(); self.bolhas.v.clear(); }
            self.ouve();
        }
    }

    /// Mantém camada e janelinhas logo acima dos ícones, abaixo de qualquer programa.
    /// Descer é na hora. Subir junto com a mesa (Win+D), só com `sobe`: um clique nela pode trazê-la para a frente por
    /// um instante, e quem subisse junto apareceria por cima dos programas.
    fn encaixa(&mut self, sobe: bool) {
        if self.mudo { return; }
        if !fundo::vale(self.mesa) { self.mesa = fundo::mesa().unwrap_or_default(); }
        let mut v = vec![self.camada]; v.extend(self.w.iter().filter(|w| w.ligado).map(|w| w.hwnd));
        if !sobe && fundo::cobre(self.mesa, &v) { self.rever.get_or_insert_with(|| Instant::now() + REVER); return; }
        fundo::encaixa(self.mesa, &v);
    }
    fn jorro(&mut self, x: f32, y: f32, n: usize) {
        if self.cfg.ger[BOLHAS] == 2 || self.cfg.solido() { return; }
        let e = (0..N).find(|i| { let ((hx, hy), w) = (self.meia(*i), &self.w[*i]); w.ligado && (x - w.x.x).abs() < hx && (y - w.y.x).abs() < hy }).map_or_else(|| tela::em(x as i32 + self.org.0, y as i32 + self.org.1).widgets(), |i| self.w[i].z.x);
        for _ in 0..n {
            let (a, v) = (self.bolhas.sorte.entre(0.0, 6.28), self.bolhas.sorte.entre(40.0, 190.0) * e);
            let r = self.bolhas.sorte.entre(3.5, 11.0) * e;
            self.bolhas.solta(x + a.cos() * 8.0, y + a.sin() * 8.0, a.cos() * v, a.sin() * v - 30.0, r, e);
        }
    }

    /// Segundos desde `t`; na filmagem, o passo fixo do quadro.
    fn desde(&self, t: Instant) -> f32 { #[cfg(feature = "filme")] if let Some(f) = &self.filme { return f.dt; } t.elapsed().as_secs_f32() }
    fn tempo(&self) -> f32 { #[cfg(feature = "filme")] if let Some(f) = &self.filme { return f.t; } self.ini.elapsed().as_secs_f32() }
    fn animando(&self) -> bool {
        let p = |m: &Mola| !m.parada();
        self.arrasto.is_some() || p(&self.tema) || p(&self.retro) || p(&self.carro) || self.partida.is_some() || self.carro.x > 0.001 && self.pont.iter().any(|q| p(&q.2)) || p(&self.uniao) || p(&self.fosco) || p(&self.sdf_mix) || self.est.iter().any(p) || self.w[CLAUDE].ligado && self.anel.iter().flatten().any(p) || self.w[FONE].ligado && !self.cena.parada()
            || self.w.iter().any(|w| p(&w.x) || p(&w.y) || p(&w.escala) || p(&w.opac) || p(&w.foco) || p(&w.lx) || p(&w.ly) || p(&w.mistura) || p(&w.ex) || p(&w.ey) || p(&w.z) || p(&w.luz.0) || p(&w.luz.1))
    }
    fn passo(&mut self) {
        let dt = self.desde(self.ult).min(0.05); self.ult = Instant::now();
        if let Some(a) = &mut self.arrasto {
            let k = (-dt * 12.0).exp(); if a.quando.elapsed().as_millis() > 30 { a.vx *= k; a.vy *= k; }
            // estica na direção do movimento e afina na outra, conservando o "volume" da gota
            let (vx, vy) = (a.vx.abs() / 7000.0, a.vy.abs() / 7000.0); let w = &mut self.w[a.i];
            if !self.cfg.solido() { w.ex.alvo = (1.0 + vx.min(0.16) - vy.min(0.16) * 0.6).max(0.8); w.ey.alvo = (1.0 + vy.min(0.16) - vx.min(0.16) * 0.6).max(0.8); }
        }
        for m in [&mut self.tema, &mut self.retro, &mut self.carro, &mut self.uniao, &mut self.fosco, &mut self.sdf_mix].into_iter().chain(&mut self.est).chain(self.anel.iter_mut().flatten()).chain(self.pont.iter_mut().map(|p| &mut p.2)) { m.passo(dt); }
        for w in &mut self.w { for m in [&mut w.x, &mut w.y, &mut w.escala, &mut w.opac, &mut w.foco, &mut w.lx, &mut w.ly, &mut w.mistura, &mut w.ex, &mut w.ey, &mut w.z, &mut w.luz.0, &mut w.luz.1] { m.passo(dt); } }
        if self.ambiente() {
            let cx: Vec<_> = self.w.iter().enumerate().filter(|(_, w)| w.ligado).map(|(i, w)| { let m = self.meia(i); (w.x.x, w.y.x, if i == RELOGIO && self.cfg.disco() { m.0 * 0.8 } else { m.0 }, m.1, w.z.x) }).collect();
            self.bolhas.ambiente(dt, &cx);
        }
        self.bolhas.passo(dt);
        if self.w[FONE].ligado && !self.cena.parada() { let v = self.cena.degrau(carro::PULOS); self.cena.passo(dt); if !self.cfg.solido() || v != self.cena.degrau(carro::PULOS) { self.pinta(FONE, false); } }
    }

    /// Os anéis do jeito que o shader espera: centro e tamanho contados do meio do widget.
    fn dos_aneis(&self) -> [[f32; 4]; 8] {
        let c = &self.cfg; let (l, a) = tam(CLAUDE, c); let k = folga(c); let (mx, my) = (l / 2.0, a / 2.0); let mut s = [[0.0; 4]; 8]; let onde = aneis(c);
        for n in 0..NANEL {
            let v = |i: usize| self.anel[n][i].x.clamp(0.0, 1.0); s[n * 4 + 2][1] = -1.0; let Some([x, y, r, h]) = onde[n].filter(|_| self.w[CLAUDE].opac.x > 0.01) else { continue };
            s[n * 4] = [(x / mx - 1.0) * k, (y / my - 1.0) * k, mx / k, my / k]; s[n * 4 + 1] = [v(0), v(1), v(2), r]; s[n * 4 + 2] = [h, CLAUDE as f32, (self.passo98() % 16) as f32, if self.ias.de(n).is_some_and(|i| i.anel[1].is_some()) { v(3) } else { -1.0 }]; s[n * 4 + 3] = [v(4), v(5), carro::tom_do_aro(c) as f32, 0.0];
        } s
    }
    fn desenha(&mut self, sinc: bool) {
        self.sujo = false;
        if !self.gpu.tem_fundo() || self.ocultos { return; }
        let t = self.tema.x.clamp(0.0, 1.0); let g: [f32; 8] = std::array::from_fn(|i| self.est[i].x.clamp(0.0, 1.0)); let digitos = (1.0 - g[5]) * (1.0 - g[6]);
        let mut c = Cena { tela: [self.gpu.w as f32, self.gpu.h as f32, self.tempo() % 3600.0, t], geral: [N as f32, 0.0, self.uniao.x.max(0.0), 0.0],      // o que depende da escala é preenchido por região
            luz: [0.0, 0.0, 1.0, self.fosco.x], extra: [self.amostras, g[0], g[1], g[2]], forma: [g[5], g[6], g[3], g[4]],
            retro: [self.retro.x.clamp(0.0, 1.0), 2.0, self.cfg.w98() as u8 as f32, !self.retro.parada() as u8 as f32], anel: self.dos_aneis(), w: [[0.0; 4]; MAX_W * 4], b: [[0.0; 4]; gpu::MAX_B], carro: [0.0; 4], pw: [[0.0; 4]; MAX_W * 2], f: [[0.0; 4]; gpu::MAX_F * 2], p: [[0.0; 4]; gpu::MAX_P * 2], v: [[0.0; 4]; 8], l: std::array::from_fn(|i| self.w.get(i).map_or([REPOUSO.0, REPOUSO.1, 0.0, 0.0], |w| [w.luz.0.x, w.luz.1.x, 0.0, 0.0])) };
        let mut regs: Vec<RECT> = vec![]; let dentro = self.cfg.carro(); let (velha, nova) = if dentro { (&self.antiga, &self.cfg) } else { (&self.cfg, &self.antiga) }; if self.carro.x > 0.001 { self.do_carro(&mut c, nova, dentro, &mut regs); }
        for i in 0..N {
            let w = &self.w[i]; let (e, pronto) = (w.z.x, if dentro { self.antes[i] } else { w.z.alvo }); let (mut hx, mut hy) = (w.lx.x * e / 2.0, w.ly.x * e / 2.0); let (mut sx, mut sy) = (w.escala.x * w.ex.x, w.escala.x * w.ey.x); let (mut x, mut y) = (w.x.x, w.y.x);
            // no Windows 98 nada estica, e cada ponto cai exatamente num pixel da tela
            if self.cfg.solido() { (sx, sy) = (1.0, 1.0); (hx, hy) = ((hx * 2.0).round() / 2.0, (hy * 2.0).round() / 2.0); (x, y) = ((x - hx).round() + hx, (y - hy).round() + hy); }
            let canto = (g[7] * RAIO_MAX * e).min(hx.min(hy)); let raio = if i == RELOGIO { RAIO_DISCO * e * w.escala.x } else { canto };
            let (lt, at) = tam(i, velha);
            c.w[i * 4] = [x, y, hx * sx, hy * sy];
            c.w[i * 4 + 1] = [raio, (i == RELOGIO) as u8 as f32, if i == RELOGIO { self.sdf_mix.x.clamp(0.0, 1.0) } else { w.mistura.x.clamp(0.0, 1.0) }, w.opac.x.clamp(0.0, 1.0)];
            let (aw, ah) = self.gpu.atlas;
            c.w[i * 4 + 2] = [0.0, self.slot_y(i) as f32 / ah as f32, (lt * pronto).round() / aw as f32, (at * pronto).round() / ah as f32];
            c.w[i * 4 + 3] = [w.foco.x, canto, if i == RELOGIO { 12.0 * e } else { 30.0 * e }, if i == RELOGIO { digitos } else { 0.0 }];
            if w.opac.x > 0.01 && self.carro.x < 0.999 { let m = 44.0 * e; regs.push(caixa(w.x.x, w.y.x, hx * sx + m, hy * sy + m)); }
        }
        for b in &self.bolhas.v { let m = b.r + 26.0 * b.e; regs.push(caixa(b.x, b.y, m, m)); }
        let regs = junta(regs, self.gpu.w as i32, self.gpu.h as i32);
        let r: Vec<Regiao> = regs.into_iter().map(|r| {
            // a escala da região é a do widget que está nela ou, sem nenhum, a da bolha
            let toca = |x: f32, y: f32, hx: f32, hy: f32| x + hx > r.left as f32 && x - hx < r.right as f32 && y + hy > r.top as f32 && y - hy < r.bottom as f32;
            let e = self.w.iter().enumerate().filter(|(i, w)| { let m = self.meia(*i); w.opac.x > 0.01 && toca(w.x.x, w.y.x, m.0, m.1) }).map(|(_, w)| w.z.x).reduce(f32::max).or_else(|| self.bolhas.v.iter().find(|b| toca(b.x, b.y, b.r, b.r)).map(|b| b.e)).unwrap_or(self.e);
            let k = 45.0 * e;
            let b = self.bolhas.v.iter().filter(|b| b.r > 0.4 && b.x + b.r + k > r.left as f32 && b.x - b.r - k < r.right as f32 && b.y + b.r + k > r.top as f32 && b.y - b.r - k < r.bottom as f32).map(|b| [b.x, b.y, b.r, 1.0]).collect();
            (r, b, e)
        }).collect();
        if self.gpu.desenha(&mut c, &r, sinc).is_err() { reinicia(); }
    }

    /// O que o shader precisa para o Painel: peças que fazem sombra, ponteiros e barras, contados do meio de cada widget.
    fn do_carro(&self, c: &mut Cena, cfg: &Config, dentro: bool, regs: &mut Vec<RECT>) {
        let x = self.carro.x.clamp(0.0, 1.0); let z = carro::luzes(cfg, true); let luz = if self.espera { 0.0 } else { self.partida.map_or(1.0, |p| carro::acende(self.tempo() - p)) }; let (mut nf, mut np) = (0, 0); c.v[1][3] = -1.0; if !self.carro.parada() { c.retro[2] = dentro as u8 as f32; }
        for i in 0..N {
            let w = &self.w[i]; if w.opac.x < 0.01 { continue; } let k = w.z.x * w.escala.x; let (l, a) = tam(i, cfg); let (hx, hy) = (l * k / 2.0, a * k / 2.0); let em = |x: f32, y: f32| [(x - l / 2.0) * k, (y - a / 2.0) * k];
            // parado, cada ponto do desenho cai num ponto da tela
            let (hx, hy) = if (w.escala.x - 1.0).abs() < 1e-3 && w.z.parada() { ((l * k).round() / 2.0, (a * k).round() / 2.0) } else { (hx, hy) }; c.pw[i] = [hx, hy, luz, if !dentro { 0.0 } else if self.espera { 1.0 } else { luz }]; let (n, (aw, ah)) = (if dentro { w.z.alvo } else { self.antes[i] }, self.gpu.atlas); c.pw[MAX_W + i] = [0.0, self.slot_y(i) as f32 / ah as f32, (l * n).round() / aw as f32, (a * n).round() / ah as f32];
            for f in carro::formas(i, cfg) { if nf == gpu::MAX_F { break; } let [x, y] = em(f[0], f[1]); let m = f[2].min(f[3]); c.f[nf * 2] = [x, y, f[2] * k, f[3] * k]; c.f[nf * 2 + 1] = [f[4] * k, i as f32, (m * 0.17).min(13.0) * k, (m * 0.12).min(10.0) * k]; nf += 1; }
            for (n, (_, p, m)) in self.pont.iter().filter(|p| p.0 == i).enumerate() { if np == gpu::MAX_P { break; } let t = self.tempo(); let v = if self.treme(p, m) { m.x + ((t * 71.0 + n as f32).sin() + (t * 113.0).sin()) * 0.0026 } else { m.x };
                let [x, y] = em(p.x, p.y); let v = if p.volta() { v } else { v.clamp(-0.02, 1.03) }; c.p[np * 2] = [x, y, p.r * k, i as f32]; c.p[np * 2 + 1] = [(p.de + (p.ate - p.de) * v).to_radians(), p.comp, p.larg, (p.cor + 8 * p.fim as usize + 16 * p.tanque as usize) as f32]; np += 1; }
            if i == MUSICA { let (b, n, g) = carro::barras(cfg); let [x, y] = em(b[0], b[1]); c.v[0] = [x, y, b[2] * k, b[3] * k]; c.v[1] = [n as f32, g as f32, z.forca, i as f32]; for (n, v) in self.barras().iter().enumerate() { c.v[2 + n / 4][n % 4] = *v; } }
            let m = 48.0 * w.z.x; regs.push(caixa(w.x.x, w.y.x, hx + m, hy + m));
        }
        c.carro = [x * x * (3.0 - 2.0 * x), nf as f32, np as f32, z.reflexo];
    }

    fn janela_no_lugar(&self, i: usize) { unsafe {
        let w = &self.w[i]; let (hx, hy) = self.meia(i);
        let _ = SetWindowPos(w.hwnd, None, (w.x.alvo - hx) as i32 + self.org.0, (w.y.alvo - hy) as i32 + self.org.1, (hx * 2.0) as i32, (hy * 2.0) as i32, SWP_NOZORDER | SWP_NOACTIVATE);
    } }
    fn recorta(&self, i: usize) { unsafe {
        let (hx, hy) = self.meia(i); let (l, a) = ((hx * 2.0) as i32, (hy * 2.0) as i32);
        if self.cfg.carro() {      // só as peças recebem o mouse; entre um mostrador e outro ele passa para a área de trabalho
            let k = self.w[i].z.alvo; let r = CreateRectRgn(0, 0, 0, 0); for f in carro::formas(i, &self.cfg) { let q = [f[0] - f[2], f[1] - f[3], f[0] + f[2], f[1] + f[3]].map(|v| (v * k) as i32); let d = (2.0 * f[4] * k) as i32; let s = CreateRoundRectRgn(q[0], q[1], q[2] + 1, q[3] + 1, d, d); CombineRgn(Some(r), Some(r), Some(s), RGN_OR); let _ = DeleteObject(s.into()); }
            SetWindowRgn(self.w[i].hwnd, Some(r), false); return;
        }
        let r = if i == RELOGIO && self.cfg.disco() { let r = RAIO_DISCO * self.w[i].z.alvo; CreateEllipticRgn((hx - r) as i32, (hy - r) as i32, (hx + r) as i32, (hy + r) as i32) } else { let d = if self.cfg.w98() || i == RELOGIO && self.cfg.digitos() { 0 } else { ((self.cfg.f(CANTOS) * RAIO_MAX * self.w[i].z.alvo).min(hx.min(hy)) * 1.8) as i32 }; CreateRoundRectRgn(0, 0, l, a, d, d) };
        SetWindowRgn(self.w[i].hwnd, Some(r), false);
    } }
    fn liga(&mut self, i: usize, sim: bool) {
        if self.w[i].ligado == sim { return; }
        self.w[i].ligado = sim; self.w[i].opac.alvo = sim as u8 as f32; self.w[i].escala.x = if sim { 0.8 } else { 1.0 }; self.w[i].escala.alvo = if sim { 1.0 } else { 0.8 };
        if !self.mudo { unsafe { let _ = ShowWindow(self.w[i].hwnd, if sim { SW_SHOWNOACTIVATE } else { SW_HIDE }); } self.encaixa(true); }
        if sim { self.w[i].escala.v = 0.0; if i == RELOGIO { self.hora(false); } self.pinta(i, false); }
    }
    /// Aponta as molas para a aparência pedida.
    fn mira(&mut self) {
        // o tema de saída fica parado por baixo enquanto o Painel aparece; na volta, o de chegada já está pronto
        if self.cfg.carro() { if self.carro.alvo < 0.5 { let (r, t) = (self.retro.alvo, self.tema.alvo); self.retro.fixa(r); self.tema.fixa(t); } self.carro.alvo = 1.0; return; }
        let saiu = self.carro.alvo > 0.5; self.carro.alvo = 0.0;
        let c = &self.cfg; let velho = c.w98(); let alvos = [c.f(REFRACAO), c.f(PRISMA), c.f(OPACO), c.f(LUZ), c.f(SOMBRA), c.disco() as u8 as f32, (velho || c.e(ROSTO) == 1) as u8 as f32, if velho { 0.0 } else { c.f(CANTOS) }];
        for (m, a) in self.est.iter_mut().zip(alvos) { m.alvo = a; } self.fosco.alvo = c.f(DESFOQUE); self.retro.alvo = velho as u8 as f32; if !velho { self.tema.alvo = c.vista() as u8 as f32; if self.retro.x > 0.999 { self.tema.fixa(self.tema.alvo); } }
        for i in 0..N { let t = tam(i, &self.cfg); self.w[i].lx.alvo = t.0; self.w[i].ly.alvo = t.1; }
        if saiu { for m in self.est.iter_mut().chain([&mut self.fosco, &mut self.retro, &mut self.tema]).chain(self.w.iter_mut().flat_map(|w| [&mut w.lx, &mut w.ly])) { let a = m.alvo; m.fixa(a); } }
    }
    /// Única porta de entrada das preferências: compara com o que está valendo e só refaz o que mudou.
    fn muda(&mut self, mut novo: Config, grava: bool) {
        novo.pos = self.cfg.pos; novo.escala = self.cfg.escala; novo.altura = self.cfg.altura; let bordas: [_; N] = std::array::from_fn(|i| self.encostado(i)); let v = std::mem::replace(&mut self.cfg, novo); let c = self.cfg.clone();
        let formou: [bool; N] = std::array::from_fn(|i| v.tema == c.tema && v.quadrado(i) != c.quadrado(i)); let (a0, a1) = (tam(CLAUDE, &v).1, tam(CLAUDE, &c).1); let alonga = !formou[CLAUDE] && a0 != a1 && v.carro() == c.carro(); let virou = v.carro() != c.carro(); let zs = std::array::from_fn(|i| self.w[i].z.alvo); let cresce = v.tamanho != c.tamanho || formou.contains(&true) || alonga || virou; let (outro, novas) = if cresce { self.afere() } else { ([false; N], false) };
        let novos: [bool; N] = std::array::from_fn(|i| c.aparece(i) && !self.w[i].ligado);
        self.mira();
        let troca = v.tema != c.tema; if virou { self.antiga = v.clone(); self.antes = zs; self.partida = None; self.giro = None; self.espera = c.carro() && c.est[PAINEL as usize][PARTIDA] == 1 && self.parte; self.gpu.congela(); if c.carro() { self.carro.x = self.carro.x.max(0.002); } }
        if troca { retro::solta(); if c.solido() { self.bolhas.v.clear(); self.uniao.fixa(0.0); } }
        let geral = troca || v.e(COR) != c.e(COR) || c.carro() && v.est[PAINEL as usize][LUZES..=REFLEXO] != c.est[PAINEL as usize][LUZES..=REFLEXO];
        if v.fones != c.fones { self.do_fone(); }
        let recuo = folga(&v) != folga(&c);       // segue a barra de cantos direto: com transição, o texto apareceria dobrado
        for i in 0..N {
            let forma = tam(i, &v) != tam(i, &c) || outro[i];
            if i == CLAUDE && alonga && bordas[i].1 == 0 { self.casa[i].1 += (a1 - a0) / 2.0 * self.w[i].z.alvo; }      // uma IA a mais ou a menos: o topo fica onde está
            if formou[i] || virou || i == CLAUDE && alonga { self.encosta(i, bordas[i]); }
            if forma || virou { self.limpa(i); self.prende(i); self.janela_no_lugar(i); }
            let estilo = match i { RELOGIO => v.e(ROSTO) != c.e(ROSTO) || v.ger[DOZE] != c.ger[DOZE] || v.ger[TRACO] != c.ger[TRACO] || v.ger[DATA] != c.ger[DATA], MUSICA => v.e(PLAYER) != c.e(PLAYER), SISTEMA => v.ger[PROC..=GRAUS] != c.ger[PROC..=GRAUS] || v.discos != c.discos || v.ger[MOSTRADOR] != c.ger[MOSTRADOR], CLAUDE => v.ger[IA..IA + ia::NIA] != c.ger[IA..IA + ia::NIA] || v.ger[TANQUE] != c.ger[TANQUE], _ => false };
            if geral || forma || estilo { self.pinta(i, true); if troca && v.w98() != c.w98() { self.w[i].mistura.fixa(1.0); } } else if recuo || novas { self.pinta(i, false); }
            if forma || v.e(CANTOS) != c.e(CANTOS) || troca || estilo { self.recorta(i); }
            self.liga(i, c.aparece(i));
        }
        if outro[RELOGIO] || v.ger[DOZE] != c.ger[DOZE] || v.ger[TRACO] != c.ger[TRACO] || macio(&v) != macio(&c) { self.hora(!outro[RELOGIO]); }
        if cresce || novos.contains(&true) { self.arruma(); for i in 0..N { if novos[i] { let w = &mut self.w[i]; w.x.fixa(w.x.alvo); w.y.fixa(w.y.alvo); } } }      // quem aparece já nasce no lugar
        if self.precisa_fundo() && !self.ocultos { let _ = self.fundo.retoma(); }
        if troca { novidades::veste(); for i in 0..N { if self.w[i].ligado { let (x, y) = (self.w[i].x.x, self.w[i].y.x); self.jorro(x, y, 3); } } }
        if v.ger[ANEL] != c.ger[ANEL] { self.aponta(); } if v.ger[IA..=FOCO] != c.ger[IA..=FOCO] { self.pede_ias(); }
        if v.discos != c.discos || v.ger[PROC..=GRAUS] != c.ger[PROC..=GRAUS] { self.mede(false); }
        self.ouve(); self.aponteira(); self.sujo = true; if grava { self.guarda(); } painel::atualiza(&self.cfg);
        if v != self.cfg { self.ve_se_aparece(); }
    }
    /// Onde o centro do widget pode ficar no monitor mais próximo de (px, py).
    fn limites(&self, i: usize, px: f32, py: f32) -> (f32, f32, f32, f32) {
        let (hx, hy) = self.meia(i); let g = 20.0 * self.w[i].z.alvo;
        #[cfg(feature = "filme")] if let Some(f) = &self.filme { return (hx + g, f.w - hx - g, hy + g, f.h - hy - g); }
        let r = tela::em(px as i32 + self.org.0, py as i32 + self.org.1).trab; let l = |v: i32, o: i32| (v - o) as f32;
        let (x0, x1, y0, y1) = (l(r.left, self.org.0) + hx + g, l(r.right, self.org.0) - hx - g, l(r.top, self.org.1) + hy + g, l(r.bottom, self.org.1) - hy - g);
        (x0, x1.max(x0), y0, y1.max(y0))
    }
    /// Em que bordas da tela o widget está encostado: -1 (esquerda ou cima), 1 (direita ou baixo) ou 0, em cada eixo.
    fn encostado(&self, i: usize) -> (i8, i8) {
        let (x, y) = self.casa[i]; let (x0, x1, y0, y1) = self.limites(i, x, y); let m = 6.0 * self.w[i].z.alvo; let lado = |v: f32, a: f32, b: f32| if (v - a).abs() < m { -1 } else if (v - b).abs() < m { 1 } else { 0 }; (lado(x, x0, x1), lado(y, y0, y1))
    }
    /// Mudou de formato: quem estava encostado numa borda continua encostado nela; os outros ficam no mesmo centro.
    fn encosta(&mut self, i: usize, (a, b): (i8, i8)) {
        let (x, y) = self.casa[i]; let (x0, x1, y0, y1) = self.limites(i, x, y); let em = |l: i8, v: f32, a: f32, b: f32| match l { -1 => a, 1 => b, _ => v }; self.casa[i] = (em(a, x, x0, x1), em(b, y, y0, y1));
    }
    fn prende(&mut self, i: usize) { let (x, y) = (self.w[i].x.alvo, self.w[i].y.alvo); let (x0, x1, y0, y1) = self.limites(i, x, y); self.w[i].x.alvo = x.clamp(x0, x1); self.w[i].y.alvo = y.clamp(y0, y1); }
    fn guarda(&mut self) { for i in 0..N { self.cfg.pos[i] = Some((self.w[i].x.alvo + self.org.0 as f32, self.w[i].y.alvo + self.org.1 as f32)); self.cfg.escala[i] = self.w[i].z.alvo; self.cfg.altura[i] = tam(i, &self.cfg).1; } if !self.mudo { self.cfg.grava(); } }

    /// O botão debaixo do mouse, com (dx, dy) contados do centro do widget.
    fn botao(&self, i: usize, dx: f32, dy: f32) -> Option<Acao> { let t = tam(i, &self.cfg); let k = self.w[i].z.alvo * folga(&self.cfg); acao(i, &self.cfg, dx / k + t.0 / 2.0, dy / k + t.1 / 2.0) }
    /// Destino ao soltar: projeta o arremesso, prende na tela e gruda no alinhamento dos vizinhos.
    fn solta(&mut self) {
        let Some(a) = self.arrasto.take() else { return };
        let i = a.i; self.uniao.alvo = 0.0; self.w[i].escala.alvo = 1.0; self.w[i].ex.alvo = 1.0; self.w[i].ey.alvo = 1.0;
        if !a.moveu {
            if retro::solta() { self.pinta(i, false); }
            let entrar = i == CLAUDE && self.entrar() && !(self.cfg.carro() && self.cfg.quadrado(i) && a.dy < 0.0);      // no 1×1 do Painel, a metade de cima troca de IA
            if let Some(q) = self.botao(i, a.dx, a.dy).filter(|_| !entrar) {
                match q {
                    Acao::Esconde => { let mut n = self.cfg.clone(); n.ligado[i] = false; self.muda(n, true); }
                    Acao::Ajusta => { let _ = painel::abre(self.cfg.clone(), inicia_com_windows(None), self.mudo); }
                    Acao::Troca => { let mut n = self.cfg.clone(); carro::troca(i, &mut n); self.muda(n, true); } Acao::Volume => {}
                    Acao::MesMais | Acao::MesMenos | Acao::AnoMais | Acao::AnoMenos | Acao::Hoje => { retro::folheia(q, self.tiques); self.pinta(i, false); }
                    _ => { let _ = self.mus.send(match q { Acao::Anterior => musica::Cmd::Anterior, Acao::Toca => musica::Cmd::Alterna, Acao::Repete => musica::Cmd::Repete, Acao::Mistura => musica::Cmd::Mistura, _ => musica::Cmd::Proxima }); }
                }
                if q == Acao::Toca { if let Some(m) = musica::ESTADO.lock().unwrap().as_mut() { m.pos = m.agora(); m.lido = Some(Instant::now()); m.tocando = !m.tocando; } self.pinta(MUSICA, false); }
                return;
            }
            if i == FONE && !self.sem_ambiente { self.cena.repete(); }      // um toque e o estojo abre de novo
            // sem login não há limite para mostrar: o anel vira o botão que abre o do Claude Code
            if entrar { let (t, k) = (tam(i, &self.cfg), self.w[i].z.alvo * folga(&self.cfg)); if let Some([x, y, r, _]) = aneis(&self.cfg)[0] { if (a.dx / k + t.0 / 2.0 - x).hypot(a.dy / k + t.1 / 2.0 - y) < r + 6.0 { claude::entra(); } } }
            self.jorro(self.w[i].x.x + a.dx, self.w[i].y.x + a.dy, 6); return;
        }
        let (px, py) = (self.w[i].x.x + projeta(a.vx), self.w[i].y.x + projeta(a.vy)); if self.zoom(i, px, py) { self.texturas(); self.refaz(i); }      // arremessado para um monitor com outro zoom
        let (hx, hy) = self.meia(i); let e = self.w[i].z.alvo; let g = 20.0 * e; let ima = 26.0 * e; let (x0, x1, y0, y1) = self.limites(i, px, py);
        let (px, py) = (px.clamp(x0, x1), py.clamp(y0, y1));
        let (mut bx, mut by) = ((ima, px), (ima, py));
        for (j, o) in self.w.iter().enumerate() {
            if j == i || !o.ligado { continue; }
            let (ox, oy) = (o.x.alvo, o.y.alvo); let (ohx, ohy) = self.meia(j);
            for c in [ox, ox - ohx + hx, ox + ohx - hx, ox + ohx + g + hx, ox - ohx - g - hx] { if (c - px).abs() < bx.0 { bx = ((c - px).abs(), c); } }
            for c in [oy, oy - ohy + hy, oy + ohy - hy, oy + ohy + g + hy, oy - ohy - g - hy] { if (c - py).abs() < by.0 { by = ((c - py).abs(), c); } }
        }
        let w = &mut self.w[i]; w.x.alvo = bx.1; w.y.alvo = by.1; w.x.v = a.vx; w.y.v = a.vy;
        self.janela_no_lugar(i); self.assenta(std::array::from_fn(|i| self.w[i].z.alvo), std::array::from_fn(|i| tam(i, &self.cfg).1)); self.guarda();
    }
}

fn menu(i: Option<usize>) { unsafe {
    veste_menus(app().is_some_and(|a| a.cfg.vista() || a.cfg.w98())); let Ok(m) = CreatePopupMenu() else { return };
    let sub = |itens: &[(usize, &str, bool)]| { let s = CreatePopupMenu().unwrap(); for (id, t, on) in itens { let _ = AppendMenuW(s, MF_STRING | if *on { MF_CHECKED } else { MF_UNCHECKED }, *id, &HSTRING::from(*t)); } s };
    let Some((c, dono)) = app().map(|a| (a.cfg.clone(), a.msg)) else { return };
    let pop = |t: PCWSTR, s: HMENU| { let _ = AppendMenuW(m, MF_POPUP, s.0 as usize, t); }; let some = c.ger[ESCONDIDO] == 1;
    let _ = AppendMenuW(m, MF_STRING, 1, w!("Personalizar...")); let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
    pop(w!("Tema"), sub(&(0..NT).map(|k| (10 + k, NOMES_TEMA[k], c.tema as usize == k)).collect::<Vec<_>>()));
    pop(w!("Widgets"), sub(&(0..N).map(|k| (50 + k, NOMES[k], c.aparece(k))).collect::<Vec<_>>()));
    if i == Some(SISTEMA) {      // o que o widget de desempenho mostra, sem precisar abrir o painel
        let s = sub(&[(PROC, "Processador"), (VIDEO, "Placa de vídeo"), (MEMO, "Memória RAM"), (GRAUS, "Temperaturas")].map(|(k, n)| (30 + k, n, c.ger[k] == 1))); let _ = AppendMenuW(s, MF_SEPARATOR, 0, None);
        let mut l = sensores::existentes(); l.extend(discos(&c)); l.sort(); l.dedup();
        for d in l { let on = c.discos >> (d - b'A') & 1 == 1; let _ = AppendMenuW(s, MF_STRING | if on { MF_CHECKED } else { MF_UNCHECKED }, 100 + (d - b'A') as usize, &HSTRING::from(format!("Disco {}:", d as char))); }
        pop(w!("O que mostrar"), s);
    }
    if i == Some(CLAUDE) { let _ = AppendMenuW(m, MF_STRING, 72, if app().is_some_and(|a| a.entrar()) { w!("Entrar no Claude para ver o limite...") } else { w!("Atualizar os limites agora") }); }
    if i == Some(CLAUDE) { let s = sub(&(0..ia::NIA).map(|k| (30 + IA + k, ia::NOMES_IA[k], c.ger[IA + k] == 1)).collect::<Vec<_>>()); if !c.carro() { let _ = AppendMenuW(s, MF_SEPARATOR, 0, None); for (k, n) in ["Semana no anel de fora", "5 horas no anel de fora"].into_iter().enumerate() { let _ = AppendMenuW(s, MF_STRING | if c.ger[FOCO] as usize == k { MF_CHECKED } else { MF_UNCHECKED }, 28 + k, &HSTRING::from(n)); } } pop(w!("O que mostrar"), s); }
    if i == Some(CLAUDE) { pop(if c.carro() { w!("Luz do aro") } else { w!("Efeito dos anéis") }, sub(&(0..3).map(|k| (25 + k, ["Girar e pulsar", "Só girar", "Parado"][k], c.ger[ANEL] as usize == k)).collect::<Vec<_>>())); }
    if let Some(f) = fone::estado().filter(|f| i == Some(FONE) && !f.nome.is_empty()) { let t = c.fones.iter().find(|x| x.0 == f.id).map_or(0, |x| x.1); pop(w!("Tipo de fone"), sub(&(0..3).map(|k| (90 + k, [if f.arco { "Automático (headphone)" } else { "Automático (fone de ouvido)" }, "Fone de ouvido", "Headphone"][k], t as usize == k)).collect::<Vec<_>>())); }
    if i == Some(FONE) { let _ = AppendMenuW(m, MF_STRING | if c.ger[AVISA_FONE] == 1 { MF_CHECKED } else { MF_UNCHECKED }, 30 + AVISA_FONE, w!("Avisar quando conectar ou cair")); }
    if let Some(i) = i { pop(w!("Formato"), sub(&[(23, "Largo (2×1)", !c.quadrado(i)), (24, "Quadrado (1×1)", c.quadrado(i))])); }
    if let Some(i) = i { pop(w!("Tamanho"), sub(&(0..3).map(|k| (20 + k, NOMES_TAMANHO[k], c.tamanho[i] as usize == k)).collect::<Vec<_>>())); let _ = AppendMenuW(m, MF_STRING, 60 + i, &HSTRING::from(format!("Esconder {}", NOMES[i].to_lowercase().replace(" ia", " IA")))); }
    let _ = AppendMenuW(m, MF_STRING, 71, if some { w!("Mostrar widgets") } else { w!("Esconder todos") });
    let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
    let nova = app().and_then(|a| a.nova.clone()); let _ = AppendMenuW(m, MF_STRING, 80, &HSTRING::from(nova.map_or("Verificar atualização...".into(), |n| format!("Atualizar para o Gota {}...", n.versao))));
    let _ = AppendMenuW(m, MF_STRING, 82, &HSTRING::from(format!("Novidades do Gota {}...", novidades::VERSAO)));
    let _ = AppendMenuW(m, MF_STRING | if c.ger[AVISOS] == 1 { MF_CHECKED } else { MF_UNCHECKED }, 81, w!("Avisar sobre versões novas"));
    let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
    let _ = AppendMenuW(m, MF_STRING, 83, w!("Relatar um bug..."));
    let _ = AppendMenuW(m, MF_STRING, 99, w!("Sair do Gota"));
    let mut p = POINT::default(); let _ = GetCursorPos(&mut p); let _ = SetForegroundWindow(dono);
    let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, None, dono, None).0 as usize;
    let _ = DestroyMenu(m);
    let Some(a) = app() else { return }; let mut n = a.cfg.clone();
    match id {
        1 => { let _ = painel::abre(n, inicia_com_windows(None), false); return; }
        10..=19 => n.tema = (id - 10) as u8,
        20..=22 => if let Some(i) = i { n.tamanho[i] = (id - 20) as u8; },
        23..=24 => if let Some(i) = i { n.formata(i, id == 24); },
        25..=27 => n.ger[ANEL] = (id - 25) as u8,
        28..=29 => n.ger[FOCO] = (id - 28) as u8,
        30..=49 if id - 30 < NG => n.ger[id - 30] = 1 - n.ger[id - 30],
        100..=125 => n.troca_disco((id - 100) as u8),
        50..=59 => if some { n.ger[ESCONDIDO] = 0; n.ligado = std::array::from_fn(|k| k == id - 50); } else { n.ligado[id - 50] = !n.ligado[id - 50]; },
        60..=69 => n.ligado[id - 60] = false,
        90..=92 => if let Some(f) = fone::estado() { n.tipo_fone(f.id, (id - 90) as u8); },
        71 => n.ger[ESCONDIDO] = 1 - n.ger[ESCONDIDO],
        72 => { if a.entrar() { claude::entra(); } else { ia::refresca(); } return; }
        80 => { a.verifica(); return; }
        83 => { novidades::relata(a.cfg.tema); return; }
        82 => { novidades::mostra_aviso(novidades::log(None), a.mudo); return; }
        81 => n.ger[AVISOS] = 1 - n.ger[AVISOS],
        99 => { PostQuitMessage(0); return; }
        _ => return,
    }
    a.muda(n, true);
} }

/// Raio dos cantos no máximo do ajuste, em unidades lógicas.
const RAIO_MAX: f32 = 84.0;
/// Quanto as quinas dos dígitos de vidro são amaciadas: acompanha o ajuste de cantos.
fn macio(c: &Config) -> u32 { 1 + (c.f(CANTOS) * 6.0).round() as u32 }
/// Pequeno, médio e grande.
const TAMANHOS: [f32; 3] = [0.82, 1.0, 1.22];
const NOMES_TAMANHO: [&str; 3] = ["Pequeno", "Médio", "Grande"];
/// Escala de um widget num monitor.
fn escala(c: &Config, i: usize, t: &tela::Tela) -> f32 { #[cfg(feature = "filme")] if let Some(e) = filme::escala() { return e; } t.widgets() * TAMANHOS[c.tamanho[i] as usize] * if c.carro() { t.painel() } else { 1.0 } }
/// A mesma em todos os temas: trocar de tema não refaz as texturas.
fn maior_escala(c: &Config) -> f32 { let c = Config { tema: LIQUID, ..c.clone() }; tela::todas().iter().flat_map(|t| (0..N).map(|i| escala(&c, i, t)).collect::<Vec<_>>()).reduce(f32::max).unwrap_or(1.0) }
/// Tamanho da textura de conteúdo, na maior escala, e da dos dígitos, na escala do relógio.
fn texturas(e: f32, relogio: f32) -> ((u32, u32), (u32, u32)) { (((MAX_L * e).round() as u32 + 4, slot(N, e)), ((MAX[0].0 * relogio).round() as u32, (MAX[0].1 * relogio).round() as u32)) }
const PASSO_CALMO: u32 = 28;   // o relógio do Windows arredonda para ~31 ms, ou seja, ~30 quadros/s
fn slot(i: usize, e: f32) -> u32 { MAX[..i].iter().map(|t| (t.1 * e).round() as u32 + 4).sum() }
fn caixa(x: f32, y: f32, hx: f32, hy: f32) -> RECT { RECT { left: (x - hx) as i32, top: (y - hy) as i32, right: (x + hx) as i32 + 1, bottom: (y + hy) as i32 + 1 } }
/// Une retângulos que se tocam até sobrarem só regiões separadas (nenhum pixel é desenhado duas vezes).
fn junta(mut v: Vec<RECT>, w: i32, h: i32) -> Vec<RECT> {
    for r in &mut v { r.left = r.left.clamp(0, w); r.right = r.right.clamp(0, w); r.top = r.top.clamp(0, h); r.bottom = r.bottom.clamp(0, h); }
    v.retain(|r| r.right > r.left && r.bottom > r.top);
    'de_novo: loop {
        for i in 0..v.len() { for j in i + 1..v.len() {
            let (a, b) = (v[i], v[j]);
            if a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom {
                v[i] = RECT { left: a.left.min(b.left), top: a.top.min(b.top), right: a.right.max(b.right), bottom: a.bottom.max(b.bottom) }; v.swap_remove(j); continue 'de_novo;
            }
        } }
        return v;
    }
}
fn inicia_com_windows(muda: Option<bool>) -> bool { unsafe {
    let (ch, nome) = (w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"), w!("Gota"));
    match muda {
        None => RegGetValueW(HKEY_CURRENT_USER, ch, nome, RRF_RT_REG_SZ, None, None, None).is_ok(),
        Some(true) => { let v: Vec<u16> = format!("\"{}\"", std::env::current_exe().unwrap_or_default().display()).encode_utf16().chain([0]).collect();
            RegSetKeyValueW(HKEY_CURRENT_USER, ch, nome, REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2).is_ok() }
        Some(false) => RegDeleteKeyValueW(HKEY_CURRENT_USER, ch, nome).is_err(),
    }
} }
fn reinicia() -> ! {
    if let Ok(x) = std::env::current_exe() { let _ = std::process::Command::new(x).arg("--reinicio").spawn(); }
    if let Some(a) = app() { unsafe { let _ = Shell_NotifyIconW(NIM_DELETE, &NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: a.msg, uID: 1, ..Default::default() }); } }
    std::process::exit(0)
}

unsafe extern "system" fn proc_widget(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    let Some(a) = app() else { return DefWindowProcW(h, m, wp, l) };
    let Some(i) = a.w.iter().position(|w| w.hwnd == h) else { return DefWindowProcW(h, m, wp, l) };
    let mouse = || { #[cfg(feature = "filme")] if let Some(f) = &a.filme { return f.cursor; } let p = tela::mouse(); ((p.0 - a.org.0) as f32, (p.1 - a.org.1) as f32) };
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_SETCURSOR => { SetCursor(LoadCursorW(None, IDC_ARROW).ok()); return LRESULT(1); }
        WM_LBUTTONDOWN => {
            let (x, y) = mouse(); if !a.mudo { SetCapture(h); }
            let (cx, cy) = (a.w[i].x.x, a.w[i].y.x);
            if a.cfg.carro() && a.botao(i, x - cx, y - cy) == Some(Acao::Volume) { let k = a.w[i].z.x; let t = tam(i, &a.cfg); a.giro = Some(((y - cy) - (carro::VOLUME[1] - t.1 / 2.0) * k).atan2((x - cx) - (carro::VOLUME[0] - t.0 / 2.0) * k)); a.deve = true; a.volume(0.0); return LRESULT(0); }
            a.arrasto = Some(Arrasto { i, dx: x - cx, dy: y - cy, inicio: (x, y), vx: 0.0, vy: 0.0, quando: Instant::now(), andou: 0.0, moveu: false, z: a.w[i].z.x });
            if a.cfg.solido() { if let Some(q) = a.botao(i, x - cx, y - cy) { retro::aperta(i, q); a.pinta(i, false); } } else { a.w[i].escala.alvo = 0.965; }
            a.ult = a.ult.max(Instant::now() - std::time::Duration::from_millis(16));
        }
        WM_MOUSEMOVE => {
            let (x, y) = mouse();
            if a.sobre != Some(i) {
                a.sobre = Some(i); a.w[i].foco.alvo = 1.0;
                if !a.mudo { let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); }
            }
            let (cx, cy) = (a.w[i].x.x, a.w[i].y.x); let (lx, ly) = ((x - cx) / a.meia(i).0, (y - cy) / a.meia(i).1);
            if let Some(g) = a.giro {      // o volume acompanha o giro da mão em volta do botão, de onde quer que ela tenha pegado
                let k = a.w[i].z.x; let t = tam(i, &a.cfg); let (u, v) = ((x - cx) - (carro::VOLUME[0] - t.0 / 2.0) * k, (y - cy) - (carro::VOLUME[1] - t.1 / 2.0) * k); if u.hypot(v) < 6.0 * k { return LRESULT(0); }
                let n = v.atan2(u); let d = (n - g + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI; a.giro = Some(n); a.volume(d / 270f32.to_radians()); return LRESULT(0);
            }
            if a.arrasto.is_none() && !a.cfg.solido() { let l = &mut a.w[i].luz; l.0.alvo = REPOUSO.0 + lx * 0.9; l.1.alvo = REPOUSO.1 + (ly + 0.2).max(0.0) * 1.1; }   // a luz deste widget acompanha o cursor
            let mut pinga = None; let e = a.w[i].z.alvo; let mut outro = false; let velho = a.cfg.solido(); let mut soltou = false; let desde = a.arrasto.as_ref().map_or(0.0, |d| a.desde(d.quando));
            if let Some(d) = &mut a.arrasto {
                if !d.moveu && (x - d.inicio.0).hypot(y - d.inicio.1) > 6.0 { d.moveu = true; d.dx += x - d.inicio.0; d.dy += y - d.inicio.1; if velho { soltou = retro::solta(); } else { a.uniao.alvo = 46.0 * e; } }
                if d.moveu {
                    let w = &mut a.w[i]; let dt = desde.max(0.002); d.quando = Instant::now();
                    let k = w.z.x / d.z; d.z = w.z.x; d.dx *= k; d.dy *= k;       // mudou de tamanho no caminho: continua preso pelo mesmo ponto
                    let (nx, ny) = (x - d.dx, y - d.dy); let (vx, vy) = ((nx - w.x.x) / dt, (ny - w.y.x) / dt);
                    d.vx += (vx - d.vx) * 0.35; d.vy += (vy - d.vy) * 0.35; d.andou += (nx - w.x.x).hypot(ny - w.y.x);
                    w.x.fixa(nx); w.y.fixa(ny); outro = tela::id(x as i32 + a.org.0, y as i32 + a.org.1) != w.tela;
                    if d.andou > 110.0 * e { d.andou = 0.0; pinga = Some((nx - d.vx.signum() * 0.0, ny, d.vx, d.vy)); }
                }
            }
            if soltou { a.pinta(i, false); }
            // cruzou para um monitor com outro zoom; vale onde está o mouse, porque o centro anda quando o tamanho muda
            if outro && a.zoom(i, x, y) { a.texturas(); a.refaz(i); }
            if let Some((px, py, vx, vy)) = pinga { a.janela_no_lugar(i); if a.cfg.ger[BOLHAS] < 2 && !velho {   // gotas que ficam para trás
                let (hx, hy) = a.meia(i); let v = vx.hypot(vy).max(1.0); let (r, k) = (a.bolhas.sorte.entre(4.0, 12.0) * e, a.bolhas.sorte.entre(-0.6, 0.6));
                a.bolhas.solta(px - vx / v * hx * 0.9 + k * hx * (vy / v).abs(), py - vy / v * hy * 0.9 + k * hy * (vx / v).abs(), vx * 0.18, vy * 0.18, r, e); } }
        }
        WM_MOUSELEAVE_ => { if a.sobre == Some(i) { a.sobre = None; } let w = &mut a.w[i]; w.foco.alvo = 0.0; w.luz.0.alvo = REPOUSO.0; w.luz.1.alvo = REPOUSO.1; }      // o mouse pode já estar no vizinho
        WM_LBUTTONUP | WM_CAPTURECHANGED if a.giro.is_some() => { a.giro = None; a.deve = true; let _ = ReleaseCapture(); }
        WM_MOUSEWHEEL if i == MUSICA && carro::tem_volume(&a.cfg) => { let d = (wp.0 >> 16) as i16 as f32 / 120.0; a.volume(d * 0.02); }
        WM_LBUTTONUP => { a.solta(); let _ = ReleaseCapture(); }
        WM_CAPTURECHANGED => a.solta(),
        WM_RBUTTONUP => menu(Some(i)),
        WM_WINDOWPOSCHANGING => { let p = &mut *(l.0 as *mut WINDOWPOS); p.flags |= SWP_NOZORDER; }      // a ordem é só da encaixa
        _ => return DefWindowProcW(h, m, wp, l),
    }
    LRESULT(0)
}
const WM_MOUSELEAVE_: u32 = 0x02A3;

unsafe extern "system" fn proc_msg(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    let Some(a) = app() else { return DefWindowProcW(h, m, wp, l) };
    match m {
        musica::WM_MUSICA => { a.pinta(MUSICA, true); a.ouve(); LRESULT(0) }
        som::WM_SOM => { if a.giro.is_none() { let v = som::volume(); if a.vol.is_some() && v != a.vol { a.diz_vol = a.tempo() + 1.2; } a.vol = v; a.deve = true; } LRESULT(0) }
        WM_OLA => { let _ = painel::abre(a.cfg.clone(), inicia_com_windows(None), false); LRESULT(0) }      // abriram o Gota de novo
        sensores::WM_SIS => { a.leitura(); LRESULT(0) }
        ia::WM_IA => { a.das_ias(); LRESULT(0) }
        fone::WM_FONE => { a.do_fone(); LRESULT(0) }
        novidades::WM_NOVA => { a.novidade(wp.0 == 1); LRESULT(0) }
        WM_REVE => { a.rever = Some(Instant::now() + REVER); a.encaixa(false); LRESULT(0) }
        WM_BANDEJA => { match l.0 as u32 { WM_RBUTTONUP => menu(None), WM_LBUTTONUP => { let _ = painel::abre(a.cfg.clone(), inicia_com_windows(None), false); } _ => {} } LRESULT(0) }
        WM_ENTERMENULOOP => { SetTimer(Some(h), 1, 16, None); LRESULT(0) }          // o vidro continua vivo com o menu aberto
        WM_EXITMENULOOP => { let _ = KillTimer(Some(h), 1); LRESULT(0) }
        WM_TIMER => { quadro(a); LRESULT(0) }
        WM_DISPLAYCHANGE => reinicia(),
        WM_ENDSESSION | WM_CLOSE => { PostQuitMessage(0); LRESULT(0) }
        _ if m == a.taskbar => reinicia(),                                             // o Explorer reiniciou
        _ => DefWindowProcW(h, m, wp, l),
    }
}
unsafe extern "system" fn gancho(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) { if let Some(a) = app() { let _ = PostMessageW(Some(a.msg), WM_REVE, WPARAM(0), LPARAM(0)); } }

/// Um quadro, se houver motivo. Devolve se ainda há movimento.
fn quadro(a: &mut App) -> bool {
    if a.ocultos { return false; } a.conduz();
    // O DWM entrega o fundo a cada atualização de qualquer monitor (100+ por segundo com dois).
    // Parado, 30 por segundo bastam; sem buffers livres, a própria captura também desacelera.
    if !a.animando() && !a.sujo && a.ult.elapsed().as_millis() < a.calmo as u128 { return false; }
    let novo = a.fundo.quadro_novo(); let chegou = novo.is_some() && a.precisa_fundo(); a.conta.0 += chegou as u32;
    if let Some(t) = novo.filter(|_| !a.fixo) { let _ = a.gpu.fundo(&t); }
    let anda = a.animando(); let bolhas = !a.bolhas.v.is_empty() || a.ambiente(); let volta = a.vivo() || a.gira() && (!a.cfg.w98() || a.passo98() != a.volta); if volta { a.volta = a.passo98(); }
    if anda || chegou || a.sujo || bolhas || volta { if anda && a.andava && a.cena.parada() { a.vigia(a.ult.elapsed().as_secs_f32()); } a.andava = anda; a.passo(); a.desenha(anda); a.conta.1 += 1; }
    anda
}

fn icone() -> HICON { unsafe {
    let Ok(m) = GetModuleHandleW(None) else { return HICON::default() };
    LoadImageW(Some(m.into()), PCWSTR(1 as _), IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), LR_DEFAULTCOLOR).map(|h| HICON(h.0)).unwrap_or_default()
} }
/// Menu escuro (se o Windows estiver escuro) no Liquid Glass e no Painel, e sempre claro no Vista e no 98.
fn veste_menus(claro: bool) { unsafe { // sem API pública: os ordinais 135 e 136 do uxtheme são os que o Explorer usa
    if let Ok(d) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) { if let Some(f) = GetProcAddress(d, windows::core::PCSTR(135 as _)) { let f: extern "system" fn(i32) -> i32 = std::mem::transmute(f); f(if claro { 3 } else { 1 }); }
        if let Some(f) = GetProcAddress(d, windows::core::PCSTR(136 as _)) { let f: extern "system" fn() = std::mem::transmute(f); f(); } }
} }

fn main() -> Result<()> { unsafe {
    let args: Vec<String> = std::env::args().collect(); let arg = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    let foto = arg("--foto"); #[cfg(feature = "filme")] let foto = foto.or(arg("--filme"));
    if args.iter().any(|a| a == "--sensores") { sensores::mostra(); return Ok(()); }
    if args.iter().any(|a| a == "--som") { som::mostra(); return Ok(()); }
    if args.iter().any(|a| a == "--fone") { fone::mostra(); return Ok(()); }
    if let Some(p) = arg("--filma-fone") { cartao::filma(&p); return Ok(()); }
    if let Some(p) = arg("--fotos-fone") { estojo::fotos(&p); cartao::fotos(&p); return Ok(()); }
    if args.iter().any(|a| a == "--ia") { ia::mostra(args.iter().any(|a| a == "--curta")); return Ok(()); }
    if let Some(p) = arg("--fotos-instalador") { instalador::fotos(&p); novidades::fotos(&p); return Ok(()); }
    if args.iter().any(|a| a == "--instalar-silencioso" || a == "--desinstalar-silencioso") {
        let r = if args.iter().any(|a| a == "--instalar-silencioso") { instalador::instala(&instalador::Escolhas { tema: tema_de(&arg("--tema").unwrap_or_default()), auto: args.iter().any(|a| a == "--auto"), mesa: args.iter().any(|a| a == "--mesa") }) } else { instalador::desinstala() };
        if let Err(e) = &r { eprintln!("{e}"); } std::process::exit(r.is_err() as i32);
    }
    if args.iter().any(|a| a == "--atualizar") {
        if let Err(e) = instalador::atualiza() { MessageBoxW(None, &HSTRING::from(format!("{e}.\n\nO Gota que você já tinha continua funcionando.")), w!("Não deu para atualizar o Gota"), MB_OK | MB_ICONWARNING); std::process::exit(1); } return Ok(());
    }
    // um arquivo só: com "instalador" no nome ele instala; instalado, roda os widgets
    let nome = std::env::current_exe().ok().and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase())).unwrap_or_default();
    if args.iter().any(|a| a == "--desinstalar") { return instalador::janela(true); }
    if nome.contains("instalador") && foto.is_none() { return instalador::janela(false); }
    let trava = CreateMutexW(None, false, &HSTRING::from(format!("GotaWidgets{}", if std::env::var_os("GOTA_TESTE").is_some() { "Teste" } else { "" })))?;
    if foto.is_none() && WaitForSingleObject(trava, if args.iter().any(|a| a == "--reinicio") { 5000 } else { 0 }) == WAIT_TIMEOUT {
        if let Ok(h) = FindWindowW(w!("GotaMsg"), w!("Gota")) { let _ = PostMessageW(Some(h), WM_OLA, WPARAM(0), LPARAM(0)); }
        return Ok(());
    }
    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    RoInitialize(RO_INIT_MULTITHREADED)?;
    // --demo: hora, números e música de exemplo, para imagens de divulgação sem dados de ninguém
    if args.iter().any(|a| a == "--demo") { DEMO.store(true, std::sync::atomic::Ordering::Relaxed); }
    let mut cfg = Config::le(); if let Some(t) = arg("--tema") { cfg.tema = tema_de(&t); }
    if let Some(t) = arg("--ajuste") { cfg.aplica(&t.replace(';', "\n")); }
    if let Some(p) = arg("--fotos-painel") { painel::fotos(&p, &cfg, &arg("--nome").unwrap_or_default(), arg("--escala").and_then(|e| e.parse().ok()).unwrap_or(1.0)); return Ok(()); }
    let inst: HINSTANCE = GetModuleHandleW(None)?.into();
    for (n, p) in [(w!("GotaWidget"), proc_widget as unsafe extern "system" fn(_, _, _, _) -> _), (w!("GotaMsg"), proc_msg)] { RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(p), hInstance: inst, lpszClassName: n, hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), ..Default::default() }); }

    let g = |i| GetSystemMetrics(i);
    let r = RECT { left: g(SM_XVIRTUALSCREEN), top: g(SM_YVIRTUALSCREEN), right: g(SM_XVIRTUALSCREEN) + g(SM_CXVIRTUALSCREEN), bottom: g(SM_YVIRTUALSCREEN) + g(SM_CYVIRTUALSCREEN) };
    let mut area = RECT::default(); SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut area as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0))?;
    let real = r; #[cfg(feature = "filme")] let (r, area) = filme::quadro(&args).map_or((r, area), |q| (q, q));
    // posições de fábrica: relógio no alto ao centro, os outros em coluna à direita
    let (ax, ay) = ((area.left - r.left) as f32, (area.top - r.top) as f32); let (al, aa) = ((area.right - area.left) as f32, (area.bottom - area.top) as f32); let e = (0..N).map(|i| escala(&cfg, i, &tela::principal())).fold(0.0, f32::max);
    let t = |i: usize| tam(i, &cfg); let folga = (280.0 * e).min(al / 2.0 - 660.0 * e).max(20.0 * e); let mut col = ax + al - t(1).0 / 2.0 * e - folga; let mut y = ay + aa - 40.0 * e; let mut padrao = [(ax + al / 2.0, ay + (MAX[0].1 / 2.0 + 40.0) * e); N];
    for i in (1..N).rev() {
        if y - t(i).1 * e < ay + 20.0 * e { y = ay + aa - 40.0 * e; col -= (t(1).0 + 20.0) * e; }       // tela baixa para o zoom: outra coluna
        y -= t(i).1 * e / 2.0; padrao[i] = (col, y); y -= (t(i).1 / 2.0 + 20.0) * e;
    }
    let mut ps: [(f32, f32); N] = std::array::from_fn(|i| cfg.pos[i].map(|(x, y)| (x - r.left as f32, y - r.top as f32)).filter(|p| p.0 > 0.0 && p.1 > 0.0 && p.0 < (r.right - r.left) as f32 && p.1 < (r.bottom - r.top) as f32).unwrap_or(padrao[i]));
    let zs: [f32; N] = std::array::from_fn(|i| escala(&cfg, i, &tela::em(ps[i].0 as i32 + r.left, ps[i].1 as i32 + r.top))); let e = maior_escala(&cfg);
    // até a 1.5 a escala não era gravada: valia o zoom do monitor principal para todos
    let antes: [f32; N] = std::array::from_fn(|i| if cfg.pos[i].is_none() { zs[i] } else if cfg.escala[i] > 0.0 { cfg.escala[i] } else { GetDpiForSystem() as f32 / 96.0 * TAMANHOS[cfg.tamanho[i] as usize] }); let mudou = (0..N).any(|i| cfg.pos[i].is_none() || (antes[i] - zs[i]).abs() > 0.005); 
    // com um monitor desligado, o widget dele aparece noutro lugar, mas a posição gravada fica para quando ele voltar
    let anota = (0..N).all(|i| cfg.pos[i].is_some_and(|p| (p.0 - r.left as f32, p.1 - r.top as f32) == ps[i])) && (mudou || cfg.escala.contains(&0.0));
    // desta versão para trás o widget das IAs era mais baixo e a altura não era gravada: ele cresce para baixo, e os vizinhos abrem espaço
    let alturas: [f32; N] = std::array::from_fn(|i| if cfg.pos[i].is_none() { t(i).1 } else if cfg.altura[i] > 0.0 { cfg.altura[i] } else if i == CLAUDE && !cfg.quadrado(i) { if cfg.w98() { 166.0 } else { 168.0 } } else { t(i).1 });
    let cresceu = (0..N).any(|i| (alturas[i] - t(i).1).abs() > 0.6); let anota = anota || cresceu && (0..N).all(|i| cfg.pos[i].is_some_and(|p| (p.0 - r.left as f32, p.1 - r.top as f32) == ps[i])); let mudou = mudou || cresceu; for i in 0..N { ps[i].1 += (t(i).1 - alturas[i]) * zs[i] / 2.0; }
    let mesa = fundo::mesa().unwrap_or_default();
    // a camada de vidro: cobre a área de trabalho, mas o mouse passa direto por ela
    let camada = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("GotaMsg"), w!("Gota camada"), WS_POPUP, r.left, r.top, r.right - r.left, r.bottom - r.top, None, None, Some(inst), None)?;
    let msg = CreateWindowExW(WS_EX_TOOLWINDOW, w!("GotaMsg"), w!("Gota"), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst), None)?;
    let evento = CreateEventW(None, false, false, None)?;
    let (atlas, sdf) = texturas(e, zs[RELOGIO]);
    let gpu = Gpu::nova(camada, (r.right - r.left) as u32, (r.bottom - r.top) as u32, atlas, sdf, foto.is_none())?;
    let fundo = fundo::Fundo::novo(&gpu.dev, real, gpu.esc, evento)?;

    let mut ws = vec![];
    for i in 0..N {
        let (lt, at) = tam(i, &cfg); let (p, z) = (ps[i], zs[i]); let (hx, hy) = (lt * z / 2.0, at * z / 2.0);
        let h = CreateWindowExW(WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("GotaWidget"), &HSTRING::from(NOMES[i]), WS_POPUP, (p.0 - hx) as i32 + r.left, (p.1 - hy) as i32 + r.top, (hx * 2.0) as i32, (hy * 2.0) as i32, None, None, Some(inst), None)?;
        SetLayeredWindowAttributes(h, COLORREF(0), 1, LWA_ALPHA)?;
        let m = |x, r, a| Mola::nova(x, r, a); let mut es = m(0.82, 0.5, 0.72); es.alvo = 1.0; let mut op = m(0.0, 0.35, 1.0); op.alvo = cfg.aparece(i) as u8 as f32;
        ws.push(Widget { hwnd: h, ligado: cfg.aparece(i), x: m(p.0, 0.42, 0.78), y: m(p.1, 0.42, 0.78), escala: es, opac: op, foco: m(0.0, 0.3, 1.0), lx: m(lt, 0.42, 0.82), ly: m(at, 0.42, 0.82), mistura: m(1.0, 0.45, 1.0), ex: m(1.0, 0.34, 0.5), ey: m(1.0, 0.34, 0.5), z: m(z, 0.42, 0.9), tela: tela::id(p.0 as i32 + r.left, p.1 as i32 + r.top), luz: (m(REPOUSO.0, 0.5, 1.0), m(REPOUSO.1, 0.5, 1.0)) });
    }
    let parte = foto.is_none() || args.iter().any(|a| a == "--partida"); let mus = if demo() { *musica::ESTADO.lock().unwrap() = Some(musica_demo()); std::sync::mpsc::channel().0 } else { musica::inicia(msg) }; let (t, velho) = (cfg.vista() as u8 as f32, cfg.w98() as u8 as f32);
    let a = Box::leak(Box::new(App { camada, mesa, rever: None, #[cfg(feature = "filme")] filme: filme::novo(&args), gpu, fundo, w: ws, bolhas: Bolhas::nova(GetTickCount()), e, org: (r.left, r.top), casa: ps, juntos: [[false; N]; N], tema: Mola::nova(t, 0.55, 1.0), retro: Mola::nova(velho, 0.45, 1.0), uniao: Mola::nova(0.0, 0.55, 0.9),
        carro: Mola::nova(cfg.carro() as u8 as f32, 0.5, 1.0), pont: vec![], partida: None, espera: cfg.carro() && cfg.e(PARTIDA) == 1 && parte, parte, antiga: cfg.clone(), antes: zs, som: som::inicia(msg), vol: demo().then_some(0.64), giro: None, diz_vol: 0.0, olha: (false, false), letreiro: 0, deve: false,
        fosco: Mola::nova(cfg.f(DESFOQUE), 0.3, 1.0), est: [Mola::nova(0.0, 0.3, 1.0); 8], sdf_mix: Mola::nova(1.0, 0.7, 1.0), arrasto: None, sobre: None, ocultos: false,
        ini: Instant::now(), ult: Instant::now(), minuto: agora().wMinute, dia: agora().wDay, sis: if demo() { sis_demo() } else { Sis::default() }, sens: sensores::inicia(msg), mus, ias: if demo() { ia::demo() } else { ia::Leitura::default() }, iat: ia::inicia(msg), anel: [[0.7, 0.5, 0.5, 0.7, 0.4, 0.4].map(|r| Mola::nova(0.0, r, 1.0)); NANEL], volta: 0, fone: demo().then(fone::demo), cena: estojo::Cena::nova(), radio: fone::inicia(msg), espia: (false, false), msg, taskbar: RegisterWindowMessageW(w!("TaskbarCreated")), sujo: true, tiques: 0, sempre: std::env::var_os("GOTA_SEMPRE").is_some() || arg("--foto").is_some(), nova: None, busca: Instant::now() + std::time::Duration::from_secs(if std::env::var_os("GOTA_ORIGEM").is_some() { 2 } else { 25 }), mudo: foto.is_some(), fixo: false, log: std::env::var_os("GOTA_LOG").is_some(), conta: (0, 0),
        calmo: PASSO_CALMO, amostras: 12.0, lentos: 0, sem_ambiente: false, na_bateria: false, andava: false, cfg }));
    APP = a; let a = app().unwrap(); a.mira(); for m in &mut a.est { m.fixa(m.alvo); }
    if let Some(f) = a.fone.clone() { a.cena.mira(&f); a.cena.pula(); }
    a.mede(false); a.hora(false); a.ouve();
    for i in 0..N { a.pinta(i, false); a.recorta(i); if a.w[i].ligado && foto.is_none() { let _ = ShowWindow(a.w[i].hwnd, SW_SHOWNOACTIVATE); }  }
    a.assenta(antes, alturas); for i in 0..N { for j in 0..N { if a.cfg.pos[i].is_none() || a.cfg.pos[j].is_none() { a.juntos[i][j] = false; } } }      // no lugar de fábrica ninguém foi posto em cima do outro de propósito
    if mudou { a.arruma(); for w in &mut a.w { w.x.fixa(w.x.alvo); w.y.fixa(w.y.alvo); } } if anota && foto.is_none() { a.guarda(); }      // o zoom mudou desde a última vez
    a.energia(); if demo() { for m in a.anel.iter_mut().flatten() { m.fixa(m.alvo); } } if foto.is_none() { novidades::faxina(); if let Some(v) = args.iter().find_map(|a| a.strip_prefix("--atualizado=")) { novidades::mostra_aviso(novidades::log(Some(v)), false); } }
    if foto.is_none() { let _ = ShowWindow(camada, SW_SHOWNOACTIVATE); } a.encaixa(true);
    let mut nid = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: msg, uID: 1, uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP, uCallbackMessage: WM_BANDEJA, hIcon: icone(), ..Default::default() };
    for (d, s) in nid.szTip.iter_mut().zip("Gota".encode_utf16()) { *d = s; }
    if foto.is_none() { let _ = Shell_NotifyIconW(NIM_ADD, &nid); }
    let _g1 = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(gancho), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
    let _g2 = SetWinEventHook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, None, Some(gancho), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);

    #[cfg(feature = "filme")] if a.filme.is_some() { return filme::roda(a, &args); }
    let foto = foto.map(|f| (f, Instant::now(), arg("--espera").and_then(|s| s.parse::<f32>().ok()).unwrap_or(3.0)));
    if foto.is_some() {     // congela estados de transição para conferência
        a.ocultos = false; let n = |k: &str| arg(k).and_then(|s| s.parse::<f32>().ok());
        if let Some(u) = n("--uniao") { a.uniao.fixa(u * a.e); }
        if let Some(t) = n("--mistura") { a.tema.fixa(t); }
    }
    // --ensaio "painel|toque:x0,y0,x1,y1|liquid.cantos=80": um passo a cada 0,6 s; a foto sai no fim
    let mut passos: std::collections::VecDeque<String> = arg("--ensaio").map(|s| s.split('|').map(str::to_string).collect()).unwrap_or_default(); let mut passo = Instant::now();
    // --fundo arq: BGRA cru de 1920x1080 no lugar do papel de parede
    let proprio = match arg("--fundo").and_then(|f| std::fs::read(f).ok()).filter(|v| v.len() == 1920 * 1080 * 4) { Some(v) => { let t = a.gpu.textura(&v, 1920, 1080)?; a.gpu.fundo(&t)?; a.fixo = true; Some(t) } None => None };
    let mut prox = Instant::now();
    loop {
        let mut m = MSG::default();
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            if m.message == WM_QUIT { let _ = Shell_NotifyIconW(NIM_DELETE, &nid); return Ok(()); }
            let _ = TranslateMessage(&m); DispatchMessageW(&m);
        }
        if a.rever.is_some_and(|t| Instant::now() >= t) { a.rever = None; a.encaixa(true); a.ve_se_aparece(); }
        if prox.elapsed().as_millis() >= 1000 { if foto.is_none() || a.tiques < 2 { a.tique(); }
            // acerta o passo com a virada do segundo: os segundos do relógio andam junto com os do Windows
            let ms = GetLocalTime().wMilliseconds as u64; prox = if ms > 900 { Instant::now() + std::time::Duration::from_millis(1000 - ms) } else { Instant::now().checked_sub(std::time::Duration::from_millis(ms)).unwrap_or_else(Instant::now) }; }
        if let Some((f, t, s)) = &foto { a.ocultos = false; let _ = a.fundo.retoma(); if t.elapsed().as_secs_f32() > *s { a.desenha(true); let t = proprio.clone().or_else(|| a.fundo.textura().map(|t| t.clone())); if t.is_none() { eprintln!("sem quadro do fundo"); } if let Some(t) = t { a.gpu.foto(&t, arg("--x").and_then(|s| s.parse().ok()).unwrap_or(0), 0, 1920.min(a.gpu.w), 1080.min(a.gpu.h), f)?; } let _ = Shell_NotifyIconW(NIM_DELETE, &nid); return Ok(()); } }
        if !passos.is_empty() && passo.elapsed().as_millis() > 600 && a.gpu.tem_fundo() {
            passo = Instant::now(); let s = passos.pop_front().unwrap();
            if s == "painel" { painel::abre(a.cfg.clone(), false, true)?; }
            else if let Some(t) = s.strip_prefix("toque:") { let v: Vec<f32> = t.split(',').filter_map(|x| x.parse().ok()).collect(); painel::toque(v[0], v[1], v[2], v[3]); }
            else if let Some((x, y)) = s.strip_prefix("mouse:").and_then(|t| t.split_once(',')) { tela::finge(x.parse().unwrap_or(0), y.parse().unwrap_or(0)); }
            else if let Some((k, v)) = s.strip_prefix("env:").and_then(|t| t.split_once(':')) { std::env::set_var(k, v); a.confere(); painel::confere(); }      // GOTA_ZOOM ou GOTA_TEXTO mudando com o app aberto
            else if let Some(t) = s.strip_prefix("fone:") { fone::finge(t); a.do_fone(); }      // fone de mentira: "fone:nome,1,80" ou "fone:nome,1,,90,80,60"
            else if s == "ola" { SendMessageW(a.msg, WM_OLA, None, None); } else if s == "sai" { PostQuitMessage(0); } else if s.is_empty() {}
            else if let Some(t) = s.strip_prefix("passa:") {      // o mouse por cima de um widget, no ponto (-1 a 1); só o número dele: o mouse saiu
                let v: Vec<f32> = t.split(',').filter_map(|x| x.parse().ok()).collect(); let i = v[0] as usize; let (hx, hy) = a.meia(i);
                if v.len() < 3 { SendMessageW(a.w[i].hwnd, WM_MOUSELEAVE_, None, None); } else { tela::finge((a.w[i].x.x + v[1] * hx) as i32 + a.org.0, (a.w[i].y.x + v[2] * hy) as i32 + a.org.1); SendMessageW(a.w[i].hwnd, WM_MOUSEMOVE, None, None); }
            }
            else if let Some(t) = s.strip_prefix("clica:") {      // aperta e solta no ponto (-1 a 1) de um widget
                let v: Vec<f32> = t.split(',').filter_map(|x| x.parse().ok()).collect(); let i = v[0] as usize; let (hx, hy) = a.meia(i);
                tela::finge((a.w[i].x.x + v[1] * hx) as i32 + a.org.0, (a.w[i].y.x + v[2] * hy) as i32 + a.org.1); for m in [WM_LBUTTONDOWN, WM_LBUTTONUP] { SendMessageW(a.w[i].hwnd, m, None, None); }
            }
            else if let Some(t) = s.strip_prefix("leva:") {      // pega o widget num ponto (-1 a 1), arrasta até (x, y) da tela em 0,5 s e solta parado
                let v: Vec<f32> = t.split(',').filter_map(|x| x.parse().ok()).collect(); let i = v[0] as usize; let (hx, hy) = a.meia(i); let (x0, y0) = (a.w[i].x.x + v[1] * hx + a.org.0 as f32, a.w[i].y.x + v[2] * hy + a.org.1 as f32);
                for k in 0..=40 { let s = (k as f32 / 30.0).min(1.0); tela::finge((x0 + (v[3] - x0) * s) as i32, (y0 + (v[4] - y0) * s) as i32); SendMessageW(a.w[i].hwnd, if k == 0 { WM_LBUTTONDOWN } else { WM_MOUSEMOVE }, None, None); quadro(a); std::thread::sleep(std::time::Duration::from_millis(16));
                    if k % 5 == 0 { let w = &a.w[i]; println!("  {k}: centro {:.0},{:.0} escala {:.3} pego em {:.3}", w.x.x, w.y.x, w.z.x, (tela::mouse().0 as f32 - a.org.0 as f32 - w.x.x) / (tam(i, &a.cfg).0 / 2.0 * w.z.x)); } }
                SendMessageW(a.w[i].hwnd, WM_LBUTTONUP, None, None);
            }
            else { let mut c = a.cfg.clone(); c.aplica(&s.replace(';', "\n")); a.muda(c, false); }
            println!("[{s}] painel={:?} ias={:?} hoje={:?} centros={:?} {}", painel::lugar(), a.ias.ias.iter().map(|i| (i.qual, i.estado.as_str(), i.centro.as_str(), i.linhas.iter().map(|l| format!("{} {} {}", l.nome, l.valor, l.lado)).collect::<Vec<_>>())).collect::<Vec<_>>(), a.ias.hoje, a.w.iter().map(|w| (w.ligado, (w.x.x + a.org.0 as f32) as i32, (w.y.x + a.org.1 as f32) as i32)).collect::<Vec<_>>(), a.cfg.texto().replace('\n', " "));
        }
        let anda = quadro(a);
        let resta = 1000u32.saturating_sub(prox.elapsed().as_millis() as u32).max(1);
        let calmo = a.calmo.saturating_sub(a.ult.elapsed().as_millis() as u32);
        let (ev, espera) = if anda { (true, 0) } else if a.ocultos { (true, resta) }
            else if calmo > 0 { (false, resta.min(calmo)) }                                  // ignora o fundo até a hora do próximo quadro
            else if !a.bolhas.v.is_empty() || a.ambiente() || a.vivo() || a.gira() && !a.cfg.w98() { (true, 1) } else if a.gira() { (true, resta.min(60)) } else { (true, resta) };
        let espera = a.rever.map_or(espera, |t| espera.min(t.saturating_duration_since(Instant::now()).as_millis() as u32 + 1));
        let evs = [evento];
        MsgWaitForMultipleObjectsEx(if ev { Some(&evs[..]) } else { None }, espera, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
    }
} }
