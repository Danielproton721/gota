//! Direct3D 11 + DirectComposition: uma única camada transparente para todos os widgets.
use windows::core::{Interface, Result};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Direct3D::*, Direct3D11::*, DirectComposition::*, Dxgi::{Common::*, *}};

pub const MAX_W: usize = 6;
pub const MAX_B: usize = 48;
/// Peças que fazem sombra e ponteiros, no tema Painel.
pub const MAX_F: usize = 20;
pub const MAX_P: usize = 14;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Cena { pub tela: [f32; 4], pub geral: [f32; 4], pub luz: [f32; 4], pub extra: [f32; 4], pub forma: [f32; 4], pub retro: [f32; 4], pub anel: [[f32; 4]; 8], pub w: [[f32; 4]; MAX_W * 4], pub b: [[f32; 4]; MAX_B],
    pub carro: [f32; 4], pub pw: [[f32; 4]; MAX_W * 2], pub f: [[f32; 4]; MAX_F * 2], pub p: [[f32; 4]; MAX_P * 2], pub v: [[f32; 4]; 8], pub l: [[f32; 4]; MAX_W] }

struct Alvo { srv: ID3D11ShaderResourceView, rtv: ID3D11RenderTargetView, w: u32, h: u32 }

pub struct Gpu {
    pub dev: ID3D11Device, ctx: ID3D11DeviceContext, sc: IDXGISwapChain1, rtv: ID3D11RenderTargetView,
    _dc: IDCompositionDevice, _dt: IDCompositionTarget, _dv: IDCompositionVisual,
    vs: ID3D11VertexShader, desce: ID3D11PixelShader, sobe: ID3D11PixelShader, ps: ID3D11PixelShader,
    cb: ID3D11Buffer, niveis: Vec<Alvo>, sobes: Vec<Alvo>,
    cont: [ID3D11Texture2D; 2], cont_srv: [ID3D11ShaderResourceView; 2], sdf: [ID3D11Texture2D; 2], sdf_srv: [ID3D11ShaderResourceView; 2],
    fundo: Option<ID3D11ShaderResourceView>, borrar: bool,
    pub w: u32, pub h: u32, pub atlas: (u32, u32), pub sdf_tam: (u32, u32), antes: Vec<RECT>, primeira: bool, pub fraca: bool, pub esc: u32,
}

/// Área a desenhar, as bolhas que a tocam e a escala dos widgets dela.
pub type Regiao = (RECT, Vec<[f32; 4]>, f32);

