//! Draws a `scene::Shot` with Direct3D 11 and reads it back. The passes are
//! the page's `render`: shadow, reflection and floor (stage only), the
//! picture in HDR with four samples a pixel, light in the air (stage only),
//! bloom, colours.

use std::collections::HashMap;
use std::time::Duration;

use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_ERROR_NOT_FOUND, DXGI_GPU_PREFERENCE_MINIMUM_POWER, IDXGIAdapter1,
    IDXGIDevice3, IDXGIFactory6,
};
use windows::core::{Interface, Result, s};

use super::coat::TILE;
use super::figures::FigurePart;
use super::scene::{Figure, FigureCb, Geo, PartCb, Path, Shot, StageCb};
use super::shape::{self, Blade, MascotMesh, Mesh, MeshId, Vertex};
use crate::theme::Mascot;

/// Side of the shadow map.
const SHADOW: u32 = 768;
/// Most bytes of targets kept for the next picture: a few everyday sizes, not
/// a story's.
pub const KEPT_BYTES: usize = 16 << 20;
/// Draws from dropping targets to `Trim`. The driver keeps their memory until
/// then, and a trim within the first three draws frees nothing.
pub const TRIM_AFTER: u32 = 5;
/// The driver lets go of what was dropped a while after it was told to, and
/// gives that back in the next `Trim`.
const LET_GO: Duration = Duration::from_millis(100);

/// `Post` in `post.hlsl`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct PostCb {
    px: [f32; 2],
    first: f32,
    bloom_k: f32,
    out: [f32; 2],
    vol_k: f32,
    alpha: f32,
    ss: i32,
    pad: [f32; 3],
}

struct MeshBuf {
    verts: ID3D11Buffer,
    idx: ID3D11Buffer,
    n: u32,
}

/// Hairs, feathers or whiskers: one instance each.
struct Blades {
    list: ID3D11Buffer,
    count: u32,
    /// A feather's wider strip in place of a hair's.
    quill: bool,
}

/// The most feathers a figure lays out itself.
const QUILLS: usize = 48;

/// A texture to draw into and then read from.
struct Target {
    tex: ID3D11Texture2D,
    to: ID3D11RenderTargetView,
    from: ID3D11ShaderResourceView,
    w: u32,
    h: u32,
}

/// Everything one size of picture needs.
struct Targets {
    key: (u32, u32, u32, bool),
    color: ID3D11Texture2D,
    color_to: ID3D11RenderTargetView,
    depth_to: ID3D11DepthStencilView,
    depth_from: ID3D11ShaderResourceView,
    main: Target,
    mips: Vec<Target>,
    stage: Option<StageTargets>,
    out: ID3D11Texture2D,
    out_to: ID3D11RenderTargetView,
    /// Where the processor reads a picture, one for each of this size in a
    /// frame.
    back: Vec<ID3D11Texture2D>,
}

struct StageTargets {
    refl: Target,
    refl_depth: ID3D11DepthStencilView,
    air: Target,
}

struct Shaders {
    mesh: (ID3D11VertexShader, ID3D11PixelShader),
    mesh_depth: ID3D11VertexShader,
    blade: (ID3D11VertexShader, ID3D11PixelShader),
    blade_depth: ID3D11VertexShader,
    floor: (ID3D11VertexShader, ID3D11PixelShader),
    dust: (ID3D11VertexShader, ID3D11PixelShader),
    full: ID3D11VertexShader,
    air: ID3D11PixelShader,
    down: ID3D11PixelShader,
    up: ID3D11PixelShader,
    last: ID3D11PixelShader,
}

pub struct Gpu {
    device: ID3D11Device,
    ctx: ID3D11DeviceContext,
    sh: Shaders,
    mesh_layout: ID3D11InputLayout,
    blade_layout: ID3D11InputLayout,
    /// Figure, Part, Path and Stage, by slot.
    slots: [ID3D11Buffer; 4],
    post: ID3D11Buffer,
    samplers: [Option<ID3D11SamplerState>; 3],
    raster: ID3D11RasterizerState,
    no_back: ID3D11RasterizerState,
    no_front: ID3D11RasterizerState,
    depth_on: ID3D11DepthStencilState,
    depth_test: ID3D11DepthStencilState,
    depth_off: ID3D11DepthStencilState,
    add: ID3D11BlendState,
    shadow_to: ID3D11DepthStencilView,
    shadow_from: ID3D11ShaderResourceView,
    suckers: ID3D11Buffer,
    /// A hair's and a feather's strip: corners, indices, how many.
    strips: [MeshBuf; 2],
    tiles: Option<ID3D11ShaderResourceView>,
    meshes: HashMap<MeshId, MeshBuf>,
    fur: HashMap<Mascot, Blades>,
    extra: HashMap<Mascot, Blades>,
    /// The feathers of the figure being drawn.
    quills: ID3D11Buffer,
    /// The fur of the stories' bodies.
    figure_fur: HashMap<FigurePart, Blades>,
    /// Most recently used last.
    targets: Vec<Targets>,
    /// Draws left until the driver is told to let go of dropped targets.
    trim_in: u32,
    /// The next draw fails as on a lost device.
    #[cfg(test)]
    pub lost: bool,
    #[cfg(test)]
    pub meter: Option<meter::Meter>,
    /// Draws the far sides of the shapes too.
    #[cfg(test)]
    pub both_sides: bool,
}

// SAFETY: Direct3D 11 objects may be used from any thread, except the context,
// which only one may use at a time. A `Gpu` is moved between threads, never
// shared.
unsafe impl Send for Gpu {}

macro_rules! blob {
    ($name:literal) => {
        include_bytes!(concat!("shaders/", $name, ".dxbc")).as_slice()
    };
}

/// The value a call handed back through its last argument.
fn made<T>(value: Option<T>) -> T {
    value.expect("Direct3D reported success")
}

