//! One shared upload area. The page never needs an image-sized JS allocation.
//! Only the currently displayed line, two recent text blocks, and live Kern
//! texture handles survive a request. No references into evictable blocks escape.
use crate::story::*;
use kern::{bridge, graphics::Texture, Result, Single};
pub const WAIT: i32 = -11;
struct Transfer {
    id: u32,
    len: usize,
    used: usize,
    bytes: [u8; SCRATCH],
}
static IO: Single<Transfer> = Single::new(Transfer {
    id: 0,
    len: 0,
    used: 0,
    bytes: [0; SCRATCH],
});
struct Blocks {
    pc: [u16; 2],
    latest: usize,
    bytes: [[u8; BLOCK_SIZE]; 2],
}
static CACHE: Single<Blocks> = Single::new(Blocks {
    pc: [NONE; 2],
    latest: 0,
    bytes: [[0; BLOCK_SIZE]; 2],
});
pub fn reset() {
    let _ = IO.with(|io| {
        io.len = 0;
        io.used = 0;
        Ok(())
    });
}
pub fn busy() -> bool {
    IO.with(|io| Ok(io.len != 0)).unwrap_or(false)
}
pub fn waiting() -> bool {
    IO.with(|io| Ok(io.len > io.used)).unwrap_or(false)
}
pub fn feed(packet: &[u8]) -> Result<i32> {
    if packet.len() <= 8 {
        return Err(-22);
    }
    let id = u32::from_le_bytes(packet[0..4].try_into().unwrap());
    let offset = u32::from_le_bytes(packet[4..8].try_into().unwrap()) as usize;
    IO.with(|io| {
        let end = offset.saturating_add(packet.len() - 8);
        if id != io.id || offset != io.used || end > io.len {
            return Err(-22);
        }
        io.bytes[offset..end].copy_from_slice(&packet[8..]);
        io.used = end;
        Ok(0)
    })
}
fn resource<T>(id: u32, len: usize, consume: impl FnOnce(&[u8]) -> Result<T>) -> Result<T> {
    IO.with(|io| {
        if len == 0 || len > SCRATCH {
            return Err(-22);
        }
        if io.len == 0 {
            let mut req = [0u8; 8];
            req[..4].copy_from_slice(&id.to_le_bytes());
            req[4..].copy_from_slice(&(len as u32).to_le_bytes());
            bridge::emit("need", &req)?;
            io.id = id;
            io.len = len;
            io.used = 0;
        }
        if io.used != io.len {
            return Err(WAIT);
        }
        if id != io.id || len != io.len {
            return Err(-22);
        }
        io.len = 0;
        io.used = 0;
        consume(&io.bytes[..len])
    })
}
pub fn texture(id: u32, w: u16, h: u16) -> Result<Texture> {
    let area = w as usize * h as usize;
    if id == 254 {
        resource(id, area, |b| Texture::a8(w, h, b))
    } else {
        resource(id, area + 1024, |b| Texture::index8(w, h, b))
    }
}
fn word(b: &[u8], at: usize) -> usize {
    u16::from_le_bytes([b[at], b[at + 1]]) as usize
}
pub fn read(pc: u16, line: &mut Line) -> Result<()> {
    if pc as usize >= COUNT {
        return Err(-22);
    }
    let idx = BLOCKS.partition_point(|&(start, _)| start <= pc) - 1;
    let (start, len) = BLOCKS[idx];
    let len = len as usize;
    let count = BLOCKS.get(idx + 1).map_or(COUNT, |e| e.0 as usize) - start as usize;
    CACHE.with(|cache| {
        let slot = if let Some(slot) = cache.pc.iter().position(|&n| n == start) {
            slot
        } else {
            let slot = cache.latest ^ 1;
            resource(512 + idx as u32, len, |bytes| {
                if len < 12 + 2 * count
                    || &bytes[..4] != b"XSB1"
                    || word(bytes, 4) != start as usize
                    || word(bytes, 6) != count
                {
                    return Err(-22);
                }
                let sum = bytes[12..]
                    .iter()
                    .fold(0u32, |s, &v| s.wrapping_mul(31).wrapping_add(v as u32));
                if bytes[8..12] != sum.to_le_bytes() {
                    return Err(-22);
                }
                cache.bytes[slot][..len].copy_from_slice(bytes);
                cache.pc[slot] = start;
                Ok(())
            })?;
            slot
        };
        cache.latest = slot;
        let b = &cache.bytes[slot][..len];
        let n = (pc - start) as usize;
        let at = 12 + 2 * n;
        let end = if n + 1 == count { len } else { word(b, at + 2) };
        line.load(b.get(word(b, at)..end).ok_or(-22)?)?;
        if n + 3 == count && line.next == pc + 1 {
            if let Some(&(first, bytes)) = BLOCKS.get(idx + 1) {
                if !cache.pc.contains(&first) {
                    let mut hint = [0; 8];
                    hint[..4].copy_from_slice(&(513 + idx as u32).to_le_bytes());
                    hint[4..].copy_from_slice(&(bytes as u32).to_le_bytes());
                    let _ = bridge::emit("hint", &hint);
                }
            }
        }
        Ok(())
    })
}
