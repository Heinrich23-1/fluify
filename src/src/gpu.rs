//! Direct3D 11: una ventana, un programa de dibujo y pocas texturas de tamaño fijo.

use crate::ui::{ATLAS, Frame, Quad, Upload, WALL, tier_pixels, tier_slots};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::core::*;

const MAX: usize = 3000;
/// Mitades sucesivas de la ventana con las que se difumina el fondo del vidrio.
const STEPS: usize = 3;

struct Target {
    texture: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
    paint: ID3D11RenderTargetView,
    size: (u32, u32),
}

pub struct Gpu {
    context: ID3D11DeviceContext,
    swap: IDXGISwapChain1,
    device: ID3D11Device,
    back: Option<(ID3D11Texture2D, ID3D11RenderTargetView)>,
    quads: ID3D11Buffer,
    frame: ID3D11Buffer,
    layout: ID3D11InputLayout,
    main: (ID3D11VertexShader, ID3D11PixelShader),
    flat: ID3D11VertexShader,
    down: ID3D11PixelShader,
    up: ID3D11PixelShader,
    blend: ID3D11BlendState,
    raster: ID3D11RasterizerState,
    sampler: ID3D11SamplerState,
    /// Letras, portadas chicas, medianas y grandes, y fondo difuminado.
    textures: [ID3D11Texture2D; 5],
    views: [Option<ID3D11ShaderResourceView>; 5],
    /// Solo existen mientras hay un tema de vidrio.
    glass: Option<(Target, Vec<Target>)>,
    /// Solo existe durante un cambio de tema.
    old: Option<Target>,
    pub size: (u32, u32),
}

/// Programas de la placa de video, ya compilados desde `sombras/dibujo.hlsl`.
mod code {
    pub static VS: &[u8] = include_bytes!("sombras/vs.cso");
    pub static PS: &[u8] = include_bytes!("sombras/ps.cso");
    pub static FLAT: &[u8] = include_bytes!("sombras/vs_flat.cso");
    pub static DOWN: &[u8] = include_bytes!("sombras/ps_down.cso");
    pub static UP: &[u8] = include_bytes!("sombras/ps_up.cso");
}

fn plain(w: u32, h: u32, format: DXGI_FORMAT, bind: D3D11_BIND_FLAG) -> D3D11_TEXTURE2D_DESC {
    D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: bind.0 as u32,
        ..Default::default()
    }
}