/// The most frugal real graphics card.
pub fn adapter() -> Result<IDXGIAdapter1> {
    let factory: IDXGIFactory6 = unsafe { CreateDXGIFactory1() }?;
    for i in 0.. {
        let adapter: IDXGIAdapter1 = unsafe { factory.EnumAdapterByGpuPreference(i, DXGI_GPU_PREFERENCE_MINIMUM_POWER) }?;
        if unsafe { adapter.GetDesc1() }?.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0 {
            return Ok(adapter);
        }
    }
    Err(DXGI_ERROR_NOT_FOUND.into())
}

impl Gpu {
    pub fn open() -> Result<Gpu> {
        let (mut device, mut ctx) = (None, None);
        unsafe {
            D3D11CreateDevice(
                &adapter()?,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_FLAG(0),
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut ctx),
            )
        }?;
        let (device, ctx) = (made(device), made(ctx));
        let d = &device;
        let vs = |code: &[u8]| -> Result<ID3D11VertexShader> {
            let mut out = None;
            unsafe { d.CreateVertexShader(code, None, Some(&mut out)) }?;
            Ok(made(out))
        };
        let ps = |code: &[u8]| -> Result<ID3D11PixelShader> {
            let mut out = None;
            unsafe { d.CreatePixelShader(code, None, Some(&mut out)) }?;
            Ok(made(out))
        };
        let sh = Shaders {
            mesh: (vs(blob!("vs_mesh"))?, ps(blob!("ps_mesh"))?),
            mesh_depth: vs(blob!("vs_mesh_depth"))?,
            blade: (vs(blob!("vs_blade"))?, ps(blob!("ps_blade"))?),
            blade_depth: vs(blob!("vs_blade_depth"))?,
            floor: (vs(blob!("vs_floor"))?, ps(blob!("ps_floor"))?),
            dust: (vs(blob!("vs_dust"))?, ps(blob!("ps_dust"))?),
            full: vs(blob!("vs_full"))?,
            air: ps(blob!("ps_vol"))?,
            down: ps(blob!("ps_down"))?,
            up: ps(blob!("ps_up"))?,
            last: ps(blob!("ps_final"))?,
        };
        const F2: DXGI_FORMAT = DXGI_FORMAT_R32G32_FLOAT;
        const F3: DXGI_FORMAT = DXGI_FORMAT_R32G32B32_FLOAT;
        const F4: DXGI_FORMAT = DXGI_FORMAT_R32G32B32A32_FLOAT;
        let field = |name, format, slot: u32, at: u32| D3D11_INPUT_ELEMENT_DESC {
            SemanticName: name,
            SemanticIndex: 0,
            Format: format,
            InputSlot: slot,
            AlignedByteOffset: at,
            InputSlotClass: if slot == 0 { D3D11_INPUT_PER_VERTEX_DATA } else { D3D11_INPUT_PER_INSTANCE_DATA },
            InstanceDataStepRate: slot,
        };
        let layout = |fields: &[D3D11_INPUT_ELEMENT_DESC], code: &[u8]| -> Result<ID3D11InputLayout> {
            let mut out = None;
            unsafe { d.CreateInputLayout(fields, code, Some(&mut out)) }?;
            Ok(made(out))
        };
        let mesh_layout = layout(
            &[
                field(s!("POSITION"), F3, 0, 0),
                field(s!("NORMAL"), F3, 0, 12),
                field(s!("TAG"), F4, 0, 24),
                field(s!("AO"), DXGI_FORMAT_R32_FLOAT, 0, 40),
                field(s!("SPOT"), F4, 1, 0),
            ],
            blob!("vs_mesh"),
        )?;
        let blade_layout = layout(
            &[
                field(s!("CORNER"), F2, 0, 0),
                field(s!("SPOT"), F3, 1, 0),
                field(s!("NORMAL"), F3, 1, 12),
                field(s!("ALONG"), F3, 1, 24),
                field(s!("TAG"), F4, 1, 36),
                field(s!("SIZE"), F4, 1, 52),
            ],
            blob!("vs_blade"),
        )?;
        let slot = |size: usize| -> Result<ID3D11Buffer> {
            let desc = D3D11_BUFFER_DESC {
                ByteWidth: size as u32,
                Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                ..Default::default()
            };
            let mut out = None;
            unsafe { d.CreateBuffer(&desc, None, Some(&mut out)) }?;
            Ok(made(out))
        };
        let slots = [
            slot(size_of::<FigureCb>())?,
            slot(size_of::<PartCb>())?,
            slot(size_of::<Path>())?,
            slot(size_of::<StageCb>())?,
        ];
        let post = slot(size_of::<PostCb>())?;
        let quills = {
            let desc = D3D11_BUFFER_DESC {
                ByteWidth: (QUILLS * size_of::<Blade>()) as u32,
                Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: D3D11_BIND_VERTEX_BUFFER.0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                ..Default::default()
            };
            let mut out = None;
            unsafe { d.CreateBuffer(&desc, None, Some(&mut out)) }?;
            made(out)
        };
        let sampler = |filter, address, compare| -> Result<Option<ID3D11SamplerState>> {
            let desc = D3D11_SAMPLER_DESC {
                Filter: filter,
                AddressU: address,
                AddressV: address,
                AddressW: address,
                MaxAnisotropy: 1,
                ComparisonFunc: compare,
                MaxLOD: D3D11_FLOAT32_MAX,
                ..Default::default()
            };
            let mut out = None;
            unsafe { d.CreateSamplerState(&desc, Some(&mut out)) }?;
            Ok(out)
        };
        let samplers = [
            sampler(D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_TEXTURE_ADDRESS_WRAP, D3D11_COMPARISON_NEVER)?,
            sampler(D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_COMPARISON_NEVER)?,
            sampler(D3D11_FILTER_COMPARISON_MIN_MAG_LINEAR_MIP_POINT, D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_COMPARISON_LESS_EQUAL)?,
        ];
        let [raster, no_back, no_front] = [D3D11_CULL_NONE, D3D11_CULL_BACK, D3D11_CULL_FRONT].map(|cull| {
            let desc = D3D11_RASTERIZER_DESC {
                FillMode: D3D11_FILL_SOLID,
                CullMode: cull,
                DepthClipEnable: true.into(),
                MultisampleEnable: true.into(),
                ..Default::default()
            };
            let mut out = None;
            unsafe { d.CreateRasterizerState(&desc, Some(&mut out)) }.map(|()| made(out))
        });
        let (raster, no_back, no_front) = (raster?, no_back?, no_front?);
        let depth = |test: bool, write: bool| -> Result<ID3D11DepthStencilState> {
            let desc = D3D11_DEPTH_STENCIL_DESC {
                DepthEnable: test.into(),
                DepthWriteMask: if write { D3D11_DEPTH_WRITE_MASK_ALL } else { D3D11_DEPTH_WRITE_MASK_ZERO },
                DepthFunc: D3D11_COMPARISON_LESS,
                ..Default::default()
            };
            let mut out = None;
            unsafe { d.CreateDepthStencilState(&desc, Some(&mut out)) }?;
            Ok(made(out))
        };
        let add = {
            let mut desc = D3D11_BLEND_DESC::default();
            desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_ONE,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_ONE,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            let mut out = None;
            unsafe { d.CreateBlendState(&desc, Some(&mut out)) }?;
            made(out)
        };
        let (shadow_to, shadow_from) = depth_target(d, SHADOW, SHADOW, 1)?;
        let strips = [strip(d, 3, 2)?, strip(d, 7, 3)?];
        Ok(Gpu {
            suckers: fixed(d, &shape::suckers(), D3D11_BIND_VERTEX_BUFFER)?,
            depth_on: depth(true, true)?,
            depth_test: depth(true, false)?,
            depth_off: depth(false, false)?,
            sh,
            mesh_layout,
            blade_layout,
            slots,
            post,
            samplers,
            raster,
            no_back,
            no_front,
            add,
            shadow_to,
            shadow_from,
            strips,
            tiles: None,
            meshes: HashMap::new(),
            fur: HashMap::new(),
            extra: HashMap::new(),
            quills,
            figure_fur: HashMap::new(),
            targets: Vec::new(),
            trim_in: 0,
            #[cfg(test)]
            lost: false,
            #[cfg(test)]
            meter: None,
            #[cfg(test)]
            both_sides: false,
            device,
            ctx,
        })
    }

    /// Bytes of targets held now.
    #[cfg(test)]
    pub fn held(&self) -> usize {
        self.targets.iter().map(|t| target_bytes(t.key)).sum()
    }

    pub fn has(&self, m: Mascot) -> bool {
        self.meshes.contains_key(&MeshId::Head(m))
    }

    /// Lets go of every other mascot, of the targets and of the memory the
    /// driver keeps for them. Takes a moment: for a worker.
    pub fn keep_only(&mut self, m: Option<Mascot>) -> Result<()> {
        self.targets.clear();
        self.meshes.retain(|id, _| match id {
            MeshId::Head(other) => Some(*other) == m,
            MeshId::Figure(part) => Some(part.mascot()) == m,
            _ => true,
        });
        self.fur.retain(|other, _| Some(*other) == m);
        self.extra.retain(|other, _| Some(*other) == m);
        self.figure_fur.retain(|part, _| Some(part.mascot()) == m);
        self.trim()?;
        std::thread::sleep(LET_GO);
        self.trim()
    }

    /// Has the driver give back what is no longer used. `begin` sets the
    /// state again.
    fn trim(&self) -> Result<()> {
        unsafe {
            self.ctx.ClearState();
            self.ctx.Flush();
            self.device.cast::<IDXGIDevice3>()?.Trim();
        }
        Ok(())
    }

    pub fn load_shared(&mut self, parts: &[(MeshId, Mesh)], tiles: &[Vec<Vec<u8>>; 3]) -> Result<()> {
        for (id, mesh) in parts {
            let buf = self.mesh(mesh)?;
            self.meshes.insert(*id, buf);
        }
        let desc = D3D11_TEXTURE2D_DESC {
            Width: TILE as u32,
            Height: TILE as u32,
            MipLevels: tiles[0].len() as u32,
            ArraySize: 3,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_IMMUTABLE,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            ..Default::default()
        };
        let data: Vec<_> = tiles
            .iter()
            .flat_map(|levels| levels.iter().enumerate())
            .map(|(i, px)| D3D11_SUBRESOURCE_DATA { pSysMem: px.as_ptr().cast(), SysMemPitch: (TILE >> i) as u32 * 4, SysMemSlicePitch: 0 })
            .collect();
        let (mut tex, mut view) = (None, None);
        unsafe {
            self.device.CreateTexture2D(&desc, Some(data.as_ptr()), Some(&mut tex))?;
            self.device.CreateShaderResourceView(&made(tex), None, Some(&mut view))?;
        }
        self.tiles = view;
        Ok(())
    }

    pub fn load(&mut self, m: &MascotMesh) -> Result<()> {
        let head = self.mesh(&m.head)?;
        self.meshes.insert(MeshId::Head(m.mascot), head);
        let quill = m.mascot == Mascot::Falk;
        for (list, into) in [(&m.fur, &mut self.fur), (&m.extra, &mut self.extra)] {
            if !list.is_empty() {
                let count = list.len() as u32;
                let list = fixed(&self.device, list, D3D11_BIND_VERTEX_BUFFER)?;
                into.insert(m.mascot, Blades { list, count, quill });
            }
        }
        for f in &m.figure {
            if let Some(mesh) = &f.mesh {
                let mesh = self.mesh(mesh)?;
                self.meshes.insert(MeshId::Figure(f.part), mesh);
            }
            if !f.fur.is_empty() {
                let list = fixed(&self.device, &f.fur, D3D11_BIND_VERTEX_BUFFER)?;
                self.figure_fur.insert(f.part, Blades { list, count: f.fur.len() as u32, quill });
            }
        }
        Ok(())
    }

    fn mesh(&self, m: &Mesh) -> Result<MeshBuf> {
        Ok(MeshBuf {
            verts: fixed(&self.device, &m.verts, D3D11_BIND_VERTEX_BUFFER)?,
            idx: fixed(&self.device, &m.idx, D3D11_BIND_INDEX_BUFFER)?,
            n: m.idx.len() as u32,
        })
    }

    /// Draws every shot, under one shadow map for all of them, and reads
    /// them back as premultiplied BGRA.
    pub fn draw(&mut self, shots: &[Shot]) -> Result<Vec<Vec<u8>>> {
        #[cfg(test)]
        if std::mem::take(&mut self.lost) {
            return Err(windows::Win32::Graphics::Dxgi::DXGI_ERROR_DEVICE_REMOVED.into());
        }
        #[cfg(test)]
        self.meter.iter().for_each(|m| m.start(&self.ctx));
        self.begin();
        self.shadow(shots)?;
        let mut backs = Vec::with_capacity(shots.len());
        for (i, shot) in shots.iter().enumerate() {
            let of_this_size = shots[..i].iter().filter(|s| key(s) == key(shot)).count();
            let t = self.targets_for(shot, of_this_size)?;
            self.shot(shot, &t)?;
            unsafe { self.ctx.CopyResource(&t.back[of_this_size], &t.out) };
            backs.push(t.back[of_this_size].clone());
            self.targets.push(t);
        }
        #[cfg(test)]
        self.meter.iter().for_each(|m| m.stop(&self.ctx));
        // This frame's own are the last ones.
        let own = self.targets.iter().filter(|t| shots.iter().any(|s| key(s) == t.key)).count();
        let mut bytes: usize = self.targets.iter().map(|t| target_bytes(t.key)).sum();
        while bytes > KEPT_BYTES && self.targets.len() > own {
            bytes -= target_bytes(self.targets.remove(0).key);
            self.trim_in = TRIM_AFTER;
        }
        let pictures = shots.iter().zip(&backs).map(|(shot, back)| self.read(back, shot.w, shot.h)).collect();
        #[cfg(test)]
        if let Some(m) = &mut self.meter {
            m.take(&self.ctx);
        }
        if self.trim_in > 0 {
            self.trim_in -= 1;
            if self.trim_in == 0 {
                self.trim()?;
            }
        }
        pictures
    }

    fn read(&self, back: &ID3D11Texture2D, w: u32, h: u32) -> Result<Vec<u8>> {
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe { self.ctx.Map(back, 0, D3D11_MAP_READ, 0, Some(&mut map)) }?;
        let row = w as usize * 4;
        let mut out = Vec::with_capacity(row * h as usize);
        for y in 0..h as usize {
            // The mapped picture is `RowPitch` bytes a row, `h` rows.
            out.extend_from_slice(unsafe {
                std::slice::from_raw_parts(map.pData.cast::<u8>().add(y * map.RowPitch as usize), row)
            });
        }
        unsafe { self.ctx.Unmap(back, 0) };
        Ok(out)
    }

    fn write<T>(&self, buffer: &ID3D11Buffer, value: &T) -> Result<()> {
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe {
            self.ctx.Map(buffer, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut map))?;
            std::ptr::copy_nonoverlapping(value, map.pData.cast(), 1);
            self.ctx.Unmap(buffer, 0);
        }
        Ok(())
    }

    /// What every pass shares.
    fn begin(&self) {
        let slots = self.slots.clone().map(Some);
        unsafe {
            self.ctx.RSSetState(&self.raster);
            self.ctx.VSSetConstantBuffers(0, Some(&slots));
            self.ctx.PSSetConstantBuffers(0, Some(&slots));
            self.ctx.PSSetSamplers(0, Some(&self.samplers));
            self.ctx.OMSetBlendState(None, None, u32::MAX);
            self.ctx.OMSetDepthStencilState(&self.depth_on, 0);
        }
    }

    fn view(&self, w: u32, h: u32) {
        let port = D3D11_VIEWPORT { Width: w as f32, Height: h as f32, MaxDepth: 1.0, ..Default::default() };
        unsafe { self.ctx.RSSetViewports(Some(&[port])) };
    }

    fn shadow(&self, shots: &[Shot]) -> Result<()> {
        unsafe {
            self.ctx.PSSetShaderResources(0, Some(&[None, None, None, None]));
            self.ctx.OMSetRenderTargets(None, &self.shadow_to);
            self.ctx.ClearDepthStencilView(&self.shadow_to, D3D11_CLEAR_DEPTH.0, 1.0, 0);
        }
        self.view(SHADOW, SHADOW);
        let all: Vec<&Figure> = shots.iter().flat_map(|s| &s.figures).collect();
        for (i, f) in all.iter().enumerate() {
            // An arm both behind and in front of the island casts one shadow.
            if !all[..i].iter().any(|g| g.draws == f.draws && g.paths == f.paths && g.quills == f.quills) {
                self.figure(f, true)?;
            }
        }
        Ok(())
    }

    fn figure(&self, f: &Figure, shadow: bool) -> Result<()> {
        self.write(&self.slots[0], &f.cb)?;
        if !f.quills.is_empty() {
            let mut list = [f.quills[0]; QUILLS];
            list.iter_mut().zip(&f.quills).for_each(|(to, q)| *to = *q);
            self.write(&self.quills, &list)?;
        }
        let mut bent = None;
        for d in f.draws.iter().filter(|d| d.casts || !shadow) {
            self.write(&self.slots[1], &d.part)?;
            if let Some(i) = d.path.filter(|_| d.path != bent) {
                self.write(&self.slots[2], &f.paths[i])?;
                bent = d.path;
            }
            let (geo, list, instances, layout, vs, ps) = match d.geo {
                Geo::Mesh(id) => {
                    let Some(m) = self.meshes.get(&id) else { continue };
                    let vs = if shadow { &self.sh.mesh_depth } else { &self.sh.mesh.0 };
                    (m, (&self.suckers, size_of::<[f32; 4]>()), d.instances, &self.mesh_layout, vs, &self.sh.mesh.1)
                }
                Geo::Quills => {
                    let vs = if shadow { &self.sh.blade_depth } else { &self.sh.blade.0 };
                    (&self.strips[1], (&self.quills, size_of::<Blade>()), d.instances.min(QUILLS as u32), &self.blade_layout, vs, &self.sh.blade.1)
                }
                Geo::Fur(..) | Geo::Extra(_) | Geo::FigureFur(..) => {
                    let (blades, share) = match d.geo {
                        Geo::Fur(m, share) => (self.fur.get(&m), share),
                        Geo::Extra(m) => (self.extra.get(&m), 1000),
                        Geo::FigureFur(part, share) => (self.figure_fur.get(&part), share),
                        Geo::Mesh(_) | Geo::Quills => continue,
                    };
                    let Some(b) = blades else { continue };
                    let count = b.count * share / 1000;
                    let vs = if shadow { &self.sh.blade_depth } else { &self.sh.blade.0 };
                    let strip = &self.strips[usize::from(b.quill)];
                    (strip, (&b.list, size_of::<Blade>()), count, &self.blade_layout, vs, &self.sh.blade.1)
                }
            };
            let corner = if matches!(d.geo, Geo::Mesh(_)) { size_of::<Vertex>() } else { size_of::<[f32; 2]>() };
            let buffers = [Some(geo.verts.clone()), Some(list.0.clone())];
            let strides = [corner as u32, list.1 as u32];
            // The far side of a closed shape never shows, but costs as much. A
            // limb's rings and the shapes of `polygonize` turn opposite ways;
            // the mirror turns both over. Of a rim only the far side shows,
            // past the shape in front of it.
            let rim = d.part.solid > 0.5;
            let sides = match d.geo {
                #[cfg(test)]
                _ if self.both_sides && !rim => &self.raster,
                Geo::Mesh(MeshId::Limb) if rim => &self.no_front,
                Geo::Mesh(MeshId::Head(_) | MeshId::Figure(_) | MeshId::Paw) if rim => &self.no_back,
                Geo::Mesh(MeshId::Limb) if f.cb.mirror < 0.5 => &self.no_back,
                Geo::Mesh(MeshId::Head(_) | MeshId::Figure(_)) if f.cb.mirror < 0.5 => &self.no_front,
                _ => &self.raster,
            };
            unsafe {
                self.ctx.RSSetState(sides);
                self.ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                self.ctx.IASetInputLayout(layout);
                self.ctx.IASetVertexBuffers(0, 2, Some(buffers.as_ptr()), Some(strides.as_ptr()), Some([0, 0].as_ptr()));
                self.ctx.IASetIndexBuffer(&geo.idx, DXGI_FORMAT_R32_UINT, 0);
                self.ctx.VSSetShader(vs, None);
                self.ctx.PSSetShader((!shadow).then_some(ps), None);
                self.ctx.DrawIndexedInstanced(geo.n, instances, 0, 0, 0);
            }
        }
        Ok(())
    }

    fn shot(&self, shot: &Shot, t: &Targets) -> Result<()> {
        let c = &self.ctx;
        let (w, h) = (shot.w * shot.ss, shot.h * shot.ss);
        if let (Some(mirror), Some(st)) = (&shot.mirror, &t.stage) {
            unsafe {
                c.PSSetShaderResources(0, Some(&[None, None, None, None]));
                c.OMSetRenderTargets(Some(&[Some(st.refl.to.clone())]), &st.refl_depth);
                c.ClearRenderTargetView(&st.refl.to, &[0.0; 4]);
                c.ClearDepthStencilView(&st.refl_depth, D3D11_CLEAR_DEPTH.0, 1.0, 0);
                c.PSSetShaderResources(0, Some(&[self.tiles.clone(), Some(self.shadow_from.clone())]));
            }
            self.view(st.refl.w, st.refl.h);
            self.figure(mirror, false)?;
            unsafe {
                c.OMSetRenderTargets(None, None);
                c.GenerateMips(&st.refl.from);
            }
        }
        let clear = shot.stage.map_or([0.0; 4], |s| [s.bg[0] * 0.8, s.bg[1] * 0.8, s.bg[2] * 0.8, 1.0]);
        unsafe {
            c.PSSetShaderResources(0, Some(&[None, None, None, None]));
            c.OMSetRenderTargets(Some(&[Some(t.color_to.clone())]), &t.depth_to);
            c.ClearRenderTargetView(&t.color_to, &clear);
            c.ClearDepthStencilView(&t.depth_to, D3D11_CLEAR_DEPTH.0, 1.0, 0);
            c.PSSetShaderResources(0, Some(&[self.tiles.clone(), Some(self.shadow_from.clone())]));
        }
        self.view(w, h);
        shot.figures.iter().try_for_each(|f| self.figure(f, false))?;
        // The passes over the whole picture have no far side to leave out.
        unsafe { c.RSSetState(&self.raster) };
        if let (Some(cb), Some(st)) = (&shot.stage, &t.stage) {
            self.write(&self.slots[3], cb)?;
            unsafe {
                c.PSSetShaderResources(2, Some(&[Some(st.refl.from.clone())]));
                c.IASetInputLayout(None);
                c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
                c.VSSetShader(&self.sh.floor.0, None);
                c.PSSetShader(&self.sh.floor.1, None);
                c.Draw(4, 0);
                c.OMSetBlendState(&self.add, None, u32::MAX);
                c.OMSetDepthStencilState(&self.depth_test, 0);
                c.VSSetShader(&self.sh.dust.0, None);
                c.PSSetShader(&self.sh.dust.1, None);
                c.DrawInstanced(4, 110, 0, 0);
                c.OMSetBlendState(None, None, u32::MAX);
            }
        }
        unsafe { c.ResolveSubresource(&t.main.tex, 0, &t.color, 0, hdr(shot.stage.is_none())) };

        unsafe {
            c.IASetInputLayout(None);
            c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.OMSetDepthStencilState(&self.depth_off, 0);
            c.VSSetShader(&self.sh.full, None);
        }
        let air = t.stage.as_ref().map(|st| &st.air);
        if let Some(air) = air {
            unsafe {
                c.OMSetRenderTargets(Some(&[Some(air.to.clone())]), None);
                c.PSSetShaderResources(3, Some(&[Some(t.depth_from.clone())]));
                c.PSSetShader(&self.sh.air, None);
            }
            self.view(air.w, air.h);
            unsafe {
                c.Draw(3, 0);
                c.PSSetShaderResources(3, Some(&[None]));
            }
        }
        unsafe { c.PSSetConstantBuffers(0, Some(&[Some(self.post.clone())])) };
        let mut from = &t.main;
        for (i, to) in t.mips.iter().enumerate() {
            self.pass(&self.sh.down, from, to, if i == 0 { 1.0 } else { 0.0 })?;
            from = to;
        }
        unsafe { c.OMSetBlendState(&self.add, None, u32::MAX) };
        for pair in t.mips.windows(2).rev() {
            self.pass(&self.sh.up, &pair[1], &pair[0], 0.0)?;
        }
        unsafe { c.OMSetBlendState(None, None, u32::MAX) };
        let staged = f32::from(u8::from(shot.stage.is_some()));
        let cb = PostCb {
            bloom_k: shot.bloom,
            out: [shot.w as f32, shot.h as f32],
            vol_k: staged,
            alpha: 1.0 - staged,
            ss: shot.ss as i32,
            ..PostCb::default()
        };
        self.write(&self.post, &cb)?;
        self.view(shot.w, shot.h);
        unsafe {
            c.PSSetShaderResources(0, Some(&[None, None, None, None]));
            c.OMSetRenderTargets(Some(&[Some(t.out_to.clone())]), None);
            let bloom = t.mips.first().map(|m| m.from.clone());
            c.PSSetShaderResources(0, Some(&[Some(t.main.from.clone()), bloom, air.map(|a| a.from.clone())]));
            c.PSSetShader(&self.sh.last, None);
            c.Draw(3, 0);
            c.OMSetRenderTargets(None, None);
            c.PSSetConstantBuffers(0, Some(&[Some(self.slots[0].clone())]));
            c.OMSetDepthStencilState(&self.depth_on, 0);
        }
        Ok(())
    }

    /// One step of the bloom.
    fn pass(&self, ps: &ID3D11PixelShader, from: &Target, to: &Target, first: f32) -> Result<()> {
        self.write(&self.post, &PostCb { px: [1.0 / from.w as f32, 1.0 / from.h as f32], first, ..PostCb::default() })?;
        self.view(to.w, to.h);
        unsafe {
            self.ctx.PSSetShaderResources(0, Some(&[None, None]));
            self.ctx.OMSetRenderTargets(Some(&[Some(to.to.clone())]), None);
            self.ctx.PSSetShaderResources(0, Some(&[Some(from.from.clone())]));
            self.ctx.PSSetShader(ps, None);
            self.ctx.Draw(3, 0);
        }
        Ok(())
    }

    /// The targets of `shot`'s size, taken out of the kept ones or made, with
    /// room to read back the `nth` picture of that size in a frame.
    fn targets_for(&mut self, shot: &Shot, nth: usize) -> Result<Targets> {
        let k = key(shot);
        let mut t = match self.targets.iter().position(|t| t.key == k) {
            Some(i) => self.targets.remove(i),
            None => Targets::new(&self.device, k)?,
        };
        while t.back.len() <= nth {
            let desc = D3D11_TEXTURE2D_DESC {
                BindFlags: 0,
                Usage: D3D11_USAGE_STAGING,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                ..flat(shot.w, shot.h, DXGI_FORMAT_B8G8R8A8_UNORM, 1)
            };
            t.back.push(texture(&self.device, &desc)?);
        }
        Ok(t)
    }
}

