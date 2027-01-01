use kern::graphics::{text_width, Rect};

pub struct Image {
    pub w: u16,
    pub h: u16,
}
pub struct Actor {
    pub image: u8,
    pub rect: Rect,
    pub blink: Option<(u8, i16, i16)>,
}
pub struct Scene {
    pub bg: u8,
    pub panorama: u16,
    pub actors: &'static [Actor],
    pub fx: u8,
}
#[allow(dead_code)]
pub enum Sound {
    Keep,
    Stop,
    Voice(&'static str),
    Midi(&'static [u8]),
}
pub struct Photo {
    pub at: u16,
    pub scene: u8,
}
pub struct Album {
    pub title: &'static str,
    pub photos: &'static [Photo],
}
pub struct Route {
    pub end: u16,
    pub name: &'static str,
    pub steps: &'static [(u16, [i16; 8], usize)],
}
pub struct Chapter {
    pub pc: u16,
    pub hidden: bool,
    pub after_clear: bool,
    pub chapter: &'static str,
}
pub fn chapter_name(start: usize) -> &'static str {
    CHAPTERS
        .binary_search_by_key(&(start as u16), |c| c.pc)
        .ok()
        .map_or("", |i| CHAPTERS[i].chapter)
}
// id, speaker, UTF-8 dialogue. One record is copied, never a Rust reference
// into a cache entry that might be evicted during a rewind.
pub struct Line {
    pub next: u16,
    pub jump: u16,
    pub ms: u32,
    pub scene: u8,
    pub transition: u8,
    id_end: usize,
    body: usize,
    end: usize,
    bytes: [u8; MAX_RECORD],
}
impl Line {
    pub const EMPTY: Self = Self {
        next: NONE,
        jump: NONE,
        ms: 1,
        scene: COVER,
        transition: 0,
        id_end: 0,
        body: 0,
        end: 0,
        bytes: [0; MAX_RECORD],
    };
    pub fn load(&mut self, b: &[u8]) -> kern::Result<()> {
        if b.len() < 11 || b.len() - 10 > MAX_RECORD {
            return Err(-22);
        }
        let id = b[8] as usize;
        let body = id + b[9] as usize;
        let data = core::str::from_utf8(&b[10..]).map_err(|_| -22)?;
        let u = |at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
        if !data.is_char_boundary(id)
            || !data.is_char_boundary(body)
            || body >= data.len()
            || b[6] as usize >= SCENES.len()
            || u(4) == 0
            || [u(0), u(2)]
                .iter()
                .any(|&i| i != NONE && i as usize >= COUNT)
        {
            return Err(-22);
        }
        self.bytes[..data.len()].copy_from_slice(data.as_bytes());
        self.id_end = id;
        self.body = body;
        self.end = data.len();
        self.next = u(0);
        self.jump = u(2);
        self.ms = u(4) as u32;
        self.scene = b[6];
        self.transition = b[7];
        Ok(())
    }
    pub fn text(&self) -> &str {
        core::str::from_utf8(&self.bytes[self.body..self.end]).unwrap_or("")
    }
    pub fn speaker(&self) -> &str {
        core::str::from_utf8(&self.bytes[self.id_end..self.body]).unwrap_or("")
    }
    pub fn id(&self) -> &[u8] {
        &self.bytes[..self.id_end]
    }
}
#[derive(Copy, Clone, Default)]
pub struct Brief(pub [u8; 32]);
impl Brief {
    pub fn from(s: &str) -> Self {
        let mut b = Self::default();
        let s = s.split('\n').next().unwrap_or("");
        let n = s.char_indices().nth(8).map_or(s.len(), |(i, _)| i);
        b.0[..n].copy_from_slice(&s.as_bytes()[..n]);
        b
    }
    pub fn text(&self) -> &str {
        core::str::from_utf8(&self.0)
            .unwrap_or("")
            .trim_end_matches('\0')
    }
}
pub struct Choice {
    pub label: &'static str,
    pub when: Option<(usize, u8, i16)>,
    pub changes: &'static [(usize, bool, i16)],
    pub to: u16,
}
include!("../build/story.rs");

pub const NONE: u16 = u16::MAX;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub pc: u16,
    pub offset: u16,
    pub vars: [i16; 8],
}
impl Point {
    pub const EMPTY: Self = Self {
        pc: NONE,
        offset: 0,
        vars: [0; 8],
    };
    pub const START: Self = Self {
        pc: ENTRY,
        offset: 0,
        vars: INITIAL,
    };
    pub fn valid(self) -> bool {
        if self.pc == NONE {
            return self == Self::EMPTY;
        }
        (self.pc as usize) < COUNT
            && (self.offset as usize) < MAX_RECORD
            && (!self.is_choice() || self.offset == 0)
    }
    pub fn options(self) -> &'static [Choice] {
        DECISIONS
            .binary_search_by_key(&self.pc, |item| item.0)
            .ok()
            .map_or(&[], |i| DECISIONS[i].1)
    }
    pub fn is_choice(self) -> bool {
        !self.options().is_empty()
    }
    pub fn sound(self) -> &'static Sound {
        SOUNDS
            .binary_search_by_key(&self.pc, |item| item.0)
            .ok()
            .map_or(&Sound::Keep, |i| &SOUNDS[i].1)
    }
    pub fn choices(self) -> impl Iterator<Item = &'static Choice> {
        self.options().iter().filter(move |c| match c.when {
            None => true,
            Some((i, op, b)) => {
                let a = self.vars[i];
                match op {
                    0 => a == b,
                    1 => a != b,
                    2 => a > b,
                    3 => a >= b,
                    4 => a < b,
                    _ => a <= b,
                }
            }
        })
    }
    pub fn branch(self, choice: &Choice) -> Self {
        let mut vars = self.vars;
        for &(i, add, x) in choice.changes {
            vars[i] = if add { vars[i].saturating_add(x) } else { x }
        }
        Self {
            pc: choice.to,
            offset: 0,
            vars,
        }
    }
}

