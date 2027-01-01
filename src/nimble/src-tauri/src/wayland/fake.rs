use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Arc, Mutex},
};

use super::{
    Compositor, Session,
    desktop::WaylandDesktop,
    model::{Display, Frame, Window},
};
use crate::{
    backoff::fake::FakeClock,
    tiling::{Move, Rect, WindowId},
};

#[derive(Default)]
pub(crate) struct Fake {
    pub displays: Mutex<Vec<Display>>,
    pub windows: Mutex<Vec<Window>>,
    pub focused: Mutex<WindowId>,
    pub locked: Mutex<bool>,
    pub held: Mutex<bool>,
    pub raised: Mutex<Vec<WindowId>>,
    pub moves: Mutex<Vec<(WindowId, Rect)>>,
    pub starts: BTreeMap<i32, u64>,
    pub steps: Mutex<VecDeque<Step>>,
    pub reads: Mutex<usize>,
    pub redraw: Mutex<usize>,
    pub version: Mutex<Option<(u32, u32)>>,
    pub bars: Mutex<Vec<Bar>>,
    pub reserved: Mutex<BTreeMap<String, Rect>>,
    pub redrawing: Mutex<BTreeMap<WindowId, (usize, Frame)>>,
    pub session: Mutex<Option<Session>>,
    pub narrowest: Mutex<BTreeMap<WindowId, i32>>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bar {
    pub title: String,
    pub frame: Rect,
    pub strip: Option<Rect>,
    pub keyboard: bool,
}

pub(crate) enum Step {
    Frame(WindowId, Frame),
    Same,
    Fails,
}

impl Compositor for Fake {
    fn session(&self) -> Session {
        self.session.lock().unwrap().unwrap_or(Session::Gnome)
    }

    fn displays(&self) -> Result<Vec<Display>, String> {
        let mut displays = self.displays.lock().unwrap().clone();
        for display in &mut displays {
            display.clear_area.get_or_insert(display.work_area);
            for strip in self.reserved.lock().unwrap().values() {
                if display.work_area.contains((strip.x, strip.y)) {
                    let bottom = display.work_area.y + display.work_area.height;
                    display.work_area.y = strip.bottom();
                    display.work_area.height = bottom - strip.bottom();
                }
            }
        }
        Ok(displays)
    }

    fn extension_version(&self) -> Result<(u32, u32), String> {
        let version = *self.version.lock().unwrap();
        version.ok_or_else(|| "The extension is off.".into())
    }

    fn place_bar(
        &self,
        title: &str,
        frame: Rect,
        strip: Option<Rect>,
        keyboard: bool,
    ) -> Result<(), String> {
        if !crate::gnome::places_bars(*self.version.lock().unwrap()) {
            return Err("org.freedesktop.DBus.Error.UnknownMethod".into());
        }
        let mut bars = self.bars.lock().unwrap();
        let held = bars.iter().rfind(|bar| bar.title == title);
        let takes = keyboard && !held.is_some_and(|bar| bar.keyboard);
        bars.push(Bar {
            title: title.into(),
            frame,
            strip,
            keyboard,
        });
        let mut reserved = self.reserved.lock().unwrap();
        match strip {
            Some(strip) => reserved.insert(title.into(), strip),
            None => reserved.remove(title),
        };
        let windows = self.windows.lock().unwrap();
        if let Some(bar) = windows.iter().find(|w| w.title == title).filter(|_| takes) {
            *self.focused.lock().unwrap() = bar.id;
        }
        Ok(())
    }

    fn release_bar(&self, title: &str) -> Result<(), String> {
        self.reserved.lock().unwrap().remove(title);
        Ok(())
    }

    fn windows(&self) -> Result<Vec<Window>, String> {
        *self.reads.lock().unwrap() += 1;
        let mut windows = self.windows.lock().unwrap();
        let mut place = |id, frame| {
            if let Some(window) = windows.iter_mut().find(|w| w.id == id) {
                window.frame = frame;
            }
        };
        self.redrawing.lock().unwrap().retain(|&id, (left, frame)| {
            *left -= 1;
            if *left == 0 {
                place(id, *frame);
            }
            *left > 0
        });
        match self.steps.lock().unwrap().pop_front() {
            Some(Step::Frame(id, frame)) => place(id, frame),
            Some(Step::Fails) => return Err("GNOME Shell did not answer.".into()),
            Some(Step::Same) | None => {}
        }
        Ok(windows.clone())
    }