/// What a draw costs the graphics card, whatever else runs on this PC.
#[cfg(test)]
pub mod meter {
    use super::*;

    pub struct Meter {
        disjoint: ID3D11Query,
        from: ID3D11Query,
        to: ID3D11Query,
        work: ID3D11Query,
        /// Since the test last looked: milliseconds on the card, pixels
        /// shaded, and the card's ticks a second.
        pub ms: f64,
        pub shaded: u64,
        pub clock: u64,
    }

    impl Meter {
        pub fn new(gpu: &Gpu) -> Meter {
            let [disjoint, from, to, work] =
                [D3D11_QUERY_TIMESTAMP_DISJOINT, D3D11_QUERY_TIMESTAMP, D3D11_QUERY_TIMESTAMP, D3D11_QUERY_PIPELINE_STATISTICS].map(|q| {
                    let mut out = None;
                    unsafe { gpu.device.CreateQuery(&D3D11_QUERY_DESC { Query: q, MiscFlags: 0 }, Some(&mut out)) }.unwrap();
                    made(out)
                });
            Meter { disjoint, from, to, work, ms: 0.0, shaded: 0, clock: 0 }
        }

        pub fn start(&self, c: &ID3D11DeviceContext) {
            unsafe {
                c.Begin(&self.disjoint);
                c.End(&self.from);
                c.Begin(&self.work);
            }
        }

