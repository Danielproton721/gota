//! Molas e bolhas. Molas no modelo da Apple: amortecimento + resposta, sempre interrompíveis.

#[derive(Clone, Copy)]
pub struct Mola { pub x: f32, pub v: f32, pub alvo: f32, resposta: f32, amort: f32 }

impl Mola {
    pub fn nova(x: f32, resposta: f32, amort: f32) -> Self { Self { x, v: 0.0, alvo: x, resposta, amort } }
    pub fn passo(&mut self, dt: f32) {
        let w = std::f32::consts::TAU / self.resposta;
        let n = (dt / 0.004).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as i32 {
            self.v += (w * w * (self.alvo - self.x) - 2.0 * self.amort * w * self.v) * h;
            self.x += self.v * h;
        }
        if self.parada() { self.x = self.alvo; self.v = 0.0; }
    }
    pub fn parada(&self) -> bool {
        let e = 0.0006 * self.alvo.abs().max(1.0);
        (self.alvo - self.x).abs() < e && self.v.abs() < e * 20.0
    }
    /// Troca a resposta e o amortecimento sem parar o movimento.
    pub fn ajusta(&mut self, resposta: f32, amort: f32) { self.resposta = resposta; self.amort = amort; }
    pub fn fixa(&mut self, x: f32) { self.x = x; self.alvo = x; self.v = 0.0; }
}

/// Onde um arremesso para, com a mesma desaceleração do scroll do iOS.
pub fn projeta(v: f32) -> f32 { let d = 0.994; v / 1000.0 * d / (1.0 - d) }

pub struct Sorte(u32);
impl Sorte {
    pub fn nova(s: u32) -> Self { Self(s | 1) }
    pub fn f(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; (self.0 >> 8) as f32 / 16_777_216.0 }
    pub fn entre(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.f() }
}

pub struct Bolha { pub x: f32, pub y: f32, pub vx: f32, pub vy: f32, pub r: f32, alvo_r: f32, idade: f32, vida: f32, fase: f32, estourando: f32, gotinha: bool,
    /// Escala de onde ela nasceu.
    pub e: f32 }

pub const MAX_BOLHAS: usize = 40;

pub struct Bolhas { pub v: Vec<Bolha>, pub sorte: Sorte, espera: f32 }

impl Bolhas {
    pub fn nova(semente: u32) -> Self { Self { v: Vec::with_capacity(MAX_BOLHAS), sorte: Sorte::nova(semente), espera: 0.4 } }

    pub fn solta(&mut self, x: f32, y: f32, vx: f32, vy: f32, r: f32, e: f32) {
        if self.v.len() >= MAX_BOLHAS { return; }
        let (vida, fase) = (self.sorte.entre(3.2, 6.5), self.sorte.entre(0.0, 6.28));
        self.v.push(Bolha { x, y, vx, vy, r: 0.5, alvo_r: r, idade: 0.0, vida, fase, estourando: 0.0, gotinha: false, e });
    }

    /// Bolha espontânea nascendo no pé de um widget: ela sobe por dentro do vidro e escapa pelo topo.
    pub fn ambiente(&mut self, dt: f32, caixas: &[(f32, f32, f32, f32, f32)]) {
        self.espera -= dt;
        if self.espera > 0.0 || caixas.is_empty() || self.v.len() > 12 { return; }
        self.espera = self.sorte.entre(0.7, 1.9);
        let c = caixas[((self.sorte.f() * caixas.len() as f32) as usize).min(caixas.len() - 1)];
        let (x, y) = (c.0 + self.sorte.entre(-0.82, 0.82) * c.2, c.1 + c.3 * self.sorte.entre(0.3, 0.8));
        let r = (4.0 + 10.0 * self.sorte.f().powi(2)) * c.4;
        self.solta(x, y, 0.0, 0.0, r, c.4);
    }

    pub fn passo(&mut self, dt: f32) {
        let mut novas: Vec<(f32, f32, f32, f32, f32, f32)> = vec![];
        for b in &mut self.v {
            b.idade += dt; let e = b.e;
            if b.gotinha { b.vy += 420.0 * e * dt; } else {
                let terminal = -(26.0 + b.alvo_r / e * 3.4) * e;      // as grandes sobem mais rápido
                b.vy += (terminal - b.vy) * (1.0 - (-dt * 2.2).exp());
                let onda = (b.idade * 2.3 + b.fase).sin() * 13.0 * e;
                b.vx += (onda - b.vx) * (1.0 - (-dt * 1.9).exp());
            }
            b.x += b.vx * dt; b.y += b.vy * dt;
            if b.idade > b.vida && b.estourando == 0.0 {
                b.estourando = 1e-4;
                if !b.gotinha { for i in 0..4 { let a = i as f32 * 1.57 + b.fase; novas.push((b.x + a.cos() * b.alvo_r, b.y + a.sin() * b.alvo_r, a.cos() * 70.0 * e, a.sin() * 70.0 * e - 40.0 * e, b.alvo_r * 0.2, e)); } }
            }
            if b.estourando > 0.0 {
                b.estourando += dt;
                b.r = b.alvo_r * (1.0 + 0.12 * (b.estourando / 0.05).min(1.0)) * (1.0 - ((b.estourando - 0.04) / 0.09).clamp(0.0, 1.0));
            } else {
                let pulso = 1.0 + 0.035 * (b.idade * 5.0 + b.fase).sin();
                b.r += (b.alvo_r * pulso - b.r) * (1.0 - (-dt * 6.0).exp());
            }
        }
        self.v.retain(|b| b.estourando < 0.13);
        for n in novas {
            if self.v.len() < MAX_BOLHAS { self.v.push(Bolha { x: n.0, y: n.1, vx: n.2, vy: n.3, r: n.4, alvo_r: n.4, idade: 0.0, vida: 0.28, fase: 0.0, estourando: 0.0, gotinha: true, e: n.5 }); }
        }
    }
}
