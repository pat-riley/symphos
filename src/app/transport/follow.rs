//! Follow durations start on the actual launch boundary. An automatic action
//! already has a musical deadline, so it must not quantize a second time.
use super::*;
use crate::scenes::launch::{Follow, Step};
use std::hash::{BuildHasher, RandomState};

pub(super) struct Timer {
    pub(super) clip: Option<u64>,
    row: usize,
    pub(super) due: f64,
    recipe: Follow,
}
impl Transport {
    pub(crate) fn arm_clip(&mut self, grid: &Launcher, slot: usize) {
        self.follows.retain(|timer| {
            timer
                .clip
                .is_some_and(|id| grid.slot_of(id).is_some_and(|s| col(s) != col(slot)))
        });
        if let Some(clip) = grid.at_slot(slot)
            && let Some(f) = clip.launch.follow
        {
            self.arm(Some(clip.id), row(slot), f);
        }
    }
    pub(crate) fn arm_row(&mut self, grid: &Launcher, row: usize) {
        if let Some(f) = grid.master_row(row).and_then(|r| r.follow) {
            self.follows.clear();
            self.arm(None, row, f);
        }
    }
    fn arm(&mut self, clip: Option<u64>, row: usize, recipe: Follow) {
        self.follows.push(Timer {
            clip,
            row,
            recipe,
            due: self.anchor.unwrap_or(self.ticks) + recipe.ticks(self.meter) as f64,
        });
    }
}
impl Timer {
    fn destination(&self, g: &Launcher, random: u64) -> Option<StepResult> {
        let col = if let Some(id) = self.clip {
            if !g.playing(id) || g.clip(id)?.launch.follow != Some(self.recipe) {
                return None;
            }
            Some(col(g.slot_of(id)?))
        } else {
            if g.master_row(self.row)?.follow != Some(self.recipe) {
                return None;
            }
            None
        };
        let step = if random % 100 < u64::from(self.recipe.chance) {
            self.recipe.a
        } else {
            self.recipe.b
        };
        let mut rows = (0..g.display_rows()).filter(|&r| match col {
            Some(c) => g.at_slot(cell(c, r)).is_some(),
            None => {
                g.master_row(r).is_some()
                    || (0..g.tracks.len()).any(|c| g.at_slot(cell(c, r)).is_some())
            }
        });
        let dest = match step {
            Step::Hold => return None,
            Step::Stop => None,
            Step::Repeat => Some(self.row),
            Step::Next => Some(
                rows.clone()
                    .find(|&r| r > self.row)
                    .or_else(|| rows.next())?,
            ),
            Step::Previous => Some(
                rows.clone()
                    .rfind(|&r| r < self.row)
                    .or_else(|| rows.next_back())?,
            ),
            Step::First => Some(rows.next()?),
            Step::Last => Some(rows.next_back()?),
            Step::Jump => Some(
                usize::from(self.recipe.jump)
                    .checked_sub(1)
                    .filter(|&r| r < g.display_rows())?,
            ),
            Step::Random | Step::Other => {
                let mut options = rows.filter(|&r| step == Step::Random || r != self.row);
                let n = options.clone().count();
                Some(options.nth(((random >> 16) as usize).checked_rem(n)?)?)
            }
        };
        Some(StepResult { column: col, dest })
    }
}
struct StepResult {
    column: Option<usize>,
    dest: Option<usize>,
}
impl SymphosApp {
    pub(super) fn advance_follows(&mut self) {
        let t = &mut self.studio.transport;
        if !t.running || !t.follows.iter().any(|f| f.due <= t.ticks) {
            return;
        }
        let Some(grid) = &self.scenes.launcher else {
            return;
        };
        let mut ready = vec![];
        t.follows.retain(|f| {
            if f.due > t.ticks {
                return true;
            }
            if let Some(step) = f.destination(grid, RandomState::new().hash_one(f.row)) {
                ready.push((step, f.due));
            }
            false
        });
        if ready.is_empty() {
            return;
        }
        self.sync_playing_clips();
        let start = Instant::now();
        for (step, due) in ready {
            self.studio.transport.anchor = Some(due);
            match (step.column, step.dest) {
                (None, Some(r)) => self.launch_clips(None, r),
                (Some(c), Some(r))
                    if self
                        .scenes
                        .launcher
                        .as_ref()
                        .unwrap()
                        .at_slot(cell(c, r))
                        .is_some() =>
                {
                    self.launch_slot(cell(c, r), false, start);
                }
                (column, _) => {
                    for (i, track) in self
                        .scenes
                        .launcher
                        .as_mut()
                        .unwrap()
                        .tracks
                        .iter_mut()
                        .enumerate()
                    {
                        if column.is_none_or(|c| c == i) {
                            track.playing = None;
                            track.blank = true;
                        }
                    }
                }
            }
            self.studio.transport.anchor = None;
        }
        self.ensure_mix_layers();
    }
}
