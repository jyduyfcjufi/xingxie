//! Retain command lists, never a second framebuffer. A transition draws the
//! incoming frame first, then reveals it by clipping the outgoing commands.
//! Only the ABI 2 record forms used by this renderer are replayed.
use crate::{ui::Mode, App};
use kern::{
    graphics::{Frame, ONE},
    motion::{ease_in_out, mix},
    Result, Single,
};

const CAP: usize = 1536;
struct Frames {
    last: [u32; CAP],
    work: [u32; 2 * CAP + 16],
}
static BUFFERS: Single<Frames> = Single::new(Frames {
    last: [0; CAP],
    work: [0; 2 * CAP + 16],
});
#[link(wasm_import_module = "kern")]
extern "C" {
    fn submit(view: i32, words: *const u32, bytes: u32) -> i32;
}
#[derive(Copy, Clone, PartialEq)]
struct Screen {
    mode: Mode,
    scroll: usize,
    pc: u16,
    page: u16,
    variant: usize,
    clean: bool,
}
impl Screen {
    fn of(a: &App) -> Self {
        Self {
            mode: a.mode,
            scroll: a.scroll,
            pc: a.point.pc,
            page: a.point.offset,
            variant: a.variant,
            clean: a.art_clean,
        }
    }
    fn major(self) -> bool {
        use Mode::*;
        matches!(
            self.mode,
            Title
                | Play
                | Menu
                | History
                | Slots(_)
                | Settings
                | Chart
                | About
                | Library(_)
                | Gallery(_)
                | Ending
        )
    }
    // Do not animate pagination, in-place changes, popups, sliders, HUD,
    // gallery variants, rapid reading or an interrupted transition.
    fn animate(self, to: Self) -> bool {
        self.major()
            && to.major()
            && core::mem::discriminant(&self.mode) != core::mem::discriminant(&to.mode)
    }
}
#[derive(Default)]
pub struct Transition {
    screen: Option<Screen>,
    length: usize,
    old_len: usize,
    elapsed: u32,
    duration: u32,
    back: bool,
}
impl Transition {
    pub fn step(&mut self, dt: u32) {
        self.elapsed = self.elapsed.saturating_add(dt)
    }
    pub fn active(&self) -> bool {
        self.old_len > 0 && self.elapsed < self.duration
    }
}
impl App {
    pub fn render(&mut self, visible: bool) -> Result<()> {
        let key = Screen::of(self);
        BUFFERS.with(|buffers| {
            let Frames { last, work } = buffers;
            let t = &mut self.transition;
            if t.screen != Some(key) {
                self.art.release_previous();
                let interrupted = t.active();
                let old = t.screen.replace(key);
                let animate = old.is_some_and(|o| o.animate(key))
                    && !interrupted
                    && self.book.motion != 0
                    && !(self.skip || self.held || self.rewind);
                t.old_len = if animate { t.length } else { 0 };
                if animate {
                    last[..t.length].copy_from_slice(&work[..t.length])
                }
                t.elapsed = 0;
                t.duration = 192;
                t.back = old.is_some_and(|o| {
                    matches!(key.mode, Mode::Title)
                        || matches!(o.mode, Mode::Gallery(_))
                        || key.mode == Mode::Play && o.mode != Mode::Title
                        || key.mode == Mode::Menu && o.mode != Mode::Play
                });
            }
            if self.book.motion == 0 {
                t.elapsed = t.duration
            }
            if !t.active() && t.old_len != 0 {
                self.art.release_previous();
                t.old_len = 0
            }
            let mut f = Frame::new(&mut work[..CAP], crate::ui::PAPER);
            if visible {
                self.stage(&mut f)?
            }
            self.ui(&mut f)?;
            let len = f.bytes() / 4;
            self.transition.length = len;
            let t = &self.transition;
            if !t.active() {
                f.submit(self.view)?;
                self.art.trim(self.mode);
                return Ok(());
            }
            let progress = ease_in_out((t.elapsed * ONE as u32 / t.duration) as i32);
            let edge = mix(0, 212, progress).clamp(0, 212) as u32;
            if edge == 212 {
                return f.submit(self.view);
            }
            let (x, right) = if t.back { (edge, 212) } else { (0, 212 - edge) };
            let mut count = 0;
            let mut i = 0;
            while i < len {
                if work[i] as u16 == 2 {
                    count += 1
                }
                i += (work[i] >> 18) as usize;
            }
            let used = overlay(&last[..t.old_len], &mut work[len..], x, right, count)?;
            // Both arrays are bounded, the old texture handles remain alive,
            // and the host copies all records before returning from submit.
            let rc = unsafe { submit(self.view.0, work.as_ptr(), ((len + used) * 4) as u32) };
            if rc < 0 {
                return Err(rc);
            }
            Ok(())
        })
    }
}
fn overlay(old: &[u32], out: &mut [u32], x: u32, right: u32, transforms: u32) -> Result<usize> {
    // The second background becomes an ordinary clipped fill. Intersect
    // existing glyph clips rather than replacing them. Preserve transform IDs.
    let mut at = 0;
    let mut used = 0;
    while at < old.len() {
        let n = (old[at] >> 18) as usize;
        if n == 0 || at + n > old.len() {
            return Err(-22);
        }
        let r = &old[at..at + n];
        at += n;
        match r[0] as u16 {
            1 if n == 2 => {
                out[..10].copy_from_slice(&[
                    4 | (40 << 16),
                    0,
                    0,
                    0,
                    0,
                    r[1],
                    255,
                    x,
                    (right - x) | (520 << 16),
                    0,
                ]);
                used = 10;
            }
            2 if n == 8 => {
                out[used..used + n].copy_from_slice(r);
                out[used + 1] += transforms;
                used += n
            }
            4..=6 if n >= 9 => {
                let (left, top, w, h) = if r[3] == 0 {
                    (0, 0, 212, 520)
                } else {
                    (
                        r[2] as i16 as i32,
                        (r[2] >> 16) as i16 as i32,
                        (r[3] & 65535) as i32,
                        (r[3] >> 16) as i32,
                    )
                };
                let l = left.max(x as i32);
                let rgt = (left + w).min(right as i32);
                if rgt <= l {
                    continue;
                }
                let dst = &mut out[used..used + n];
                dst.copy_from_slice(r);
                if dst[1] >> 16 != 0 {
                    dst[1] += transforms << 16
                }
                dst[2] = l as u32 | ((top as u32) << 16);
                dst[3] = (rgt - l) as u32 | ((h as u32) << 16);
                used += n;
            }
            _ => return Err(-22),
        }
    }
    Ok(used)
}
