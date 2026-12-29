//! The mascots in 3D ("Bulu asli" and "Lampu tidur"): drawn on the graphics
//! card into a small picture and read back, for `RobotPainter` to place.
//!
//! The engine belongs to the UI thread and opens on the first picture asked
//! for in a 3D look, never before: with the flat look there is no device, no
//! shape and no thread. What takes long (opening the device, making shapes,
//! giving memory back) a worker does; until it is done the last picture stays.

mod accessory;
pub mod coat;
pub mod figures;
mod gpu;
pub mod pose;
pub mod scene;
pub mod shape;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
use windows::core::Result as WinResult;

use crate::theme::{Mascot, MascotLook};
use crate::ui::cat_style::CatLook;
use crate::ui::robot::{Expr, Pose};
use gpu::Gpu;
use pose::Pose3;
use shape::MascotMesh;

/// Posted to `set_notify`'s window when a mascot's shapes are ready, or the
/// graphics card turned out not to work: call `arrived` and paint again.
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

/// The mascot fades in this long after its place was empty.
const FADE: Duration = Duration::from_millis(150);
/// A switch that takes longer than this says so.
const SAY_PREPARING: Duration = Duration::from_millis(300);

static NOTIFY: AtomicIsize = AtomicIsize::new(0);

/// The window `WM_APP_MASCOT3D` goes to.
pub fn set_notify(hwnd: isize) {
    NOTIFY.store(hwnd, Ordering::Relaxed);
}

fn notify() {
    let hwnd = NOTIFY.load(Ordering::Relaxed);
    if hwnd != 0 {
        // A window that is gone needs no repaint.
        let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), WM_APP_MASCOT3D, WPARAM(0), LPARAM(0)) };
    }
}

/// What a worker is asked for.
enum Task<C> {
    /// A new card that can draw this mascot.
    Open(Mascot),
    /// This mascot's shapes, for the open card.
    Shapes(Mascot),
    /// The card back with only this mascot, its spare memory returned.
    Tidy(C, Mascot),
    /// Its memory returned, then closed. Nothing comes back.
    Close(C),
}

enum Built<C> {
    Card(C),
    Shapes(MascotMesh),
}

type Done<C> = WinResult<Built<C>>;

/// A picture's request without what only moves it.
#[derive(Clone, Copy, PartialEq)]
struct Key {
    look: CatLook,
    pose: Pose3,
    unit_px: f32,
    frac: (f32, f32),
    stage: Option<Stage>,
    half: bool,
}

/// Most pictures kept, and most bytes of them: a stage picture is as large as
/// twenty notch ones.
const KEPT: usize = 64;
const KEPT_BYTES: usize = 8 << 20;

/// Where devices, shapes and the time come from; the tests have their own.
trait Maker {
    type Card: Card;
    fn start(&self, task: Task<Self::Card>) -> Receiver<Done<Self::Card>>;
    /// Returns when every worker is done.
    fn join(&self);
    fn now(&self) -> Instant;
}

/// An open graphics device.
trait Card {
    fn has(&self, m: Mascot) -> bool;
    fn load(&mut self, mesh: &MascotMesh) -> WinResult<()>;
    fn draw(&mut self, shots: &[scene::Shot]) -> WinResult<Vec<Vec<u8>>>;
}

/// This PC, and the workers that may still be on its card.
#[derive(Default)]
struct Pc(RefCell<Vec<JoinHandle<()>>>);

impl Maker for Pc {
    type Card = Gpu;

    fn start(&self, task: Task<Gpu>) -> Receiver<Done<Gpu>> {
        let (done, work) = channel();
        let worker = std::thread::spawn(move || {
            let built = match task {
                Task::Open(m) => opened(m).map(Built::Card),
                Task::Shapes(m) => Ok(Built::Shapes(shape::build(m))),
                Task::Tidy(mut card, m) => card.keep_only(Some(m)).map(|()| Built::Card(card)),
                Task::Close(mut card) => {
                    // It closes either way.
                    let _ = card.keep_only(None);
                    return;
                }
            };
            if done.send(built).is_ok() {
                notify();
            }
        });
        let mut workers = self.0.borrow_mut();
        workers.retain(|w| !w.is_finished());
        workers.push(worker);
        work
    }

    fn join(&self) {
        for worker in self.0.take() {
            let _ = worker.join();
        }
    }

    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// A card that can draw `m`, and has once: the first picture waits long for
/// the driver.
fn opened(m: Mascot) -> WinResult<Gpu> {
    let mut gpu = Gpu::open()?;
    gpu.load_shared(&shape::small_parts(), &coat::tiles())?;
    gpu.load(&shape::build(m))?;
    let first = Request {
        look: CatLook { mascot: m, style: MascotLook::BuluAsli, ..CatLook::default() },
        expr: Expr::Idle,
        pose: Pose::default(),
        unit_px: scene::HEAD,
        frac: (0.0, 0.0),
        stage: None,
    };
    gpu.draw(&[scene::single(&first)])?;
    Ok(gpu)
}

impl Card for Gpu {
    fn has(&self, m: Mascot) -> bool {
        Gpu::has(self, m)
    }

    fn load(&mut self, mesh: &MascotMesh) -> WinResult<()> {
        Gpu::load(self, mesh)
    }

    fn draw(&mut self, shots: &[scene::Shot]) -> WinResult<Vec<Vec<u8>>> {
        Gpu::draw(self, shots)
    }
}

/// How well the graphics card keeps up. Two steps down, never up again: half
/// smoothing, then a new picture of the mascot in every second frame only.
/// What a story draws beside it does not count.
#[derive(Default)]
struct Pace {
    steps: u8,
    /// What the last animated frames took to draw.
    took: VecDeque<Duration>,
    /// The work in the frame being painted; `None` at rest.
    frame: Option<Duration>,
    skip: bool,
}

impl Pace {
    const FRAMES: usize = 30;
    const LIMIT: Duration = Duration::from_millis(10);

    fn begin(&mut self, animated: bool) {
        self.frame = animated.then_some(Duration::ZERO);
        self.skip = animated && self.steps == 2 && !self.skip;
    }