        pub fn stop(&self, c: &ID3D11DeviceContext) {
            unsafe {
                c.End(&self.work);
                c.End(&self.to);
                c.End(&self.disjoint);
            }
        }

        /// Waits for the numbers and adds them.
        pub fn take(&mut self, c: &ID3D11DeviceContext) {
            fn read<T: Copy>(c: &ID3D11DeviceContext, q: &ID3D11Query, mut empty: T, there: fn(&T) -> bool) -> T {
                // `GetData` is no error either while there is nothing yet.
                while !there(&empty) {
                    unsafe { c.GetData(q, Some((&raw mut empty).cast()), size_of::<T>() as u32, 0) }.unwrap();
                }
                empty
            }
            let d = read(c, &self.disjoint, D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default(), |d| d.Frequency > 0);
            let [from, to] = [&self.from, &self.to].map(|q| read(c, q, 0u64, |t| *t > 0));
            let nothing = D3D11_QUERY_DATA_PIPELINE_STATISTICS { VSInvocations: u64::MAX, ..Default::default() };
            let work = read(c, &self.work, nothing, |w| w.VSInvocations < u64::MAX);
            self.clock = d.Frequency;
            if !d.Disjoint.as_bool() {
                self.ms += (to - from) as f64 * 1000.0 / d.Frequency as f64;
            }
            self.shaded += work.PSInvocations;
        }
    }
}

