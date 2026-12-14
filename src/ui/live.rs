//! Live glass: the island presented through Windows.UI.Composition.
//!
//! The window's own pixels go into a drawing surface on a sprite visual. Under
//! it, a second sprite shows the host backdrop brush (Windows' live blur of
//! what is behind the window), cut to the island's shape by a mask surface.
//! The root visual's opacity is the island's opacity.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use windows::Foundation::{IPropertyValue, Size};
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::Graphics::Effects::{
    IGraphicsEffect, IGraphicsEffect_Impl, IGraphicsEffectSource, IGraphicsEffectSource_Impl,
};
use windows::System::{DispatcherQueue, DispatcherQueueController};
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionDrawingSurface, CompositionEffectSourceParameter, CompositionGraphicsDevice,
    CompositionStretch, CompositionSurfaceBrush, Compositor, ContainerVisual, SpriteVisual,
};
use windows::Win32::Foundation::{
    D2DERR_RECREATE_TARGET, E_INVALIDARG, E_UNEXPECTED, HMODULE, HWND, POINT, RECT, SIZE,
};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_RECT_U, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F,
    D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1AlphaMask, D2D1_ANTIALIAS_MODE_ALIASED, D2D1_BITMAP_PROPERTIES1,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1CreateFactory, ID2D1Bitmap1, ID2D1Device,
    ID2D1DeviceContext, ID2D1Factory1,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device,
};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::{
    DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET, IDXGIDevice,
};
use windows::Win32::System::WinRT::Composition::{
    ICompositionDrawingSurfaceInterop, ICompositionGraphicsDeviceInterop,
    ICompositorDesktopInterop, ICompositorInterop,
};
use windows::Win32::System::WinRT::Graphics::Direct2D::{
    GRAPHICS_EFFECT_PROPERTY_MAPPING, IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl,
};
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions,
};
use windows::core::{BOOL, Error, GUID, HSTRING, Interface, PCWSTR, Result, implement};
use windows_numerics::{Matrix3x2, Vector2};

thread_local! {
    /// The UI thread's dispatcher queue, which `Compositor` needs. Kept for
    /// the thread's life: dropping it would stop composition on the thread.
    static QUEUE: RefCell<Option<DispatcherQueueController>> = const { RefCell::new(None) };
}

/// Gives the current thread a dispatcher queue, once. The thread's own
/// message loop runs it; nothing here pumps.
pub fn ensure_dispatcher_queue() -> Result<()> {
    QUEUE.with(|queue| {
        let mut queue = queue.borrow_mut();
        if queue.is_some() || DispatcherQueue::GetForCurrentThread().is_ok() {
            return Ok(());
        }
        let options = DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            // The UI thread already set up COM for itself.
            apartmentType: DQTAT_COM_NONE,
        };
        *queue = Some(unsafe { CreateDispatcherQueueController(options) }?);
        Ok(())
    })
}

/// The D3D11 device and the Direct2D device on it that the composition
/// surfaces draw with. Rebuilt whole when the GPU is lost.
struct Gpu {
    d2d: ID2D1Device,
    _d3d: ID3D11Device,
}

impl Gpu {
    fn new() -> Result<Gpu> {
        let device = |driver: D3D_DRIVER_TYPE| -> Result<ID3D11Device> {
            let mut device = None;
            unsafe {
                D3D11CreateDevice(
                    None,
                    driver,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut device),
                    None,
                    None,
                )?;
            }
            device.ok_or_else(|| Error::from(E_UNEXPECTED))
        };
        // WARP keeps the glass on machines without a usable GPU driver.
        let d3d = device(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| device(D3D_DRIVER_TYPE_WARP))?;
        let factory: ID2D1Factory1 =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }?;
        let d2d = unsafe { factory.CreateDevice(&d3d.cast::<IDXGIDevice>()?) }?;
        Ok(Gpu { d2d, _d3d: d3d })
    }

    /// The content and mask upload bitmaps for a surface of `size`.
    fn uploads(&self, size: SIZE) -> Result<(ID2D1Bitmap1, ID2D1Bitmap1)> {
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let px = D2D_SIZE_U {
            width: size.cx as u32,
            height: size.cy as u32,
        };
        unsafe {
            let dc = self
                .d2d
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            Ok((
                dc.CreateBitmap(px, None, 0, &props)?,
                dc.CreateBitmap(px, None, 0, &props)?,
            ))
        }
    }
}

