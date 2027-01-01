use crate::{story::*, ui::Mode, App, STILL};
use kern::{
    graphics::{Frame, Matrix, Rect, Style, Texture, TextureId, ONE},
    motion::{ease_out, mix},
    Result,
};

// Only the two actors (including small eye patches) and background for the
// current scene have host handles. The next scene reuses any shared textures.
pub struct Art {
    cache: [Option<(u8, Texture)>; 5],
    title: Option<Texture>,
    previous: [Option<Texture>; 9],
    thumbs: [Option<(u8, Texture)>; 4],
}
impl Art {
    pub fn new() -> Self {
        Self {
            cache: [const { None }; 5],
            title: None,
            previous: [const { None }; 9],
            thumbs: [const { None }; 4],
        }
    }
    pub fn release_previous(&mut self) {
        self.previous.fill_with(|| None)
    }
    pub fn trim(&mut self, mode: Mode) {
        if mode != Mode::Title {
            self.title = None
        }
        if mode != Mode::Library(true) {
            self.thumbs.fill_with(|| None)
        }
        // Keep the active cast for a quick return from reading controls only.
        if matches!(
            mode,
            Mode::Library(true) | Mode::About | Mode::Chart | Mode::Ending
        ) {
            self.cache.fill_with(|| None)
        }
        self.release_previous();
    }
    pub fn thumb(&mut self, f: &mut Frame, slot: usize, scene: u8, x: i16, y: i16) -> Result<()> {
        if self.thumbs[slot].as_ref().map(|p| p.0) != Some(scene) {
            let tex = crate::stream::texture(256 + scene as u32, 44, 46)?;
            if let Some((_, t)) = self.thumbs[slot].take() {
                self.previous[5 + slot] = Some(t)
            }
            self.thumbs[slot] = Some((scene, tex));
        }
        f.sprite(
            self.thumbs[slot].as_ref().unwrap().1.id(),
            Rect::new(0, 0, 44, 46),
            x,
            y,
        )
    }
    fn select(&mut self, scene: &Scene) {
        for (idx, slot) in self.thumbs.iter_mut().enumerate() {
            if let Some((_, t)) = slot.take() {
                self.previous[5 + idx] = Some(t)
            }
        }
        for (idx, slot) in self.cache.iter_mut().enumerate() {
            if let Some((i, _)) = slot {
                if *i != scene.bg
                    && !scene
                        .actors
                        .iter()
                        .any(|a| a.image == *i || a.blink.is_some_and(|b| b.0 == *i))
                {
                    self.previous[idx] = slot.take().map(|pair| pair.1)
                }
            }
        }
    }
    fn get(&mut self, i: u8) -> Result<TextureId> {
        for (key, tex) in self.cache.iter().flatten() {
            if i == *key {
                return Ok(tex.id());
            }
        }
        let pic = &IMAGES[i as usize];
        let t = crate::stream::texture(i as u32, pic.w, pic.h)?;
        let id = t.id();
        *self.cache.iter_mut().find(|e| e.is_none()).ok_or(-28)? = Some((i, t));
        Ok(id)
    }
    fn image(&mut self, f: &mut Frame, i: u8, dst: Rect, style: &Style) -> Result<()> {
        let pic = &IMAGES[i as usize];
        f.image_with(
            self.get(i)?,
            Rect::new(0, 0, pic.w, pic.h),
            dst,
            0xffffff,
            style,
        )
    }
    fn frontispiece(&mut self, f: &mut Frame, bg: u8) -> Result<()> {
        let id = self.get(bg)?;
        let asset = &IMAGES[bg as usize];
        f.image(
            id,
            Rect::new(0, 0, asset.w, asset.h - 3),
            Rect::new(0, 0, 212, 196),
        )?;
        if self.title.is_none() {
            self.title = Some(crate::stream::texture(254, 180, 54)?)
        }
        let title = self.title.as_ref().unwrap().id();
        f.image_with(
            title,
            Rect::new(0, 0, 180, 54),
            Rect::new(16, 160, 180, 54),
            0x272621,
            &Style::default(),
        )
    }
}
fn weather(f: &mut Frame, kind: u8, time: i32) -> Result<()> {
    if kind == 0 {
        return Ok(());
    }
    let rain = kind == 3;
    let skew = if rain {
        Some(f.transform(&Matrix {
            c: -12000,
            ..Matrix::IDENTITY
        })?)
    } else {
        None
    };
    for i in 0..if rain { 42 } else { 24 } {
        let seed = i * 197 + i * i * 23;
        let phase = (seed + time / 12) % 320;
        let alpha = if rain {
            70 + i % 6 * 14
        } else {
            210 - (phase - 160).abs()
        };
        let style = Style {
            node: 3,
            alpha: alpha as u8,
            transform: skew,
            ..Style::default()
        };
        let (x, y) = match kind {
            1 => (
                (seed * 7 + time / 230) % 212,
                (seed * 13 + 520 - time / (45 + i % 5 * 17)).rem_euclid(520),
            ),
            2 => (
                (seed + time / 55) % 212,
                (seed * 11 + time / (12 + i % 7)) % 520,
            ),
            _ => (
                (seed * 7) % 315,
                (seed * 13 + time / (2 + i % 4)) % 550 - 25,
            ),
        };
        let (x, y) = (x as i16, y as i16);
        if kind == 4 {
            let y = ((seed * 7 + time / (28 + i % 7)) % 540 - 8) as i16;
            let x = ((seed * 3 + time / (60 + i % 6)) % 215) as i16;
            f.fill_with(
                Rect::new(x, y, 4 + (i % 3) as u16, 3),
                if i % 3 == 0 { 0xc56045 } else { 0xffead4 },
                2,
                &style,
            )?
        } else if rain {
            f.fill_with(
                Rect::new(x, y, 1, 10 + (i % 6) as u16 * 3),
                0xc5eaff,
                0,
                &style,
            )?
        } else if kind == 1 && i % 4 == 0 {
            f.fill_with(Rect::new(x - 2, y, 5, 1), 0xffdf99, 0, &style)?;
            f.fill_with(Rect::new(x, y - 3, 1, 7), 0xfff5be, 0, &style)?;
        } else {
            let r = 1 + (i % 3) as u16;
            f.fill_with(Rect::new(x, y, r, r), 0xf6fbff, 2, &style)?
        }
    }
    Ok(())
}
impl App {
    pub fn stage(&mut self, f: &mut Frame) -> Result<()> {
        let scene = &SCENES[self.scene() as usize];
        self.art.select(scene);
        if self.mode == Mode::Title {
            return self.art.frontispiece(f, scene.bg);
        }
        let t = if self.book.motion != 0 {
            self.time.min(STILL) as i32
        } else {
            0
        };
        let n = &self.line;
        let p = if self.mode == Mode::Play
            && self.book.motion != 0
            && self.point.offset == 0
            && !(self.skip || self.rewind || self.held || self.pending_full)
        {
            ease_out((self.time.min(n.ms) * 65536 / n.ms) as i32)
        } else {
            ONE
        };
        let effect = if p == ONE { 0 } else { n.transition };
        let [tx, ty] = self.tilt.pull(0.42);
        let (dx, dy) = if matches!(self.mode, Mode::Gallery(_)) {
            (0, 0)
        } else {
            ((tx * 7.) as i16, (ty * 7.) as i16)
        };
        let shake = if effect == 5 {
            mix(7, 0, p) * [1, 0, -1, 0][(t as usize / 42) % 4]
        } else {
            0
        };
        let clip = if effect == 2 {
            Rect::new(0, 0, mix(1, 212, p) as u16, 520)
        } else {
            Rect::default()
        };
        let style = Style {
            node: 1,
            clip,
            ..Style::default()
        };
        let width = scene.panorama;
        let pan = if matches!(self.mode, Mode::Gallery(_) | Mode::Hidden) {
            self.pan
        } else {
            0
        };
        let bg = Rect::new(
            -10 - dx - shake as i16 - (width as i16 - 212) / 2 + pan,
            -10 - dy,
            width + 20,
            540,
        );
        self.art.image(f, scene.bg, bg, &style)?;
        for (i, actor) in scene.actors.iter().enumerate() {
            let r = actor.rect;
            let clock = t + i as i32 * 1310;
            let breathe = if self.book.motion == 0 {
                0
            } else {
                ((clock % 3200 - 1600).abs() / 540) as i16
            };
            let slide = if effect == 4 {
                mix(if i == 0 { -100 } else { 100 }, 0, p)
            } else {
                0
            };
            let dst = Rect::new(
                r.x + dx + slide as i16 + shake as i16 + pan,
                r.y + breathe + dy / 2,
                r.w,
                r.h.saturating_sub(breathe as u16).max(1),
            );

            let actor_style = Style {
                node: 2,
                alpha: if effect == 4 {
                    mix(0, 255, p) as u8
                } else {
                    255
                },
                ..style
            };
            self.art.image(f, actor.image, dst, &actor_style)?;
            if let Some((patch, x, y)) = actor.blink {
                if (clock + 1390) % 2980 < 135 {
                    let pic = &IMAGES[actor.image as usize];
                    let eye = &IMAGES[patch as usize];
                    let sx = |x: u16| (x as u32 * dst.w as u32 / pic.w as u32) as u16;
                    let sy = |y: u16| (y as u32 * dst.h as u32 / pic.h as u32) as u16;
                    let rect = Rect::new(
                        dst.x + sx(x as u16) as i16,
                        dst.y + sy(y as u16) as i16,
                        sx(eye.w),
                        sy(eye.h),
                    );
                    self.art.image(f, patch, rect, &actor_style)?
                }
            }
        }
        weather(f, scene.fx, t)?;
        if matches!(effect, 1 | 3) {
            f.fill_with(
                Rect::new(0, 0, 212, 520),
                if effect == 3 { 0xffedce } else { 0x06091c },
                0,
                &Style {
                    alpha: mix(240, 0, p) as u8,
                    ..Style::default()
                },
            )?
        }
        match self.mode {
            Mode::Play if !self.point.is_choice() => {
                // Bleed the translucent reading surface to the edge of the glass.
                // Only the background tint varies on scenery-only / wide shots.
                let alpha = if scene.actors.is_empty() || scene.panorama > 212 {
                    92
                } else {
                    143
                };
                f.fill_with(
                    Rect::new(0, 300, 212, 220),
                    0x191710,
                    0,
                    &Style {
                        alpha,
                        node: 4,
                        ..Style::default()
                    },
                )?;
            }
            _ => {}
        }
        Ok(())
    }
}
