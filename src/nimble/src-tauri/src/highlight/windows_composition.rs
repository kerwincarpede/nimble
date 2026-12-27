use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    ops::Range,
    sync::LazyLock,
};

use windows::{
    Win32::{
        Foundation::{HINSTANCE, HMODULE, HWND, POINT},
        Graphics::{
            Direct3D::{D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP},
            Direct3D11::{
                D3D11_BOX, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice,
                ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
            },
            DirectComposition::{
                DCOMPOSITION_BORDER_MODE_HARD, DCompositionCreateDevice, IDCompositionAnimation,
                IDCompositionDevice, IDCompositionRectangleClip, IDCompositionTarget,
                IDCompositionVisual,
            },
            Dxgi::{
                Common::{DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM},
                IDXGIDevice, IDXGISurface,
            },
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
            SWP_NOZORDER, SetWindowPos, ShowWindow, WS_EX_LAYERED, WS_EX_NOACTIVATE,
            WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
            WS_POPUP,
        },
    },
    core::{Error, Interface, Result, w},
};

use super::{
    Motion, Rect, paint,
    tiles::{self, Bitmap, Look, Spot, TILES, Tiled},
    windows_overlay::{CLASS_NAME, GLIDE_DURATION, OverlayEntry, register_class},
};

struct Gpu {
    context: ID3D11DeviceContext,
    device: IDCompositionDevice,
}

impl Gpu {
    fn open() -> Result<Self> {
        Self::open_on(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| Self::open_on(D3D_DRIVER_TYPE_WARP))
    }

    fn open_on(driver: D3D_DRIVER_TYPE) -> Result<Self> {
        let mut device: Option<ID3D11Device> = None;
        let mut context = None;
        unsafe {
            D3D11CreateDevice(
                None,
                driver,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&raw mut device),
                None,
                Some(&raw mut context),
            )?;
        }
        let device: IDXGIDevice = device.ok_or_else(Error::empty)?.cast()?;
        Ok(Self {
            context: context.ok_or_else(Error::empty)?,
            device: unsafe { DCompositionCreateDevice(&device)? },
        })
    }

    fn lost(&self) -> bool {
        !unsafe { self.device.CheckDeviceState() }.is_ok_and(|valid| valid.as_bool())
    }

    fn clock(&self) -> Result<Clock> {
        let frames = unsafe { self.device.GetFrameStatistics()? };
        let soon = frames.currentTime + frames.timeFrequency / 10;
        Ok(Clock {
            next_frame: frames
                .nextEstimatedFrameTime
                .clamp(frames.currentTime, soon),
            per_second: frames.timeFrequency as f64,
        })
    }

    fn fill(&self, visual: &IDCompositionVisual, bitmap: &Bitmap) -> Result<()> {
        let (width, height) = (bitmap.width as u32, bitmap.height as u32);
        unsafe {
            let surface = self.device.CreateSurface(
                width,
                height,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_PREMULTIPLIED,
            )?;
            let mut at = POINT::default();
            let drawing: IDXGISurface = surface.BeginDraw(None, &raw mut at)?;
            let texture: ID3D11Texture2D = drawing.cast()?;
            let (left, top) = (at.x as u32, at.y as u32);
            let area = D3D11_BOX {
                left,
                top,
                front: 0,
                right: left + width,
                bottom: top + height,
                back: 1,
            };
            self.context.UpdateSubresource(
                &texture,
                0,
                Some(&raw const area),
                bitmap.pixels.as_ptr().cast(),
                width * 4,
                0,
            );
            surface.EndDraw()?;
            visual.SetContent(&surface)
        }
    }

    fn motion(&self, from: f64, to: f64, clock: Clock) -> Result<Option<IDCompositionAnimation>> {
        if from == to {
            return Ok(None);
        }
        let seconds = GLIDE_DURATION.as_secs_f64();
        let [constant, linear, square, cube] = tiles::ease_out(from, to, seconds);
        unsafe {
            let motion = self.device.CreateAnimation()?;
            motion.SetAbsoluteBeginTime(clock.next_frame)?;
            motion.AddCubic(0.0, constant, linear, square, cube)?;
            motion.End(seconds, to as f32)?;
            Ok(Some(motion))
        }
    }
}