/// About what the targets of a size take: colour and depth at four samples,
/// the picture they become, its bloom.
pub fn target_bytes((w, h, ss, staged): (u32, u32, u32, bool)) -> usize {
    let color = if staged { 4 } else { 8 };
    (w * ss * h * ss) as usize * ((color + 4) * 4 + color + 2)
}

fn key(s: &Shot) -> (u32, u32, u32, bool) {
    (s.w, s.h, s.ss, s.stage.is_some())
}

/// The HDR format: with alpha for a picture on nothing.
fn hdr(alpha: bool) -> DXGI_FORMAT {
    if alpha { DXGI_FORMAT_R16G16B16A16_FLOAT } else { DXGI_FORMAT_R11G11B10_FLOAT }
}

/// A plain texture to draw into and read from.
fn flat(w: u32, h: u32, format: DXGI_FORMAT, samples: u32) -> D3D11_TEXTURE2D_DESC {
    D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: samples, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
        ..Default::default()
    }
}

fn texture(d: &ID3D11Device, desc: &D3D11_TEXTURE2D_DESC) -> Result<ID3D11Texture2D> {
    let mut out = None;
    unsafe { d.CreateTexture2D(desc, None, Some(&mut out)) }?;
    Ok(made(out))
}

fn draw_to(d: &ID3D11Device, tex: &ID3D11Texture2D) -> Result<ID3D11RenderTargetView> {
    let mut out = None;
    unsafe { d.CreateRenderTargetView(tex, None, Some(&mut out)) }?;
    Ok(made(out))
}