/// What lives on the window: its target, the visuals and their surfaces.
/// Fields drop in order, so the target goes first.
struct Tree {
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    backdrop: SpriteVisual,
    _content: SpriteVisual,
    content_surface: CompositionDrawingSurface,
    mask_surface: CompositionDrawingSurface,
}

impl Tree {
    fn build(
        compositor: &Compositor,
        graphics: &CompositionGraphicsDevice,
        hwnd: HWND,
        size: SIZE,
    ) -> Result<Tree> {
        let interop: ICompositorDesktopInterop = compositor.cast()?;
        // Top-most, so the island's content sits above anything else
        // composed onto the window.
        let target = unsafe { interop.CreateDesktopWindowTarget(hwnd, true) }?;
        let whole = Vector2 { X: 1.0, Y: 1.0 };
        let root = compositor.CreateContainerVisual()?;
        root.SetRelativeSizeAdjustment(whole)?;

        let surface = || {
            graphics.CreateDrawingSurface(
                Size {
                    Width: size.cx as f32,
                    Height: size.cy as f32,
                },
                DirectXPixelFormat::B8G8R8A8UIntNormalized,
                DirectXAlphaMode::Premultiplied,
            )
        };
        // Pixel for pixel from the top-left, never scaled: a resize must not
        // stretch the old pixels before the new ones arrive.
        let pinned = |surface: &CompositionDrawingSurface| -> Result<CompositionSurfaceBrush> {
            let brush = compositor.CreateSurfaceBrushWithSurface(surface)?;
            brush.SetStretch(CompositionStretch::None)?;
            brush.SetHorizontalAlignmentRatio(0.0)?;
            brush.SetVerticalAlignmentRatio(0.0)?;
            Ok(brush)
        };
        let content_surface = surface()?;
        let mask_surface = surface()?;

        // A mask brush refuses the host backdrop as its source ("Unsupported
        // source brush type"); an effect brush takes it as a parameter.
        let (backdrop_name, mask_name) = (HSTRING::from("backdrop"), HSTRING::from("mask"));
        let effect: IGraphicsEffect = AlphaMask {
            sources: [
                CompositionEffectSourceParameter::Create(&backdrop_name)?.cast()?,
                CompositionEffectSourceParameter::Create(&mask_name)?.cast()?,
            ],
        }
        .into();
        let glass = compositor.CreateEffectFactory(&effect)?.CreateBrush()?;
        glass.SetSourceParameter(&backdrop_name, &compositor.CreateHostBackdropBrush()?)?;
        glass.SetSourceParameter(&mask_name, &pinned(&mask_surface)?)?;
        let backdrop = compositor.CreateSpriteVisual()?;
        backdrop.SetRelativeSizeAdjustment(whole)?;
        backdrop.SetBrush(&glass)?;
        backdrop.SetIsVisible(false)?;

        let content = compositor.CreateSpriteVisual()?;
        content.SetRelativeSizeAdjustment(whole)?;
        content.SetBrush(&pinned(&content_surface)?)?;

        let children = root.Children()?;
        children.InsertAtTop(&backdrop)?;
        children.InsertAtTop(&content)?;
        target.SetRoot(&root)?;
        Ok(Tree {
            _target: target,
            root,
            backdrop,
            _content: content,
            content_surface,
            mask_surface,
        })
    }
}

/// The GPU devices and the compositor a `Live` draws with. The island makes
/// its own; the Kaca widgets share one between all their windows.
pub struct LiveDevice {
    graphics: CompositionGraphicsDevice,
    compositor: Compositor,
    gpu: RefCell<Gpu>,
    /// Counts the GPUs made after a lost one: a `Live` whose uploads were
    /// made on an older one makes them again.
    generation: Cell<u64>,
}

