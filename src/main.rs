#![no_std]
mod save;
mod stage;
mod story;
mod stream;
mod transition;
mod ui;
use kern::{
    audio, bridge, debug,
    input::{self, Event, Phase, Touch},
    tilt::Tilt,
    Result, Single, View,
};
use save::Book;
use stage::Art;
use story::*;
use ui::{Action, Mode};

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    debug::panic(info)
}

const HISTORY: usize = 24;
const STILL: u32 = 6500;
struct App {
    view: View,
    art: Art,
    transition: transition::Transition,
    pending_back: bool,
    book: Book,
    point: Point,
    line: Line,
    pending: Option<Point>,
    pending_full: bool,
    speaker_width: u16,
    notes: [(Brief, Brief); HISTORY],
    save_due: bool,

    page: Page,
    active: bool,
    mode: Mode,
    history: [Point; HISTORY],
    len: usize,
    scroll: usize,
    time: u32,
    hold_ms: u32,
    held: bool,
    dragged: bool,
    last_right: Option<u32>,
    secret: u8,
    secret_at: u32,
    slider: bool,
    variant: usize,
    art_clean: bool,
    rewind: bool,
    awake: bool,
    pan: i16,
    origin: i16,

    reveal: u32,
    wait: u32,
    auto: bool,
    skip: bool,
    toast: &'static str,
    toast_ms: u32,
    press: Option<(i32, i32)>,
    fingers: u8,
    dual: bool,
    tilt: Tilt,
    sensing: bool,
    interval: u32,
    playing: bool,
    voice: bool,
}
static APP: Single<Option<App>> = Single::new(None);
static RESTORED: Single<Book> = Single::new(Book::NEW);

