//! The mascots in 3D ("Bulu asli" and "Lampu tidur"): drawn on the graphics
//! card into a small picture and read back, for `RobotPainter` to place.
//!
//! The engine belongs to the UI thread and opens on the first picture asked
//! for in a 3D look, never before: with the flat look there is no device, no
//! shape and no thread.

mod accessory;
pub mod coat;
mod gpu;
pub mod pose;
pub mod scene;
pub mod shape;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
use windows::core::Result as WinResult;

use crate::theme::Mascot;
use crate::ui::cat_style::CatLook;
use crate::ui::robot::{Expr, Pose};
use gpu::Gpu;
use pose::Pose3;
use shape::{MascotMesh, Mesh, MeshId};

/// Posted to `set_notify`'s window when a mascot's shapes are ready: paint
/// again.
pub const WM_APP_MASCOT3D: u32 = WM_APP + 105;

/// One picture of the mascot.
#[derive(Clone, Copy, Debug)]
pub struct Request {
    pub look: CatLook,
    pub expr: Expr,
    pub pose: Pose,
    /// The head's width in pixels (26 dip in the notch).
    pub unit_px: f32,
    /// Where in its pixel the head's top left lies.
    pub frac: (f32, f32),
    /// On the Settings stage, filling `w` x `h`; else on nothing.
    pub stage: Option<Stage>,
}

/// The lit floor behind the mascot in Settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    pub w: u32,
    pub h: u32,
    /// The wall's colour, 0xRRGGBB.
    pub bg: u32,
}

/// Premultiplied BGRA, row by row from the top.
#[derive(Debug, PartialEq)]
pub struct Picture {
    pub w: u32,
    pub h: u32,
    /// Its top left from the pixel the head's top left lies in.
    pub origin: (i32, i32),
    pub bgra: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Nothing 3D was asked for.
    Off,
    Preparing,
    Ready,
    /// No graphics card, or it failed twice in a row; until Vale restarts.
    Unsupported,
}

static NOTIFY: AtomicIsize = AtomicIsize::new(0);

/// The window `WM_APP_MASCOT3D` goes to.
pub fn set_notify(hwnd: isize) {
    NOTIFY.store(hwnd, Ordering::Relaxed);
}

/// What every mascot shares.
struct Shared {
    parts: Vec<(MeshId, Mesh)>,
    tiles: [Vec<Vec<u8>>; 3],
}

/// A worker's finished shapes.
struct Built {
    shared: Option<Shared>,
    mesh: MascotMesh,
}

/// A picture's request without what only moves it.
#[derive(Clone, Copy, PartialEq)]
struct Key {
    look: CatLook,
    pose: Pose3,
    unit_px: f32,
    frac: (f32, f32),
    stage: Option<Stage>,
}

/// Most pictures kept, and most bytes of them: a stage picture is as large as
/// twenty notch ones.
const KEPT: usize = 64;
const KEPT_BYTES: usize = 8 << 20;

#[derive(Default)]
struct Engine {
    gpu: Option<Gpu>,
    /// Kept in memory too, so a lost device is replaced within one paint.
    shared: Option<Shared>,
    meshes: Vec<MascotMesh>,
    building: Option<Receiver<Built>>,
    /// The mascot last asked for.
    asked: Option<Mascot>,
    unsupported: bool,
    /// Most recently used last.
    kept: Vec<(Key, Rc<Picture>)>,
    #[cfg(test)]
    draws: u32,
}

thread_local! {
    static ENGINE: RefCell<Engine> = RefCell::default();
}

pub fn status() -> Status {
    ENGINE.with_borrow(|e| match e.asked {
        _ if e.unsupported => Status::Unsupported,
        None => Status::Off,
        Some(m) if e.has(m) => Status::Ready,
        Some(_) => Status::Preparing,
    })
}

/// The picture `req` asks for; `None` until its shapes are ready.
pub fn picture(req: &Request) -> Option<Rc<Picture>> {
    if !req.look.style.is_3d() {
        return None;
    }
    ENGINE.with_borrow_mut(|e| e.picture(req))
}

/// The pictures of one story frame; `None` until the shapes are ready.
pub fn figures(list: &scene::Shotlist) -> Option<Vec<Picture>> {
    if !list.look.style.is_3d() {
        return None;
    }
    ENGINE.with_borrow_mut(|e| e.figures(list))
}