impl LiveDevice {
    pub fn new() -> Result<LiveDevice> {
        let gpu = Gpu::new()?;
        let compositor = Compositor::new()?;
        let graphics = unsafe {
            compositor
                .cast::<ICompositorInterop>()?
                .CreateGraphicsDevice(&gpu.d2d)
        }?;
        Ok(LiveDevice {
            graphics,
            compositor,
            gpu: RefCell::new(gpu),
            generation: Cell::new(0),
        })
    }

    /// Moves on each time a lost GPU is replaced: every surface on the
    /// device lost its pixels then.
    pub fn generation(&self) -> u64 {
        self.generation.get()
    }

    /// New D3D/D2D devices for the same compositor. Every surface on it loses
    /// its pixels.
    fn recover(&self) -> Result<()> {
        let gpu = Gpu::new()?;
        unsafe {
            self.graphics
                .cast::<ICompositionGraphicsDeviceInterop>()?
                .SetRenderingDevice(&gpu.d2d)
        }?;
        *self.gpu.borrow_mut() = gpu;
        self.generation.set(self.generation.get() + 1);
        Ok(())
    }
}

/// The island's composition presenter: content pixels over a live, masked
/// backdrop on one window.
pub struct Live {
    // Fields drop in order: the tree (target, visuals, surfaces) goes before
    // the devices it draws with. `None` only after a failed `rebuild`.
    tree: Option<Tree>,
    content_upload: ID2D1Bitmap1,
    mask_upload: ID2D1Bitmap1,
    dev: Rc<LiveDevice>,
    /// The device generation the uploads were made on.
    generation: u64,
    size: SIZE,
    /// The last mask, kept to draw it again after a lost device or a rebuild.
    mask: Option<Vec<u8>>,
    /// The content surface holds nothing yet: the next present draws it whole.
    whole: bool,
}

impl Live {
    /// Composes onto `hwnd`, which must have no other composition target.
    /// The glass starts hidden until `set_mask`.
    pub fn new(hwnd: HWND, size: SIZE) -> Result<Live> {
        if size.cx <= 0 || size.cy <= 0 {
            return Err(E_INVALIDARG.into());
        }
        Live::with_device(hwnd, size, Rc::new(LiveDevice::new()?))
    }

    /// `new` on a device shared with other windows: each window keeps its own
    /// target, visuals, surfaces and uploads.
    pub fn with_device(hwnd: HWND, size: SIZE, dev: Rc<LiveDevice>) -> Result<Live> {
        if size.cx <= 0 || size.cy <= 0 {
            return Err(E_INVALIDARG.into());
        }
        use_host_backdrop(hwnd)?;
        let tree = Tree::build(&dev.compositor, &dev.graphics, hwnd, size)?;
        let (content_upload, mask_upload) = dev.gpu.borrow().uploads(size)?;
        Ok(Live {
            tree: Some(tree),
            content_upload,
            mask_upload,
            generation: dev.generation.get(),
            dev,
            size,
            mask: None,
            whole: true,
        })
    }

    /// The whole window's opacity, without uploading anything.
    pub fn set_opacity(&mut self, opacity: f32) {
        if let Ok(tree) = tree(&self.tree) {
            let _ = tree.root.SetOpacity(opacity);
        }
    }

    /// Shows `bgra` (premultiplied, top-down, `size`, stride `size.cx * 4`):
    /// only `rect` (left, top, right, bottom) is uploaded, unless the size
    /// changed or the surface is fresh. `opacity` is the whole island's.
    pub fn present(
        &mut self,
        bgra: &[u8],
        size: SIZE,
        rect: (i32, i32, i32, i32),
        opacity: f32,
    ) -> Result<()> {
        let (l, t, r, b) = rect;
        let fits = 0 <= l && l <= r && r <= size.cx && 0 <= t && t <= b && b <= size.cy;
        if !fits || size.cx <= 0 || size.cy <= 0 || bgra.len() < area(size) {
            return Err(E_INVALIDARG.into());
        }
        let step = |live: &mut Live| -> Result<()> {
            if size != live.size {
                live.resize(size)?;
            }
            live.draw_content(bgra, rect)
        };
        // Another window on the shared device replaced a lost GPU.
        let stale = self.generation != self.dev.generation.get();
        if stale {
            self.catch_up()?;
        }
        match step(self) {
            Err(e) if lost(&e) => {
                self.recover()?;
                step(self)?;
                self.redraw_mask()?;
            }
            other => other?,
        }
        if stale {
            self.redraw_mask()?;
        }
        tree(&self.tree)?.root.SetOpacity(opacity)
    }