impl Target {
    fn new(d: &ID3D11Device, desc: &D3D11_TEXTURE2D_DESC) -> Result<Target> {
        let tex = texture(d, desc)?;
        let mut from = None;
        unsafe { d.CreateShaderResourceView(&tex, None, Some(&mut from)) }?;
        Ok(Target { to: draw_to(d, &tex)?, from: made(from), tex, w: desc.Width, h: desc.Height })
    }
}

/// A depth buffer that can be read afterwards.
fn depth_target(d: &ID3D11Device, w: u32, h: u32, samples: u32) -> Result<(ID3D11DepthStencilView, ID3D11ShaderResourceView)> {
    let desc = D3D11_TEXTURE2D_DESC {
        BindFlags: (D3D11_BIND_DEPTH_STENCIL.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
        ..flat(w, h, DXGI_FORMAT_R32_TYPELESS, samples)
    };
    let tex = texture(d, &desc)?;
    let ms = samples > 1;
    let to = D3D11_DEPTH_STENCIL_VIEW_DESC {
        Format: DXGI_FORMAT_D32_FLOAT,
        ViewDimension: if ms { D3D11_DSV_DIMENSION_TEXTURE2DMS } else { D3D11_DSV_DIMENSION_TEXTURE2D },
        ..Default::default()
    };
    let mut from = D3D11_SHADER_RESOURCE_VIEW_DESC {
        Format: DXGI_FORMAT_R32_FLOAT,
        ViewDimension: if ms { D3D11_SRV_DIMENSION_TEXTURE2DMS } else { D3D11_SRV_DIMENSION_TEXTURE2D },
        ..Default::default()
    };
    if !ms {
        from.Anonymous.Texture2D = D3D11_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1 };
    }
    let (mut dsv, mut srv) = (None, None);
    unsafe {
        d.CreateDepthStencilView(&tex, Some(&to), Some(&mut dsv))?;
        d.CreateShaderResourceView(&tex, Some(&from), Some(&mut srv))?;
    }
    Ok((made(dsv), made(srv)))
}