impl App {
    fn new(view: View, book: Book) -> Self {
        Self {
            view,
            art: Art::new(),
            transition: Default::default(),
            pending_back: false,
            book,
            point: Point::START,
            line: Line::EMPTY,
            pending: None,
            pending_full: false,
            speaker_width: 0,
            notes: [(Brief([0; 32]), Brief([0; 32])); HISTORY],
            save_due: false,
            page: Page::EMPTY,
            active: false,
            mode: Mode::Title,
            history: [Point::EMPTY; HISTORY],
            len: 0,
            scroll: 0,
            time: 0,
            hold_ms: 0,
            held: false,
            dragged: false,
            last_right: None,
            secret: 0,
            secret_at: 0,
            slider: false,
            variant: 0,
            art_clean: false,
            rewind: false,
            awake: false,
            pan: 0,
            origin: 0,
            reveal: 0,
            wait: 0,
            auto: false,
            skip: false,
            toast: "",
            toast_ms: 0,
            press: None,
            fingers: 0,
            dual: false,
            tilt: Tilt::new(),
            sensing: false,
            interval: u32::MAX,
            playing: false,
            voice: false,
        }
    }
    fn notify(&mut self, msg: &'static str) {
        self.toast = msg;
        self.toast_ms = 1350
    }
    fn persist(&mut self) {
        self.save_due = false;
        if !self.book.save() {
            self.notify("写入请求失败")
        }
    }
    fn stop(&mut self) {
        if self.playing {
            let _ = audio::stop();
        }
        self.playing = false;
        self.voice = false
    }
    fn sound(&mut self) {
        let cue = self.point.sound();
        if self.voice || !matches!(cue, Sound::Keep) || self.skip || !self.book.sound {
            self.stop()
        }
        if !self.book.sound || self.skip {
            return;
        }
        let ok = match cue {
            Sound::Voice(file) => {
                self.voice = true;
                audio::play_recording(file, 0).is_ok()
            }
            Sound::Midi(midi) => audio::play_midi(midi).is_ok(),
            _ => return,
        };
        self.playing = ok;
        if !ok {
            self.voice = false;
            self.notify("音频不可用")
        }
    }
    fn guide(&self) -> Option<&'static Route> {
        ROUTES.get(self.book.guide.wrapping_sub(1) as usize)
    }
    fn suggested(&self) -> Option<usize> {
        self.guide()?
            .steps
            .iter()
            .find(|s| s.0 == self.point.pc && s.1 == self.point.vars)
            .map(|s| s.2)
    }
    fn shown_chapter(&self, n: &Chapter) -> bool {
        !n.chapter.is_empty() && !n.hidden && (!n.after_clear || self.book.cleared)
    }
    fn photos(&self, i: usize) -> impl Iterator<Item = &'static Photo> + '_ {
        ALBUMS[i]
            .photos
            .iter()
            .filter(|p| self.book.gallery_all || self.book.unlocked(p.at))
    }
    fn chapter(&self) -> (usize, usize) {
        let pc = self.point.pc as usize;
        let pos = CHAPTERS.partition_point(|ch| ch.pc as usize <= pc);
        let from = if pos == 0 {
            0
        } else {
            CHAPTERS[pos - 1].pc as usize
        };
        let to = CHAPTERS.get(pos).map_or(COUNT, |ch| ch.pc as usize);
        (from, to)
    }
    fn scene(&self) -> u8 {
        if let Mode::Gallery(i) = self.mode {
            self.photos(i).nth(self.variant).map_or(COVER, |p| p.scene)
        } else if self.active {
            self.line.scene
        } else {
            COVER
        }
    }
    fn enter(&mut self, point: Point) {
        self.pending = Some(point);
        self.pending_full = false
    }
    fn load_point(&mut self, mut point: Point) -> Result<()> {
        stream::read(point.pc, &mut self.line)?;
        let body = self.line.text();
        let at = point.offset as usize;
        if at >= body.len() || !body.is_char_boundary(at) {
            point.offset = 0
        }
        self.pending = None;
        self.speaker_width = if self.line.speaker().is_empty() {
            0
        } else {
            kern::graphics::text_width(self.line.speaker(), 16)?.clamp(1, 144) as u16
        };
        self.pan = 0;
        self.point = point;
        self.active = true;
        self.mode = Mode::Play;
        self.time = 0;
        self.wait = 0;
        self.page = Page::layout(point, self.book.size(), self.line.text());
        self.reveal = 0;
        if point.is_choice() {
            self.auto = false;
            self.skip = false;
            self.reveal = self.page.count
        }
        if self.skip && self.book.read_only && !self.book.seen(point.pc) {
            self.skip = false
        }
        if self.book.speed == 0 || self.skip || self.pending_full {
            self.reveal = self.page.count
        }
        self.book.unlock(point.pc);
        self.book.slots[0] = point;
        self.book.notes[0] = Brief::from(&self.line.text()[point.offset as usize..]);
        self.save_due = true;
        if !(self.rewind || self.skip || self.held) {
            self.persist()
        }
        if point.offset == 0 && !self.rewind && !self.held {
            self.sound()
        }
        Ok(())
    }
    fn remember(&mut self) {
        if self.len == HISTORY {
            self.history.copy_within(1.., 0);
            self.notes.copy_within(1.., 0);
            self.len -= 1
        }
        self.history[self.len] = self.point;
        self.notes[self.len] = (Brief::from(self.line.speaker()), self.book.notes[0]);
        self.len += 1
    }
    fn title(&mut self) {
        self.stop();
        self.active = false;
        self.mode = Mode::Title;
        self.time = 0;
        self.pan = 0;
        self.auto = false;
        self.skip = false;
        self.len = 0;
    }
    fn advance(&mut self) {
        if self.mode != Mode::Play || self.point.is_choice() {
            return;
        }
        if self.reveal < self.page.count {
            self.reveal = self.page.count;
            self.wait = 0;
            return;
        }
        self.remember();
        let mut next = self.point;
        next.offset = self.page.next;
        if next.offset == 0 {
            self.book.mark(next.pc);
            next.pc = self.line.next;
            if next.pc == NONE {
                self.book.cleared = true;
                self.persist();
                self.stop();
                self.mode = Mode::Ending;
                self.auto = false;
                self.skip = false;
                return;
            }
        }
        self.enter(next)
    }
    fn jump_choice(&mut self) {
        let pc = self.line.jump;
        if pc == NONE {
            self.notify("前方没有选项");
            return;
        }
        if pc == self.point.pc {
            self.mode = Mode::Play;
            return;
        }
        self.remember();
        self.stop();
        self.auto = false;
        self.enter(Point {
            pc,
            offset: 0,
            ..self.point
        })
    }
    fn rewind_step(&mut self) {
        if self.len == 0 {
            self.rewind = false;
            self.notify("已到最早记录");
            return;
        }
        self.len -= 1;
        self.enter(self.history[self.len]);
        self.pending_full = true;
    }
    fn right(&mut self) {
        // A single swipe may arrive via both the native panel and the page.
        let now = kern::now_ms();
        if self.last_right.is_some_and(|t| now.wrapping_sub(t) < 260) {
            return;
        }
        self.last_right = Some(now);
        self.rewind = false;
        self.reset_input();
        if self.mode == Mode::Play {
            self.auto = false;
            self.skip = false;
            if self.len > 0 {
                self.action(Action::Recall(self.len - 1))
            } else {
                self.notify("已到最早记录")
            }
        } else {
            self.back()
        }
    }
    fn reset_input(&mut self) {
        self.slider = false;
        self.held = false;
        self.dragged = false;
        self.hold_ms = 0;
        self.press = None;
        self.fingers = 0;
        self.dual = false
    }
    fn back(&mut self) {
        self.reset_input();
        self.wait = 0;
        self.skip = false;
        self.mode = match self.mode {
            Mode::Title => {
                let _ = self.view.close();
                return;
            }
            Mode::Play => Mode::Menu,
            Mode::Hidden => {
                self.reveal = self.page.count;
                Mode::Play
            }
            Mode::Menu | Mode::History => Mode::Play,
            Mode::Confirm(_) => Mode::Slots(true),
            Mode::Delete(_, write) => Mode::Slots(write),
            Mode::Gallery(_) => Mode::Library(true),
            Mode::Guide(_, _) => Mode::Chart,
            Mode::Secret => Mode::About,
            Mode::Reset => Mode::Secret,
            Mode::Tune(_) => Mode::Settings,
            Mode::Ending => {
                self.title();
                return;
            }
            _ => {
                if self.active {
                    Mode::Menu
                } else {
                    Mode::Title
                }
            }
        }
    }
    fn action(&mut self, a: Action) {
        use Action::*;
        match a {
            Back => self.back(),
            Home => self.title(),
            Jump => self.jump_choice(),
            GuideFor(i) => self.mode = Mode::Guide(i, false),
            ToggleGuide(i) => {
                self.book.guide = if self.book.guide == i as u16 + 1 {
                    0
                } else {
                    i as u16 + 1
                };
                self.persist();
                self.mode = Mode::Chart
            }
            SecretTap => {
                let now = kern::now_ms();
                if now.wrapping_sub(self.secret_at) > 2000 {
                    self.secret = 0
                }
                self.secret_at = now;
                self.secret += 1;
                if self.secret == 7 {
                    self.secret = 0;
                    self.mode = Mode::Secret
                }
            }
            Unlock(which) => {
                if which == 0 {
                    self.book.gallery_all = true;
                    self.notify("画廊全部解锁")
                } else if which == 1 {
                    self.book.cleared = true;
                    self.notify("已标记通关")
                } else {
                    self.book.cleared = false;
                    self.book.guide = 0;
                    self.notify("通关标记已清除")
                }
                self.persist();
                self.mode = Mode::About
            }
            Adjust(delta) => {
                if let Mode::Tune(i) = self.mode {
                    let (v, min, max) = self.range(i);
                    self.adjust(i, (v + delta).clamp(min, max));
                    self.persist()
                }
            }
            Defaults => {
                self.book = Book {
                    slots: self.book.slots,
                    notes: self.book.notes,
                    viewed: self.book.viewed,
                    read: self.book.read,
                    guide: self.book.guide,
                    cleared: self.book.cleared,
                    gallery_all: self.book.gallery_all,
                    ..Book::NEW
                };
                self.reflow();
                self.persist();
                self.notify("设置已重置")
            }
            Quit => {
                self.stop();
                let _ = self.view.close();
            }
            Rewind => {
                self.stop();
                self.mode = Mode::Play;
                self.auto = false;
                self.skip = false;
                self.rewind = true;
                self.rewind_step()
            }
            NextChapter => {
                let to = CHAPTERS
                    .iter()
                    .find(|n| n.pc > self.point.pc && self.shown_chapter(n))
                    .map_or(COUNT, |n| n.pc as usize);
                if to == COUNT {
                    self.notify("已是最后一章")
                } else {
                    self.remember();
                    self.stop();
                    self.auto = false;
                    self.enter(Point {
                        pc: to as u16,
                        offset: 0,
                        ..self.point
                    })
                }
            }
            Variant(step) => {
                if let Mode::Gallery(i) = self.mode {
                    let total = self.photos(i).count();
                    if total > 1 {
                        self.variant =
                            (self.variant as isize + step).rem_euclid(total as isize) as usize;
                        self.time = 0;
                        self.clamp_pan(self.pan as i32)
                    }
                }
            }
            Pan(step) => self.clamp_pan(self.pan as i32 + step),
            Clean => self.art_clean = !self.art_clean,
            Chapter(i) => {
                self.stop();
                self.auto = false;
                self.len = 0;
                self.enter(Point {
                    pc: i as u16,
                    ..Point::START
                })
            }
            Remove(i, write) => {
                if i > 0 {
                    self.book.slots[i] = Point::EMPTY;
                    self.persist()
                }
                self.mode = Mode::Slots(write)
            }
            Inspect(i) => {
                self.mode = Mode::Gallery(i);
                self.variant = 0;
                self.art_clean = false;
                self.pan = 0;
                self.time = 0
            }
            Start => {
                self.stop();
                self.auto = false;
                self.skip = false;
                self.len = 0;
                self.enter(Point::START)
            }
            Open(m) => {
                if m == Mode::About {
                    self.secret = 0
                }
                self.pan = 0;
                self.mode = m;
                self.rewind = false;
                self.scroll = if m == Mode::Library(false) && self.active {
                    self.chapters()
                        .position(|(i, _)| i == self.chapter().0)
                        .unwrap_or(0)
                        / 4
                        * 4
                } else {
                    0
                };
                self.wait = 0;
                self.skip = false
            }
            Load(i) => {
                let p = self.book.slots[i];
                if p.pc != NONE {
                    self.stop();
                    self.auto = false;
                    self.len = 0;
                    self.enter(p)
                }
            }
            Save(i) => {
                if self.book.slots[i].pc != NONE && !matches!(self.mode, Mode::Confirm(_)) {
                    self.mode = Mode::Confirm(i);
                    return;
                }
                self.book.slots[i] = self.point;
                self.book.notes[i] = self.book.notes[0];
                self.mode = Mode::Play;
                self.notify("已提交存档");
                self.persist()
            }
            Branch(i) => {
                if let Some(c) = self.point.choices().nth(i) {
                    self.remember();
                    self.book.mark(self.point.pc);
                    self.enter(self.point.branch(c))
                }
            }
            Recall(i) => {
                self.stop();
                self.auto = false;
                self.len = i;
                self.enter(self.history[i]);
                self.pending_full = true
            }
            Older => {
                if self.scroll + 4 < self.list_len() {
                    self.scroll += 4
                }
            }
            Newer => self.scroll = self.scroll.saturating_sub(4),
            Auto => {
                if self.point.is_choice() {
                    self.notify("请先选择");
                    return;
                }
                self.mode = Mode::Play;
                self.auto = !self.auto;
                self.skip = false;
                self.wait = 0
            }
            Skip => {
                self.mode = Mode::Play;
                self.auto = false;
                self.wait = 0;
                if self.point.is_choice() {
                    self.notify("等待选择");
                    return;
                }
                self.skip = !self.book.read_only || self.book.seen(self.point.pc);
                if self.skip {
                    self.stop();
                    self.reveal = self.page.count
                } else {
                    self.notify("已到未读处")
                }
            }
            Setting(i) => {
                match i {
                    0 | 1 | 5 => {
                        self.mode = Mode::Tune(i);
                        return;
                    }
                    2 => {
                        self.book.motion = (self.book.motion + 1) % 3;
                        self.time = 0;
                        self.pan = 0
                    }
                    6 => self.book.awake = !self.book.awake,
                    7 => self.book.read_only = !self.book.read_only,
                    4 => self.book.hold = (self.book.hold + 1) % 3,

                    _ => {
                        self.book.sound = !self.book.sound;
                        if !self.book.sound {
                            self.stop()
                        }
                    }
                }

                self.persist()
            }
            Next => {
                if self.skip || self.auto || self.rewind {
                    self.rewind = false;
                    self.skip = false;
                    self.auto = false
                } else {
                    self.advance()
                }
            }
        }
    }
    fn reflow(&mut self) {
        if self.active {
            self.page = Page::layout(self.point, self.book.size(), self.line.text());
            self.reveal = self.page.count
        }
    }
    fn range(&self, i: usize) -> (i32, i32, i32) {
        match i {
            1 => (self.book.font as i32, 14, 28),
            0 => (self.book.speed as i32, 0, 120),
            _ => (self.book.pace as i32, 0, 200),
        }
    }
    fn adjust(&mut self, i: usize, value: i32) {
        match i {
            1 => {
                self.book.font = value as u8;
                self.reflow()
            }
            0 => self.book.speed = value as u8,
            _ => self.book.pace = value as u8,
        }
    }
    fn touch(&mut self, t: Touch) {
        if t.view != self.view || !(0..=1).contains(&t.finger) {
            return;
        }
        if let Mode::Tune(i) = self.mode {
            if t.finger != 0 {
                return;
            }
            if t.phase == Phase::Down {
                self.slider = (176..242).contains(&t.y)
            }
            if self.slider {
                let (_, lo, hi) = self.range(i);
                if t.phase != Phase::Cancel {
                    self.adjust(i, lo + ((t.x - 27).clamp(0, 158) * (hi - lo) + 79) / 158)
                }
                if matches!(t.phase, Phase::Up | Phase::Cancel) {
                    self.slider = false;
                    self.persist()
                }
                return;
            }
        }
        let bit = 1 << t.finger;
        match t.phase {
            Phase::Down => {
                if self.rewind && t.finger == 0 {
                    self.rewind = false;
                    self.reset_input();
                    return;
                }
                self.hold_ms = 0;
                self.held = false;
                self.dragged = false;
                self.origin = self.pan;
                self.fingers |= bit;
                if self.fingers == 3 {
                    self.dual = true;
                    self.press = None
                } else if !self.dual && t.finger == 0 {
                    self.press = Some((t.x, t.y))
                }
            }
            Phase::Up => {
                if self.fingers & bit == 0 {
                    return;
                }
                self.fingers &= !bit;
                if self.dual {
                    if self.fingers == 0 {
                        self.dual = false;
                        self.pan = 0;
                        self.mode = match self.mode {
                            Mode::Hidden => Mode::Play,
                            Mode::Play => Mode::Hidden,
                            m => m,
                        };
                        self.skip = false
                    }
                    return;
                }
                let Some((x, y)) = self.press.take() else {
                    return;
                };
                if self.held {
                    self.held = false;
                    return;
                }
                let (dx, dy) = (t.x - x, t.y - y);
                if dx >= 45 && dx > dy.abs() {
                    if !self.pannable() {
                        self.right()
                    }
                    return;
                }
                if dy.abs() >= 46 && dy.abs() > dx.abs() {
                    match self.mode {
                        Mode::Play => self.action(Action::Open(if dy < 0 {
                            Mode::History
                        } else {
                            Mode::Menu
                        })),
                        Mode::History | Mode::Library(_) | Mode::Slots(_) | Mode::Chart => {
                            self.action(if dy < 0 { Action::Older } else { Action::Newer })
                        }
                        Mode::Title => {}
                        _ => self.back(),
                    }
                } else if !self.dragged && dx.abs() <= 15 && dy.abs() <= 15 {
                    if let Some(a) = self.hit(x, y) {
                        if self.hit(t.x, t.y) == Some(a) {
                            self.action(a)
                        }
                    }
                }
            }
            Phase::Cancel => self.reset_input(),
            Phase::Move => {
                if let Some((x, y)) = self.press {
                    if (x - t.x).abs() > 15 || (y - t.y).abs() > 15 {
                        self.dragged = true
                    }
                    if self.pannable() {
                        self.clamp_pan(self.origin as i32 + t.x - x);
                    }
                }
            }
        }
    }
    fn clamp_pan(&mut self, x: i32) {
        let bound = (SCENES[self.scene() as usize].panorama as i32 - 212) / 2;
        self.pan = x.clamp(-bound, bound) as i16;
    }
    fn pannable(&self) -> bool {
        matches!(self.mode, Mode::Gallery(_) | Mode::Hidden)
            && SCENES[self.scene() as usize].panorama > 212
    }
    fn hold(&mut self, dt: u32) {
        let Some((x, y)) = self.press else { return };
        if self.dragged || self.dual {
            return;
        }
        self.hold_ms = self.hold_ms.saturating_add(dt);
        if self.hold_ms < 480 {
            return;
        }
        if self.mode == Mode::Chart {
            if let Some(Action::GuideFor(i)) = self.hit(x, y) {
                self.held = true;
                self.mode = Mode::Guide(i, true)
            }
            return;
        }
        if let Mode::Slots(write) = self.mode {
            if let Some(Action::Load(i) | Action::Save(i)) = self.hit(x, y) {
                if i != 0 && self.book.slots[i].pc != NONE {
                    self.held = true;
                    self.mode = Mode::Delete(i, write)
                }
            }
            return;
        }
        if self.mode != Mode::Play || self.book.hold == 2 || self.hit(x, y) != Some(Action::Next) {
            return;
        }
        self.held = true;
        self.auto = false;
        self.skip = false;
        if self.book.hold == 0 {
            self.mode = Mode::Hidden;
            self.pan = 0;
            return;
        }
        if !self.point.is_choice() {
            self.hold_ms = 280;
            if self.line.next == NONE && self.page.next == 0 {
                self.reveal = self.page.count;
                return;
            }
            self.reveal = self.page.count;
            self.advance()
        }
    }
    fn tick(&mut self, dt: u32) {
        self.transition.step(dt);
        if self.pending_back {
            self.pending_back = false;
            self.right()
        }
        self.hold(dt);
        self.toast_ms = self.toast_ms.saturating_sub(dt);
        if !matches!(
            self.mode,
            Mode::Play | Mode::Title | Mode::Hidden | Mode::Gallery(_)
        ) {
            return;
        }
        self.time = self.time.saturating_add(dt).min(100_000);
        if self.mode != Mode::Play {
            return;
        }
        if self.rewind {
            self.wait += dt;
            if self.wait >= 200 {
                self.rewind_step()
            }
            return;
        }
        if self.reveal < self.page.count {
            self.reveal = (self.time / self.book.speed.max(1) as u32).min(self.page.count);
        } else if (self.auto || self.skip) && self.fingers == 0 && !self.point.is_choice() {
            self.wait += dt;
            if self.wait
                >= if self.skip {
                    160
                } else {
                    (700 + self.page.count * self.book.pace as u32).clamp(1200, 12000)
                }
            {
                if !self.skip && self.voice && self.wait < 60_000 && audio::alive() {
                    return;
                }
                if self.line.next == NONE && self.page.next == 0 {
                    self.skip = false;
                    self.auto = false
                } else {
                    self.advance()
                }
            }
        }
    }
    fn paint(&mut self) -> Result<()> {
        if stream::waiting() {
            return Ok(());
        }
        match self.update_screen() {
            Err(stream::WAIT) if stream::waiting() => {
                self.view.wait_event()?;
                self.interval = 0;
                Ok(())
            }
            result => result,
        }
    }
    fn update_screen(&mut self) -> Result<()> {
        if let Some(point) = self.pending {
            self.load_point(point)?
        }
        if self.save_due && !(self.skip || self.rewind || self.held) {
            self.persist()
        }

        let visible = matches!(
            self.mode,
            Mode::Play | Mode::Hidden | Mode::Title | Mode::Gallery(_)
        );
        let awake = self.book.awake && (self.active || matches!(self.mode, Mode::Gallery(_)));
        if self.awake != awake {
            let _ = self.view.keep_awake(awake);
            self.awake = awake
        }
        let stage = visible && self.mode != Mode::Title;
        let scene = &SCENES[self.scene() as usize];
        let animated = stage && self.book.motion != 0 && self.time < STILL;
        let sensing = animated && self.book.motion == 2;
        let fx = animated && scene.fx != 0;
        let acting = animated && !scene.actors.is_empty();
        if self.sensing != sensing {
            self.sensing = sensing;
            self.tilt = Tilt::new();
            let _ = self.view.set_accelerometer(if sensing { 50 } else { 0 });
        }
        let typing = self.mode == Mode::Play && self.reveal < self.page.count;
        self.render(visible)?;
        // No periodic wake for a static screen. Sleep directly to the next
        // hold, toast expiry or autoplay deadline, rather than polling.
        let mut due = u32::MAX;
        if self.transition.active() {
            due = 32
        }
        if fx
            || sensing
            || acting
            || (animated
                && self.mode == Mode::Play
                && self.time < self.line.ms
                && self.line.transition != 0)
        {
            due = due.min(40)
        }
        if typing {
            due = due.min((self.book.speed as u32).max(40))
        }
        if self.rewind {
            due = due.min(200u32.saturating_sub(self.wait).max(1))
        }
        if self.toast_ms > 0 {
            due = due.min(self.toast_ms)
        }
        if matches!(self.mode, Mode::Gallery(_)) && self.time < 2050 && self.pannable() {
            due = due.min(2050 - self.time)
        }
        if self.press.is_some()
            && !self.dragged
            && !self.dual
            && self.hold_ms < 480
            && matches!(self.mode, Mode::Play | Mode::Chart | Mode::Slots(_))
        {
            due = due.min(480 - self.hold_ms)
        }
        if self.mode == Mode::Play && (self.auto || self.skip) && !typing && self.fingers == 0 {
            let target = if self.skip {
                160
            } else {
                (700 + self.page.count * self.book.pace as u32).clamp(1200, 12000)
            };
            due = due.min(if self.wait >= target {
                200
            } else {
                target - self.wait
            })
        }
        let next = if due == u32::MAX { 0 } else { due };
        if next != self.interval {
            if next == 0 {
                self.view.wait_event()?
            } else {
                self.view.set_interval(next)?
            }
            self.interval = next
        }
        Ok(())
    }
}
fn open(view: View, w: i32, h: i32) -> Result<()> {
    if (w, h) != (212, 520) {
        return Err(-95);
    }
    let _ = view.keep_awake(false);
    let _ = view.set_fingers(2);
    let _ = bridge::allow_back(false);
    for (id, name) in [
        (1, "Backdrop"),
        (2, "Cast"),
        (3, "Atmosphere"),
        (4, "Dialogue"),
    ] {
        let _ = debug::node(id, 0, name);
    }
    APP.with(|slot| {
        if slot.is_some() {
            return Err(-16);
        }
        stream::reset();
        let mut app = App::new(view, RESTORED.with(|b| Ok(*b))?);
        app.paint()?;
        *slot = Some(app);
        Ok(())
    })
}
fn frame(_: View, dt: i32) -> Result<()> {
    APP.with(|slot| {
        let a = slot.as_mut().ok_or(-13)?;
        let loading = stream::busy();
        if !loading {
            a.tick(dt.clamp(0, a.interval.clamp(200, 12000) as i32 + 50) as u32)
        }
        input::drain(|event| match event {
            Event::Touch(t) if loading || a.pending.is_some() => {
                if matches!(t.phase, Phase::Up | Phase::Cancel) {
                    a.reset_input()
                }
            }
            Event::Touch(t) => a.touch(t),
            Event::Accel { x, y, .. } => a.tilt.feel(x, y, false),
            Event::Lost(_) => a.reset_input(),
        })?;
        a.paint()
    })
}
fn pause(view: View, paused: bool) {
    let _ = APP.with(|slot| {
        let a = slot.as_mut().ok_or(-13)?;
        a.reset_input();
        a.skip = false;
        a.rewind = false;
        if a.playing {
            let _ = if paused {
                audio::pause()
            } else {
                audio::resume()
            };
        }
        if paused {
            if a.save_due {
                a.persist()
            }
            let _ = view.keep_awake(false);
            a.awake = false;
            let _ = view.set_accelerometer(0);
            a.sensing = false;
        } else {
            a.paint()?
        }
        Ok(())
    });
}
fn close(view: View) {
    let _ = APP.with(|slot| {
        if let Some(mut a) = slot.take() {
            if a.save_due {
                a.persist()
            }
            a.stop();
            let _ = view.keep_awake(false);
            let _ = view.set_accelerometer(0);
            RESTORED.with(|b| {
                *b = a.book;
                Ok(())
            })?;
        }
        Ok(())
    });
    for id in 1..=4 {
        let _ = debug::remove(id);
    }
}
fn invoke(name: &str, data: &[u8]) -> Result<i32> {
    match name {
        "feed" => return stream::feed(data),
        "restore" => {
            save::restore_extra(data);
            if let Some(book) = Book::restore(data) {
                RESTORED.with(|b| {
                    *b = book;
                    Ok(())
                })?
            }
        }
        "back" => APP.with(|slot| {
            let a = slot.as_mut().ok_or(-13)?;
            // ABI 2 disallows submit/text measurement from inside an invoke.
            if !a.pannable() && !a.slider {
                a.pending_back = true
            }
            Ok(())
        })?,
        "screen" => APP.with(|slot| {
            let a = slot.as_ref().ok_or(-13)?;
            bridge::reply(a.mode.name().as_bytes())
        })?,
        "state" => APP.with(|slot| {
            let a = slot.as_ref().ok_or(-13)?;
            bridge::reply(if a.active { a.line.id() } else { b"@title" })
        })?,
        _ => return Err(-95),
    }
    Ok(0)
}
kern::exports! {open:open,close:close,pause:pause,frame:frame,invoke(4224):invoke,}