    /// Cuts the glass to `mask` (same format and size as the last present;
    /// alpha > 0 shows glass), or hides it with `None`.
    pub fn set_mask(&mut self, mask: Option<&[u8]>) -> Result<()> {
        let Some(bgra) = mask else {
            self.mask = None;
            return tree(&self.tree)?.backdrop.SetIsVisible(false);
        };
        if bgra.len() < area(self.size) {
            return Err(E_INVALIDARG.into());
        }
        if self.generation != self.dev.generation.get() {
            self.catch_up()?;
        }
        let kept = self.mask.get_or_insert_with(Vec::new);
        kept.clear();
        kept.extend_from_slice(&bgra[..area(self.size)]);
        match self.redraw_mask() {
            Err(e) if lost(&e) => {
                self.recover()?;
                self.redraw_mask()?;
            }
            other => other?,
        }
        tree(&self.tree)?.backdrop.SetIsVisible(true)
    }

    /// Drops the target, visuals and surfaces and builds them again on
    /// `hwnd`, for a composition failure the devices did not cause. The kept
    /// mask is drawn again; the next present draws the content whole.
    pub fn rebuild(&mut self, hwnd: HWND) -> Result<()> {
        // A window takes one target at a time: the old one goes first.
        self.tree = None;
        use_host_backdrop(hwnd)?;
        self.tree = Some(Tree::build(
            &self.dev.compositor,
            &self.dev.graphics,
            hwnd,
            self.size,
        )?);
        self.whole = true;
        if self.mask.is_some() {
            self.redraw_mask()?;
            tree(&self.tree)?.backdrop.SetIsVisible(true)?;
        }
        Ok(())
    }

    fn resize(&mut self, size: SIZE) -> Result<()> {
        let current = tree(&self.tree)?;
        for surface in [&current.content_surface, &current.mask_surface] {
            unsafe {
                surface
                    .cast::<ICompositionDrawingSurfaceInterop>()?
                    .Resize(size)
            }?;
        }
        (self.content_upload, self.mask_upload) = self.dev.gpu.borrow().uploads(size)?;
        self.size = size;
        self.whole = true;
        // The kept mask no longer fits, so the glass hides until the caller
        // sends a new one.
        self.mask = None;
        tree(&self.tree)?.backdrop.SetIsVisible(false)
    }

    /// New D3D/D2D devices for the same compositor, unless another window
    /// on the shared device already made them. Every surface loses its
    /// pixels, so the content is drawn whole next and the mask again.
    fn recover(&mut self) -> Result<()> {
        if self.generation == self.dev.generation.get() {
            self.dev.recover()?;
        }
        self.catch_up()
    }

    /// Uploads made on the device's current GPU; the content is drawn whole
    /// next.
    fn catch_up(&mut self) -> Result<()> {
        (self.content_upload, self.mask_upload) = self.dev.gpu.borrow().uploads(self.size)?;
        self.generation = self.dev.generation.get();
        self.whole = true;
        Ok(())
    }

    fn draw_content(&mut self, bgra: &[u8], rect: (i32, i32, i32, i32)) -> Result<()> {
        let rect = if self.whole {
            (0, 0, self.size.cx, self.size.cy)
        } else {
            rect
        };
        let tree = tree(&self.tree)?;
        upload(
            &tree.content_surface,
            &self.content_upload,
            bgra,
            self.size,
            rect,
        )?;
        self.whole = false;
        Ok(())
    }

    fn redraw_mask(&self) -> Result<()> {
        let Some(bgra) = &self.mask else {
            return Ok(());
        };
        let whole = (0, 0, self.size.cx, self.size.cy);
        upload(
            &tree(&self.tree)?.mask_surface,
            &self.mask_upload,
            bgra,
            self.size,
            whole,
        )
    }
}