/// Closes the engine and frees all it holds.
pub fn release() {
    ENGINE.with_borrow_mut(|e| *e = Engine { unsupported: e.unsupported, ..Engine::default() });
}

impl Engine {
    fn has(&self, m: Mascot) -> bool {
        self.shared.is_some() && self.meshes.iter().any(|x| x.mascot == m)
    }

    fn picture(&mut self, req: &Request) -> Option<Rc<Picture>> {
        if !self.prepare(req.look.mascot) {
            return None;
        }
        let Request { look, unit_px, frac, stage, .. } = *req;
        let key = Key { look, pose: pose::pose3(look, req.expr, &req.pose), unit_px, frac, stage };
        if let Some(i) = self.kept.iter().position(|(k, _)| *k == key) {
            let hit = self.kept.remove(i);
            let picture = hit.1.clone();
            self.kept.push(hit);
            return Some(picture);
        }
        let shot = scene::single(req);
        let (w, h, origin) = scene::frame(req);
        let bgra = self.draw(&[shot])?.pop()?;
        let picture = Rc::new(Picture { w, h, origin, bgra });
        self.kept.push((key, picture.clone()));
        let mut bytes: usize = self.kept.iter().map(|(_, p)| p.bgra.len()).sum();
        while self.kept.len() > KEPT || (bytes > KEPT_BYTES && self.kept.len() > 1) {
            bytes -= self.kept.remove(0).1.bgra.len();
        }
        Some(picture)
    }

    fn figures(&mut self, list: &scene::Shotlist) -> Option<Vec<Picture>> {
        if !self.prepare(list.look.mascot) {
            return None;
        }
        let shots = scene::story(list);
        let drawn = self.draw(&shots)?;
        let pictures = shots.iter().zip(drawn).map(|(s, bgra)| Picture { w: s.w, h: s.h, origin: (0, 0), bgra });
        Some(pictures.collect())
    }

