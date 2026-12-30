use crate::app::{App, Tick};
use crate::state::*;
use crate::views::topic;
use smooth_core::config::NoteSpeed;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    Drop,
    #[default]
    Said,
    Leave,
}

const MOST: usize = 5;
pub const SHORT: Duration = Duration::from_millis(3000);
const DROP: f32 = 380.0;
const LEAVE: f32 = 330.0;
const GAP: f32 = 220.0;

#[derive(Debug, Default)]
pub struct Line {
    waits: VecDeque<(Toast, Duration)>,
}
impl Line {
    pub fn len(&self) -> usize {
        self.waits.len()
    }
    fn add(&mut self, t: Toast, time: Duration) {
        if ours(&t) {
            self.waits.retain(|w| !ours(&w.0));
            self.waits.push_front((t, time));
        } else {
            self.waits.push_back((t, time));
        }
        if self.waits.len() > MOST {
            let at = self.waits.iter().position(|w| !ours(&w.0)).unwrap_or(0);
            self.waits.remove(at);
        }
    }
    fn next(&mut self) -> Option<(Toast, Duration)> {
        let (t, time) = self.waits.pop_front()?;
        Some((t, if self.waits.is_empty() { time } else { time.min(SHORT) }))
    }
    pub fn forget(&mut self, id: u32) {
        self.waits.retain(|w| w.0.note.id != id);
    }
    pub fn demo(&mut self, all: impl Iterator<Item = smooth_platform::notify::Note>) {
        all.for_each(|note| self.waits.push_back((Toast { note, until: Instant::now(), to: To::Sender }, SHORT)));
    }
    pub fn clear(&mut self) {
        self.waits.clear();
    }
}
fn ours(t: &Toast) -> bool {
    t.note.aumid.is_empty() && t.note.app == smooth_core::NAME
}

pub fn pace(s: NoteSpeed) -> f32 {
    match s {
        NoteSpeed::Fast => 0.8,
        NoteSpeed::Smooth => 1.0,
        NoteSpeed::Slow => 1.5,
    }
}