/// Lets the host backdrop brush draw on `hwnd`; without it the glass is empty.
fn use_host_backdrop(hwnd: HWND) -> Result<()> {
    let on = BOOL(1);
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_HOSTBACKDROPBRUSH,
            &on as *const BOOL as *const _,
            size_of::<BOOL>() as u32,
        )
    }
}

/// Bytes in a top-down BGRA frame of `size`.
fn area(size: SIZE) -> usize {
    size.cx.max(0) as usize * size.cy.max(0) as usize * 4
}

fn tree(tree: &Option<Tree>) -> Result<&Tree> {
    tree.as_ref().ok_or_else(|| Error::from(E_UNEXPECTED))
}

/// The errors that mean the GPU device is gone, not the composition tree.
fn lost(e: &Error) -> bool {
    [
        DXGI_ERROR_DEVICE_REMOVED,
        DXGI_ERROR_DEVICE_RESET,
        D2DERR_RECREATE_TARGET,
    ]
    .contains(&e.code())
}

/// Copies `rect` of `bgra` into `bitmap`, then draws it into the same rect of
/// `surface`. An empty rect changes nothing.
fn upload(
    surface: &CompositionDrawingSurface,
    bitmap: &ID2D1Bitmap1,
    bgra: &[u8],
    size: SIZE,
    rect: (i32, i32, i32, i32),
) -> Result<()> {
    let (l, t, r, b) = rect;
    if l >= r || t >= b {
        return Ok(());
    }
    let stride = size.cx as usize * 4;
    let start = t as usize * stride + l as usize * 4;
    let dst = D2D_RECT_U {
        left: l as u32,
        top: t as u32,
        right: r as u32,
        bottom: b as u32,
    };
    let interop: ICompositionDrawingSurfaceInterop = surface.cast()?;
    unsafe {
        bitmap.CopyFromMemory(Some(&dst), bgra[start..].as_ptr().cast(), stride as u32)?;
        let mut offset = POINT::default();
        let update = RECT {
            left: l,
            top: t,
            right: r,
            bottom: b,
        };
        let dc: ID2D1DeviceContext = interop.BeginDraw(Some(&update), &mut offset)?;
        // The update rect lands at `offset` in the surface's shared atlas.
        dc.SetDpi(96.0, 96.0);
        dc.SetTransform(&Matrix3x2::translation(offset.x as f32, offset.y as f32));
        let (w, h) = ((r - l) as f32, (b - t) as f32);
        let area = D2D_RECT_F {
            left: 0.0,
            top: 0.0,
            right: w,
            bottom: h,
        };
        // `Clear` ignores the transform and fills the whole clip, so without
        // this it could wipe atlas pixels outside the update rect.
        dc.PushAxisAlignedClip(&area, D2D1_ANTIALIAS_MODE_ALIASED);
        dc.Clear(Some(&D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        }));
        let source = D2D_RECT_F {
            left: l as f32,
            top: t as f32,
            right: r as f32,
            bottom: b as f32,
        };
        dc.DrawBitmap(
            bitmap,
            Some(&area),
            1.0,
            D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
            Some(&source),
            None,
        );
        dc.PopAxisAlignedClip();
        interop.EndDraw()
    }
}

/// Direct2D's alpha mask effect, described for the compositor: the first
/// source (the backdrop) shows where the second (the mask) has alpha.
#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct AlphaMask {
    sources: [IGraphicsEffectSource; 2],
}

impl IGraphicsEffect_Impl for AlphaMask_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(HSTRING::new())
    }

    fn SetName(&self, _: &HSTRING) -> Result<()> {
        Ok(())
    }
}

impl IGraphicsEffectSource_Impl for AlphaMask_Impl {}