impl Gpu {
    pub fn new(window: HWND) -> Result<Self> {
        // SAFETY: llamadas a Direct3D con estructuras completas que viven toda la llamada.
        unsafe {
            let (mut device, mut context) = (None, None);
            for driver in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
                let made = D3D11CreateDevice(
                    None,
                    driver,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_SINGLETHREADED,
                    Some(&[D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_10_0]),
                    D3D11_SDK_VERSION,
                    Some(&mut device),
                    None,
                    Some(&mut context),
                );
                // Sin placa de video sirve el dibujo por procesador que trae Windows.
                if made.is_ok() {
                    break;
                } else if driver == D3D_DRIVER_TYPE_WARP {
                    made?;
                }
            }
            let (device, context): (ID3D11Device, ID3D11DeviceContext) =
                (device.unwrap(), context.unwrap());
            let dxgi: IDXGIDevice1 = device.cast()?;
            let _ = dxgi.SetMaximumFrameLatency(1);
            let factory: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let swap = factory.CreateSwapChainForHwnd(
                &device,
                window,
                &DXGI_SWAP_CHAIN_DESC1 {
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                    BufferCount: 2,
                    Scaling: DXGI_SCALING_NONE,
                    SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                    ..Default::default()
                },
                None,
                None,
            )?;
            let _ = factory.MakeWindowAssociation(window, DXGI_MWA_NO_ALT_ENTER);

            let names = [s!("A"), s!("B"), s!("C"), s!("D"), s!("E"), s!("F"), s!("G"), s!("H")];
            let fields: Vec<_> = names
                .iter()
                .enumerate()
                .map(|(i, name)| D3D11_INPUT_ELEMENT_DESC {
                    SemanticName: *name,
                    SemanticIndex: 0,
                    Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
                    InputSlot: 0,
                    AlignedByteOffset: i as u32 * 16,
                    InputSlotClass: D3D11_INPUT_PER_INSTANCE_DATA,
                    InstanceDataStepRate: 1,
                })
                .collect();
            let mut layout = None;
            device.CreateInputLayout(&fields, code::VS, Some(&mut layout))?;
            let vertex = |code: &[u8]| -> Result<ID3D11VertexShader> {
                let mut made = None;
                device.CreateVertexShader(code, None, Some(&mut made))?;
                Ok(made.unwrap())
            };
            let pixel = |code: &[u8]| -> Result<ID3D11PixelShader> {
                let mut made = None;
                device.CreatePixelShader(code, None, Some(&mut made))?;
                Ok(made.unwrap())
            };
            let buffer = |size: usize, bind: D3D11_BIND_FLAG| -> Result<ID3D11Buffer> {
                let mut made = None;
                device.CreateBuffer(
                    &D3D11_BUFFER_DESC {
                        ByteWidth: size as u32,
                        Usage: D3D11_USAGE_DYNAMIC,
                        BindFlags: bind.0 as u32,
                        CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                        ..Default::default()
                    },
                    None,
                    Some(&mut made),
                )?;
                Ok(made.unwrap())
            };
            let stored = |desc: D3D11_TEXTURE2D_DESC| -> Result<ID3D11Texture2D> {
                let mut made = None;
                device.CreateTexture2D(&desc, None, Some(&mut made))?;
                Ok(made.unwrap())
            };
            let covers = |tier: usize| {
                stored(D3D11_TEXTURE2D_DESC {
                    MipLevels: 3,
                    ArraySize: tier_slots(tier),
                    ..plain(
                        tier_pixels(tier),
                        tier_pixels(tier),
                        DXGI_FORMAT_R8G8B8A8_UNORM,
                        D3D11_BIND_SHADER_RESOURCE,
                    )
                })
            };
            let textures = [
                stored(plain(ATLAS, ATLAS, DXGI_FORMAT_R8_UNORM, D3D11_BIND_SHADER_RESOURCE))?,
                covers(0)?,
                covers(1)?,
                covers(2)?,
                stored(D3D11_TEXTURE2D_DESC {
                    ArraySize: 2,
                    ..plain(WALL, WALL, DXGI_FORMAT_R8G8B8A8_UNORM, D3D11_BIND_SHADER_RESOURCE)
                })?,
            ];
            let mut views = [const { None }; 5];
            for (texture, view) in textures.iter().zip(&mut views) {
                device.CreateShaderResourceView(texture, None, Some(view))?;
            }
            let mut sampler = None;
            device.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                    AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                    MipLODBias: -0.4,
                    ComparisonFunc: D3D11_COMPARISON_NEVER,
                    MaxLOD: f32::MAX,
                    ..Default::default()
                },
                Some(&mut sampler),
            )?;
            let mut desc = D3D11_BLEND_DESC::default();
            desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_SRC_ALPHA,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            let mut blend = None;
            device.CreateBlendState(&desc, Some(&mut blend))?;
            let mut raster = None;
            device.CreateRasterizerState(
                &D3D11_RASTERIZER_DESC {
                    FillMode: D3D11_FILL_SOLID,
                    CullMode: D3D11_CULL_NONE,
                    DepthClipEnable: true.into(),
                    ..Default::default()
                },
                Some(&mut raster),
            )?;
            Ok(Self {
                swap,
                back: None,
                quads: buffer(MAX * size_of::<Quad>(), D3D11_BIND_VERTEX_BUFFER)?,
                frame: buffer(size_of::<Frame>(), D3D11_BIND_CONSTANT_BUFFER)?,
                layout: layout.unwrap(),
                main: (vertex(code::VS)?, pixel(code::PS)?),
                flat: vertex(code::FLAT)?,
                down: pixel(code::DOWN)?,
                up: pixel(code::UP)?,
                blend: blend.unwrap(),
                raster: raster.unwrap(),
                sampler: sampler.unwrap(),
                textures,
                views,
                glass: None,
                old: None,
                size: (0, 0),
                context,
                device,
            })
        }
    }

    pub fn resize(&mut self, w: u32, h: u32) -> Result<()> {
        if self.size == (w, h) || w == 0 || h == 0 {
            return Ok(());
        }
        // SAFETY: se suelta la vista anterior antes de cambiar el tamaño, como pide DXGI.
        unsafe {
            self.context.OMSetRenderTargets(None, None);
            (self.back, self.glass, self.old) = (None, None, None);
            self.context.Flush();
            self.swap.ResizeBuffers(0, w, h, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
            let back: ID3D11Texture2D = self.swap.GetBuffer(0)?;
            let mut paint = None;
            self.device.CreateRenderTargetView(&back, None, Some(&mut paint))?;
            self.back = Some((back, paint.unwrap()));
        }
        self.size = (w, h);
        Ok(())
    }

    fn target(&self, w: u32, h: u32) -> Result<Target> {
        let (w, h) = (w.max(1), h.max(1));
        let bind = D3D11_BIND_SHADER_RESOURCE | D3D11_BIND_RENDER_TARGET;
        let (mut texture, mut view, mut paint) = (None, None, None);
        // SAFETY: descripción completa y salidas propias.
        unsafe {
            let desc = plain(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, bind);
            self.device.CreateTexture2D(&desc, None, Some(&mut texture))?;
            let texture: ID3D11Texture2D = texture.unwrap();
            self.device.CreateShaderResourceView(&texture, None, Some(&mut view))?;
            self.device.CreateRenderTargetView(&texture, None, Some(&mut paint))?;
            Ok(Target {
                texture,
                view: view.unwrap(),
                paint: paint.unwrap(),
                size: (w, h),
            })
        }
    }

    /// Agranda el lugar para portadas de un tamaño, con las que ya estaban.
    pub fn grow(&mut self, tier: usize, slots: u32) -> bool {
        let (mut texture, mut view) = (None, None);
        // SAFETY: las dos texturas tienen el mismo formato y los mismos niveles, y la nueva
        // tiene más capas que la vieja, así que cada copia cae adentro.
        unsafe {
            let old = &self.textures[tier + 1];
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            old.GetDesc(&mut desc);
            let parts = desc.ArraySize * desc.MipLevels;
            desc.ArraySize = slots;
            if self.device.CreateTexture2D(&desc, None, Some(&mut texture)).is_err() {
                return false;
            }
            let texture: ID3D11Texture2D = texture.unwrap();
            if self.device.CreateShaderResourceView(&texture, None, Some(&mut view)).is_err() {
                return false;
            }
            for part in 0..parts {
                self.context.CopySubresourceRegion(&texture, part, 0, 0, 0, old, part, None);
            }
            self.textures[tier + 1] = texture;
            self.views[tier + 1] = view;
        }
        true
    }

    /// Prepara o suelta la memoria del vidrio según el tema.
    pub fn use_glass(&mut self, on: bool) -> Result<()> {
        if !on {
            self.glass = None;
        } else if self.glass.is_none() {
            let (w, h) = self.size;
            let steps: Result<Vec<_>> = (1..=STEPS).map(|n| self.target(w >> n, h >> n)).collect();
            self.glass = Some((self.target(w, h)?, steps?));
        }
        Ok(())
    }

    pub fn upload(&self, uploads: &mut Vec<Upload>) {
        for u in uploads.drain(..) {
            let texture = &self.textures[u.texture];
            let bpp = if u.texture == 0 { 1 } else { 4 };
            let levels = if (1..=3).contains(&u.texture) { 3 } else { 1 };
            let (mut from, mut w, mut h) = (0, u.size.0, u.size.1);
            for level in 0..levels {
                let end = from + (w * h * bpp) as usize;
                debug_assert!(end <= u.bytes.len());
                let area = D3D11_BOX {
                    left: u.at.0,
                    top: u.at.1,
                    front: 0,
                    right: u.at.0 + w,
                    bottom: u.at.1 + h,
                    back: 1,
                };
                // SAFETY: `bytes` tiene `w * h * bpp` octetos desde `from`, según `end`.
                unsafe {
                    self.context.UpdateSubresource(
                        texture,
                        u.layer * levels + level,
                        Some(&area),
                        u.bytes[from..end].as_ptr().cast(),
                        w * bpp,
                        0,
                    );
                }
                (from, w, h) = (end, w / 2, h / 2);
            }
        }
    }

    fn view_port(&self, size: (u32, u32)) {
        let port = D3D11_VIEWPORT {
            Width: size.0 as f32,
            Height: size.1 as f32,
            MaxDepth: 1.,
            ..Default::default()
        };
        // SAFETY: estructura completa.
        unsafe { self.context.RSSetViewports(Some(&[port])) };
    }

    fn use_main(&self) {
        // SAFETY: todos los objetos son del mismo dispositivo y siguen vivos.
        unsafe {
            let c = &self.context;
            c.RSSetState(&self.raster);
            c.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            c.IASetInputLayout(&self.layout);
            c.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            c.VSSetShader(&self.main.0, None);
            c.PSSetShader(&self.main.1, None);
            c.OMSetBlendState(&self.blend, None, u32::MAX);
            c.OMSetRenderTargets(Some(&[self.back.as_ref().map(|b| b.1.clone())]), None);
            let blurred = self.glass.as_ref().map(|g| g.1[0].view.clone());
            let old = self.old.as_ref().map(|t| t.view.clone());
            c.PSSetShaderResources(5, Some(&[blurred, old]));
        }
        self.view_port(self.size);
    }

    /// Difumina lo dibujado hasta ahora, para verlo a través de un vidrio.
    fn blur(&self) {
        let (Some((copy, steps)), Some((back, _))) = (&self.glass, &self.back) else {
            return;
        };
        // SAFETY: origen y destino miden lo mismo, y ninguna textura se lee y escribe a la vez.
        unsafe {
            let c = &self.context;
            c.PSSetShaderResources(5, Some(&[None, None]));
            c.OMSetRenderTargets(None, None);
            c.CopyResource(&copy.texture, back);
            c.IASetInputLayout(None);
            c.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.VSSetShader(&self.flat, None);
            c.OMSetBlendState(None, None, u32::MAX);
            let pass = |from: &Target, to: &Target, how: &ID3D11PixelShader| {
                c.PSSetShaderResources(6, Some(&[None]));
                c.OMSetRenderTargets(Some(&[Some(to.paint.clone())]), None);
                c.PSSetShaderResources(6, Some(&[Some(from.view.clone())]));
                c.PSSetShader(how, None);
                self.view_port(to.size);
                c.Draw(3, 0);
            };
            pass(copy, &steps[0], &self.down);
            for pair in steps.windows(2) {
                pass(&pair[0], &pair[1], &self.down);
            }
            for pair in steps.windows(2).rev() {
                pass(&pair[1], &pair[0], &self.up);
            }
            c.PSSetShaderResources(6, Some(&[None]));
            c.OMSetRenderTargets(None, None);
        }
        self.use_main();
    }

    /// Guarda la pantalla actual para el cambio de tema. Hay que llamarla tras dibujar.
    pub fn keep(&mut self) {
        let (w, h) = self.size;
        self.old = self.target(w, h).ok();
        if let (Some(old), Some((back, _))) = (&self.old, &self.back) {
            // SAFETY: las dos texturas tienen el mismo tamaño y formato.
            unsafe { self.context.CopyResource(&old.texture, back) };
        }
    }

    pub fn forget(&mut self) {
        self.old = None;
    }

    /// Dibuja `quads`. En cada posición de `cuts` se difumina lo anterior.
    pub fn draw(&self, frame: &Frame, clear: [f32; 4], quads: &[Quad], cuts: &[usize]) -> Result<()> {
        let quads = &quads[..quads.len().min(MAX)];
        let Some((_, paint)) = &self.back else {
            return Ok(());
        };
        // SAFETY: se copian como mucho `MAX` elementos, que es lo que mide el búfer.
        unsafe {
            let c = &self.context;
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            c.Map(&self.quads, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut map))?;
            std::ptr::copy_nonoverlapping(quads.as_ptr(), map.pData.cast(), quads.len());
            c.Unmap(&self.quads, 0);
            c.Map(&self.frame, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut map))?;
            map.pData.cast::<Frame>().write(*frame);
            c.Unmap(&self.frame, 0);
            c.IASetVertexBuffers(
                0,
                1,
                Some(&Some(self.quads.clone())),
                Some(&(size_of::<Quad>() as u32)),
                Some(&0),
            );
            c.VSSetConstantBuffers(0, Some(&[Some(self.frame.clone())]));
            c.PSSetConstantBuffers(0, Some(&[Some(self.frame.clone())]));
            c.PSSetShaderResources(0, Some(&self.views));
            c.ClearRenderTargetView(paint, &clear);
            self.use_main();
            let mut from = 0;
            for cut in cuts.iter().copied().chain([quads.len()]) {
                let cut = cut.min(quads.len());
                if cut > from {
                    c.DrawInstanced(4, (cut - from) as u32, 0, from as u32);
                }
                from = cut;
                if cut < quads.len() {
                    self.blur();
                }
            }
        }
        Ok(())
    }

    pub fn present(&self) -> Result<()> {
        // SAFETY: la cadena de imágenes sigue viva.
        unsafe { self.swap.Present(1, DXGI_PRESENT(0)).ok() }
    }

    /// Con la ventana minimizada, el controlador de video puede soltar memoria.
    pub fn rest(&self) {
        if let Ok(device) = self.device.cast::<IDXGIDevice3>() {
            // SAFETY: antes se vacía el estado, como pide la documentación de `Trim`.
            unsafe {
                self.context.ClearState();
                device.Trim();
            }
        }
    }
}
