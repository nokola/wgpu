//! turbodot-wgpu change: which part of a window's back buffer a present writes.
//!
//! Needed because a frame is drawn into a renderbuffer and copied to the window
//! at the present, all of it: 4 to 5 ms of an Adreno 330 in each frame, whatever
//! changed. A back buffer shows an earlier frame, so the part that changed
//! since then is enough.
//!
//! One rectangle around all that changed: Android's own UI names one
//! (`EglManager::damageFrame`), so that is what drivers are tried with.
//!
//! No EGL here, so tests check it as numbers.

use arrayvec::ArrayVec;
use wgt::Rect;

/// How many presented frames are kept. A window has two to four buffers that
/// take turns, so the oldest shows the frame three or four presents ago.
const FRAMES_KEPT: usize = 3;

/// Where the frames presented last differ from the one before each, the newest
/// first. `None`: nobody said, so everywhere.
///
/// Rectangles are in pixels from the window's upper left corner.
#[derive(Debug, Default)]
pub(super) struct WindowDamage {
    frames: ArrayVec<Option<Rect<u32>>, FRAMES_KEPT>,
}

impl WindowDamage {
    /// The part to write so that a back buffer shows the frame being presented,
    /// in which `damage` changed.
    ///
    /// `age`: how many presents ago the buffer was shown, as
    /// `EGL_BUFFER_AGE_KHR` says; 0 when nobody knows.
    ///
    /// Gotcha: every pixel of the part must be written. EGL keeps what lies
    /// outside of it, and may leave anything inside.
    ///
    /// Returns `None` when all of the window, `width` by `height`, is to be
    /// written: an unknown or too old buffer, a frame since then that did not
    /// say what changed, the first frame, or more than half of the window. A
    /// write of everything loads nothing of what was there.
    pub fn part_to_write(
        &self,
        age: i32,
        damage: &[Rect<u32>],
        (width, height): (u32, u32),
    ) -> Option<Rect<u32>> {
        let frames_between = usize::try_from(age).ok()?.checked_sub(1)?;
        if self.frames.is_empty() {
            return None;
        }
        let mut part = around_all(damage)?;
        for frame in self.frames.get(..frames_between)? {
            part = around(part, (*frame)?);
        }
        let area = |w: u32, h: u32| u64::from(w) * u64::from(h);
        (area(part.w, part.h) * 2 <= area(width, height)).then_some(part)
    }

    /// Notes that a frame was presented in which `damage` changed; empty for
    /// everything, as in `Queue::present`.
    pub fn present(&mut self, damage: &[Rect<u32>]) {
        self.frames.truncate(FRAMES_KEPT - 1);
        self.frames.insert(0, around_all(damage));
    }

    /// Nobody knows any more what the window's buffers show.
    pub fn forget(&mut self) {
        self.frames.clear();
    }
}

/// `None` for no rectangle.
fn around_all(rects: &[Rect<u32>]) -> Option<Rect<u32>> {
    rects.iter().copied().reduce(around)
}

fn around(a: Rect<u32>, b: Rect<u32>) -> Rect<u32> {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect {
        x,
        y,
        w: (a.x + a.w).max(b.x + b.w) - x,
        h: (a.y + a.h).max(b.y + b.h) - y,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (u32, u32) = (100, 100);

    fn rect(x: u32, y: u32, w: u32, h: u32) -> Rect<u32> {
        Rect { x, y, w, h }
    }

    #[test]
    fn a_buffer_gets_what_changed_since_it_was_shown() {
        let [a, b, c, d] = [0, 20, 40, 60].map(|x| rect(x, x / 2, 10, 10));
        let mut window = WindowDamage::default();
        for damage in [a, b, c] {
            window.present(&[damage]);
        }
        let of_age = |age| window.part_to_write(age, &[d], SIZE);
        assert_eq!(of_age(0), None, "nobody knows");
        assert_eq!(of_age(1), Some(d));
        assert_eq!(of_age(2), Some(rect(40, 20, 30, 20)));
        assert_eq!(of_age(3), Some(rect(20, 10, 50, 30)));
        assert_eq!(of_age(4), Some(rect(0, 0, 70, 40)));
        assert_eq!(of_age(5), None, "older than what is kept");
        assert_eq!(of_age(-1), None);
        assert_eq!(
            window.part_to_write(1, &[d, a, b], SIZE),
            Some(rect(0, 0, 70, 40)),
            "one around all"
        );
    }

    #[test]
    fn a_frame_that_did_not_say_what_changed_changed_everything() {
        let a = rect(0, 0, 10, 10);
        let mut window = WindowDamage::default();
        window.present(&[]);
        window.present(&[a]);
        assert_eq!(window.part_to_write(2, &[a], SIZE), Some(a));
        assert_eq!(window.part_to_write(3, &[a], SIZE), None);
        assert_eq!(window.part_to_write(1, &[], SIZE), None);
    }

    #[test]
    fn the_first_frame_is_written_whole() {
        let a = rect(0, 0, 10, 10);
        let mut window = WindowDamage::default();
        assert_eq!(window.part_to_write(1, &[a], SIZE), None, "of a new size");
        window.present(&[a]);
        assert_eq!(window.part_to_write(1, &[a], SIZE), Some(a));
        window.forget();
        assert_eq!(window.part_to_write(1, &[a], SIZE), None);
    }

    #[test]
    fn more_than_half_of_the_window_is_all_of_it() {
        let mut window = WindowDamage::default();
        window.present(&[]);
        let half = rect(0, 0, 100, 50);
        assert_eq!(window.part_to_write(1, &[half], SIZE), Some(half));
        assert_eq!(window.part_to_write(1, &[rect(0, 0, 100, 51)], SIZE), None);
    }
}