impl IGraphicsEffectD2D1Interop_Impl for AlphaMask_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(CLSID_D2D1AlphaMask)
    }

    // The effect has no properties to animate or set.
    fn GetNamedPropertyMapping(
        &self,
        _: &PCWSTR,
        _: *mut u32,
        _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> Result<()> {
        Err(E_INVALIDARG.into())
    }

    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(0)
    }

    fn GetProperty(&self, _: u32) -> Result<IPropertyValue> {
        Err(E_INVALIDARG.into())
    }

    fn GetSource(&self, index: u32) -> Result<IGraphicsEffectSource> {
        let source = self.sources.get(index as usize).cloned();
        source.ok_or_else(|| E_INVALIDARG.into())
    }

    fn GetSourceCount(&self) -> Result<u32> {
        Ok(self.sources.len() as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::COLORREF;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, LWA_ALPHA, SetLayeredWindowAttributes, WS_EX_LAYERED,
        WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_POPUP,
    };
    use windows::core::w;

    /// A never-shown popup with the island's styles, far off screen.
    fn hidden_window() -> HWND {
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED,
                w!("STATIC"),
                None,
                WS_POPUP,
                -32000,
                -32000,
                8,
                8,
                None,
                None,
                None,
                None,
            )
            .expect("hidden window");
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA).expect("layered");
            hwnd
        }
    }

    #[test]
    fn dispatcher_queue_is_made_once() {
        assert!(ensure_dispatcher_queue().is_ok());
        assert!(ensure_dispatcher_queue().is_ok());
        assert!(windows::System::DispatcherQueue::GetForCurrentThread().is_ok());
    }

    #[test]
    fn live_refuses_an_empty_size() {
        ensure_dispatcher_queue().unwrap();
        let hwnd = hidden_window();
        // Only meaningful where composition works at all.
        if let Err(e) = Live::new(hwnd, SIZE { cx: 8, cy: 8 }) {
            eprintln!("live: skipped, no composition here: {e}");
        } else {
            let empty = Live::new(hwnd, SIZE { cx: 0, cy: 8 });
            assert_eq!(empty.err().map(|e| e.code()), Some(E_INVALIDARG));
        }
        unsafe { DestroyWindow(hwnd).unwrap() };
    }

    #[test]
    fn live_presents_and_masks_on_a_hidden_window() {
        ensure_dispatcher_queue().unwrap();
        let hwnd = hidden_window();
        let small = SIZE { cx: 8, cy: 8 };
        let mut live = match Live::new(hwnd, small) {
            Ok(live) => live,
            Err(e) => {
                // CI runners have no DWM composition.
                eprintln!("live: skipped, no composition here: {e}");
                unsafe { DestroyWindow(hwnd).unwrap() };
                return;
            }
        };
        let px = [0x80u8; 8 * 8 * 4];
        live.present(&px, small, (0, 0, 8, 8), 1.0).unwrap();
        live.present(&px, small, (2, 2, 4, 4), 0.5).unwrap();
        assert_eq!(live.tree.as_ref().unwrap().root.Opacity().unwrap(), 0.5);

        let tall = SIZE { cx: 8, cy: 12 };
        let px = [0x80u8; 8 * 12 * 4];
        live.set_mask(Some(&[0xFF; 8 * 8 * 4])).unwrap();
        live.present(&px, tall, (2, 2, 4, 4), 1.0).unwrap();
        assert_eq!(live.size, tall);
        // The old mask does not fit the new size: the glass waits for a new one.
        assert!(!live.tree.as_ref().unwrap().backdrop.IsVisible().unwrap());
        // A short buffer is refused before anything reads it.
        assert!(live.present(&px[..16], tall, (0, 0, 8, 12), 1.0).is_err());

        live.set_mask(Some(&px)).unwrap();
        assert!(live.tree.as_ref().unwrap().backdrop.IsVisible().unwrap());
        live.set_mask(None).unwrap();
        assert!(!live.tree.as_ref().unwrap().backdrop.IsVisible().unwrap());

        live.set_mask(Some(&px)).unwrap();
        live.rebuild(hwnd).unwrap();
        // The rebuilt tree keeps the mask and draws the next frame whole.
        assert!(live.tree.as_ref().unwrap().backdrop.IsVisible().unwrap());
        live.present(&px, tall, (2, 2, 4, 4), 1.0).unwrap();

        drop(live);
        unsafe { DestroyWindow(hwnd).unwrap() };
    }
}