    fn focused(&self) -> Result<WindowId, String> {
        Ok(*self.focused.lock().unwrap())
    }

    fn pointer(&self) -> Result<(i32, i32), String> {
        Ok((1, 2))
    }

    fn button_held(&self) -> Result<bool, String> {
        Ok(*self.held.lock().unwrap())
    }

    fn raise(&self, id: WindowId) -> Result<(), String> {
        self.raised.lock().unwrap().push(id);
        Ok(())
    }

    fn locked(&self) -> Result<bool, String> {
        Ok(*self.locked.lock().unwrap())
    }

    fn move_windows(&self, moves: &[Move]) -> Result<(), String> {
        let mut windows = self.windows.lock().unwrap();
        for &Move { id, mut frame } in moves {
            self.moves.lock().unwrap().push((id, frame));
            let narrowest = self.narrowest.lock().unwrap().get(&id).copied();
            frame.width = frame.width.max(narrowest.unwrap_or(0));
            let window = windows.iter_mut().find(|w| w.id == id).ok_or("gone")?;
            match *self.redraw.lock().unwrap() {
                0 => window.frame = frame.into(),
                reads => {
                    let late = (reads, frame.into());
                    self.redrawing.lock().unwrap().insert(id, late);
                }
            }
        }
        Ok(())
    }

    // Like the extension: focusing shows a window and clears Nimble's mark,
    // and Workspace hiding sets it.
    fn focus(&self, id: WindowId) -> Result<(), String> {
        *self.focused.lock().unwrap() = id;
        if let Some(window) = self.windows.lock().unwrap().iter_mut().find(|w| w.id == id) {
            window.minimised = false;
            window.hidden_by_nimble = false;
        }
        Ok(())
    }

    fn set_minimised(&self, id: WindowId, minimised: bool) -> Result<(), String> {
        let mut windows = self.windows.lock().unwrap();
        let window = windows.iter_mut().find(|w| w.id == id).ok_or("gone")?;
        window.minimised = minimised;
        window.hidden_by_nimble = minimised;
        Ok(())
    }

    fn close(&self, id: WindowId) -> Result<(), String> {
        self.windows.lock().unwrap().retain(|w| w.id != id);
        Ok(())
    }

    fn hide_for_user(&self, id: WindowId) -> Result<(), String> {
        let mut windows = self.windows.lock().unwrap();
        let window = windows.iter_mut().find(|w| w.id == id).ok_or("gone")?;
        window.minimised = true;
        window.hidden_by_nimble = false;
        Ok(())
    }

    fn process_start(&self, pid: i32) -> Option<u64> {
        self.starts.get(&pid).copied()
    }
}

pub(crate) fn frame(x: i32, y: i32, width: i32, height: i32) -> Frame {
    Frame {
        x,
        y,
        width,
        height,
    }
}

pub(crate) fn display(index: usize, frame: Frame) -> Display {
    Display {
        id: format!("monitor-{index}"),
        name: format!("Display {}", index + 1),
        index,
        frame,
        work_area: frame,
        primary: index == 0,
        ..Display::default()
    }
}

pub(crate) fn window(id: WindowId, pid: i32, class: &str) -> Window {
    Window {
        id,
        pid,
        title: format!("{class} {id}"),
        wm_class: class.into(),
        frame: frame(10, 10, 300, 200),
        normal: true,
        resizable: true,
        current_workspace: Some(true),
        ..Window::default()
    }
}

pub(crate) fn desktop(windows: Vec<Window>) -> (Arc<Fake>, WaylandDesktop) {
    let fake = Arc::new(Fake {
        displays: Mutex::new(vec![display(0, frame(0, 0, 1000, 800))]),
        windows: Mutex::new(windows),
        starts: BTreeMap::from([(40, 900), (41, 901)]),
        ..Fake::default()
    });
    let desktop = WaylandDesktop::with_clock(fake.clone(), Box::new(FakeClock::new()));
    (fake, desktop)
}