impl Gpu {
    pub fn nova(hwnd: HWND, w: u32, h: u32, atlas: (u32, u32), sdf_tam: (u32, u32), tela_real: bool) -> Result<Self> { unsafe {
        let (mut dev, mut ctx) = (None, None);
        let mut fraca = false;
        // sem as threads internas do driver: menos memória, e a cena é pequena demais para precisar delas
        let mut cria = |tipo| D3D11CreateDevice(None::<&IDXGIAdapter>, tipo, HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS,
            Some(&[D3D_FEATURE_LEVEL_11_0]), D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx));
        // sem placa compatível (PC antigo, máquina virtual), desenha pela CPU em modo econômico
        if cria(D3D_DRIVER_TYPE_HARDWARE).is_err() { cria(D3D_DRIVER_TYPE_WARP)?; fraca = true; }
        let (dev, ctx) = (dev.unwrap(), ctx.unwrap());
        let mt: ID3D11Multithread = dev.cast()?; let _ = mt.SetMultithreadProtected(true);   // a captura usa o device em outra thread
        let dxgi: IDXGIDevice1 = dev.cast()?; dxgi.SetMaximumFrameLatency(1)?;
        let ad = dxgi.GetAdapter()?; let fab: IDXGIFactory2 = ad.GetParent()?;
        // vídeo integrado divide a memória com o sistema; em 4K ou mais o fundo é lido pela metade
        fraca |= ad.GetDesc()?.DedicatedVideoMemory < 1 << 30;
        let esc = if tela_real && (fraca || w * h > 9_000_000) { 2 } else { 1 };
        let sc = fab.CreateSwapChainForComposition(&dev, &DXGI_SWAP_CHAIN_DESC1 {
            Width: w, Height: h, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED, ..Default::default() }, None)?;
        let bb: ID3D11Texture2D = sc.GetBuffer(0)?;
        let mut rtv = None; dev.CreateRenderTargetView(&bb, None, Some(&mut rtv))?;
        let dc: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
        let dt = dc.CreateTargetForHwnd(hwnd, true)?; let dv = dc.CreateVisual()?;
        dv.SetContent(&sc)?; dt.SetRoot(&dv)?; dc.Commit()?;

        let (mut vs, mut p1, mut p2, mut p3) = (None, None, None, None);
        dev.CreateVertexShader(include_bytes!(concat!(env!("OUT_DIR"), "/vs.cso")), None, Some(&mut vs))?;
        dev.CreatePixelShader(include_bytes!(concat!(env!("OUT_DIR"), "/desce.cso")), None, Some(&mut p1))?;
        dev.CreatePixelShader(include_bytes!(concat!(env!("OUT_DIR"), "/sobe.cso")), None, Some(&mut p2))?;
        dev.CreatePixelShader(include_bytes!(concat!(env!("OUT_DIR"), "/ps.cso")), None, Some(&mut p3))?;
        let mut cb = None;
        dev.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: size_of::<Cena>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() }, None, Some(&mut cb))?;
        let mut samp = None;
        dev.CreateSamplerState(&D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR, AddressU: D3D11_TEXTURE_ADDRESS_MIRROR, AddressV: D3D11_TEXTURE_ADDRESS_MIRROR, AddressW: D3D11_TEXTURE_ADDRESS_CLAMP, MaxLOD: f32::MAX, ..Default::default() }, Some(&mut samp))?;
        ctx.PSSetSamplers(0, Some(&[samp]));
        ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        let mut rs = None;
        dev.CreateRasterizerState(&D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, ScissorEnable: true.into(), DepthClipEnable: true.into(), ..Default::default() }, Some(&mut rs))?;
        ctx.RSSetState(rs.as_ref());

        let alvo = |d: u32| -> Result<Alvo> {
            let (w, h) = ((w / esc / d).max(1), (h / esc / d).max(1));
            let t = tex(&dev, w, h, DXGI_FORMAT_R11G11B10_FLOAT, D3D11_BIND_RENDER_TARGET.0 as u32 | D3D11_BIND_SHADER_RESOURCE.0 as u32)?;
            let mut r = None; dev.CreateRenderTargetView(&t, None, Some(&mut r))?;
            Ok(Alvo { srv: srv(&dev, &t)?, rtv: r.unwrap(), w, h })
        };
        let niveis = vec![alvo(2)?, alvo(4)?, alvo(8)?, alvo(16)?];
        let sobes = vec![alvo(8)?, alvo(4)?];
        let sr = D3D11_BIND_SHADER_RESOURCE.0 as u32;
        let cont = [tex(&dev, atlas.0, atlas.1, DXGI_FORMAT_B8G8R8A8_UNORM, sr)?, tex(&dev, atlas.0, atlas.1, DXGI_FORMAT_B8G8R8A8_UNORM, sr)?];
        let sdf = [tex(&dev, sdf_tam.0, sdf_tam.1, DXGI_FORMAT_R16_SNORM, sr)?, tex(&dev, sdf_tam.0, sdf_tam.1, DXGI_FORMAT_R16_SNORM, sr)?];
        Ok(Self { cont_srv: [srv(&dev, &cont[0])?, srv(&dev, &cont[1])?], sdf_srv: [srv(&dev, &sdf[0])?, srv(&dev, &sdf[1])?], cont, sdf,
            vs: vs.unwrap(), desce: p1.unwrap(), sobe: p2.unwrap(), ps: p3.unwrap(), cb: cb.unwrap(), niveis, sobes, rtv: rtv.unwrap(),
            dev, ctx, sc, _dc: dc, _dt: dt, _dv: dv, fundo: None, borrar: false, w, h, atlas, sdf_tam, antes: vec![], primeira: true, fraca, esc })
    } }

    /// Troca o tamanho dos widgets sem reiniciar: só as texturas de conteúdo dependem da escala.
    pub fn escala(&mut self, atlas: (u32, u32), sdf_tam: (u32, u32)) -> Result<()> {
        let sr = D3D11_BIND_SHADER_RESOURCE.0 as u32; let d = &self.dev;
        if atlas != self.atlas {
            let n = || tex(d, atlas.0, atlas.1, DXGI_FORMAT_B8G8R8A8_UNORM, sr); let c = [n()?, n()?];
            self.cont_srv = [srv(d, &c[0])?, srv(d, &c[1])?]; (self.cont, self.atlas) = (c, atlas);
        }
        if sdf_tam != self.sdf_tam {
            let n = || tex(d, sdf_tam.0, sdf_tam.1, DXGI_FORMAT_R16_SNORM, sr); let s = [n()?, n()?];
            self.sdf_srv = [srv(d, &s[0])?, srv(d, &s[1])?]; (self.sdf, self.sdf_tam) = (s, sdf_tam);
        }
        Ok(())
    }

    pub fn fundo(&mut self, t: &ID3D11Texture2D) -> Result<()> { self.fundo = Some(srv(&self.dev, t)?); self.borrar = true; Ok(()) }
    pub fn tem_fundo(&self) -> bool { self.fundo.is_some() }

    /// Troca o conteúdo de uma faixa do atlas; com `guarda`, o anterior vai para a textura A, para a transição.
    pub fn conteudo(&self, y: u32, w: u32, h: u32, px: &[u8], guarda: bool) { unsafe {
        let b = D3D11_BOX { left: 0, top: y, front: 0, right: w, bottom: y + h, back: 1 };
        if guarda { self.ctx.CopySubresourceRegion(&self.cont[0], 0, 0, y, 0, &self.cont[1], 0, Some(&b)); }
        self.ctx.UpdateSubresource(&self.cont[1], 0, Some(&b), px.as_ptr() as _, w * 4, 0);
    } }
    /// Guarda na textura A tudo o que está na tela, para a troca entre o Painel e os outros temas.
    pub fn congela(&self) { unsafe { self.ctx.CopyResource(&self.cont[0], &self.cont[1]); } }
    pub fn hora(&self, d: &[f32]) { unsafe {
        let v: Vec<i16> = d.iter().map(|x| ((x / 64.0).clamp(-1.0, 1.0) * 32767.0) as i16).collect();
        self.ctx.CopyResource(&self.sdf[0], &self.sdf[1]);
        self.ctx.UpdateSubresource(&self.sdf[1], 0, None, v.as_ptr() as _, self.sdf_tam.0 * 2, 0);
    } }

    unsafe fn passe(&self, ps: &ID3D11PixelShader, de: &ID3D11ShaderResourceView, para: &Alvo) {
        self.ctx.OMSetRenderTargets(Some(&[Some(para.rtv.clone())]), None);
        self.ctx.PSSetShaderResources(0, Some(&[Some(de.clone())]));
        self.tela_cheia(para.w, para.h); self.ctx.PSSetShader(ps, None); self.ctx.Draw(3, 0);
    }
    unsafe fn tela_cheia(&self, w: u32, h: u32) {
        self.ctx.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: w as f32, Height: h as f32, MaxDepth: 1.0, ..Default::default() }]));
        self.ctx.RSSetScissorRects(Some(&[RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 }]));
    }

    pub fn desenha(&mut self, cena: &mut Cena, regioes: &[Regiao], sinc: bool) -> Result<()> { unsafe {
        let Some(fundo) = self.fundo.clone() else { return Ok(()) };
        let c = &self.ctx;
        c.VSSetShader(&self.vs, None);
        if std::mem::take(&mut self.borrar) {   // só refaz o desfoque quando o papel de parede mudou
            c.PSSetShaderResources(0, Some(&[None, None, None]));
            let n = &self.niveis;
            self.passe(&self.desce, &fundo, &n[0]);
            for i in 1..n.len() { self.passe(&self.desce, &n[i - 1].srv, &n[i]); }
            self.passe(&self.sobe, &n[3].srv, &self.sobes[0]);
            self.passe(&self.sobe, &self.sobes[0].srv, &self.sobes[1]);
        }
        c.OMSetRenderTargets(Some(&[Some(self.rtv.clone())]), None);
        c.ClearRenderTargetView(&self.rtv, &[0.0; 4]);
        self.tela_cheia(self.w, self.h);
        c.PSSetShader(&self.ps, None);
        c.PSSetConstantBuffers(0, Some(&[Some(self.cb.clone())]));
        c.PSSetShaderResources(0, Some(&[Some(fundo), Some(self.niveis[0].srv.clone()), Some(self.sobes[1].srv.clone()),
            Some(self.cont_srv[0].clone()), Some(self.cont_srv[1].clone()), Some(self.sdf_srv[0].clone()), Some(self.sdf_srv[1].clone())]));
        for (r, b, e) in regioes {              // cada região só recebe as bolhas que a tocam
            cena.luz[2] = *e; cena.geral[3] = 20.0 * e; cena.retro[1] = e.round().max(1.0) * 2.0;
            let n = b.len().min(MAX_B); cena.b[..n].copy_from_slice(&b[..n]); cena.geral[1] = n as f32;
            c.UpdateSubresource(&self.cb, 0, None, cena as *const _ as _, 0, 0);
            c.RSSetScissorRects(Some(&[*r])); c.Draw(3, 0);
        }
        let agora: Vec<RECT> = regioes.iter().map(|r| r.0).collect();
        let mut sujos = agora.clone(); sujos.extend(&self.antes);
        self.antes = agora;
        let par = if std::mem::take(&mut self.primeira) || sujos.is_empty() { DXGI_PRESENT_PARAMETERS::default() }
            else { DXGI_PRESENT_PARAMETERS { DirtyRectsCount: sujos.len() as u32, pDirtyRects: sujos.as_mut_ptr(), ..Default::default() } };
        self.sc.Present1(sinc as u32, DXGI_PRESENT(0), &par).ok()
    } }

    /// Textura do tamanho da tela a partir de uma imagem BGRA, repetida para cobrir tudo.
    pub fn textura(&self, v: &[u8], l: usize, a: usize) -> Result<ID3D11Texture2D> { unsafe {
        let (w, h) = (self.w as usize, self.h as usize); let mut d = vec![0u8; w * h * 4];
        for y in 0..h { for x in 0..w { let (i, j) = ((y * w + x) * 4, ((y % a) * l + x % l) * 4); d[i..i + 4].copy_from_slice(&v[j..j + 4]); } }
        let t = tex(&self.dev, self.w, self.h, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_BIND_SHADER_RESOURCE.0 as u32)?; self.ctx.UpdateSubresource(&t, 0, None, d.as_ptr() as _, self.w * 4, 0); Ok(t)
    } }

    /// Último quadro, com transparência (BGRA pré-multiplicado).
    #[cfg(feature = "filme")] pub fn le(&self, v: &mut Vec<u8>) -> Result<()> { unsafe {
        let bb: ID3D11Texture2D = self.sc.GetBuffer(1)?; let mut d = D3D11_TEXTURE2D_DESC::default(); bb.GetDesc(&mut d);
        d.Usage = D3D11_USAGE_STAGING; d.BindFlags = 0; d.MiscFlags = 0; d.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        let mut s = None; self.dev.CreateTexture2D(&d, None, Some(&mut s))?; let s = s.unwrap(); self.ctx.CopyResource(&s, &bb);
        let mut m = D3D11_MAPPED_SUBRESOURCE::default(); self.ctx.Map(&s, 0, D3D11_MAP_READ, 0, Some(&mut m))?; v.clear();
        for j in 0..self.h { v.extend_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add((j * m.RowPitch) as usize), (self.w * 4) as usize)); }
        self.ctx.Unmap(&s, 0); Ok(())
    } }

    /// Para conferência: junta o último quadro com o papel de parede e grava um BMP.
    pub fn foto(&self, fundo: &ID3D11Texture2D, x: u32, y: u32, w: u32, h: u32, arq: &str) -> Result<()> { unsafe {
        let ler = |t: &ID3D11Texture2D| -> Result<Vec<u8>> {
            let mut d = D3D11_TEXTURE2D_DESC::default(); t.GetDesc(&mut d);
            d.Usage = D3D11_USAGE_STAGING; d.BindFlags = 0; d.MiscFlags = 0; d.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            let mut s = None; self.dev.CreateTexture2D(&d, None, Some(&mut s))?; let s = s.unwrap(); self.ctx.CopyResource(&s, t);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default(); self.ctx.Map(&s, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let mut v = Vec::with_capacity((w * h * 4) as usize);
            for j in y..y + h { v.extend_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add((j * m.RowPitch + x * 4) as usize), (w * 4) as usize)); }
            self.ctx.Unmap(&s, 0); Ok(v)
        };
        let bb: ID3D11Texture2D = self.sc.GetBuffer(1)?;
        let (a, b) = (ler(&bb)?, ler(fundo)?);
        let mut o = Vec::with_capacity(a.len() + 54);
        o.extend(b"BM"); o.extend((54 + w * h * 4).to_le_bytes()); o.extend([0; 4]); o.extend(54u32.to_le_bytes()); o.extend(40u32.to_le_bytes());
        o.extend((w as i32).to_le_bytes()); o.extend((-(h as i32)).to_le_bytes()); o.extend(1u16.to_le_bytes()); o.extend(32u16.to_le_bytes()); o.extend([0; 24]);
        for (p, q) in a.chunks(4).zip(b.chunks(4)) { let k = 255 - p[3] as u32; for i in 0..3 { o.push((p[i] as u32 + q[i] as u32 * k / 255).min(255) as u8); } o.push(255); }
        let _ = std::fs::write(arq, o); Ok(())
    } }
}

fn tex(dev: &ID3D11Device, w: u32, h: u32, f: DXGI_FORMAT, uso: u32) -> Result<ID3D11Texture2D> { unsafe {
    let mut t = None;
    dev.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: f, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: uso, ..Default::default() }, None, Some(&mut t))?;
    Ok(t.unwrap())
} }
fn srv(dev: &ID3D11Device, t: &ID3D11Texture2D) -> Result<ID3D11ShaderResourceView> { unsafe { let mut s = None; dev.CreateShaderResourceView(t, None, Some(&mut s))?; Ok(s.unwrap()) } }