impl Targets {
    fn new(d: &ID3D11Device, key: (u32, u32, u32, bool)) -> Result<Targets> {
        let (out_w, out_h, ss, staged) = key;
        let (w, h) = (out_w * ss, out_h * ss);
        let format = hdr(!staged);
        let color = texture(d, &D3D11_TEXTURE2D_DESC { BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, ..flat(w, h, format, 4) })?;
        let (depth_to, depth_from) = depth_target(d, w, h, 4)?;
        let (hw, hh) = ((w / 2).max(2), (h / 2).max(2));
        let mut mips = Vec::new();
        let (mut a, mut b) = (hw, hh);
        while mips.len() < 5 && a > 3 && b > 3 {
            mips.push(Target::new(d, &flat(a, b, DXGI_FORMAT_R11G11B10_FLOAT, 1))?);
            (a, b) = (a / 2, b / 2);
        }
        let stage = if staged {
            let (rw, rh) = if w < 500 { (w, h) } else { (hw, hh) };
            let refl = D3D11_TEXTURE2D_DESC {
                MipLevels: 0,
                MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
                ..flat(rw, rh, DXGI_FORMAT_R16G16B16A16_FLOAT, 1)
            };
            Some(StageTargets {
                refl: Target::new(d, &refl)?,
                refl_depth: depth_target(d, rw, rh, 1)?.0,
                air: Target::new(d, &flat(hw, hh, DXGI_FORMAT_R11G11B10_FLOAT, 1))?,
            })
        } else {
            None
        };
        let out = texture(d, &flat(out_w, out_h, DXGI_FORMAT_B8G8R8A8_UNORM, 1))?;
        Ok(Targets {
            key,
            color_to: draw_to(d, &color)?,
            color,
            depth_to,
            depth_from,
            main: Target::new(d, &flat(w, h, format, 1))?,
            mips,
            stage,
            out_to: draw_to(d, &out)?,
            out,
            back: Vec::new(),
        })
    }
}

