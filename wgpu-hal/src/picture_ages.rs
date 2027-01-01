//! turbodot-wgpu change: which earlier frame each picture of a window holds.

// A build without a backend that draws into windows uses none of it.
#![allow(dead_code)]

/// How long ago each picture of a window's swapchain was presented.
///
/// Needed by an app that paints only what changed: a window has two or three
/// pictures that take turns, and the one it is given holds an older frame.
#[derive(Debug, Default)]
pub(crate) struct PictureAges {
    /// How many pictures were presented so far.
    presents: u64,
    /// For each picture: the count in `presents` its last present made; 0 for
    /// one whose pixels are unknown.
    presented_at: alloc::vec::Vec<u64>,
}

impl PictureAges {
    /// Hands out picture `index`: its pixels are unknown from here until it is
    /// presented.
    ///
    /// Returns its age, as [`crate::AcquiredSurfaceTexture::age`] has it.
    pub fn acquire(&mut self, index: usize) -> u32 {
        match self.presented_at.get_mut(index).map(core::mem::take) {
            None | Some(0) => 0,
            Some(at) => u32::try_from(self.presents - at + 1).unwrap_or(0),
        }
    }

    /// Notes that picture `index` was presented.
    ///
    /// WARNING: after a present that failed, call `forget` instead: the app
    /// counts that frame too.
    pub fn present(&mut self, index: usize) {
        if self.presented_at.len() <= index {
            self.presented_at.resize(index + 1, 0);
        }
        self.presents += 1;
        self.presented_at[index] = self.presents;
    }

    /// Makes the pixels of every picture unknown.
    pub fn forget(&mut self) {
        self.presented_at.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::PictureAges;

    #[test]
    fn a_picture_is_as_old_as_the_presents_since() {
        let mut ages = PictureAges::default();
        for index in [0, 1, 2] {
            assert_eq!(ages.acquire(index), 0, "never presented");
            ages.present(index);
        }
        assert_eq!(ages.acquire(0), 3);
        ages.present(0);
        assert_eq!(ages.acquire(2), 2);
        assert_eq!(ages.acquire(2), 0, "handed out, and not presented since");
        ages.present(2);
        assert_eq!(ages.acquire(2), 1, "presented last");
        ages.forget();
        assert_eq!(ages.acquire(0), 0);
    }
}