    /// Whether `m` can be drawn now; else its shapes are on their way.
    fn prepare(&mut self, m: Mascot) -> bool {
        if self.unsupported {
            return false;
        }
        self.asked = Some(m);
        if let Some(work) = &self.building {
            match work.try_recv() {
                Ok(built) => {
                    self.building = None;
                    self.keep(built);
                }
                Err(TryRecvError::Disconnected) => self.building = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        if self.attempt(|_| Ok(())).is_none() {
            return false;
        }
        let ready = self.has(m);
        if !ready && self.building.is_none() {
            self.building = Some(build(m, self.shared.is_none()));
        }
        ready
    }

    fn keep(&mut self, built: Built) {
        if let Some(gpu) = &mut self.gpu {
            let shared = built.shared.as_ref().map_or(Ok(()), |s| gpu.load_shared(&s.parts, &s.tiles));
            if shared.and_then(|()| gpu.load(&built.mesh)).is_err() {
                // The next one is opened with everything kept here.
                self.gpu = None;
            }
        }
        if built.shared.is_some() {
            self.shared = built.shared;
        }
        self.meshes.push(built.mesh);
    }

    fn draw(&mut self, shots: &[scene::Shot]) -> Option<Vec<Vec<u8>>> {
        let drawn = self.attempt(|gpu| gpu.draw(shots));
        #[cfg(test)]
        {
            self.draws += u32::from(drawn.is_some());
        }
        drawn
    }

    /// Does `work` on the device; a lost one is replaced once. Failing twice
    /// in a row ends the engine.
    fn attempt<T>(&mut self, work: impl Fn(&mut Gpu) -> WinResult<T>) -> Option<T> {
        for _ in 0..2 {
            match self.open().and_then(&work) {
                Ok(done) => return Some(done),
                Err(_) => self.gpu = None,
            }
        }
        *self = Engine { unsupported: true, ..Engine::default() };
        None
    }

    fn open(&mut self) -> WinResult<&mut Gpu> {
        if self.gpu.is_none() {
            let mut gpu = Gpu::open()?;
            if let Some(s) = &self.shared {
                gpu.load_shared(&s.parts, &s.tiles)?;
            }
            for mesh in &self.meshes {
                gpu.load(mesh)?;
            }
            self.gpu = Some(gpu);
        }
        Ok(self.gpu.as_mut().expect("just opened"))
    }
}

/// Builds `m`'s shapes on a worker, and the shared ones if they are missing.
fn build(m: Mascot, shared: bool) -> Receiver<Built> {
    let (done, work) = channel();
    std::thread::spawn(move || {
        let shared = shared.then(|| Shared { parts: shape::small_parts(), tiles: coat::tiles() });
        if done.send(Built { shared, mesh: shape::build(m) }).is_ok() {
            let hwnd = NOTIFY.load(Ordering::Relaxed);
            if hwnd != 0 {
                // A window that is gone needs no repaint.
                let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), WM_APP_MASCOT3D, WPARAM(0), LPARAM(0)) };
            }
        }
    });
    work
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Coat, MascotLook};
    use std::time::{Duration, Instant};

    /// The terracotta cat at rest in the notch, in fur.
    fn notch() -> Request {
        Request {
            look: CatLook { style: MascotLook::BuluAsli, ..CatLook::default() },
            expr: Expr::Idle,
            pose: Pose::default(),
            unit_px: 26.0,
            frac: (0.0, 0.0),
            stage: None,
        }
    }

    /// Whether this PC can draw; says so in the test's output when it cannot.
    fn hardware() -> bool {
        let found = gpu::adapter().is_ok();
        if !found {
            eprintln!("skipped: no hardware GPU");
        }
        found
    }

    /// The picture once its shapes are ready.
    fn drawn(req: &Request) -> Rc<Picture> {
        let start = Instant::now();
        loop {
            if let Some(p) = picture(req) {
                return p;
            }
            assert_ne!(status(), Status::Unsupported, "the device or a draw failed twice");
            assert!(start.elapsed() < Duration::from_secs(60), "the shapes never came");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn draws() -> u32 {
        ENGINE.with_borrow(|e| e.draws)
    }

    fn with(mascot: Mascot, coat: Coat, style: MascotLook) -> CatLook {
        let mut look = CatLook { mascot, style, ..notch().look };
        match coat {
            Coat::Cat(c) => look.color = c,
            Coat::Falk(c) => look.falk = c,
            Coat::Octopus(c) => look.octopus = c,
            Coat::Corgi(c) => look.corgi = c,
        }
        look
    }

    #[test]
    fn a_picture_has_the_asked_size() {
        if !hardware() {
            return;
        }
        let p = drawn(&notch());
        assert_eq!((p.w, p.h, p.origin, p.bgra.len()), (64, 44, (-19, -9), 64 * 44 * 4));
        // Part of a pixel aside, it needs one more.
        let p = drawn(&Request { frac: (0.5, 0.25), ..notch() });
        assert_eq!((p.w, p.h, p.origin), (65, 45, (-19, -9)));
        let p = drawn(&Request { stage: Some(Stage { w: 120, h: 90, bg: 0x2B2420 }), ..notch() });
        assert_eq!((p.w, p.h, p.origin), (120, 90, (0, 0)));
        assert!(p.bgra.chunks(4).all(|px| px[3] == 255), "the stage is opaque");
    }

    #[test]
    fn alpha_is_premultiplied() {
        if !hardware() {
            return;
        }
        for style in [MascotLook::BuluAsli, MascotLook::LampuTidur] {
            let p = drawn(&Request { look: CatLook { style, ..notch().look }, ..notch() });
            for (i, px) in p.bgra.chunks(4).enumerate() {
                assert!(px[..3].iter().all(|c| *c <= px[3]), "{style:?} pixel {i}: {px:?}");
            }
        }
    }

    #[test]
    fn the_corners_are_empty_and_the_middle_is_not() {
        if !hardware() {
            return;
        }
        for m in Mascot::ALL {
            let p = drawn(&Request { look: CatLook { mascot: *m, ..notch().look }, ..notch() });
            let alpha = |x: u32, y: u32| p.bgra[((y * p.w + x) * 4 + 3) as usize];
            for (x, y) in [(0, 0), (63, 0), (0, 43), (63, 43)] {
                assert_eq!(alpha(x, y), 0, "{m:?} at {x}, {y}");
            }
            assert_eq!(alpha(32, 24), 255, "{m:?}");
        }
    }

    #[test]
    fn asking_twice_draws_once() {
        if !hardware() {
            return;
        }
        let first = drawn(&notch());
        // What only moves the mascot asks for the same picture.
        let moved = Pose { lift_px: 3.0, bounce_px: 1.0, ..notch().pose };
        let second = drawn(&Request { pose: moved, ..notch() });
        assert!(Rc::ptr_eq(&first, &second));
        assert_eq!(draws(), 1);
    }

    #[test]
    fn a_new_scale_draws_again() {
        if !hardware() {
            return;
        }
        let small = drawn(&notch());
        let large = drawn(&Request { unit_px: 52.0, ..notch() });
        assert_eq!((large.w, large.h), (small.w * 2, small.h * 2));
        assert_eq!(draws(), 2);
    }

    #[test]
    fn a_lost_device_comes_back() {
        if !hardware() {
            return;
        }
        let before = drawn(&notch());
        ENGINE.with_borrow_mut(|e| {
            e.kept.clear();
            e.gpu.as_mut().unwrap().lost = true;
        });
        // At once, not after the shapes are built again.
        let after = picture(&notch()).expect("the same paint has a picture");
        assert_eq!(before.bgra, after.bgra);
        assert_eq!(status(), Status::Ready);
    }

    #[test]
    fn each_coat_differs_from_the_others() {
        if !hardware() {
            return;
        }
        for style in [MascotLook::BuluAsli, MascotLook::LampuTidur] {
            for m in Mascot::ALL {
                let mut seen: Vec<(Coat, Rc<Picture>)> = Vec::new();
                for coat in Coat::all_of(*m) {
                    let p = drawn(&Request { look: with(*m, coat, style), ..notch() });
                    for (other, q) in &seen {
                        assert_ne!(p.bgra, q.bgra, "{style:?}: {coat:?} looks like {other:?}");
                    }
                    seen.push((coat, p));
                }
            }
        }
    }

    #[test]
    fn the_flat_look_opens_nothing() {
        let flat = CatLook { style: MascotLook::Datar, ..notch().look };
        assert!(picture(&Request { look: flat, ..notch() }).is_none());
        assert_eq!(status(), Status::Off);
        assert!(ENGINE.with_borrow(|e| e.gpu.is_none() && e.building.is_none()));
    }

    #[test]
    fn release_closes_the_engine() {
        if !hardware() {
            return;
        }
        drawn(&notch());
        release();
        assert_eq!(status(), Status::Off);
        assert!(ENGINE.with_borrow(|e| e.gpu.is_none() && e.meshes.is_empty() && e.kept.is_empty()));
    }

    /// `pictures` on the espresso surface as a PNG in `target/mascot3d`.
    fn sheet(name: &str, cols: usize, cell: (u32, u32), pictures: &[Rc<Picture>]) {
        let (w, h) = (cell.0 as usize * cols, cell.1 as usize * pictures.len().div_ceil(cols));
        let mut px = [0x0F, 0x12, 0x17, 0xFF].repeat(w * h);
        for (i, p) in pictures.iter().enumerate() {
            let (x0, y0) = (i % cols * cell.0 as usize, i / cols * cell.1 as usize);
            for (j, src) in p.bgra.chunks(4).enumerate() {
                let at = ((y0 + j / p.w as usize) * w + x0 + j % p.w as usize) * 4;
                for c in 0..3 {
                    px[at + c] = src[c] + (u32::from(px[at + c]) * u32::from(255 - src[3]) / 255) as u8;
                }
            }
        }
        let mut dib = Vec::with_capacity(40 + px.len());
        for v in [40, w as i32, -(h as i32), 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
            dib.extend(v.to_le_bytes());
        }
        dib.extend(px);
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/mascot3d").join(name);
        assert!(crate::clipboard::drag::write_png(&dib, &path), "{}", path.display());
    }

    /// Every coat with every face, a row of 14 per coat.
    #[test]
    #[ignore = "writes picture sheets to target/mascot3d"]
    fn mascot3d_sheet() {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        if !hardware() {
            return;
        }
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        for m in Mascot::ALL {
            for style in [MascotLook::BuluAsli, MascotLook::LampuTidur] {
                for size in [26u32, 52, 240] {
                    let stage = (size == 240).then_some(Stage { w: 240, h: 240, bg: 0x17120F });
                    // The page's stage shows 2.856 units.
                    let unit_px = if stage.is_some() { 480.0 / 2.856 } else { size as f32 };
                    let cell = if stage.is_some() { (240, 240) } else { (size * 64 / 26, size * 44 / 26) };
                    let mut all = Vec::new();
                    for coat in Coat::all_of(*m) {
                        for expr in Expr::ALL {
                            all.push(drawn(&Request { look: with(*m, coat, style), expr, unit_px, stage, ..notch() }));
                        }
                    }
                    let name = format!("{}-{}-{size}.png", m.name(), style.name()).to_lowercase();
                    sheet(&name, Expr::ALL.len(), cell, &all);
                }
            }
        }
    }

    /// One moment (0 to 1) of the octopus's hug (`peluk_pulau`): its arms and
    /// mantle behind the island, its arms again in front.
    fn hug(style: MascotLook, px_per_dip: f32, half: bool, u: f32) -> scene::Shotlist {
        use crate::config::Style;
        use crate::ui::geometry::{Rect, ShapeRect};
        use crate::ui::play::art::octopus::root;
        use crate::ui::play::art::tube::{along, catmull_rom, chain, curl, measure, plen};
        use crate::ui::play::stories::MascotShot;
        use crate::ui::play::stories::peluk_pulau::long_arm_path;
        use scene::{Item, LimbKind, Piece, place};
        let s = ShapeRect { x: 205.0, y: 0.0, w: 190.0, h: 34.0, radius: 16.0 };
        let (cx, half_w, bottom, k) = (s.x + s.w / 2.0, s.w / 2.0, s.y + s.h, 1.75);
        let hug = (u * std::f32::consts::PI).sin();
        let (msy, sag, flush) = (1.0 - 0.12 * hug, 3.4 * (1.0 - hug), 0.8 * hug);
        let m = (cx, bottom + 16.0 + hug);
        let mut parts: Vec<(Vec<(f32, f32)>, i8, f32, f32)> = Vec::new();
        for side in [-1.0f32, 1.0] {
            let x = |dx: f32, y: f32| (cx + dx * side, y);
            let (i1, i2, i3) = if side < 0.0 { (1, 0, 2) } else { (4, 5, 3) };
            let at = |i: usize| root(m, i, 0.0, k, k * msy);
            let cu = 2.4 + 1.2 * hug;
            let inner = [
                at(i1),
                x(-half_w * 0.12, bottom + 20.0),
                x(-half_w * 0.19, bottom + 10.0),
                x(-half_w * 0.23, bottom + 3.4 + sag * 0.3),
                x(-half_w * 0.27, bottom + 1.4),
            ];
            let d1 = catmull_rom(&inner, 8);
            let a1 = curl(&along(&d1, plen(&d1), 20), side * cu * 0.8, 8.0, 10, 0.0);
            let d2 = long_arm_path(Style::Notch, s, side, at(i2), sag);
            let a2 = curl(&along(&d2, plen(&d2), 50), side * cu, 10.0, 12, 0.1 * side * (u * 7.0).sin());
            let r3 = at(i3);
            let a3 = chain(r3.0, r3.1, (90.0 - side * 18.0).to_radians(), 11.0 * k, 16, |q| (-side * 200.0 * q).to_radians());
            let si = side as i8;
            parts.extend([(a3, -si, k * 0.85, -0.5), (a2, si, k, -0.4), (a1, si, k * 0.95, -0.3)]);
        }
        let limb = |(path, side, wm, z): &(Vec<(f32, f32)>, i8, f32, f32)| {
            let c = measure(path);
            let long = c[c.len() - 1];
            let width = c.iter().map(|v| (4.3 - 3.4 * (v / long).powf(0.75)) * wm).collect();
            let mut world = scene::m4::ID;
            world[14] = *z;
            Item { piece: Piece::Limb { path: path.clone(), width, kind: LimbKind::Arm { side: *side, flush } }, world, alpha: 1.0 }
        };
        let mut back: Vec<Item> = parts.iter().map(limb).collect();
        let front = parts.iter().filter(|p| p.3 > -0.5).map(limb).collect();
        let expr = if hug > 0.5 { Expr::Happy } else { Expr::Idle };
        let shot = MascotShot { expr, bare_octopus: true, flush, ..MascotShot::REST };
        let size = (k / msy.sqrt() * (1.0 + hug * 0.08), k * msy);
        // The mantle hangs from ten grid units above the head's middle.
        let at = (m.0, m.1 + 10.0 * 26.0 / 64.0 * size.1);
        back.push(Item { piece: Piece::Head { shot }, world: place(at, 0.0, size), alpha: 1.0 });
        let look = CatLook { mascot: Mascot::Octopus, style, ..CatLook::default() };
        let behind = Rect { x: s.x - 10.0, y: 0.0, w: s.w + 20.0, h: 80.0 };
        let face = Rect { x: s.x, y: 0.0, w: s.w, h: s.h };
        scene::Shotlist { pictures: vec![(behind, back), (face, front)], look, px_per_dip, half }
    }

    /// One head in a picture of `size` dip.
    fn alone(m: Mascot, style: MascotLook, size: (f32, f32), px_per_dip: f32, half: bool, u: f32) -> scene::Shotlist {
        use crate::ui::geometry::Rect;
        use crate::ui::play::stories::MascotShot;
        let shot = MascotShot { glance: (4.0 * u, 0.0), ..MascotShot::REST };
        let world = scene::place((size.0 / 2.0, 25.25), 0.0, (1.0, 1.0));
        let item = scene::Item { piece: scene::Piece::Head { shot }, world, alpha: 1.0 };
        let look = CatLook { mascot: m, style, ..CatLook::default() };
        let pictures = vec![(Rect { x: 0.0, y: 0.0, w: size.0, h: size.1 }, vec![item])];
        scene::Shotlist { pictures, look, px_per_dip, half }
    }

    fn told(list: &scene::Shotlist) -> Vec<Picture> {
        let start = Instant::now();
        loop {
            if let Some(p) = figures(list) {
                return p;
            }
            assert_ne!(status(), Status::Unsupported);
            assert!(start.elapsed() < Duration::from_secs(60));
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_story_frame_has_its_pictures() {
        if !hardware() {
            return;
        }
        for half in [false, true] {
            let list = hug(MascotLook::BuluAsli, 1.0, half, 0.5);
            let p = told(&list);
            assert_eq!([(p[0].w, p[0].h), (p[1].w, p[1].h)], [(210, 80), (190, 34)]);
            let alpha = |p: &Picture, x: u32, y: u32| p.bgra[((y * p.w + x) * 4 + 3) as usize];
            // The mantle under the island's middle, an arm along its lip.
            assert_eq!(alpha(&p[0], 105, 52), 255);
            assert!((34..42).any(|y| alpha(&p[0], 45, y) > 200), "the long arm under the island");
            assert_eq!(alpha(&p[1], 95, 10), 0, "nothing on the island's middle");
        }
    }

    #[test]
    fn a_storys_large_targets_are_let_go_after_it() {
        if !hardware() {
            return;
        }
        let held = || ENGINE.with_borrow(|e| e.gpu.as_ref().unwrap().held());
        let day = alone(Mascot::Octopus, MascotLook::BuluAsli, (64.0, 44.0), 1.0, false, 0.0);
        let first = told(&day);
        let everyday = held();
        told(&hug(MascotLook::BuluAsli, 2.0, false, 0.5));
        assert!(held() > gpu::KEPT_BYTES, "the story needs more than is kept");
        told(&day);
        assert_eq!(held(), everyday);
        for _ in 0..gpu::TRIM_AFTER {
            assert!(told(&day)[0].bgra == first[0].bgra, "a story changes the pictures after it");
        }
    }

    #[test]
    #[ignore = "writes picture sheets to target/mascot3d"]
    fn mascot3d_hug_sheet() {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        if !hardware() {
            return;
        }
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        for px_per_dip in [1.0, 2.0] {
            let mut all = Vec::new();
            for style in [MascotLook::BuluAsli, MascotLook::LampuTidur] {
                for (half, u) in [(false, 0.0), (false, 0.5), (true, 0.5)] {
                    all.extend(told(&hug(style, px_per_dip, half, u)).into_iter().map(Rc::new));
                }
            }
            let cell = ((210.0 * px_per_dip) as u32, (80.0 * px_per_dip) as u32);
            sheet(&format!("hug-{}.png", (px_per_dip * 100.0) as u32), 2, cell, &all);
        }
    }

    /// Prints the time from the scene to the pixels in memory. Run alone:
    /// `cargo test --locked --release --config profile.release.debug-assertions=true mascot3d_speed -- --ignored --nocapture`
    /// (tests elsewhere call helpers that only exist with debug assertions).
    #[test]
    #[ignore = "measures; run alone in release"]
    fn mascot3d_speed() {
        use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
        use windows::Win32::System::Threading::GetCurrentProcess;
        let private = || {
            let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
            let size = size_of_val(&m) as u32;
            unsafe { GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut m).cast::<PROCESS_MEMORY_COUNTERS>(), size) }.unwrap();
            m.PrivateUsage as f64 / 1048576.0
        };
        if !hardware() {
            return;
        }
        const FRAMES: u32 = 60;
        let fur = MascotLook::BuluAsli;
        println!("private memory: {:.1} MB before", private());
        let mut held = Vec::new();
        for (what, list) in [
            ("everyday at 100%", alone(Mascot::Octopus, fur, (64.0, 44.0), 1.0, false, 0.0)),
            ("everyday at 200%", alone(Mascot::Octopus, fur, (64.0, 44.0), 2.0, false, 0.0)),
            ("the hug at 200%, half", hug(fur, 2.0, true, 0.5)),
            ("everyday at 200% after it", alone(Mascot::Octopus, fur, (64.0, 44.0), 2.0, false, 0.0)),
        ] {
            for _ in 0..FRAMES {
                told(&list);
            }
            held.push(private());
            println!("private memory: {:.1} MB, {what}", held[held.len() - 1]);
        }
        assert!(held[3] - held[1] < 10.0, "the driver keeps a story's memory");
        let mut rows = Vec::new();
        for scene in ["idle 40x44", "everyday 64x44", "hug"] {
            for scale in [1.0f32, 2.0] {
                for style in [MascotLook::BuluAsli, MascotLook::LampuTidur] {
                    for half in [false, true] {
                        rows.push((scene, scale, style, half, false, Vec::new()));
                    }
                }
            }
        }
        // At the island's own pace the card may rest, and slow down, between
        // frames.
        for style in [MascotLook::BuluAsli, MascotLook::LampuTidur] {
            rows.push(("hug", 2.0, style, true, true, Vec::new()));
        }
        let list = |scene: &str, scale: f32, style, half, u: f32| match scene {
            "hug" => hug(style, scale, half, u),
            "idle 40x44" => alone(Mascot::Cat, style, (40.0, 44.0), scale, half, u),
            _ => alone(Mascot::Cat, style, (64.0, 44.0), scale, half, u),
        };
        for run in 0..5 {
            for (scene, scale, style, half, paced, times) in &mut rows {
                told(&list(scene, *scale, *style, *half, 0.0));
                for i in 0..FRAMES {
                    let l = list(scene, *scale, *style, *half, (i as f32 + run as f32 / 5.0) / FRAMES as f32);
                    let start = Instant::now();
                    figures(&l).expect("ready");
                    let took = start.elapsed();
                    times.push(took.as_secs_f64() * 1000.0);
                    if *paced {
                        std::thread::sleep(Duration::from_micros(16_667).saturating_sub(took));
                    }
                }
            }
        }
        let name = unsafe { gpu::adapter().unwrap().GetDesc1() }.unwrap().Description;
        println!("{}", String::from_utf16_lossy(&name).trim_end_matches('\0'));
        println!("{:<15} {:>5} {:<10} {:<5} {:<6} {:>7} {:>7}", "scene", "scale", "look", "smooth", "pace", "median", "p95");
        for (scene, scale, style, half, paced, mut t) in rows {
            t.sort_by(f64::total_cmp);
            let (smooth, pace) = (if half { "half" } else { "full" }, if paced { "60 fps" } else { "" });
            println!(
                "{scene:<15} {:>4}% {:<10} {smooth:<6} {pace:<6} {:>7.2} {:>7.2}",
                scale * 100.0,
                style.name(),
                t[t.len() / 2],
                t[t.len() * 95 / 100]
            );
        }
    }
}