#[derive(Clone, Copy)]
struct Clock {
    next_frame: i64,
    per_second: f64,
}

struct TileVisual {
    visual: IDCompositionVisual,
    clip: IDCompositionRectangleClip,
}

#[derive(Clone, Copy)]
struct Glide {
    from: Spot,
    begun: i64,
}

#[derive(Clone, Copy)]
struct Shown {
    spot: Spot,
    glide: Option<Glide>,
}

impl Shown {
    fn at(&self, clock: Clock) -> (Spot, bool) {
        let Some(glide) = self.glide else {
            return (self.spot, true);
        };
        let elapsed = (clock.next_frame - glide.begun) as f64 / clock.per_second;
        let seconds = GLIDE_DURATION.as_secs_f64();
        (
            glide
                .from
                .towards(self.spot, tiles::eased(elapsed, seconds)),
            elapsed >= seconds,
        )
    }
}

enum Drawn {
    Nothing,
    Tiled(Shown),
    Whole(paint::Content, i32, i32),
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Covered {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    first_row: i32,
}

struct Scene {
    hwnd: HWND,
    _target: IDCompositionTarget,
    root: IDCompositionVisual,
    ring: IDCompositionVisual,
    tiles: Vec<TileVisual>,
    whole: IDCompositionVisual,
    painted: Option<(Look, [usize; 2])>,
    drawn: Drawn,
    placed: Option<Covered>,
}

impl Scene {
    fn create(gpu: &Gpu, covered: Covered) -> Result<Self> {
        register_class().ok_or_else(Error::from_thread)?;
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE,
                CLASS_NAME,
                w!("Nimble focus"),
                WS_POPUP,
                covered.x,
                covered.y,
                covered.width,
                covered.height,
                None,
                None,
                Some(HINSTANCE(GetModuleHandleW(None)?.0)),
                None,
            )?
        };
        Self::fill_window(gpu, hwnd, covered).inspect_err(|_| {
            let _ = unsafe { DestroyWindow(hwnd) };
        })
    }

    fn fill_window(gpu: &Gpu, hwnd: HWND, covered: Covered) -> Result<Self> {
        unsafe {
            let target = gpu.device.CreateTargetForHwnd(hwnd, true)?;
            let root = gpu.device.CreateVisual()?;
            root.SetOffsetY2(-covered.first_row as f32)?;
            target.SetRoot(&root)?;
            let ring = gpu.device.CreateVisual()?;
            let whole = gpu.device.CreateVisual()?;
            let tiles = TILES
                .iter()
                .map(|_| {
                    let visual = gpu.device.CreateVisual()?;
                    let clip = gpu.device.CreateRectangleClip()?;
                    visual.SetBorderMode(DCOMPOSITION_BORDER_MODE_HARD)?;
                    visual.SetClip(&clip)?;
                    ring.AddVisual(&visual, true, None)?;
                    Ok(TileVisual { visual, clip })
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(Self {
                hwnd,
                _target: target,
                root,
                ring,
                tiles,
                whole,
                painted: None,
                drawn: Drawn::Nothing,
                placed: Some(covered),
            })
        }
    }

    fn cover(&mut self, gpu: &Gpu, covered: Covered) -> Result<()> {
        if self.placed == Some(covered) {
            return Ok(());
        }
        self.placed = None;
        unsafe {
            self.root.SetOffsetY2(-covered.first_row as f32)?;
            gpu.device.Commit()?;
            SetWindowPos(
                self.hwnd,
                None,
                covered.x,
                covered.y,
                covered.width,
                covered.height,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )?;
        }
        self.placed = Some(covered);
        Ok(())
    }

    fn hide(&mut self, gpu: &Gpu) -> Result<()> {
        if matches!(self.drawn, Drawn::Nothing) {
            return Ok(());
        }
        self.drawn = Drawn::Nothing;
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
            self.root.RemoveAllVisuals()?;
            gpu.device.Commit()
        }
    }

    fn show(&mut self, gpu: &Gpu, visual: &IDCompositionVisual, drawn: Drawn) -> Result<()> {
        let hidden = matches!(self.drawn, Drawn::Nothing);
        unsafe {
            if std::mem::discriminant(&self.drawn) != std::mem::discriminant(&drawn) {
                self.root.RemoveAllVisuals()?;
                self.root.AddVisual(visual, true, None)?;
            }
            gpu.device.Commit()?;
            if hidden {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
        }
        self.drawn = drawn;
        Ok(())
    }

    fn draw_tiled(&mut self, gpu: &Gpu, tiled: Tiled, display: Spot, glides: bool) -> Result<()> {
        let Tiled { look, spot } = tiled;
        let clock = gpu.clock()?;
        let before = match &self.drawn {
            Drawn::Tiled(shown) => Some(*shown),
            _ => None,
        };
        let same_look = self.painted.is_some_and(|(painted, _)| painted == look);
        if let Some(before) = before
            && same_look
            && before.spot == spot
            && (glides || before.at(clock).1)
        {
            return Ok(());
        }
        let from = before
            .filter(|_| glides)
            .map(|before| before.at(clock).0)
            .filter(|from| *from != spot && look.lengths(&[*from]).is_some());
        let needed = look
            .lengths(&[spot, from.unwrap_or(spot), display])
            .ok_or_else(Error::empty)?;
        let long_enough = self
            .painted
            .is_some_and(|(_, [across, down])| across >= needed[0] && down >= needed[1]);
        if !same_look || !long_enough {
            self.painted = None;
            for (tile, bitmap) in self.tiles.iter().zip(look.bitmaps(needed)) {
                gpu.fill(&tile.visual, &bitmap)?;
            }
            self.painted = Some((look, needed));
        }
        for (tile, shown) in TILES.into_iter().zip(&self.tiles) {
            let [across, down] = look.place(tile, spot);
            let [from_across, from_down] = look.place(tile, from.unwrap_or(spot));
            let moving = |from: f64, to: f64| gpu.motion(from, to, clock);
            unsafe {
                match moving(from_across.offset, across.offset)? {
                    Some(motion) => shown.visual.SetOffsetX(&motion)?,
                    None => shown.visual.SetOffsetX2(across.offset as f32)?,
                }
                match moving(from_down.offset, down.offset)? {
                    Some(motion) => shown.visual.SetOffsetY(&motion)?,
                    None => shown.visual.SetOffsetY2(down.offset as f32)?,
                }
                shown.clip.SetLeft2(across.clip.start as f32)?;
                shown.clip.SetTop2(down.clip.start as f32)?;
                match moving(from_across.clip.end, across.clip.end)? {
                    Some(motion) => shown.clip.SetRight(&motion)?,
                    None => shown.clip.SetRight2(across.clip.end as f32)?,
                }
                match moving(from_down.clip.end, down.clip.end)? {
                    Some(motion) => shown.clip.SetBottom(&motion)?,
                    None => shown.clip.SetBottom2(down.clip.end as f32)?,
                }
            }
        }
        let glide = from.map(|from| Glide {
            from,
            begun: clock.next_frame,
        });
        let ring = self.ring.clone();
        self.show(gpu, &ring, Drawn::Tiled(Shown { spot, glide }))
    }

    fn draw_whole(&mut self, gpu: &Gpu, content: paint::Content, x: i32, y: i32) -> Result<()> {
        let painted = match &self.drawn {
            Drawn::Whole(before, left, top) if *before == content => {
                if (*left, *top) == (x, y) {
                    return Ok(());
                }
                true
            }
            _ => false,
        };
        if !painted {
            gpu.fill(&self.whole, &Bitmap::of(content))?;
        }
        unsafe {
            self.whole.SetOffsetX2(x as f32)?;
            self.whole.SetOffsetY2(y as f32)?;
        }
        let whole = self.whole.clone();
        self.show(gpu, &whole, Drawn::Whole(content, x, y))
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

fn covered(area: Rect, ring: Range<i32>) -> Covered {
    let (first_row, height) = tiles::covered_rows(area.height as i32, ring);
    Covered {
        x: area.x as i32,
        y: area.y as i32 + first_row,
        width: (area.width as i32).max(1),
        height,
        first_row,
    }
}

#[derive(Default)]
struct Stage {
    scenes: BTreeMap<String, Scene>,
    gpu: Option<Gpu>,
}

impl Stage {
    fn clear(&mut self) {
        self.scenes.clear();
        self.gpu = None;
    }

    fn render(
        &mut self,
        entries: &[OverlayEntry],
        dark: bool,
        accent: Option<paint::Rgb>,
        animated: bool,
    ) -> Result<()> {
        if self.gpu.as_ref().is_some_and(Gpu::lost) {
            self.clear();
        }
        let gpu = match &mut self.gpu {
            Some(gpu) => gpu,
            empty => empty.insert(Gpu::open()?),
        };
        self.scenes
            .retain(|label, _| entries.iter().any(|entry| entry.label == *label));
        for entry in entries {
            let state = &entry.state;
            let patch = state
                .rect
                .filter(|_| state.visible && state.settings.enabled && state.mark)
                .and_then(|rect| paint::patch(rect, entry.area, entry.css, &state.settings));
            let Some(patch) = patch else {
                if let Some(scene) = self.scenes.get_mut(&entry.label) {
                    scene.hide(gpu)?;
                }
                continue;
            };
            let (x, y) = (patch.x - entry.area.x as i32, patch.y - entry.area.y as i32);
            let covered = covered(entry.area, y..y + patch.height as i32);
            let scene = match self.scenes.entry(entry.label.clone()) {
                std::collections::btree_map::Entry::Occupied(slot) => slot.into_mut(),
                std::collections::btree_map::Entry::Vacant(slot) => {
                    slot.insert(Scene::create(gpu, covered)?)
                }
            };
            scene.cover(gpu, covered)?;
            let ring = paint::Ring::resolve(
                entry.area.width as usize,
                entry.area.height as usize,
                state,
                patch.scale,
                dark,
                accent,
            );
            let display = Spot::whole(entry.area.width, entry.area.height);
            let tiled = ring
                .and_then(Tiled::of)
                .filter(|tiled| tiled.look.lengths(&[tiled.spot, display]).is_some());
            if let Some(tiled) = tiled {
                let glides = animated && !state.moving && state.settings.motion == Motion::Glide;
                scene.draw_tiled(gpu, tiled, display, glides)?;
            } else {
                let mut local = state.clone();
                local.rect = Some(patch.local);
                let content = paint::Content::of(
                    patch.width,
                    patch.height,
                    &local,
                    patch.scale,
                    dark,
                    accent,
                );
                scene.draw_whole(gpu, content, x, y)?;
            }
        }
        Ok(())
    }
}

thread_local! {
    static STAGE: RefCell<Stage> = RefCell::default();
    static REFUSED: Cell<bool> = const { Cell::new(false) };
}

fn turned_off() -> bool {
    static LAYERED: LazyLock<bool> =
        LazyLock::new(|| std::env::var("NIMBLE_HIGHLIGHT").is_ok_and(|value| value == "layered"));
    *LAYERED
}

pub(super) fn render(
    entries: &[OverlayEntry],
    dark: bool,
    accent: Option<paint::Rgb>,
    animated: bool,
) -> bool {
    if turned_off() || REFUSED.get() {
        return false;
    }
    STAGE.with_borrow_mut(|stage| {
        for _ in 0..2 {
            match stage.render(entries, dark, accent, animated) {
                Ok(()) => return true,
                Err(error) => {
                    eprintln!("The focus highlight could not be drawn on the GPU. {error}");
                    stage.clear();
                }
            }
        }
        REFUSED.set(true);
        false
    })
}

pub(super) fn clear() {
    STAGE.with_borrow_mut(Stage::clear);
}
