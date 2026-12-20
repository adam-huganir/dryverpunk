//! Reads and writes of the game's memory through `ReadProcessMemory`/`WriteProcessMemory` on our
//! own process, so a stale or bad pointer fails the call instead of crashing the game.

use std::ffi::c_void;

use windows::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows::Win32::System::Threading::GetCurrentProcess;

/// Fill `buf` from `addr`; false if any of it is unreadable.
pub fn read(addr: usize, buf: &mut [u8]) -> bool {
    let mut done = 0usize;
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            addr as *const c_void,
            buf.as_mut_ptr().cast(),
            buf.len(),
            Some(&mut done),
        )
    };
    ok.is_ok() && done == buf.len()
}

/// Write `bytes` at `addr`; false if any of it failed.
pub fn write(addr: usize, bytes: &[u8]) -> bool {
    let mut done = 0usize;
    let ok = unsafe {
        WriteProcessMemory(
            GetCurrentProcess(),
            addr as *const c_void,
            bytes.as_ptr().cast(),
            bytes.len(),
            Some(&mut done),
        )
    };
    ok.is_ok() && done == bytes.len()
}

/// A plausible heap pointer: user-space, 8-aligned, and the first 8 bytes behind it read.
pub fn looks_like_pointer(v: usize) -> bool {
    (0x1_0000..0x7FFF_0000_0000).contains(&v) && v.is_multiple_of(8) && read(v, &mut [0u8; 8])
}

/// The f32 at `addr`, NaN if unreadable.
pub fn f32_at(addr: usize) -> f32 {
    let mut b = [0u8; 4];
    if read(addr, &mut b) {
        f32::from_le_bytes(b)
    } else {
        f32::NAN
    }
}

/// The pointer at `addr`, if readable and plausible ([`looks_like_pointer`]).
pub fn ptr_at(addr: usize) -> Option<usize> {
    let mut b = [0u8; 8];
    let p = usize::from_le_bytes(read(addr, &mut b).then_some(b)?);
    looks_like_pointer(p).then_some(p)
}

pub fn u8_at(addr: usize) -> Option<u8> {
    let mut b = [0u8; 1];
    read(addr, &mut b).then_some(b[0])
}

pub fn u32_at(addr: usize) -> Option<u32> {
    let mut b = [0u8; 4];
    read(addr, &mut b).then_some(u32::from_le_bytes(b))
}

pub fn i32_at(addr: usize) -> Option<i32> {
    let mut b = [0u8; 4];
    read(addr, &mut b).then_some(i32::from_le_bytes(b))
}

pub fn u64_at(addr: usize) -> Option<u64> {
    let mut b = [0u8; 8];
    read(addr, &mut b).then_some(u64::from_le_bytes(b))
}

/// Follow every offset in `path` from `root` as a pointer: the block it ends at.
pub fn block(root: usize, path: &[usize]) -> Option<usize> {
    path.iter()
        .try_fold(root, |addr, &offset| ptr_at(addr + offset))
}

/// Follow `path` from `root`: each step reads a pointer at that offset of the current block,
/// except the last, which is the offset within the final block.
pub fn resolve(root: usize, path: &[usize]) -> Option<usize> {
    match path.split_last() {
        Some((&last, blocks)) => Some(block(root, blocks)? + last),
        None => Some(root),
    }
}

/// One f32 of the game's, on one object (a car), with a value of ours written over it and the
/// game's kept to put back: the air drag and the neutral brake on the player's car
/// (`game::resistance`). `locate` finds the place on an object, or `None` once the object is gone
/// (its physics no longer point back at it), so nothing is written to a car that has despawned.
/// The game's value goes back only where ours still is: a value something else wrote since is
/// left alone.
pub struct Overwrite {
    locate: fn(usize) -> Option<usize>,
    /// The object, the game's value and ours.
    set: Option<(usize, f32, f32)>,
}

impl Overwrite {
    pub const fn new(locate: fn(usize) -> Option<usize>) -> Self {
        Self { locate, set: None }
    }

    /// Ours on `object`, the game's value put back on another first. `ours` gets the value there
    /// and says what to write over it, or `None` to leave it; it isn't asked while ours is still
    /// there. Returns the game's value while ours is on.
    pub fn write(&mut self, object: usize, ours: impl FnOnce(f32) -> Option<f32>) -> Option<f32> {
        if self.set.is_some_and(|(on, ..)| on != object) {
            self.restore();
        }
        let at = (self.locate)(object)?;
        let value = f32_at(at);
        if let Some((_, game, set)) = self.set
            && value == set
        {
            return Some(game);
        }
        if let Some(new) = ours(value)
            && write(at, &new.to_le_bytes())
        {
            self.set = Some((object, value, new));
        }
        self.game()
    }

    /// Put the game's value back, if ours is on.
    pub fn restore(&mut self) {
        if let Some((object, game, ours)) = self.set.take()
            && let Some(at) = (self.locate)(object).filter(|&at| f32_at(at) == ours)
        {
            write(at, &game.to_le_bytes());
        }
    }

    /// The game's value while ours is on.
    pub fn game(&self) -> Option<f32> {
        self.set.map(|(_, game, _)| game)
    }
}