impl App {
    pub fn tell(&mut self, t: Toast) {
        self.dirty |= topic::NOTES;
        let time = t.until.saturating_duration_since(Instant::now());
        let busy = self.st.toast.as_ref().filter(|now| !(ours(now) && ours(&t)));
        if busy.is_none() && !self.waiting(Tick::Note) {
            return self.begin(t, time);
        }
        self.st.line.add(t, time);
        if self.st.note_step != Step::Leave && !self.st.note_held {
            let now = Instant::now();
            if let Some(t) = &mut self.st.toast {
                t.until = t.until.min(now + SHORT);
            }
        }
    }
    fn begin(&mut self, mut t: Toast, time: Duration) {
        t.until = Instant::now() + time;
        self.st.toast = Some(t);
        self.st.note_held = false;
        self.place_note();
        self.st.note_time = self.st.toast.as_ref().map_or(time, |t| t.until.saturating_duration_since(Instant::now()));
        let drops = !self.shown.notes.is_empty() && !self.motion.reduced;
        self.st.note_step = if drops { Step::Drop } else { Step::Said };
        self.cancel(Tick::Note);
        if drops {
            self.after(Tick::Note, self.paced(DROP));
        }
        self.dirty |= topic::NOTES;
    }
    fn paced(&self, ms: f32) -> u64 {
        (ms * pace(self.st.cfg.alerts.island_speed)) as u64
    }
    pub fn note_over(&mut self) {
        if self.st.toast.is_none() || self.st.note_step == Step::Leave {
            return;
        }
        self.dirty |= topic::NOTES;
        self.cancel(Tick::Note);
        if self.shown.notes.is_empty() || self.motion.reduced {
            return self.note_gone();
        }
        self.st.note_step = Step::Leave;
        self.after(Tick::Note, self.paced(LEAVE));
    }
    pub fn note_gone(&mut self) {
        self.cancel(Tick::Note);
        (self.st.toast, self.st.note_held, self.st.note_step) = (None, false, Step::Said);
        self.dirty |= topic::NOTES;
        if self.st.line.len() > 0 {
            let gap = if self.shown.notes.is_empty() || self.motion.reduced { 0 } else { self.paced(GAP) };
            self.after(Tick::Note, gap);
        }
    }
    pub fn note_tick(&mut self) {
        match (&self.st.toast, self.st.note_step) {
            (None, _) => {
                if let Some((t, time)) = self.st.line.next() {
                    self.begin(t, time);
                }
            }
            (Some(_), Step::Leave) => self.note_gone(),
            (Some(_), _) => {
                self.st.note_step = Step::Said;
                self.dirty |= topic::NOTES;
            }
        }
    }
    pub fn note_hold(&mut self, on: bool) {
        if std::mem::replace(&mut self.st.note_held, on) == on || self.st.note_step == Step::Leave {
            return;
        }
        let time = self.st.note_time;
        if let Some(t) = &mut self.st.toast {
            t.until = Instant::now() + if on { Duration::from_secs(600) } else { time.min(SHORT) };
            self.dirty |= topic::NOTES;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn toast(id: u32, app: &str) -> Toast {
        let note = smooth_platform::notify::Note { id, app: app.into(), aumid: if app == smooth_core::NAME { String::new() } else { app.into() }, title: id.to_string(), body: String::new(), at: 0, face: None, click: None, source: None, tray: None, asks: false };
        Toast { note, until: Instant::now(), to: To::Sender }
    }
    #[test]
    fn one_after_the_other_and_ours_first() {
        let long = Duration::from_secs(6);
        let mut l = Line::default();
        for (id, app) in [(1, "mail"), (2, "chat"), (0, smooth_core::NAME)] {
            l.add(toast(id, app), long);
        }
        let mut said = vec![];
        while let Some((t, time)) = l.next() {
            said.push((t.note.app, time));
        }
        assert_eq!(said, [(smooth_core::NAME.to_string(), SHORT), ("mail".into(), SHORT), ("chat".into(), long)], "the last one has all the time");
    }
    #[test]
    fn a_flood_leaves_the_newest() {
        let mut l = Line::default();
        l.add(toast(0, smooth_core::NAME), SHORT);
        (1..20).for_each(|i| l.add(toast(i, "chat"), SHORT));
        assert_eq!(l.len(), MOST);
        assert!(ours(&l.next().unwrap().0));
        assert_eq!(l.next().unwrap().0.note.id, 16);
        l.forget(17);
        assert_eq!(l.next().unwrap().0.note.id, 18);
        l.clear();
        assert!(l.next().is_none());
    }

    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn it_drops_grows_shrinks_and_flies_away() {
        crate::hidden::there(windows::core::w!("SmoothNotesTest"), || {
            use crate::{hidden, overlay::{Overlay, Shown}, render};
            let gfx = smooth_compose::Gfx::new().unwrap();
            let (m, motion) = (hidden::screen(), smooth_motion::Motion::default());
            let mut st = render::demo(false, None, None);
            (st.cfg.alerts.island, st.note_time) = (true, Duration::from_secs(2));
            let shown = Shown { notes: vec![m.id], ..Default::default() };
            let mut o = Overlay::new(&gfx, &st, &m).unwrap();
            let mut shots = 0;
            let mut film = |o: &mut Overlay, times: &[u64]| {
                for ms in times {
                    hidden::rest(Duration::from_millis(*ms), |now| o.tick(now));
                    hidden::picture(o.show, (m.w / 2 - 300, 0, 600, 130), &format!("note-{shots:02}"));
                    shots += 1;
                }
            };
            let note = st.notes[0].clone();
            st.toast = Some(Toast { note, until: Instant::now() + Duration::from_millis(2400), to: To::Sender });
            st.note_step = Step::Drop;
            o.refresh(&st, motion, &shown, topic::ALL).unwrap();
            film(&mut o, &[30, 50, 50, 60, 190]);
            let small = o.note.as_ref().unwrap().rect;
            st.note_step = Step::Said;
            o.refresh(&st, motion, &shown, topic::NOTES).unwrap();
            film(&mut o, &[40, 60, 80, 300, 700, 700]);
            let large = o.note.as_ref().unwrap().rect;
            st.note_step = Step::Leave;
            o.refresh(&st, motion, &shown, topic::NOTES).unwrap();
            film(&mut o, &[40, 60, 60, 170]);
            assert_eq!((small.w, small.w), (small.h, o.note.as_ref().unwrap().rect.w));
            assert!(large.w > 4.0 * small.w && (large.cx() - small.cx()).abs() < 1.0);
            st.toast = None;
            o.refresh(&st, motion, &shown, topic::NOTES).unwrap();
            assert!(o.note.is_none());
            film(&mut o, &[40, 50, 60, 200]);
            assert!(o.leaving.is_empty(), "nothing of it is left");
        });
    }
}
