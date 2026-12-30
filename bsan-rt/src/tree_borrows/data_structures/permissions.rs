#![allow(unused)]
use core::iter::Map;
use core::slice::Iter;
use core::{mem, ops};

use smallvec::SmallVec;

use crate::helpers::Size;
use crate::tree_borrows::perms::Permission;

/// The number of bits reserved to store a [`Permission`].
const PERM_BITS: u64 = 8;

/// The maximum offset that can be represented,
/// which is far beyond the maximum size of an
/// allocation for any of the targets that we
/// support. Theoretically, Rust can emit code
/// to handle allocations larger than this size,
/// but it will not be supported by the underlying
/// operating system, so the program will be invalid.
const MAX_OFFSET: u64 = u64::MAX >> PERM_BITS;

/// A permission for a range within the allocation.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct PermChunk(u64);

impl PermChunk {
    fn permission(&self) -> &Permission {
        // We store the permission into the least
        // significant byte of the chunk.
        unsafe { mem::transmute::<&u64, &Permission>(&self.0) }
    }

    fn permission_mut(&mut self) -> &mut Permission {
        // We store the permission into the least
        // significant byte of the chunk.
        unsafe { mem::transmute::<&mut u64, &mut Permission>(&mut self.0) }
    }

    fn offset(self) -> u64 {
        self.0 >> PERM_BITS
    }

    fn new(perm: Permission, offset: u64) -> Self {
        Self((offset << PERM_BITS) | (perm as u64))
    }
}

#[derive(Clone, Debug)]
pub struct Permissions(SmallVec<[PermChunk; 2]>);

impl Permissions {
    pub fn new(size: Size, init: Permission) -> Self {
        let mut perms = Self(SmallVec::default());
        perms.push(Size::ZERO, size, init);
        perms
    }

    fn push(&mut self, start: Size, end: Size, perm: Permission) {
        if start == end {
            return;
        }
        let end = PermChunk::new(perm, end.bytes());
        if let Some(chunk) = self.0.last_mut()
            && *chunk.permission() == perm
        {
            *chunk = end
        } else {
            self.0.push(end);
        }
    }

    fn find_offset(&self, offset: u64) -> usize {
        self.0.partition_point(|chunk: &PermChunk| chunk.offset() < offset)
    }

    fn iter_from(&self, idx: usize) -> impl Iterator<Item = (ops::Range<u64>, &Permission)> {
        let mut start = match idx {
            0 => 0,
            i => self.0[i - 1].offset(),
        };
        self.0.iter().map(move |chunk| {
            let range = start..chunk.offset();
            start = range.end;
            (range, chunk.permission())
        })
    }

    fn iter_mut_from(
        &mut self,
        idx: usize,
    ) -> impl Iterator<Item = (ops::Range<u64>, &mut Permission)> {
        let mut start = match idx {
            0 => 0,
            i => self.0[i - 1].offset(),
        };
        self.0.iter_mut().map(move |chunk| {
            let range = start..chunk.offset();
            start = range.end;
            (range, chunk.permission_mut())
        })
    }

    pub fn iter_mut_all(&mut self) -> impl Iterator<Item = (ops::Range<u64>, &mut Permission)> {
        self.iter_mut_from(0)
    }

    pub fn iter_all(&mut self) -> impl Iterator<Item = (ops::Range<u64>, &Permission)> {
        self.iter_from(0)
    }

    pub fn iter_mut(
        &mut self,
        offset: Size,
        len: Size,
    ) -> impl Iterator<Item = (ops::Range<u64>, &mut Permission)> {
        let offset = offset.bytes();
        let len = len.bytes();
        let first_idx = if len == 0 {
            // Start beyond the end, yielding an empty iterator.
            self.0.len()
        } else {
            self.find_offset(offset)
        };
        let end = offset + len;
        self.iter_mut_from(first_idx).take_while(move |(r, _)| r.start < end)
    }

    pub fn iter(
        &self,
        offset: Size,
        len: Size,
    ) -> impl Iterator<Item = (ops::Range<u64>, &Permission)> {
        let offset = offset.bytes();
        let len = len.bytes();
        let first_idx = if len == 0 {
            // Start beyond the end, yielding an empty iterator.
            self.0.len()
        } else {
            self.find_offset(offset)
        };
        let end = offset + len;
        self.iter_from(first_idx).take_while(move |(r, _)| r.start < end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reversible() {
        let widths = [0, 1, 0xF, 0xFF, MAX_OFFSET];
        for perm in Permission::ALL {
            for width in widths {
                let combined = PermChunk::new(perm, width);
                assert_eq!(*combined.permission(), perm);
                assert_eq!(combined.offset(), width);
            }
        }
    }
}
