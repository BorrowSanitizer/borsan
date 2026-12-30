#![allow(unused)]
use core::mem;

use smallvec::SmallVec;

use crate::tree_borrows::perms::Permission;

/// The number of bits reserved to store a [`Permission`], 
/// which is `repr(u8)`.
const PERM_BITS: u32 = 8;

/// The maximum number of significant bits that can be
/// represented in a single chunk of a range. 
const MAX_WIDTH: u64 = u64::MAX >> PERM_BITS;

/// A permission for a range within the allocation.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Chunk(u64);

impl Chunk {
    fn permission(self) -> Permission {
        // Implicit truncation.
        let perm: u8 = self.0 as u8;
        unsafe { mem::transmute::<u8, Permission>(perm) }
    }

    fn width(self) -> u64 {
        self.0 >> PERM_BITS
    }

    fn new(perm: Permission, width: u64) -> Self {
        Self((width << PERM_BITS) | (perm as u64))
    }
}

struct Permissions(SmallVec<[Chunk; 1]>);



#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reversible() {
        let widths = [0, 1, 0xF, 0xFF, MAX_WIDTH];
        for perm in Permission::ALL {
            for width in widths {
                let combined = Chunk::new(perm, width);
                assert_eq!(combined.permission(), perm);
                assert_eq!(combined.width(), width);
            }
        }
    }
}
