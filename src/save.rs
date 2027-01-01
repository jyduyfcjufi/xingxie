use crate::story::{Brief, Point, COMPATIBLE, COUNT, REV, ROUTES};
use kern::bridge;

// One atomic value for progress, configuration and read flags, delivered via
// the same stage.js protocol as Kern. Slot zero is the resume bookmark.
#[derive(Clone, Copy)]
pub struct Book {
    pub slots: [Point; SLOTS],
    pub notes: [Brief; SLOTS],
    pub speed: u8,
    pub font: u8,
    pub motion: u8,
    pub sound: bool,
    pub awake: bool,
    pub read_only: bool,
    pub hold: u8,
    pub pace: u8,
    pub guide: u16,
    pub cleared: bool,
    pub gallery_all: bool,
    pub read: [u8; 64],
    pub viewed: [u8; 64],
}
const PREFIX: &[u8] = b"stardust=";
pub const SLOTS: usize = 13;
const LEGACY: usize = 220;
const AFTER_SLOTS: usize = 8 + 20 * SLOTS;
const V3: usize = AFTER_SLOTS + 64 + 64 + 4 + 2;
const V4: usize = V3 + 4;
const LEN: usize = V4 + SLOTS * 32;
const HEX: &[u8] = b"0123456789abcdef";
fn checksum(bytes: &[u8]) -> u16 {
    let (mut a, mut b) = (0u16, 0u16);
    for &n in bytes {
        a = (a + n as u16) % 255;
        b = (b + a) % 255
    }
    (b << 8) | a
}
impl Book {
    pub const NEW: Self = Self {
        slots: [Point::EMPTY; SLOTS],
        notes: [Brief([0; 32]); SLOTS],
        speed: 32,
        font: 18,
        motion: 1,
        sound: true,
        hold: 0,
        awake: false,
        read_only: false,
        pace: 75,
        guide: 0,
        cleared: false,
        gallery_all: false,
        read: [0; 64],
        viewed: [0; 64],
    };
    pub fn size(&self) -> u16 {
        self.font as u16
    }
    pub fn seen(&self, pc: u16) -> bool {
        if pc >= 512 {
            return high(pc, false, false);
        }
        self.read[pc as usize / 8] & (1 << (pc % 8)) != 0
    }
    pub fn unlocked(&self, pc: u16) -> bool {
        if pc >= 512 {
            return high(pc, true, false);
        }
        self.viewed[pc as usize / 8] & (1 << (pc % 8)) != 0
    }
    pub fn unlock(&mut self, pc: u16) {
        if pc >= 512 {
            high(pc, true, true);
            return;
        }
        self.viewed[pc as usize / 8] |= 1 << (pc % 8)
    }
    pub fn mark(&mut self, pc: u16) {
        if pc >= 512 {
            high(pc, false, true);
            return;
        }
        self.read[pc as usize / 8] |= 1 << (pc % 8)
    }
    pub fn save(&self) -> bool {
        let mut buf = [0u8; LEN];
        buf[..4].copy_from_slice(&REV.to_le_bytes());
        buf[4..8].copy_from_slice(&[self.speed, self.font, self.motion, self.sound as u8]);
        for (slot, b) in self
            .slots
            .iter()
            .zip(buf[8..AFTER_SLOTS].chunks_exact_mut(20))
        {
            b[..2].copy_from_slice(&slot.pc.to_le_bytes());
            b[2..4].copy_from_slice(&slot.offset.to_le_bytes());
            for (v, word) in slot.vars.iter().zip(b[4..].chunks_exact_mut(2)) {
                word.copy_from_slice(&v.to_le_bytes())
            }
        }
        buf[AFTER_SLOTS..AFTER_SLOTS + 64].copy_from_slice(&self.read);
        buf[AFTER_SLOTS + 64..AFTER_SLOTS + 128].copy_from_slice(&self.viewed);
        buf[V3 - 6..V3 - 2].copy_from_slice(&[
            self.hold,
            self.pace,
            self.awake as u8,
            self.read_only as u8,
        ]);
        buf[V4 - 6..V4 - 4].copy_from_slice(&self.guide.to_le_bytes());
        buf[V4 - 4] = self.cleared as u8;
        buf[V4 - 3] = self.gallery_all as u8;
        for (note, bytes) in self
            .notes
            .iter()
            .zip(buf[V4 - 2..LEN - 2].chunks_exact_mut(32))
        {
            bytes.copy_from_slice(&note.0)
        }
        let sum = checksum(&buf[..LEN - 2]);
        buf[LEN - 2..].copy_from_slice(&sum.to_le_bytes());
        let mut out = [0u8; PREFIX.len() + LEN * 2];
        out[..PREFIX.len()].copy_from_slice(PREFIX);
        for (n, pair) in buf.iter().zip(out[PREFIX.len()..].chunks_exact_mut(2)) {
            pair[0] = HEX[(n >> 4) as usize];
            pair[1] = HEX[(n & 15) as usize];
        }
        flush_extra() && bridge::emit("save", &out).is_ok()
    }
    pub fn restore(data: &[u8]) -> Option<Self> {
        let line = data
            .split(|&b| b == b'\n')
            .find_map(|l| l.strip_prefix(PREFIX))?;
        let len = line.len() / 2;
        if line.len() % 2 != 0 || !matches!(len, LEN | LEGACY | V3 | V4) {
            return None;
        }
        let mut b = [0u8; LEN];
        let val = |x| HEX.iter().position(|&n| n == x).map(|n| n as u8);
        for (byte, pair) in b.iter_mut().zip(line.chunks_exact(2)) {
            *byte = val(pair[0])? * 16 + val(pair[1])?
        }
        let revision = u32::from_le_bytes(b[..4].try_into().ok()?);
        let end = if len == LEGACY { 88 } else { AFTER_SLOTS };
        let prefs = &b[end + 128..len - 2];
        if (revision != REV && !COMPATIBLE.contains(&revision))
            || b[len - 2..len] != checksum(&b[..len - 2]).to_le_bytes()
            || b[4] > if len >= V4 { 120 } else { 3 }
            || !matches!(b[5], 0 | 1 | 14..=28)
            || b[6] > 2
            || b[7] > 1
            || prefs[0] > 2
            || prefs[1] > if len >= V4 { 200 } else { 2 }
            || prefs.iter().skip(2).take(2).any(|&x| x > 1)
        {
            return None;
        }
        let mut book = Self {
            speed: if len >= V4 {
                b[4]
            } else {
                [84, 48, 25, 0][b[4] as usize]
            },
            font: match b[5] {
                0 => 20,
                1 => 22,
                v => v,
            },
            motion: b[6],
            sound: b[7] != 0,
            ..Self::NEW
        };
        for (slot, b) in book.slots.iter_mut().zip(b[8..end].chunks_exact(20)) {
            slot.pc = u16::from_le_bytes([b[0], b[1]]);
            slot.offset = u16::from_le_bytes([b[2], b[3]]);
            for (v, word) in slot.vars.iter_mut().zip(b[4..].chunks_exact(2)) {
                *v = i16::from_le_bytes([word[0], word[1]])
            }
            if !slot.valid() {
                return None;
            }
        }
        book.read.copy_from_slice(&b[end..end + 64]);
        book.viewed.copy_from_slice(&b[end + 64..end + 128]);
        book.hold = prefs[0];
        book.pace = if len >= V4 {
            prefs[1]
        } else {
            [45, 75, 120][prefs[1] as usize]
        };
        if len >= V4 {
            book.guide = u16::from_le_bytes([prefs[4], prefs[5]]);
            if book.guide as usize > ROUTES.len() {
                book.guide = 0
            }
            book.cleared = prefs[6] == 1;
            book.gallery_all = prefs[7] == 1;
        }
        if len >= V3 {
            book.awake = prefs[2] != 0;
            book.read_only = prefs[3] != 0
        }
        if len == LEN {
            for (note, bytes) in book
                .notes
                .iter_mut()
                .zip(b[V4 - 2..LEN - 2].chunks_exact(32))
            {
                note.0.copy_from_slice(bytes)
            }
        }
        Some(book)
    }
}