/// A buffer that never changes.
fn fixed<T>(d: &ID3D11Device, data: &[T], bind: D3D11_BIND_FLAG) -> Result<ID3D11Buffer> {
    let desc = D3D11_BUFFER_DESC {
        ByteWidth: size_of_val(data) as u32,
        Usage: D3D11_USAGE_IMMUTABLE,
        BindFlags: bind.0 as u32,
        ..Default::default()
    };
    let init = D3D11_SUBRESOURCE_DATA { pSysMem: data.as_ptr().cast(), ..Default::default() };
    let mut out = None;
    unsafe { d.CreateBuffer(&desc, Some(&init), Some(&mut out)) }?;
    Ok(made(out))
}

/// A strand's strip: `n` steps along, `across` corners each.
fn strip(d: &ID3D11Device, n: u32, across: u32) -> Result<MeshBuf> {
    let (mut verts, mut idx) = (Vec::new(), Vec::new());
    for i in 0..=n {
        for k in 0..across {
            let side = if across == 2 { k as f32 * 2.0 - 1.0 } else { k as f32 - 1.0 };
            verts.push([i as f32 / n as f32, side]);
        }
    }
    for i in 0..n {
        for k in 0..across - 1 {
            let a = i * across + k;
            idx.extend([a, a + across, a + 1, a + 1, a + across, a + across + 1]);
        }
    }
    Ok(MeshBuf {
        verts: fixed(d, &verts, D3D11_BIND_VERTEX_BUFFER)?,
        idx: fixed(d, &idx, D3D11_BIND_INDEX_BUFFER)?,
        n: idx.len() as u32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Direct3D::Fxc::{D3DCOMPILE_OPTIMIZATION_LEVEL3, D3DCompile};
    use windows::core::PCSTR;

    /// Each source with its line ends as Git stores them.
    fn sources() -> [(&'static str, String); 6] {
        [
            ("common", include_str!("shaders/common.hlsl")),
            ("lit", include_str!("shaders/lit.hlsl")),
            ("mesh", include_str!("shaders/mesh.hlsl")),
            ("blade", include_str!("shaders/blade.hlsl")),
            ("stage", include_str!("shaders/stage.hlsl")),
            ("post", include_str!("shaders/post.hlsl")),
        ]
        .map(|(name, text)| (name, text.replace("\r\n", "\n")))
    }

    /// The sources of one program and its entry points.
    const PROGRAMS: [(&[&str], &[&str]); 4] = [
        (&["common", "lit", "mesh"], &["vs_mesh", "vs_mesh_depth", "ps_mesh"]),
        (&["common", "lit", "blade"], &["vs_blade", "vs_blade_depth", "ps_blade"]),
        (&["common", "lit", "stage"], &["vs_floor", "ps_floor", "ps_vol", "vs_dust", "ps_dust"]),
        (&["post"], &["vs_full", "ps_down", "ps_up", "ps_final"]),
    ];

    fn hashes() -> String {
        let hex = |b: [u8; 32]| b.iter().map(|b| format!("{b:02x}")).collect::<String>();
        sources().iter().map(|(name, text)| format!("{} {name}.hlsl\n", hex(crate::google::oauth::sha256(text.as_bytes())))).collect()
    }

    fn folder() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui/mascot3d/shaders")
    }

    /// Run after changing a shader; writes the `.dxbc` files and `hashes.txt`.
    #[test]
    #[ignore = "writes the compiled shaders"]
    fn compile_mascot_shaders() {
        let sources = sources();
        for (files, entries) in PROGRAMS {
            let mut text = String::new();
            if files.contains(&"blade") {
                text.push_str("#define BLADE\n");
            }
            for file in files {
                let (_, source) = sources.iter().find(|(name, _)| name == file).expect("a known source");
                text += &format!("#line 1 \"{file}.hlsl\"\n{source}\n");
            }
            for entry in entries {
                let name = std::ffi::CString::new(*entry).unwrap();
                let target = if entry.starts_with("vs") { s!("vs_5_0") } else { s!("ps_5_0") };
                let (mut code, mut errors) = (None, None);
                let done = unsafe {
                    D3DCompile(
                        text.as_ptr().cast(),
                        text.len(),
                        None,
                        None,
                        None,
                        PCSTR(name.as_ptr().cast()),
                        target,
                        D3DCOMPILE_OPTIMIZATION_LEVEL3,
                        0,
                        &mut code,
                        Some(&mut errors),
                    )
                };
                let read = |b: &ID3DBlob| unsafe {
                    std::slice::from_raw_parts(b.GetBufferPointer().cast::<u8>(), b.GetBufferSize()).to_vec()
                };
                if let Some(errors) = &errors {
                    eprintln!("{entry}: {}", String::from_utf8_lossy(&read(errors)));
                }
                done.unwrap_or_else(|e| panic!("{entry}: {e}"));
                std::fs::write(folder().join(format!("{entry}.dxbc")), read(&code.unwrap())).unwrap();
            }
        }
        std::fs::write(folder().join("hashes.txt"), hashes()).unwrap();
    }

    #[test]
    fn compiled_shaders_match_their_source() {
        let saved = include_str!("shaders/hashes.txt").replace("\r\n", "\n");
        assert_eq!(saved, hashes(), "a shader changed: run compile_mascot_shaders (--ignored)");
    }
}