pub const TEXT_WIDTH: u16 = 168;
pub const TEXT_HEIGHT: u16 = 164;
pub const TEXT_Y: i16 = 306;
pub const fn leading(size: u16) -> u16 {
    size + 5
}
// Borrow the visible lines only. A bookmark uses a UTF-8 byte boundary,
// independent of typewriter speed and how many glyphs fitted on previous pages.
#[derive(Clone, Copy)]
pub struct Page {
    pub lines: [(u16, u16); 9],
    pub count: u32,
    pub next: u16,
}
impl Page {
    pub const EMPTY: Self = Self {
        lines: [(0, 0); 9],
        count: 0,
        next: 0,
    };
    pub fn layout(point: Point, size: u16, text: &str) -> Self {
        let mut pg = Self::EMPTY;
        let mut consumed = point.offset as usize;

        for line in pg
            .lines
            .iter_mut()
            .take((TEXT_HEIGHT / leading(size)) as usize)
        {
            let rest = &text[consumed..];
            if rest.is_empty() {
                break;
            }
            let mut used = 0;
            let mut width = 0;
            let mut last = 0;
            let mut newline = false;
            for (i, c) in rest.char_indices() {
                if c == '\n' {
                    newline = true;
                    break;
                }
                let end = i + c.len_utf8();
                let w = text_width(&rest[i..end], size).unwrap_or(size as i32);
                if width + w > i32::from(TEXT_WIDTH) && i != 0 {
                    if last > 0
                        && ("，。！？；：、”’）》】…,.!?".contains(c)
                            || "“‘（《【".contains(rest[last..i].chars().next().unwrap()))
                    {
                        used = last
                    }
                    break;
                }
                last = i;
                used = end;
                width += w;
            }
            *line = (consumed as u16, (consumed + used) as u16);
            pg.count += rest[..used].chars().count() as u32;
            consumed += used + newline as usize;
        }
        pg.next = if consumed < text.len() {
            consumed as u16
        } else {
            0
        };
        pg
    }
}