// Separate pages for the read/unlock flags above the legacy 512-node range.
// Only dirty pages are sent across the bridge, even for a 65k-line work.
const PAGES: usize = COUNT.div_ceil(512) - 1;
struct Extra {
    bytes: [[u8; 128]; PAGES],
    dirty: [bool; PAGES],
}
static EXTRA: kern::Single<Extra> = kern::Single::new(Extra {
    bytes: [[0; 128]; PAGES],
    dirty: [false; PAGES],
});
fn high(pc: u16, viewed: bool, set: bool) -> bool {
    let i = pc as usize / 512 - 1;
    EXTRA
        .with(|a| {
            let page = a.bytes.get_mut(i).ok_or(-22)?;
            let b = &mut page[64 * viewed as usize + pc as usize % 512 / 8];
            let mask = 1 << (pc % 8);
            if set && *b & mask == 0 {
                *b |= mask;
                a.dirty[i] = true
            }
            Ok(*b & mask != 0)
        })
        .unwrap_or(false)
}
fn flush_extra() -> bool {
    EXTRA
        .with(|a| {
            for (i, flag) in a.dirty.iter_mut().enumerate() {
                if !*flag {
                    continue;
                }
                let mut data = [0u8; 134];
                data[..4].copy_from_slice(&REV.to_le_bytes());
                data[4..132].copy_from_slice(&a.bytes[i]);
                let sum = checksum(&data[..132]);
                data[132..].copy_from_slice(&sum.to_le_bytes());
                let mut out = [0; 273];
                out[..5].copy_from_slice(&[b'x', b's', HEX[i >> 4], HEX[i & 15], b'=']);
                for (p, v) in out[5..].chunks_exact_mut(2).zip(data) {
                    p[0] = HEX[(v >> 4) as usize];
                    p[1] = HEX[(v & 15) as usize]
                }
                bridge::emit("save", &out)?;
                *flag = false
            }
            Ok(())
        })
        .is_ok()
}
pub fn restore_extra(bytes: &[u8]) {
    let _ = EXTRA.with(|a| {
        for line in bytes.split(|&c| c == b'\n') {
            if line.len() != 273 || !line.starts_with(b"xs") || line[4] != b'=' {
                continue;
            }
            let byte = |p: &[u8]| {
                let val = |c| HEX.iter().position(|&k| k == c).map(|n| n as u8);
                Some(val(p[0])? * 16 + val(p[1])?)
            };
            let Some(i) = byte(&line[2..4]) else { continue };
            let Some(page) = a.bytes.get_mut(i as usize) else {
                continue;
            };
            let mut data = [0; 134];
            let mut ok = true;
            for (b, pair) in data.iter_mut().zip(line[5..].chunks_exact(2)) {
                if let Some(n) = byte(pair) {
                    *b = n
                } else {
                    ok = false;
                    break;
                }
            }
            let rev = u32::from_le_bytes(data[..4].try_into().unwrap());
            if ok
                && (rev == REV || COMPATIBLE.contains(&rev))
                && data[132..] == checksum(&data[..132]).to_le_bytes()
            {
                page.copy_from_slice(&data[4..132])
            }
        }
        Ok(())
    });
}