    fn end(&mut self) {
        // A frame that drew no new picture says nothing about the card.
        let Some(took) = self.frame.take().filter(|t| !t.is_zero()) else { return };
        self.took.push_back(took);
        if self.took.len() > Self::FRAMES {
            self.took.pop_front();
        }
        let sum: Duration = self.took.iter().sum();
        if self.steps < 2 && self.took.len() == Self::FRAMES && sum > Self::LIMIT * Self::FRAMES as u32 {
            self.steps += 1;
            self.took.clear();
        }
    }
}

struct Engine<M: Maker = Pc> {
    maker: M,
    /// What the user chose last; `None` before the first `choose`.
    chosen: Option<(MascotLook, Mascot)>,
    /// The island shows its mascot.
    on: bool,
    /// What every place draws.
    shown: MascotLook,
    /// Since when the chosen mascot is waited for.
    since: Option<Instant>,
    /// A place of the chosen mascot is empty until its shapes are there.
    empty: bool,
    fade_from: Option<Instant>,
    pace: Pace,
    /// A story is on the island, and whether a `tidy` waits for its end.
    playing: bool,
    untidy: bool,
    unsupported: bool,
    /// Failures since the last picture.
    failed: u8,
    gpu: Option<M::Card>,
    /// The worker, and the mascot it is for.
    building: Option<(Mascot, Receiver<Done<M::Card>>)>,
    /// The mascot last asked for.
    asked: Option<Mascot>,
    /// Most recently used last.
    kept: Vec<(Key, Rc<Picture>)>,
    #[cfg(test)]
    draws: u32,
}

thread_local! {
    static ENGINE: RefCell<Engine> = RefCell::new(Engine::new(Pc::default()));
}

/// The look and the mascot in the settings: at start and on every change. The
/// look before stays until this one can be drawn; at start it is `shown` at
/// once, so nothing flat shows first. So it is with the island's mascot not
/// `on`: nothing waits, and nothing opens until a place draws one.
pub fn choose(look: MascotLook, mascot: Mascot, on: bool) {
    ENGINE.with_borrow_mut(|e| e.choose(look, mascot, on));
}

/// What every place draws now: `CatLook::style`.
pub fn shown() -> MascotLook {
    ENGINE.with_borrow(Engine::shown)
}

/// `WM_APP_MASCOT3D` came: takes what is ready. Every place is painted after.
pub fn arrived() {
    ENGINE.with_borrow_mut(Engine::arrived);
}

/// The mascot's opacity on the island: it fades in where its place was empty.
pub fn fade(now: Instant) -> f32 {
    ENGINE.with_borrow(|e| e.fade(now))
}

/// The fade runs at `now`.
pub fn fading(now: Instant) -> bool {
    ENGINE.with_borrow(|e| e.fading(now))
}

/// The chosen look has been waited for long enough to say so.
pub fn preparing(now: Instant) -> bool {
    ENGINE.with_borrow(|e| e.preparing(now))
}

/// Round every paint of the island; `animated` while something on it moves.
/// How long the mascot takes in those frames decides how it is drawn on a
/// slow graphics card.
pub fn begin_frame(animated: bool) {
    ENGINE.with_borrow_mut(|e| e.begin_frame(animated));
}

/// True when a story that is over leaves something to `tidy`: only now, with
/// the mascot back in its slot drawn, may the card go away for it.
pub fn end_frame() -> bool {
    ENGINE.with_borrow_mut(Engine::end_frame)
}

/// A story starts.
pub fn new_play() {
    ENGINE.with_borrow_mut(Engine::new_play);
}

/// The story is over.
pub fn end_play() {
    ENGINE.with_borrow_mut(Engine::end_play);
}

pub fn status() -> Status {
    ENGINE.with_borrow(Engine::status)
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

/// A window that showed other mascots, or large ones, closed, or a story
/// ended: only what the island draws stays.
pub fn tidy() {
    ENGINE.with_borrow_mut(Engine::tidy);
}

/// Closes the engine and frees all it holds, before the thread ends.
pub fn release() {
    ENGINE.with_borrow_mut(Engine::release);
}

impl<M: Maker> Engine<M> {
    fn new(maker: M) -> Self {
        Engine {
            maker,
            chosen: None,
            on: false,
            shown: MascotLook::Datar,
            since: None,
            empty: false,
            fade_from: None,
            pace: Pace::default(),
            playing: false,
            untidy: false,
            unsupported: false,
            failed: 0,
            gpu: None,
            building: None,
            asked: None,
            kept: Vec::new(),
            #[cfg(test)]
            draws: 0,
        }
    }

    fn free(&mut self) {
        if let Some(card) = self.gpu.take() {
            self.maker.start(Task::Close(card));
        }
        self.building = None;
        self.asked = None;
        self.kept = Vec::new();
        (self.since, self.empty, self.fade_from) = (None, false, None);
    }

    fn tidy(&mut self) {
        // The card is away meanwhile, and a story's pictures are not kept.
        if self.playing {
            self.untidy = true;
            return;
        }
        let Some((_, m)) = self.chosen.filter(|(look, _)| look.is_3d() && self.on) else {
            return self.free();
        };
        self.kept.retain(|(k, _)| k.stage.is_none() && k.look.mascot == m);
        if let Some(card) = self.gpu.take_if(|gpu| gpu.has(m)) {
            self.building = Some((m, self.maker.start(Task::Tidy(card, m))));
        }
    }

    fn release(&mut self) {
        self.gpu = None;
        self.free();
        // A worker still on a card when the process ends could crash the exit.
        self.maker.join();
    }

    fn choose(&mut self, look: MascotLook, mascot: Mascot, on: bool) {
        self.on = on;
        let before = self.chosen.replace((look, mascot));
        if before.is_none_or(|(_, m)| m != mascot) {
            (self.since, self.empty) = (None, false);
        }
        if !look.is_3d() {
            self.shown = look;
            self.free();
        } else if before.is_none() || self.shown.is_3d() || !on {
            // Drawn, and opened, when a place asks for it.
            self.shown = look;
        } else if self.prepare(mascot) {
            self.shown = look;
        }
    }

    fn shown(&self) -> MascotLook {
        if self.unsupported { MascotLook::Datar } else { self.shown }
    }

    fn arrived(&mut self) {
        self.receive();
        if let Some((look, mascot)) = self.chosen
            && look.is_3d()
            && !self.shown.is_3d()
            && self.prepare(mascot)
        {
            self.shown = look;
        }
    }

    fn fade(&self, now: Instant) -> f32 {
        match self.fade_from {
            _ if self.empty => 0.0,
            Some(from) => (now.saturating_duration_since(from).as_secs_f32() / FADE.as_secs_f32()).min(1.0),
            None => 1.0,
        }
    }

    fn fading(&self, now: Instant) -> bool {
        !self.empty && self.fade(now) < 1.0
    }

    fn preparing(&self, now: Instant) -> bool {
        self.since.is_some_and(|t| now.saturating_duration_since(t) >= SAY_PREPARING)
    }

    fn status(&self) -> Status {
        match self.asked {
            _ if self.unsupported => Status::Unsupported,
            None => Status::Off,
            Some(m) if self.has(m) => Status::Ready,
            Some(_) => Status::Preparing,
        }
    }

    fn begin_frame(&mut self, animated: bool) {
        self.pace.begin(animated);
    }

    fn end_frame(&mut self) -> bool {
        self.pace.end();
        !self.playing && std::mem::take(&mut self.untidy)
    }

    fn new_play(&mut self) {
        self.playing = true;
    }

    fn end_play(&mut self) {
        self.playing = false;
    }

    fn has(&self, m: Mascot) -> bool {
        self.gpu.as_ref().is_some_and(|gpu| gpu.has(m))
    }

    fn picture(&mut self, req: &Request) -> Option<Rc<Picture>> {
        if !req.look.style.is_3d() {
            return None;
        }
        let ready = self.prepare(req.look.mascot);
        let half = self.pace.steps > 0 && req.stage.is_none();
        let Request { look, unit_px, frac, stage, .. } = *req;
        let key = Key { look, pose: pose::pose3(look, req.expr, &req.pose), unit_px, frac, stage, half };
        if let Some(i) = self.kept.iter().position(|(k, _)| *k == key) {
            let hit = self.kept.remove(i);
            let picture = hit.1.clone();
            self.kept.push(hit);
            return Some(picture);
        }
        // In place of a new picture: in a skipped frame, or without a card.
        let last = self.kept.iter().rev().find(|(k, _)| Key { pose: key.pose, frac, ..*k } == key).map(|(_, p)| p.clone());
        // Settings, painted between the island's frames, skips none.
        if self.pace.skip && self.pace.frame.is_some() && last.is_some() {
            return last;
        }
        let drawn = if ready {
            let mut shot = scene::single(req);
            if half {
                shot.ss = 2;
            }
            self.draw(&[shot], false)
        } else {
            None
        };
        let Some(bgra) = drawn.and_then(|mut all| all.pop()) else {
            // Failing twice took the kept ones too.
            let last = last.filter(|_| !self.unsupported);
            if last.is_none() {
                self.missing(req.look.mascot);
            }
            return last;
        };
        let (w, h, origin) = scene::frame(req);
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
            self.missing(list.look.mascot);
            return None;
        }
        // Up to 30 MB of targets, of no use to the mascot in its slot.
        self.untidy = true;
        let shots = scene::story(list);
        let Some(drawn) = self.draw(&shots, true) else {
            self.missing(list.look.mascot);
            return None;
        };
        let pictures = shots.iter().zip(drawn).map(|(s, bgra)| Picture { w: s.w, h: s.h, origin: (0, 0), bgra });
        Some(pictures.collect())
    }

    /// A place of `m` stays empty in this paint.
    fn missing(&mut self, m: Mascot) {
        self.empty |= !self.unsupported && self.shown.is_3d() && self.chosen.is_some_and(|(_, c)| c == m);
    }

    /// Whether `m` can be drawn now; else it is on its way.
    fn prepare(&mut self, m: Mascot) -> bool {
        self.asked = Some(m);
        if NOTIFY.load(Ordering::Relaxed) == 0 {
            self.receive();
        }
        if self.unsupported {
            return false;
        }
        let ready = self.has(m);
        let chosen = self.chosen.filter(|(look, _)| look.is_3d()).map(|(_, m)| m);
        if !ready && chosen == Some(m) {
            self.since.get_or_insert(self.maker.now());
        }
        if !ready && self.building.is_none() {
            // The chosen mascot goes before the tiles in Settings.
            let next = chosen.filter(|c| !self.has(*c)).unwrap_or(m);
            let task = if self.gpu.is_some() { Task::Shapes(next) } else { Task::Open(next) };
            self.building = Some((next, self.maker.start(task)));
        }
        ready
    }

    /// Takes what the worker finished. With a window told of it only
    /// `arrived` does, so one repaint never loads two mascots.
    fn receive(&mut self) {
        let Some((mascot, work)) = &self.building else { return };
        let mascot = *mascot;
        let built = match work.try_recv() {
            Ok(built) => built,
            Err(TryRecvError::Disconnected) => return self.building = None,
            Err(TryRecvError::Empty) => return,
        };
        self.building = None;
        let kept = built.and_then(|built| match (built, &mut self.gpu) {
            (Built::Card(card), gpu) => {
                *gpu = Some(card);
                Ok(())
            }
            (Built::Shapes(mesh), Some(gpu)) => gpu.load(&mesh),
            // Lost meanwhile: the next card opens with a mascot of its own.
            (Built::Shapes(_), None) => Ok(()),
        });
        if kept.is_err() {
            return self.fail();
        }
        if self.has(mascot) && self.chosen.is_some_and(|(_, m)| m == mascot) {
            self.since = None;
            if std::mem::take(&mut self.empty) {
                self.fade_from = Some(self.maker.now());
            }
        }
    }

    fn draw(&mut self, shots: &[scene::Shot], story: bool) -> Option<Vec<Vec<u8>>> {
        let start = self.maker.now();
        let drawn = self.gpu.as_mut()?.draw(shots);
        if let Some(took) = self.pace.frame.as_mut().filter(|_| !story) {
            *took += self.maker.now().saturating_duration_since(start);
        }
        if drawn.is_err() {
            self.fail();
            return None;
        }
        self.failed = 0;
        #[cfg(test)]
        {
            self.draws += 1;
        }
        drawn.ok()
    }

    /// The card was lost or did not open: a worker opens the next one.
    /// Failing twice in a row ends the engine.
    fn fail(&mut self) {
        self.gpu = None;
        self.failed += 1;
        if self.failed < 2 {
            if let Some(m) = self.asked {
                self.prepare(m);
            }
            return;
        }
        self.free();
        self.unsupported = true;
        // Every place goes back to flat.
        notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Coat;
    use std::cell::Cell;
    use shape::Mesh;
    use std::sync::mpsc::Sender;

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

    /// A worker made of paper: nothing opens and nothing is built until the
    /// test says so.
    #[derive(Clone)]
    struct Fake(Rc<Paper>);

    /// Its graphics card, with the mascots it holds.
    struct Sheet(Fake, Vec<Mascot>);

    struct Paper {
        now: Cell<Instant>,
        broken: Cell<bool>,
        opened: Cell<u32>,
        /// How long a draw takes.
        draw: Cell<Duration>,
        drawn: RefCell<Vec<scene::Shot>>,
        tasks: RefCell<Vec<(Task<Sheet>, Sender<Done<Sheet>>)>>,
        /// The next draws fail as on a lost device.
        lost: Cell<u32>,
    }

    impl Maker for Fake {
        type Card = Sheet;

        fn start(&self, task: Task<Sheet>) -> Receiver<Done<Sheet>> {
            let (done, work) = channel();
            self.0.tasks.borrow_mut().push((task, done));
            work
        }

        fn join(&self) {
            self.finish();
        }

        fn now(&self) -> Instant {
            self.0.now.get()
        }
    }

    impl Card for Sheet {
        fn has(&self, m: Mascot) -> bool {
            self.1.contains(&m)
        }

        fn load(&mut self, mesh: &MascotMesh) -> WinResult<()> {
            self.1.push(mesh.mascot);
            Ok(())
        }

        fn draw(&mut self, shots: &[scene::Shot]) -> WinResult<Vec<Vec<u8>>> {
            let paper = &self.0.0;
            paper.now.set(paper.now.get() + paper.draw.get());
            if paper.lost.get() > 0 {
                paper.lost.set(paper.lost.get() - 1);
                return Err(windows::core::Error::empty());
            }
            paper.drawn.borrow_mut().extend(shots.iter().cloned());
            Ok(shots.iter().map(|s| vec![255; (s.w * s.h * 4) as usize]).collect())
        }
    }

    impl Fake {
        fn wait(&self, ms: u64) {
            self.0.now.set(self.0.now.get() + Duration::from_millis(ms));
        }

        /// Every task so far is done, oldest first. The mascots somebody still
        /// waited for.
        fn finish(&self) -> Vec<Mascot> {
            let tasks = std::mem::take(&mut *self.0.tasks.borrow_mut());
            let empty = || Mesh { verts: Vec::new(), idx: Vec::new() };
            let work = |(task, done): (Task<Sheet>, Sender<Done<Sheet>>)| {
                let (m, built) = match task {
                    Task::Open(m) => {
                        self.0.opened.set(self.0.opened.get() + 1);
                        let card = Built::Card(Sheet(self.clone(), vec![m]));
                        (m, if self.0.broken.get() { Err(windows::core::Error::empty()) } else { Ok(card) })
                    }
                    Task::Shapes(m) => (m, Ok(Built::Shapes(MascotMesh { mascot: m, head: empty(), fur: Vec::new(), extra: Vec::new(), figure: Vec::new() }))),
                    Task::Tidy(Sheet(fake, _), m) => (m, Ok(Built::Card(Sheet(fake, vec![m])))),
                    Task::Close(_) => return None,
                };
                done.send(built).is_ok().then_some(m)
            };
            tasks.into_iter().filter_map(work).collect()
        }
    }

    fn paper() -> (Fake, Engine<Fake>) {
        let fake = Fake(Rc::new(Paper {
            now: Cell::new(Instant::now()),
            broken: Cell::new(false),
            opened: Cell::new(0),
            draw: Cell::new(Duration::from_millis(2)),
            drawn: RefCell::default(),
            tasks: RefCell::default(),
            lost: Cell::new(0),
        }));
        (fake.clone(), Engine::new(fake))
    }

    const DATAR: MascotLook = MascotLook::Datar;
    const BULU: MascotLook = MascotLook::BuluAsli;
    const LAMPU: MascotLook = MascotLook::LampuTidur;

    fn of(style: MascotLook, mascot: Mascot) -> Request {
        Request { look: CatLook { style, mascot, ..notch().look }, ..notch() }
    }

    #[test]
    fn datar_opens_nothing() {
        let (fake, mut e) = paper();
        e.choose(DATAR, Mascot::Cat, true);
        assert!(e.picture(&of(DATAR, Mascot::Cat)).is_none());
        e.arrived();
        assert_eq!((e.status(), e.shown(), fake.0.opened.get()), (Status::Off, DATAR, 0));
        assert!(fake.0.tasks.borrow().is_empty());
        assert_eq!(e.fade(fake.now()), 1.0);
    }

    #[test]
    fn the_old_look_stays_until_the_new_one_is_ready() {
        let (fake, mut e) = paper();
        e.choose(DATAR, Mascot::Cat, true);
        e.choose(BULU, Mascot::Cat, true);
        assert_eq!((e.shown(), e.status()), (DATAR, Status::Preparing));
        e.arrived();
        assert_eq!(e.shown(), DATAR, "a message with nothing in it");
        fake.finish();
        e.arrived();
        assert_eq!((e.shown(), e.status()), (BULU, Status::Ready));
        // Every place changes at once, so nothing fades.
        assert_eq!(e.fade(fake.now()), 1.0);
        // The shapes serve both 3D looks.
        e.choose(LAMPU, Mascot::Cat, true);
        assert_eq!(e.shown(), LAMPU);
    }

    #[test]
    fn another_mascot_while_preparing_is_the_one_waited_for() {
        let (fake, mut e) = paper();
        e.choose(DATAR, Mascot::Cat, true);
        e.choose(BULU, Mascot::Cat, true);
        e.choose(BULU, Mascot::Corgi, true);
        fake.finish();
        e.arrived();
        assert_eq!(e.shown(), DATAR, "the corgi's shapes are not there");
        assert_eq!(fake.finish(), [Mascot::Corgi]);
        e.arrived();
        assert_eq!(e.shown(), BULU);
    }

    #[test]
    fn at_start_nothing_flat_is_shown() {
        let (fake, mut e) = paper();
        e.choose(BULU, Mascot::Cat, true);
        assert_eq!(e.shown(), BULU);
        assert!(e.picture(&of(BULU, Mascot::Cat)).is_none());
        assert_eq!(e.fade(fake.now()), 0.0);
        assert!(!e.fading(fake.now()), "no frames while it only waits");
        fake.wait(400);
        fake.finish();
        e.arrived();
        assert_eq!((e.fade(fake.now()), e.fading(fake.now())), (0.0, true));
        assert!(e.picture(&of(BULU, Mascot::Cat)).is_some());
        fake.0.now.set(fake.now() - fake.0.draw.get());
        fake.wait(75);
        assert!((e.fade(fake.now()) - 0.5).abs() < 0.01);
        fake.wait(75);
        assert_eq!((e.fade(fake.now()), e.fading(fake.now())), (1.0, false));
    }

    #[test]
    fn the_last_choice_wins() {
        let (fake, mut e) = paper();
        e.choose(DATAR, Mascot::Cat, true);
        for look in [BULU, LAMPU, DATAR, LAMPU] {
            e.choose(look, Mascot::Cat, true);
            assert_eq!(e.shown(), DATAR);
        }
        assert_eq!(fake.finish(), [Mascot::Cat], "the build before Datar goes nowhere");
        e.arrived();
        assert_eq!(e.shown(), LAMPU);
        assert!(fake.0.tasks.borrow().is_empty());
    }

    #[test]
    fn a_look_nobody_paints_opens_nothing() {
        let (fake, mut e) = paper();
        e.choose(BULU, Mascot::Cat, true);
        e.choose(LAMPU, Mascot::Cat, true);
        assert_eq!((e.status(), fake.0.opened.get()), (Status::Off, 0));
        assert!(fake.0.tasks.borrow().is_empty());
    }

    #[test]
    fn without_a_gpu_everything_is_datar() {
        // Chosen while Vale runs.
        let (fake, mut e) = paper();
        fake.0.broken.set(true);
        e.choose(DATAR, Mascot::Cat, true);
        e.choose(BULU, Mascot::Cat, true);
        for _ in 0..2 {
            assert_eq!((e.shown(), e.status()), (DATAR, Status::Preparing));
            fake.finish();
            e.arrived();
        }
        assert_eq!((e.shown(), e.status(), fake.0.opened.get()), (DATAR, Status::Unsupported, 2));
        e.choose(LAMPU, Mascot::Cat, true);
        assert_eq!((e.shown(), fake.finish().len()), (DATAR, 0), "not tried again");
        // Already chosen when Vale starts: its place is empty until then.
        let (fake, mut e) = paper();
        fake.0.broken.set(true);
        e.choose(BULU, Mascot::Cat, true);
        for _ in 0..2 {
            assert!(e.picture(&of(BULU, Mascot::Cat)).is_none());
            assert_eq!((e.shown(), e.fade(fake.now())), (BULU, 0.0));
            fake.finish();
            e.arrived();
        }
        assert!(e.picture(&of(BULU, Mascot::Cat)).is_none());
        assert_eq!((e.shown(), e.status(), e.fade(fake.now())), (DATAR, Status::Unsupported, 1.0));
    }

    /// The engine with `look` on the island, and one picture of it.
    fn ready(look: MascotLook) -> (Fake, Engine<Fake>, Rc<Picture>) {
        let (fake, mut e) = paper();
        e.choose(look, Mascot::Cat, true);
        e.picture(&of(look, Mascot::Cat));
        fake.finish();
        e.arrived();
        let first = e.picture(&of(look, Mascot::Cat)).expect("ready");
        fake.wait(1000);
        (fake, e, first)
    }

    fn turned(look: MascotLook, turn: f32) -> Request {
        Request { pose: Pose::default().looking(turn), ..of(look, Mascot::Cat) }
    }

    #[test]
    fn a_lost_card_leaves_the_last_picture_until_the_next_one() {
        let (fake, mut e, first) = ready(BULU);
        fake.0.lost.set(1);
        // The frame it is lost in, and the frames after it.
        for turn in [0.1, 0.2] {
            assert!(Rc::ptr_eq(&e.picture(&turned(BULU, turn)).expect("no gap"), &first));
        }
        assert_eq!((e.fade(fake.now()), fake.0.opened.get()), (1.0, 1));
        // Nothing has to be painted for the next card to be on its way.
        assert_eq!(fake.finish(), [Mascot::Cat]);
        e.arrived();
        assert!(!Rc::ptr_eq(&e.picture(&turned(BULU, 0.2)).unwrap(), &first));
        assert_eq!((e.status(), e.fade(fake.now()), fake.0.opened.get()), (Status::Ready, 1.0, 2));
        // It drew, so losing it is a first time again.
        fake.0.lost.set(1);
        e.picture(&turned(BULU, 0.3));
        assert_eq!((e.shown(), fake.finish()), (BULU, vec![Mascot::Cat]));
    }

    #[test]
    fn a_card_lost_twice_in_a_row_ends_the_engine() {
        let (fake, mut e, _) = ready(BULU);
        fake.0.lost.set(2);
        e.picture(&turned(BULU, 0.1));
        fake.finish();
        e.arrived();
        assert!(e.picture(&turned(BULU, 0.1)).is_none());
        assert_eq!((e.shown(), e.status(), e.fade(fake.now())), (DATAR, Status::Unsupported, 1.0));
    }

    /// Settings showed every mascot, large ones too.
    fn settings_shown(fake: &Fake, e: &mut Engine<Fake>) {
        let stage = Some(Stage { w: 120, h: 90, bg: 0 });
        for m in Mascot::ALL {
            let tile = of(BULU, *m);
            if e.picture(&tile).is_none() {
                fake.finish();
                e.arrived();
            }
            assert!(e.picture(&tile).is_some() && e.picture(&Request { stage, ..tile }).is_some());
        }
    }

    #[test]
    fn a_closed_settings_leaves_only_the_islands_mascot() {
        let (fake, mut e, first) = ready(BULU);
        settings_shown(&fake, &mut e);
        e.tidy();
        // The card is away for a moment; the island keeps what it showed.
        assert!(Rc::ptr_eq(&e.picture(&turned(BULU, 0.1)).expect("no gap"), &first));
        assert_eq!(fake.finish(), [Mascot::Cat]);
        e.arrived();
        let card = e.gpu.as_ref().unwrap();
        assert_eq!((&card.1, fake.0.opened.get()), (&vec![Mascot::Cat], 1));
        assert!(e.kept.iter().all(|(k, _)| k.stage.is_none() && k.look.mascot == Mascot::Cat));
        assert_eq!((e.status(), e.fade(fake.now())), (Status::Ready, 1.0));
    }

    #[test]
    fn a_settings_closed_during_a_story_is_tidied_after_it() {
        let (fake, mut e, _) = ready(BULU);
        settings_shown(&fake, &mut e);
        e.new_play();
        e.tidy();
        // The card stays: a story has no kept picture to show without it.
        story_frames(&fake, &mut e, 1);
        assert_eq!(e.fade(fake.now()), 1.0);
        e.end_play();
        assert!(e.end_frame(), "still to do");
        e.tidy();
        assert_eq!(fake.finish(), [Mascot::Cat]);
        e.arrived();
        // Also when the story draws nothing of its own.
        e.new_play();
        e.tidy();
        e.end_play();
        assert!(e.end_frame());
        // Nothing closed during this one.
        e.new_play();
        e.end_play();
        assert!(!e.end_frame());
    }

    #[test]
    fn what_a_story_is_drawn_with_goes_after_it() {
        let (fake, mut e, _) = ready(BULU);
        e.new_play();
        story_frames(&fake, &mut e, 1);
        e.end_play();
        assert!(e.end_frame());
        // One that moves the head in the slot alone took nothing.
        e.new_play();
        frames(&fake, &mut e, 1, true, &mut 0.0);
        e.end_play();
        assert!(!e.end_frame());
    }

    #[test]
    fn the_mascot_is_back_in_its_slot_before_the_card_goes() {
        let (fake, mut e, _) = ready(BULU);
        e.new_play();
        e.tidy();
        // The story squashes the head for longer than pictures are kept.
        for i in 0..=KEPT {
            assert!(e.picture(&Request { unit_px: 27.0 + i as f32 / 100.0, ..notch() }).is_some());
        }
        // Cut short: the first frame without it.
        e.end_play();
        e.begin_frame(true);
        let rest = e.picture(&notch()).expect("no gap");
        assert!(e.end_frame());
        e.tidy();
        assert!(Rc::ptr_eq(&e.picture(&turned(BULU, 0.1)).expect("no gap"), &rest));
        assert_eq!(e.fade(fake.now()), 1.0);
    }

    #[test]
    fn a_closed_settings_leaves_nothing_without_a_mascot_on_the_island() {
        let (fake, mut e, _) = ready(BULU);
        settings_shown(&fake, &mut e);
        e.choose(BULU, Mascot::Cat, false);
        assert!(e.gpu.is_some(), "its tiles still show them");
        e.tidy();
        assert!(e.gpu.is_none() && e.building.is_none() && e.kept.is_empty());
        assert_eq!((e.shown(), e.status()), (BULU, Status::Off));
        // The card was closed by the worker, not here.
        assert!(matches!(fake.0.tasks.borrow()[..], [(Task::Close(_), _)]));
        // Flat, there is nothing to tidy.
        let (fake, mut e) = paper();
        e.choose(DATAR, Mascot::Cat, true);
        e.tidy();
        assert!(fake.0.tasks.borrow().is_empty());
    }

    #[test]
    fn back_to_datar_releases_everything() {
        let (fake, mut e) = paper();
        e.choose(BULU, Mascot::Cat, true);
        e.picture(&of(BULU, Mascot::Cat));
        fake.finish();
        e.arrived();
        assert!(e.picture(&of(BULU, Mascot::Cat)).is_some());
        e.choose(DATAR, Mascot::Cat, true);
        assert_eq!((e.shown(), e.status()), (DATAR, Status::Off));
        assert!(e.gpu.is_none() && e.building.is_none() && e.kept.is_empty());
        assert_eq!(e.fade(fake.now()), 1.0);
    }

    #[test]
    fn preparing_is_said_after_300_ms() {
        let (fake, mut e) = paper();
        e.choose(DATAR, Mascot::Cat, true);
        e.choose(BULU, Mascot::Cat, true);
        fake.wait(299);
        assert!(!e.preparing(fake.now()));
        fake.wait(1);
        assert!(e.preparing(fake.now()));
        // Still the same wait.
        e.choose(LAMPU, Mascot::Cat, true);
        assert!(e.preparing(fake.now()));
        fake.finish();
        e.arrived();
        assert!(!e.preparing(fake.now()));
    }

    #[test]
    fn the_chosen_mascot_is_built_before_the_tiles() {
        let (fake, mut e) = paper();
        e.choose(BULU, Mascot::Corgi, true);
        for m in Mascot::ALL {
            e.picture(&of(BULU, *m));
        }
        // The cat's tile is painted first, and one is built at a time.
        assert_eq!(fake.finish(), [Mascot::Corgi]);
        e.arrived();
        assert_eq!(e.fade(fake.now()), 0.0);
        e.picture(&of(BULU, Mascot::Cat));
        assert_eq!(fake.finish(), [Mascot::Cat]);
        fake.wait(200);
        e.arrived();
        assert_eq!(e.fade(fake.now()), 1.0, "a tile's mascot fades nothing");
    }

    #[test]
    fn with_the_mascot_off_a_new_look_opens_nothing() {
        let (fake, mut e) = paper();
        e.choose(DATAR, Mascot::Cat, false);
        e.choose(BULU, Mascot::Cat, false);
        assert_eq!((e.shown(), fake.finish().len()), (BULU, 0));
        // The mascot comes back: still nothing until it is painted.
        e.choose(BULU, Mascot::Cat, true);
        assert!(fake.finish().is_empty());
        e.picture(&of(BULU, Mascot::Cat));
        assert_eq!(fake.finish(), [Mascot::Cat]);
    }

    /// `n` frames of a running animation, each asking for a new picture.
    fn frames(fake: &Fake, e: &mut Engine<Fake>, n: u32, animated: bool, turn: &mut f32) {
        for _ in 0..n {
            *turn += 0.004;
            e.begin_frame(animated);
            let r = Request { pose: Pose::default().looking(*turn), ..of(BULU, Mascot::Cat) };
            assert!(e.picture(&r).is_some());
            e.end_frame();
            fake.wait(16);
        }
    }

    #[test]
    fn a_slow_card_steps_down_and_stays_down() {
        let (fake, mut e) = paper();
        e.choose(BULU, Mascot::Cat, true);
        e.picture(&of(BULU, Mascot::Cat));
        fake.finish();
        e.arrived();
        let mut turn = 0.0;
        let last = || fake.0.drawn.borrow().last().map(|s| s.ss);
        fake.0.draw.set(Duration::from_millis(12));
        // Idle frames do not count, however slow.
        frames(&fake, &mut e, 40, false, &mut turn);
        frames(&fake, &mut e, 29, true, &mut turn);
        assert_eq!(last(), Some(4));
        frames(&fake, &mut e, 2, true, &mut turn);
        assert_eq!(last(), Some(2), "half smoothing");
        // 29 more, then every second frame draws.
        frames(&fake, &mut e, 29, true, &mut turn);
        let before = fake.0.drawn.borrow().len();
        frames(&fake, &mut e, 20, true, &mut turn);
        assert_eq!(fake.0.drawn.borrow().len() - before, 10);
        // Fast again, and through Datar and back: no step up.
        fake.0.draw.set(Duration::from_millis(1));
        frames(&fake, &mut e, 80, true, &mut turn);
        e.choose(DATAR, Mascot::Cat, true);
        e.choose(BULU, Mascot::Cat, true);
        fake.finish();
        e.arrived();
        // Nothing is kept to show in a skipped frame yet.
        frames(&fake, &mut e, 2, true, &mut turn);
        let before = fake.0.drawn.borrow().len();
        frames(&fake, &mut e, 20, true, &mut turn);
        assert_eq!((fake.0.drawn.borrow().len() - before, last()), (10, Some(2)));
        // At rest every picture asked for is drawn.
        let before = fake.0.drawn.borrow().len();
        frames(&fake, &mut e, 5, false, &mut turn);
        assert_eq!(fake.0.drawn.borrow().len() - before, 5);
    }

    #[test]
    fn only_the_islands_own_frames_are_skipped() {
        let (fake, mut e, _) = ready(BULU);
        let mut turn = 0.0;
        fake.0.draw.set(Duration::from_millis(12));
        frames(&fake, &mut e, 60, true, &mut turn);
        // Settings paints between two of them, one drawn and one skipped.
        for look in [0.8, 0.9] {
            frames(&fake, &mut e, 1, true, &mut turn);
            let before = fake.0.drawn.borrow().len();
            e.picture(&turned(BULU, look));
            assert_eq!(fake.0.drawn.borrow().len() - before, 1);
        }
    }

    /// `n` frames of a story, a picture each, beside the everyday mascot at rest.
    fn story_frames(fake: &Fake, e: &mut Engine<Fake>, n: u32) {
        for _ in 0..n {
            e.begin_frame(true);
            assert!(e.figures(&alone(Mascot::Cat, BULU, (64.0, 44.0), 1.0, 0.0)).is_some());
            e.end_frame();
            fake.wait(16);
        }
    }

    #[test]
    fn a_slow_story_says_nothing_about_the_everyday_mascot() {
        let (fake, mut e) = paper();
        e.choose(BULU, Mascot::Cat, true);
        e.picture(&of(BULU, Mascot::Cat));
        fake.finish();
        e.arrived();
        let mut turn = 0.0;
        let last = || fake.0.drawn.borrow().last().map(|s| s.ss);
        fake.0.draw.set(Duration::from_millis(12));
        // A picture in every frame, however slow.
        let before = fake.0.drawn.borrow().len();
        story_frames(&fake, &mut e, 80);
        assert_eq!(fake.0.drawn.borrow().len() - before, 80);
        // The everyday mascot is as it was, and counts from nothing.
        frames(&fake, &mut e, 29, true, &mut turn);
        assert_eq!(last(), Some(4));
        frames(&fake, &mut e, 2, true, &mut turn);
        assert_eq!(last(), Some(2));
    }

    #[test]
    fn a_fast_card_keeps_full_smoothing() {
        let (fake, mut e) = paper();
        e.choose(BULU, Mascot::Cat, true);
        e.picture(&of(BULU, Mascot::Cat));
        fake.finish();
        e.arrived();
        fake.0.draw.set(Duration::from_millis(9));
        frames(&fake, &mut e, 100, true, &mut 0.0);
        assert!(fake.0.drawn.borrow().iter().all(|s| s.ss == 4));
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
        ENGINE.with_borrow_mut(|e| e.gpu.as_mut().unwrap().lost = true);
        let moved = Request { pose: Pose::default().looking(0.5), ..notch() };
        let gap = picture(&moved).expect("the same paint has a picture");
        assert!(Rc::ptr_eq(&gap, &before));
        while status() != Status::Ready {
            picture(&moved);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_ne!(drawn(&moved).bgra, before.bgra);
        ENGINE.with_borrow_mut(|e| e.kept.clear());
        assert_eq!(drawn(&notch()).bgra, before.bgra);
    }

    #[test]
    fn a_tidied_card_holds_one_mascot_and_draws_the_same() {
        if !hardware() {
            return;
        }
        choose(MascotLook::BuluAsli, Mascot::Cat, true);
        let before = drawn(&notch());
        drawn(&Request { stage: Some(Stage { w: 240, h: 240, bg: 0 }), ..notch() });
        drawn(&Request { look: of(MascotLook::BuluAsli, Mascot::Falk).look, ..notch() });
        ENGINE.with_borrow_mut(|e| {
            e.tidy();
            e.kept.clear();
        });
        assert_eq!(drawn(&notch()).bgra, before.bgra);
        ENGINE.with_borrow(|e| {
            let gpu = e.gpu.as_ref().unwrap();
            assert!(gpu.has(Mascot::Cat) && !gpu.has(Mascot::Falk));
            assert_eq!(gpu.held(), gpu::target_bytes((64, 44, 4, false)), "the stage's targets are gone");
        });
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

    /// Settings' tile: drawn larger and averaged, with the floor's mirror
    /// found by the pixels it is drawn in.
    #[test]
    fn a_small_stage_is_smoothed_and_keeps_its_mirror_in_place() {
        for (side, ss) in [(96, 3), (192, 2), (240, 1)] {
            let shot = scene::single(&Request { stage: Some(Stage { w: side, h: side, bg: 0 }), ..notch() });
            assert_eq!(shot.ss, ss, "{side}");
            assert_eq!(shot.stage.unwrap().res, [(side * ss) as f32; 2], "{side}");
        }
    }

    #[test]
    fn a_large_head_takes_two_samples_each_way() {
        for (unit_px, ss) in [(26.0, 4), (39.0, 4), (45.5, 2), (52.0, 2)] {
            assert_eq!(scene::single(&Request { unit_px, ..notch() }).ss, ss, "{unit_px}");
        }
    }

    #[test]
    fn the_end_waits_for_every_worker() {
        let (fake, mut e) = paper();
        e.choose(BULU, Mascot::Cat, true);
        assert!(e.picture(&of(BULU, Mascot::Cat)).is_none(), "a card is being opened");
        e.choose(DATAR, Mascot::Cat, true);
        e.release();
        assert!(fake.0.tasks.borrow().is_empty(), "nobody wants the card, but a worker is on it");
    }

    #[test]
    fn join_returns_once_the_workers_are_done() {
        let pc = Pc::default();
        let work = [Mascot::Cat, Mascot::Corgi].map(|m| pc.start(Task::Shapes(m)));
        pc.join();
        assert!(work.iter().all(|w| w.try_recv().is_ok()));
    }

    #[test]
    fn release_closes_the_engine() {
        if !hardware() {
            return;
        }
        drawn(&notch());
        release();
        assert_eq!(status(), Status::Off);
        assert!(ENGINE.with_borrow(|e| e.gpu.is_none() && e.building.is_none() && e.kept.is_empty()));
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
    fn hug(style: MascotLook, px_per_dip: f32, u: f32) -> scene::Shotlist {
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
        scene::Shotlist { pictures: vec![(behind, back), (face, front)], look, px_per_dip }
    }

    /// One head in a picture of `size` dip.
    fn alone(m: Mascot, style: MascotLook, size: (f32, f32), px_per_dip: f32, u: f32) -> scene::Shotlist {
        use crate::ui::geometry::Rect;
        use crate::ui::play::stories::MascotShot;
        let shot = MascotShot { glance: (4.0 * u, 0.0), ..MascotShot::REST };
        let world = scene::place((size.0 / 2.0, 25.25), 0.0, (1.0, 1.0));
        let item = scene::Item { piece: scene::Piece::Head { shot }, world, alpha: 1.0 };
        let look = CatLook { mascot: m, style, ..CatLook::default() };
        let pictures = vec![(Rect { x: 0.0, y: 0.0, w: size.0, h: size.1 }, vec![item])];
        scene::Shotlist { pictures, look, px_per_dip }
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
        let p = told(&hug(MascotLook::BuluAsli, 1.0, 0.5));
        assert_eq!([(p[0].w, p[0].h), (p[1].w, p[1].h)], [(210, 80), (190, 34)]);
        let alpha = |p: &Picture, x: u32, y: u32| p.bgra[((y * p.w + x) * 4 + 3) as usize];
        // The mantle under the island's middle, an arm along its lip.
        assert_eq!(alpha(&p[0], 105, 52), 255);
        assert!((34..42).any(|y| alpha(&p[0], 45, y) > 200), "the long arm under the island");
        assert_eq!(alpha(&p[1], 95, 10), 0, "nothing on the island's middle");
    }

    /// `p` on the island: each pixel's colour and alpha.
    fn on_island(p: &Picture) -> Vec<(u32, u8)> {
        use crate::ui::notch_colour::INK;
        let blend = |px: &[u8]| {
            let of = |i: usize| u32::from(px[i]) + (INK >> (8 * i) & 0xFF) * (255 - u32::from(px[3])) / 255;
            (of(2).min(255) << 16 | of(1).min(255) << 8 | of(0).min(255), px[3])
        };
        p.bgra.chunks(4).map(blend).collect()
    }

    /// The share of `p`'s edge that stands out from the island at most `deep`
    /// pixels away.
    fn marked(p: &Picture, deep: i32) -> f32 {
        use crate::ui::notch_colour::{INK, contrast};
        let px = on_island(p);
        let at = |x: i32, y: i32| ((0..p.w as i32).contains(&x) && (0..p.h as i32).contains(&y)).then(|| px[(y * p.w as i32 + x) as usize]);
        let ink = |x: i32, y: i32| at(x, y).is_some_and(|(_, a)| a >= 128);
        let (mut all, mut good) = (0, 0);
        for (x, y) in (0..p.h as i32).flat_map(|y| (0..p.w as i32).map(move |x| (x, y))) {
            if !ink(x, y) || [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|d| ink(x + d.0, y + d.1)) {
                continue;
            }
            let mut near = (-deep..=deep).flat_map(|i| (-deep..=deep).map(move |j| (x + i, y + j)));
            all += 1;
            good += u32::from(near.any(|(x, y)| at(x, y).is_some_and(|(rgb, _)| contrast(rgb, INK) >= 3.0)));
        }
        good as f32 / all as f32
    }

    #[test]
    fn a_black_cats_eyes_show_in_its_fur() {
        use crate::theme::CatColor;
        use crate::ui::notch_colour::contrast;
        if !hardware() {
            return;
        }
        let look = CatLook { color: CatColor::Black, ..notch().look };
        for unit_px in [26.0, 52.0] {
            for (expr, blink) in Expr::ALL.iter().flat_map(|e| [(*e, false), (*e, true)]) {
                let p = drawn(&Request { look, expr, unit_px, pose: Pose { blink, ..Pose::default() }, ..notch() });
                let px = on_island(&p);
                let mut solid: Vec<u32> = px.iter().filter(|(_, a)| *a == 255).map(|(rgb, _)| *rgb).collect();
                solid.sort_by(|a, b| contrast(*a, 0).total_cmp(&contrast(*b, 0)));
                let fur = solid[solid.len() / 2];
                // Not the pink nose.
                let amber = |rgb: u32| (rgb >> 8 & 0xFF) > (rgb & 0xFF) + 20 && contrast(rgb, fur) >= 3.0;
                let w = p.w as usize;
                let columns: Vec<bool> = (0..w).map(|x| px.iter().skip(x).step_by(w).any(|(rgb, _)| amber(*rgb))).collect();
                let eyes = columns.windows(2).filter(|c| !c[0] && c[1]).count();
                assert_eq!(eyes, 2, "{expr:?}, blink {blink}, {unit_px} px on {fur:06X}: {columns:?}");
            }
        }
    }

    #[test]
    fn a_black_cat_shows_on_the_island() {
        use crate::theme::CatColor;
        use crate::ui::geometry::Rect;
        use crate::ui::play::stories::MascotShot;
        use scene::{Item, LimbKind, Piece, place};
        if !hardware() {
            return;
        }
        let look = CatLook { color: CatColor::Black, ..notch().look };
        for unit_px in [26.0, 52.0] {
            for expr in [Expr::Idle, Expr::Happy, Expr::Sleep] {
                let share = marked(&drawn(&Request { look, expr, unit_px, ..notch() }), unit_px as i32 / 26);
                assert!(share >= 0.9, "{expr:?} at {unit_px} px: {share}");
            }
        }
        let path: Vec<(f32, f32)> = (0..30).map(|i| i as f32 / 29.0).map(|t| (12.0 + 40.0 * t, 38.0 - 26.0 * t * t)).collect();
        let tail = Piece::Limb { width: vec![2.4; path.len()], path, kind: LimbKind::Tail { dk: 0.0, over: false } };
        for (what, piece, y) in [
            ("head", Piece::Head { shot: MascotShot::REST }, 25.0),
            ("body", Piece::CatBody { dk: 0.0 }, 8.0),
            ("paw", Piece::CatPaw, 22.0),
            ("tail", tail, 0.0),
        ] {
            let world = if what == "tail" { scene::m4::ID } else { place((32.0, y), 0.0, (1.0, 1.0)) };
            for px_per_dip in [1.0, 2.0] {
                let pictures = vec![(Rect { x: 0.0, y: 0.0, w: 64.0, h: 44.0 }, vec![Item { piece: piece.clone(), world, alpha: 1.0 }])];
                let p = told(&scene::Shotlist { pictures, look, px_per_dip });
                let share = marked(&p[0], px_per_dip as i32);
                assert!(share >= 0.9, "the {what} at {px_per_dip}: {share}");
            }
        }
    }

    /// Whatever a picture's last shape is, it is drawn and not the one before.
    #[test]
    fn a_picture_is_never_the_one_before() {
        use crate::theme::CatColor;
        use crate::ui::geometry::Rect;
        use scene::{Item, LimbKind, Piece, place};
        if !hardware() {
            return;
        }
        let path: Vec<(f32, f32)> = (0..30).map(|i| (12.0 + i as f32, 10.0 + i as f32)).collect();
        let tail = Piece::Limb { width: vec![4.0; path.len()], path, kind: LimbKind::Tail { dk: 0.0, over: false } };
        for (what, piece, world) in [("body", Piece::CatBody { dk: 0.0 }, place((32.0, 8.0), 0.0, (1.0, 1.0))), ("tail", tail, scene::m4::ID)] {
            for style in [MascotLook::BuluAsli, MascotLook::LampuTidur] {
                let of = |color: CatColor| {
                    let look = CatLook { color, style, ..notch().look };
                    let item = Item { piece: piece.clone(), world, alpha: 1.0 };
                    let pictures = vec![(Rect { x: 0.0, y: 0.0, w: 64.0, h: 44.0 }, vec![item])];
                    told(&scene::Shotlist { pictures, look, px_per_dip: 1.0 }).remove(0).bgra
                };
                assert_ne!(of(CatColor::Terracotta), of(CatColor::Black), "the {what} in {style:?}");
            }
        }
    }

    /// Every picture of the 3D stories holds what it shows: no ink on an edge
    /// that is not the window's, the island's or a clip's.
    #[test]
    fn a_storys_pictures_cut_nothing_off() {
        use crate::config::Style;
        use crate::ui::geometry::{Rect, WINDOW_H, WINDOW_W};
        use crate::ui::play::state::Beat;
        use crate::ui::play::stories::{Layer, Stage as At, ready_in, shot};
        if !hardware() {
            return;
        }
        for story in crate::ui::play::trigger::ALL {
            // The Black cat is the widest: it has a rim.
            let color = crate::theme::CatColor::Black;
            let look = CatLook { mascot: story.mascot(), style: MascotLook::BuluAsli, color, ..CatLook::default() };
            if !ready_in(story, look.style) {
                continue;
            }
            for i in 1..24 {
                let t = story.secs() * i as f32 / 24.0;
                let s = crate::ui::play::testing::shape(Style::Notch, 190.0, 34.0);
                let st = At::idle(Style::Notch, s, Beat { spread: 1.0, alpha: 1.0, t, cut_at: None }, look, true);
                let shot = shot(story, &st);
                let face = Rect { x: s.x, y: s.y, w: s.w, h: s.h };
                let cuts: Vec<_> = figures::pictures(&shot.parts, face, 1.0)
                    .into_iter()
                    .filter(|c| c.clip.is_none() && matches!(c.layer, Layer::Back | Layer::Inside | Layer::Front))
                    .collect();
                if cuts.is_empty() {
                    continue;
                }
                let pictures = cuts.iter().map(|c| (c.rect, c.items.clone())).collect();
                let drawn = told(&scene::Shotlist { pictures, look, px_per_dip: 1.0 });
                for (c, p) in cuts.iter().zip(&drawn) {
                    let a = |x: u32, y: u32| p.bgra[((y * p.w + x) * 4 + 3) as usize];
                    let edges = [
                        (c.rect.x > 0.0, (0..p.h).map(|y| a(0, y)).max()),
                        (c.rect.x + c.rect.w < WINDOW_W, (0..p.h).map(|y| a(p.w - 1, y)).max()),
                        (c.rect.y > 0.0, (0..p.w).map(|x| a(x, 0)).max()),
                        (c.rect.y + c.rect.h < WINDOW_H, (0..p.w).map(|x| a(x, p.h - 1)).max()),
                    ];
                    for (side, (open, most)) in edges.into_iter().enumerate() {
                        assert!(!open || most < Some(40), "{story:?} t={t} side {side}: {most:?} in {:?}", c.rect);
                    }
                }
            }
        }
    }

    #[test]
    fn a_storys_large_targets_are_let_go_after_it() {
        if !hardware() {
            return;
        }
        let held = || ENGINE.with_borrow(|e| e.gpu.as_ref().unwrap().held());
        let day = alone(Mascot::Octopus, MascotLook::BuluAsli, (64.0, 44.0), 1.0, 0.0);
        let first = told(&day);
        let everyday = held();
        told(&hug(MascotLook::BuluAsli, 4.0, 0.5));
        assert!(held() > gpu::KEPT_BYTES, "the story needs more than is kept");
        told(&day);
        assert!(held() <= everyday, "{} of {everyday}", held());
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
                for u in [0.0, 0.5] {
                    all.extend(told(&hug(style, px_per_dip, u)).into_iter().map(Rc::new));
                }
            }
            let cell = ((210.0 * px_per_dip) as u32, (80.0 * px_per_dip) as u32);
            sheet(&format!("hug-{}.png", (px_per_dip * 100.0) as u32), 2, cell, &all);
        }
    }

    #[test]
    fn a_story_without_its_far_sides_looks_the_same() {
        use super::figures::{pictures, shotlist};
        use crate::config::Style;
        use crate::ui::play::state::Beat;
        use crate::ui::play::stories::{Stage as Scene, shot};
        use crate::ui::play::{testing::shape, trigger::Story};
        if !hardware() {
            return;
        }
        let s = shape(Style::Notch, 190.0, 34.0);
        let face = crate::ui::geometry::Rect { x: s.x, y: s.y, w: s.w, h: s.h };
        for (story, times) in [
            (Story::PelukPulau, [3.2, 4.25, 5.3]),
            (Story::Bungee, [1.2, 3.0, 5.6]),
            (Story::PenasaranJam, [3.2, 4.2, 5.2]),
            (Story::SyalEkor, [3.1, 4.0, 5.5]),
            (Story::PianoEkor, [2.5, 3.6, 4.7]),
        ] {
            for style in [MascotLook::BuluAsli, MascotLook::LampuTidur] {
                let look = CatLook { mascot: story.mascot(), style, ..CatLook::default() };
                drawn(&Request { look, expr: Expr::Idle, pose: Pose::default(), unit_px: 52.0, frac: (0.0, 0.0), stage: None });
                for t in times {
                    let beat = Beat { spread: 1.0, alpha: 1.0, t, cut_at: None };
                    let now = shot(story, &Scene::idle(Style::Notch, s, beat, look, true));
                    let list = shotlist(&pictures(&now.parts, face, 2.0), look, 2.0);
                    let [(near, few), (both, many)] = [false, true].map(|both_sides| {
                        ENGINE.with_borrow_mut(|e| {
                            let card = e.gpu.as_mut().expect("a card");
                            (card.both_sides, card.meter) = (both_sides, Some(gpu::meter::Meter::new(card)));
                        });
                        let drawn = figures(&list).expect("ready");
                        let shaded = ENGINE.with_borrow_mut(|e| {
                            let card = e.gpu.as_mut().expect("a card");
                            card.both_sides = false;
                            card.meter.take().expect("a meter").shaded
                        });
                        (drawn, shaded)
                    });
                    assert!(few < many * 9 / 10, "{story:?} {style:?} {t}: {few} of {many} pixels shaded");
                    for (a, b) in near.iter().zip(&both) {
                        let off = a.bgra.iter().zip(&b.bgra).filter(|(a, b)| a.abs_diff(**b) > 8).count();
                        assert_eq!(off, 0, "{story:?} {style:?} {t}: {off} of {} differ", a.bgra.len());
                    }
                }
            }
        }
    }

    /// The 3D stories at 100% and 200% in both looks, the slot's head included:
    /// 20 moments a second over the whole story. Run it as `mascot3d_speed`.
    #[test]
    #[ignore = "measures; run alone in release"]
    fn mascot3d_story_speed() {
        use super::figures::{pictures, shotlist};
        use crate::config::Style;
        use crate::ui::play::state::Play;
        use crate::ui::play::stories::{MascotShot, Slot, Stage as Scene, ready_in, shot};
        use crate::ui::play::{testing::shape, trigger::ALL};
        if !hardware() {
            return;
        }
        let s = shape(Style::Notch, 190.0, 34.0);
        let face = crate::ui::geometry::Rect { x: s.x, y: s.y, w: s.w, h: s.h };
        println!("{:<13} {:<10} {:>5} {:>7} {:>7} {:>7}   {:>7} {:>7} {:>9}", "story", "look", "scale", "median", "p95", "most", "on card", "p95", "shaded");
        let mut clock = 0;
        for story in ALL.into_iter().filter(|s| ready_in(*s, MascotLook::BuluAsli)) {
            for (style, scale) in [MascotLook::BuluAsli, MascotLook::LampuTidur].into_iter().flat_map(|l| [(l, 1.0f32), (l, 2.0)]) {
                let look = CatLook { mascot: story.mascot(), style, ..CatLook::default() };
                let start = Instant::now();
                let (mut took, mut card, mut shaded) = (Vec::new(), Vec::new(), Vec::new());
                for i in 0..(story.secs() * 40.0) as u32 {
                    // Twice over: the first pass also makes the targets.
                    let t = i as f32 / 20.0 % story.secs();
                    let beat = Play::start(story, start).beat(start + Duration::from_secs_f32(t));
                    let now = shot(story, &Scene::idle(Style::Notch, s, beat, look, true));
                    let cuts = pictures(&now.parts, face, scale);
                    let list = shotlist(&cuts, look, scale);
                    let m = match now.slot {
                        Slot::App => Some(MascotShot::REST),
                        Slot::Story(m) => Some(m).filter(|m| m.alpha > 0.0),
                        Slot::Empty => None,
                    };
                    let head = m.map(|m| Request { look, expr: m.expr, pose: m.pose(Pose::default()), unit_px: 26.0 * scale, frac: (0.0, 0.0), stage: None });
                    if i == 0 {
                        drawn(&Request { look, expr: Expr::Idle, pose: Pose::default(), unit_px: 26.0 * scale, frac: (0.0, 0.0), stage: None });
                        ENGINE.with_borrow_mut(|e| e.gpu.iter_mut().for_each(|g| g.meter = Some(gpu::meter::Meter::new(g))));
                    }
                    let from = Instant::now();
                    if !cuts.is_empty() {
                        figures(&list).expect("ready");
                    }
                    head.iter().for_each(|h| drop(picture(h).expect("ready")));
                    if !cuts.is_empty() {
                        took.push(from.elapsed().as_secs_f64() * 1000.0);
                    }
                    let (ms, pixels) = ENGINE.with_borrow_mut(|e| {
                        let m = e.gpu.as_mut().and_then(|g| g.meter.as_mut()).expect("a card");
                        clock = m.clock;
                        (std::mem::take(&mut m.ms), std::mem::take(&mut m.shaded))
                    });
                    if !cuts.is_empty() {
                        card.push(ms);
                        shaded.push(pixels as f64);
                    }
                }
                // Maling angka draws the head in the slot alone.
                if took.is_empty() {
                    continue;
                }
                let at = |v: &mut Vec<f64>, k: usize| {
                    v.sort_by(f64::total_cmp);
                    v[k * (v.len() - 1) / 100]
                };
                let [a, b, c] = [50, 95, 100].map(|k| at(&mut took, k));
                let (d, e, f) = (at(&mut card, 50), at(&mut card, 95), at(&mut shaded, 50) as u64);
                println!("{:<13} {:<10} {:>4}% {a:>7.2} {b:>7.2} {c:>7.2}   {d:>7.2} {e:>7.2} {f:>9}", format!("{story:?}"), style.name(), scale * 100.0);
            }
        }
        println!("the card counts {clock} ticks a second");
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
            ("everyday at 100%", alone(Mascot::Octopus, fur, (64.0, 44.0), 1.0, 0.0)),
            ("everyday at 200%", alone(Mascot::Octopus, fur, (64.0, 44.0), 2.0, 0.0)),
            ("the hug at 200%", hug(fur, 2.0, 0.5)),
            ("everyday at 200% after it", alone(Mascot::Octopus, fur, (64.0, 44.0), 2.0, 0.0)),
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
                    rows.push((scene, scale, style, false, Vec::new()));
                }
            }
        }
        // At the island's own pace the card may rest, and slow down, between
        // frames.
        for style in [MascotLook::BuluAsli, MascotLook::LampuTidur] {
            rows.push(("hug", 2.0, style, true, Vec::new()));
        }
        let list = |scene: &str, scale: f32, style, u: f32| match scene {
            "hug" => hug(style, scale, u),
            "idle 40x44" => alone(Mascot::Cat, style, (40.0, 44.0), scale, u),
            _ => alone(Mascot::Cat, style, (64.0, 44.0), scale, u),
        };
        for run in 0..5 {
            for (scene, scale, style, paced, times) in &mut rows {
                told(&list(scene, *scale, *style, 0.0));
                for i in 0..FRAMES {
                    let l = list(scene, *scale, *style, (i as f32 + run as f32 / 5.0) / FRAMES as f32);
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
        println!("{:<15} {:>5} {:<10} {:<6} {:>7} {:>7}", "scene", "scale", "look", "pace", "median", "p95");
        for (scene, scale, style, paced, mut t) in rows {
            t.sort_by(f64::total_cmp);
            let pace = if paced { "60 fps" } else { "" };
            println!(
                "{scene:<15} {:>4}% {:<10} {pace:<6} {:>7.2} {:>7.2}",
                scale * 100.0,
                style.name(),
                t[t.len() / 2],
                t[t.len() * 95 / 100]
            );
        }
    }
}
