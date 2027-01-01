use crate::{story::*, App};
use kern::{
    graphics::{Align, Font, Frame, Rect, Style},
    Result,
};
pub const PAPER: u32 = 0xf4eddd;
const INK: u32 = 0x302f28;
const MUTED: u32 = 0x675e52;
const RED: u32 = 0xab3925;
const DEEP: u32 = 0x242820;
const SAND: u32 = 0xe9dec9;
const JADE: u32 = 0x3d6051;
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Title,
    Play,
    Hidden,
    Menu,
    History,
    Slots(bool),
    Settings,
    Confirm(usize),
    Delete(usize, bool),
    Library(bool),
    Gallery(usize),
    Chart,
    Guide(usize, bool),
    About,
    Secret,
    Reset,
    Ending,
    Tune(usize),
}
#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    Next,
    Back,
    Start,
    Home,
    Open(Mode),
    Save(usize),
    Load(usize),
    Branch(usize),
    Recall(usize),
    Older,
    Newer,
    Auto,
    Skip,
    Setting(usize),
    Jump,
    Remove(usize, bool),
    Inspect(usize),
    Chapter(usize),
    NextChapter,
    Quit,
    Rewind,
    Variant(isize),
    Pan(i32),
    Clean,
    GuideFor(usize),
    ToggleGuide(usize),
    SecretTap,
    Unlock(u8),
    Adjust(i32),
    Defaults,
}
use Action::*;
use Mode::*;

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Title => "title",
            Play => "play",
            Hidden => "hidden",
            Menu => "menu",
            History => "history",
            Slots(true) => "save",
            Slots(false) => "load",
            Settings => "settings",
            Confirm(_) => "overwrite",
            Delete(_, _) => "delete",
            Library(true) => "gallery",
            Library(false) => "chapters",
            Gallery(_) => "art",
            Chart => "chart",
            Guide(_, _) => "guide",
            About => "about",
            Secret => "tools",
            Reset => "reset",
            Ending => "ending",
            Tune(_) => "tune",
        }
    }
}
fn text(f: &mut Frame, r: Rect, s: &str, size: u16, color: u32, align: Align) -> Result<()> {
    f.text_with(
        r,
        s,
        Font { size, color, align },
        &Style {
            node: 4,
            clip: r,
            ..Style::default()
        },
    )
}
fn center(f: &mut Frame, y: i16, h: u16, s: &str, size: u16, color: u32) -> Result<()> {
    text(f, Rect::new(2, y, 208, h), s, size, color, Align::Center)
}
fn number(f: &mut Frame, r: Rect, mut v: usize, size: u16, color: u32) -> Result<()> {
    let mut b = [0u8; 12];
    let mut j = b.len();
    loop {
        j -= 1;
        b[j] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    text(
        f,
        r,
        core::str::from_utf8(&b[j..]).unwrap_or(""),
        size,
        color,
        Align::Center,
    )
}
fn fraction(f: &mut Frame, r: Rect, n: usize, total: usize, color: u32) -> Result<()> {
    let mut buf = [b' '; 16];
    let mut pos = buf.len();
    for mut v in [total, n] {
        if pos != buf.len() {
            pos -= 3;
            buf[pos + 1] = b'/'
        }
        loop {
            pos -= 1;
            buf[pos] = b'0' + (v % 10) as u8;
            v /= 10;
            if v == 0 {
                break;
            }
        }
    }
    text(
        f,
        r,
        core::str::from_utf8(&buf[pos..]).unwrap_or(""),
        if r.h <= 26 { 13 } else { 16 },
        color,
        Align::Center,
    )
}
fn heading(f: &mut Frame, title: &str) -> Result<()> {
    f.round(Rect::new(96, 34, 20, 3), RED, 1)?;
    center(f, 48, 43, title, 23, INK)?;
    f.fill(Rect::new(32, 102, 148, 1), 0xc4b6a0)
}
#[derive(Clone, Copy)]
struct Button {
    rect: Rect,
    label: &'static str,
    action: Action,
    kind: u8,
    detail: &'static str,
}
struct Controls {
    items: [Option<Button>; 14],
    n: usize,
}
impl Controls {
    fn push(&mut self, rect: Rect, label: &'static str, a: Action, kind: u8, detail: &'static str) {
        self.items[self.n] = Some(Button {
            rect,
            label,
            action: a,
            kind,
            detail,
        });
        self.n += 1;
    }
    fn row(&mut self, y: i16, s: &'static str, a: Action, k: u8) {
        self.push(Rect::new(18, y, 176, 45), s, a, k, "")
    }
    fn split(&mut self, y: i16, l: &'static str, a: Action, r: &'static str, b: Action) {
        self.push(Rect::new(18, y, 85, 45), l, a, 0, "");
        self.push(Rect::new(109, y, 85, 45), r, b, 0, "")
    }
    fn back(&mut self) {
        self.push(Rect::new(45, 433, 122, 45), "返回", Back, 2, "")
    }
}
impl App {
    pub fn chapters(&self) -> impl Iterator<Item = (usize, &'static str)> + '_ {
        CHAPTERS
            .iter()
            .filter_map(|n| self.shown_chapter(n).then_some((n.pc as usize, n.chapter)))
    }
    pub fn list_len(&self) -> usize {
        match self.mode {
            Library(true) => ALBUMS.len(),
            Library(false) => self.chapters().count(),
            Slots(_) => 16,
            Chart => ROUTES.len(),
            _ => self.len,
        }
    }
    fn controls(&self) -> Controls {
        let mut c = Controls {
            items: [None; 14],
            n: 0,
        };
        match self.mode {
            Title => {
                let saved = self.book.slots[0].pc != NONE;
                c.row(
                    237,
                    if saved {
                        "继续阅读"
                    } else {
                        "开始阅读"
                    },
                    if saved { Load(0) } else { Start },
                    1,
                );
                c.split(
                    287,
                    if saved { "新游戏" } else { "章节" },
                    if saved { Start } else { Open(Library(false)) },
                    "存档",
                    Open(Slots(false)),
                );
                c.split(
                    335,
                    if saved { "章节" } else { "流程" },
                    if saved {
                        Open(Library(false))
                    } else {
                        Open(Chart)
                    },
                    "画廊",
                    Open(Library(true)),
                );
                c.split(
                    383,
                    if saved { "流程" } else { "关于" },
                    if saved { Open(Chart) } else { Open(About) },
                    "设置",
                    Open(Settings),
                );
                if saved {
                    c.push(Rect::new(31, 432, 74, 44), "关于", Open(About), 2, "");
                    c.push(Rect::new(107, 432, 74, 44), "退出", Quit, 2, "")
                } else {
                    c.push(Rect::new(49, 437, 114, 43), "退出", Quit, 2, "")
                }
            }
            Chart => {
                for i in (self.scroll..ROUTES.len()).take(4) {
                    let active = self.book.guide == i as u16 + 1;
                    c.push(
                        Rect::new(33, 121 + (i - self.scroll) as i16 * 58, 164, 51),
                        ROUTES[i].name,
                        GuideFor(i),
                        if active { 1 } else { 0 },
                        "",
                    );
                }
                if self.scroll + 4 < ROUTES.len() {
                    c.push(Rect::new(16, 383, 86, 43), "下页", Older, 2, "")
                }
                if self.scroll > 0 {
                    c.push(Rect::new(110, 383, 86, 43), "上页", Newer, 2, "")
                }
                c.back()
            }
            Guide(i, ask) => {
                c.row(
                    292,
                    if self.book.guide == i as u16 + 1 {
                        "关闭引导"
                    } else {
                        "开启引导"
                    },
                    ToggleGuide(i),
                    1,
                );
                c.row(354, if ask { "取消" } else { "返回" }, Back, 0)
            }
            About => {
                c.push(Rect::new(47, 42, 118, 47), "关于", SecretTap, 2, "");
                c.back()
            }
            Secret => {
                c.row(154, "解锁全部画廊", Unlock(0), 0);
                c.row(214, "标记已通关", Unlock(1), 0);
                c.row(274, "清除通关标记", Open(Reset), 0);
                c.back()
            }
            Reset => {
                c.row(256, "确认清除", Unlock(2), 1);
                c.row(320, "取消", Back, 0)
            }
            Ending => {}
            Tune(_) => {
                c.push(Rect::new(21, 254, 76, 45), "−", Adjust(-1), 0, "");
                c.push(Rect::new(115, 254, 76, 45), "＋", Adjust(1), 0, "");
                c.back()
            }
            Play => {
                for (i, item) in self.point.choices().enumerate() {
                    c.row(
                        258 + i as i16 * 55,
                        item.label,
                        Branch(i),
                        if self.suggested() == Some(i) { 1 } else { 0 },
                    )
                }
            }
            Menu => {
                c.split(116, "存档", Open(Slots(true)), "读档", Open(Slots(false)));
                c.split(
                    165,
                    if self.auto { "停自动" } else { "自动" },
                    Auto,
                    "快进",
                    Skip,
                );
                c.row(214, "跳至下一选项", Jump, 0);
                c.split(263, "下一章", NextChapter, "快退", Rewind);
                c.split(
                    312,
                    "章节",
                    Open(Library(false)),
                    "画廊",
                    Open(Library(true)),
                );
                c.split(361, "设置", Open(Settings), "主页", Home);
                c.push(Rect::new(20, 414, 100, 45), "继续", Back, 1, "");
                c.push(Rect::new(125, 414, 67, 45), "退出", Quit, 2, "");
            }
            Library(g) => {
                if g {
                    for (k, i) in (self.scroll..ALBUMS.len()).take(4).enumerate() {
                        let locked = self.photos(i).next().is_none();
                        c.push(
                            Rect::new(12, 119 + k as i16 * 65, 188, 60),
                            if locked { "未解锁" } else { ALBUMS[i].title },
                            Inspect(i),
                            if locked { 5 } else { 7 },
                            "",
                        );
                    }
                } else {
                    for (k, (i, label)) in self.chapters().skip(self.scroll).take(4).enumerate() {
                        c.row(126 + k as i16 * 59, label, Chapter(i), 0)
                    }
                }
                if self.scroll + 4 < self.list_len() {
                    c.push(Rect::new(18, 385, 85, 42), "下页", Older, 2, "")
                }
                if self.scroll > 0 {
                    c.push(Rect::new(109, 385, 85, 42), "上页", Newer, 2, "")
                }
                c.back()
            }
            Gallery(i) => {
                if !self.art_clean {
                    c.push(Rect::new(67, 24, 78, 40), "关闭", Back, 8, "");
                    if self.photos(i).count() > 1 {
                        c.push(Rect::new(23, 420, 48, 46), "‹", Variant(-1), 8, "");
                        c.push(Rect::new(141, 420, 48, 46), "›", Variant(1), 8, "");
                    }
                }
            }
            Delete(i, w) => {
                c.row(263, "确认删除", Remove(i, w), 1);
                c.row(320, "取消", Back, 0)
            }
            Slots(write) => {
                let labels = [
                    "自动进度",
                    "存档 01",
                    "存档 02",
                    "存档 03",
                    "存档 04",
                    "存档 05",
                    "存档 06",
                    "存档 07",
                    "存档 08",
                    "存档 09",
                    "存档 10",
                    "存档 11",
                    "存档 12",
                ];
                for row in (write as usize)..4 {
                    let i = if row == 0 {
                        0
                    } else {
                        self.scroll / 4 * 3 + row
                    };
                    let p = self.book.slots[i];
                    c.push(
                        Rect::new(13, 112 + row as i16 * 66, 186, 61),
                        labels[i],
                        if write { Save(i) } else { Load(i) },
                        if !write && p.pc == NONE { 5 } else { 4 },
                        if p.pc == NONE { "空白" } else { "记录" },
                    )
                }
                c.push(Rect::new(21, 382, 60, 43), "上页", Newer, 2, "");
                c.push(Rect::new(131, 382, 60, 43), "下页", Older, 2, "");
                c.back()
            }
            Settings => {
                let b = &self.book;
                for (i, (label, value)) in [
                    ("文字速度", ""),
                    ("正文字号", ""),
                    ("动态效果", ["静态", "标准", "倾斜"][b.motion as usize]),
                    ("声音", if b.sound { "开启" } else { "关闭" }),
                    ("长按", ["隐藏", "快进", "关闭"][b.hold as usize]),
                    ("自动间隔", ""),
                    ("阅读常亮", if b.awake { "开启" } else { "关闭" }),
                    ("快进范围", if b.read_only { "已读" } else { "全部" }),
                ]
                .into_iter()
                .enumerate()
                {
                    c.push(
                        Rect::new(14, 84 + i as i16 * 43, 184, 40),
                        label,
                        Setting(i),
                        6,
                        value,
                    )
                }
                c.push(Rect::new(29, 435, 75, 44), "重置", Defaults, 2, "");
                c.push(Rect::new(108, 435, 75, 44), "返回", Back, 2, "");
            }
            History => {
                for k in 0..4 {
                    if self.scroll + k >= self.len {
                        break;
                    }
                    let i = self.len - self.scroll - k - 1;
                    let p = self.history[i];
                    let label = if p.is_choice() { "选择" } else { "旁白" };
                    c.push(
                        Rect::new(13, 119 + k as i16 * 66, 186, 61),
                        label,
                        Recall(i),
                        4,
                        if p.pc == NONE { "空白" } else { "记录" },
                    );
                }
                if self.scroll + 4 < self.len {
                    c.push(Rect::new(18, 385, 85, 42), "更早", Older, 2, "")
                }
                if self.scroll > 0 {
                    c.push(Rect::new(109, 385, 85, 42), "更新", Newer, 2, "")
                }
                c.back()
            }
            Confirm(i) => {
                c.row(263, "确认覆盖", Save(i), 1);
                c.row(320, "取消", Back, 0)
            }
            Hidden => {}
        }
        c
    }
    pub fn hit(&self, x: i32, y: i32) -> Option<Action> {
        for b in self.controls().items.into_iter().flatten() {
            if b.rect.contains(x, y) {
                return (b.kind != 5).then_some(b.action);
            }
        }
        match self.mode {
            Gallery(_)
                if !self.art_clean && self.pannable() && (85..390).contains(&y) && x < 56 =>
            {
                Some(Pan(90))
            }
            Gallery(_)
                if !self.art_clean && self.pannable() && (85..390).contains(&y) && x > 156 =>
            {
                Some(Pan(-90))
            }
            Gallery(_) => Some(Clean),
            Hidden => Some(Back),
            Ending => Some(Home),
            Play if !self.point.is_choice() => Some(Next),
            _ => None,
        }
    }
    fn dialogue(&self, f: &mut Frame) -> Result<()> {
        let node = &self.line;
        let (first, end) = self.chapter();
        let name = chapter_name(first);
        let status = if self.rewind {
            "连续快退"
        } else if self.auto {
            "自动阅读"
        } else if self.skip || (self.held && !self.point.is_choice()) {
            "正在快进"
        } else if name.is_empty() {
            TITLE
        } else {
            name
        };
        let compact = &status[..status
            .char_indices()
            .nth(5)
            .map_or(status.len(), |(i, _)| i)];
        f.fill_with(
            Rect::new(37, 27, 138, 26),
            0x251d17,
            13,
            &Style {
                node: 4,
                alpha: 132,
                ..Style::default()
            },
        )?;
        text(
            f,
            Rect::new(42, 27, 72, 26),
            compact,
            13,
            0xf6eee1,
            Align::Center,
        )?;
        f.fill_with(
            Rect::new(115, 35, 1, 10),
            0xe2e4ff,
            0,
            &Style {
                node: 4,
                alpha: 128,
                ..Style::default()
            },
        )?;
        fraction(
            f,
            Rect::new(117, 27, 55, 26),
            self.point.pc as usize - first + 1,
            end - first,
            0xffe3b4,
        )?;
        if self.point.is_choice() {
            if let Some(route) = self.guide() {
                f.fill_with(
                    Rect::new(46, 65, 120, 29),
                    DEEP,
                    12,
                    &Style {
                        alpha: 210,
                        ..Style::default()
                    },
                )?;
                center(
                    f,
                    65,
                    29,
                    if self.suggested().is_some() {
                        route.name
                    } else {
                        "已偏离路线"
                    },
                    14,
                    0xffddaa,
                )?
            }
            f.fill_with(
                Rect::new(13, 205, 186, 41),
                DEEP,
                15,
                &Style {
                    node: 4,
                    alpha: 147,
                    ..Style::default()
                },
            )?;
            return center(f, 205, 41, node.text(), 20, PAPER);
        }
        if !node.speaker().is_empty() {
            let width = self.speaker_width;
            f.fill_with(
                Rect::new(22, 272, width + 21, 26),
                0x231d19,
                8,
                &Style {
                    node: 4,
                    alpha: 163,
                    ..Style::default()
                },
            )?;
            f.round(Rect::new(28, 281, 2, 9), 0xffdda3, 1)?;
            text(
                f,
                Rect::new(35, 272, width + 2, 26),
                node.speaker(),
                16,
                0xffdda3,
                Align::Left,
            )?;
        }
        let size = self.book.size();
        let line_h = leading(size);
        let mut left = self.reveal as usize;
        let body = node.text();
        for (i, &(start, end)) in self.page.lines.iter().enumerate() {
            let line = &body[start as usize..end as usize];
            if left == 0 {
                break;
            }
            if line.is_empty() {
                continue;
            }
            let end = line.char_indices().nth(left).map_or(line.len(), |(i, _)| i);
            let shown = &line[..end];
            let y = TEXT_Y + i as i16 * line_h as i16;
            text(
                f,
                Rect::new(22, y + 1, TEXT_WIDTH, line_h),
                shown,
                size,
                0x01020a,
                Align::Left,
            )?;
            text(
                f,
                Rect::new(22, y, TEXT_WIDTH, line_h),
                shown,
                size,
                0xfff3e4,
                Align::Left,
            )?;
            left = left.saturating_sub(shown.chars().count());
        }
        if self.reveal >= self.page.count && !self.rewind && !self.auto && !self.skip {
            // The right edge of the glass has already curved inward here.
            for dy in 0..6i16 {
                f.fill(
                    Rect::new(151 + dy, 477 + dy, (11 - 2 * dy) as u16, 1),
                    0xffdda3,
                )?
            }
        }
        Ok(())
    }
    pub fn ui(&mut self, f: &mut Frame) -> Result<()> {
        match self.mode {
            Title => {
                if self.book.slots[0].pc != NONE {
                    center(f, 207, 26, self.book.notes[0].text(), 15, MUTED)?
                } else {
                    center(f, 207, 25, SUB, 13, RED)?
                }
            }
            Chart => {
                center(f, 33, 37, "结局流程", 24, INK)?;
                center(f, 75, 27, "长按设置引导", 16, MUTED)?;
                if ROUTES.is_empty() {
                    center(f, 210, 40, "暂无结局", 20, MUTED)?
                }
                for i in (self.scroll..ROUTES.len()).take(4) {
                    let y = 144 + (i - self.scroll) as i16 * 58;
                    if i + 1 < ROUTES.len() && i - self.scroll < 3 {
                        f.fill(Rect::new(21, y, 1, 58), 0xbaad98)?
                    }
                    f.round(
                        Rect::new(17, y - 4, 9, 9),
                        if self.book.seen(ROUTES[i].end) {
                            RED
                        } else {
                            0xb9ac96
                        },
                        5,
                    )?
                }
                center(
                    f,
                    353,
                    30,
                    self.guide().map_or("未开启引导", |r| r.name),
                    16,
                    RED,
                )?
            }
            Guide(i, _) => {
                heading(f, ROUTES[i].name)?;
                center(f, 133, 27, "路线选择次数", 17, MUTED)?;
                number(
                    f,
                    Rect::new(6, 163, 200, 49),
                    ROUTES[i].steps.len(),
                    32,
                    RED,
                )?;
                center(f, 222, 28, "朱红色标记选项", 17, INK)?
            }
            About => {
                center(f, 104, 40, "星屑", 29, RED)?;
                center(f, 145, 29, "EDITION   0.5.1", 14, MUTED)?;
                for (i, txt) in [
                    "轻触   翻页",
                    "下滑   菜单",
                    "右滑   快退",
                    "上滑   回溯",
                    "双指   隐藏",
                ]
                .iter()
                .enumerate()
                {
                    center(f, 194 + i as i16 * 32, 30, txt, 18, INK)?
                }
                center(f, 375, 28, "Kern  /  Band 11", 16, JADE)?;
                if self.secret > 3 {
                    f.fill(Rect::new(80, 91, (self.secret - 3) as u16 * 16, 2), RED)?
                }
            }
            Secret => heading(f, "辅助工具")?,
            Reset => {
                heading(f, "清除标记？")?;
                center(f, 172, 36, "存档与画廊将保留", 17, MUTED)?
            }
            Ending => {
                center(f, 144, 34, "END", 15, RED)?;
                center(
                    f,
                    205,
                    42,
                    ROUTES
                        .iter()
                        .find(|r| r.end == self.point.pc)
                        .map_or("结束", |r| r.name),
                    24,
                    INK,
                )?;
                center(f, 335, 32, "轻触返回主页", 18, MUTED)?
            }
            Tune(i) => {
                heading(
                    f,
                    match i {
                        1 => "正文字号",
                        0 => "文字速度",
                        _ => "自动间隔",
                    },
                )?;
                let (v, lo, hi) = self.range(i);
                number(f, Rect::new(25, 115, 162, 43), v as usize, 30, RED)?;
                center(
                    f,
                    156,
                    24,
                    if i == 1 {
                        "像素"
                    } else if i == 0 && v == 0 {
                        "瞬间显示"
                    } else {
                        "毫秒 / 字"
                    },
                    15,
                    MUTED,
                )?;
                let x = 27 + (158 * (v - lo) / (hi - lo)) as i16;
                f.round(Rect::new(27, 208, 158, 4), 0xc5b69d, 2)?;
                if x > 27 {
                    f.round(Rect::new(27, 208, (x - 27) as u16, 4), RED, 2)?
                }
                f.round(Rect::new(x - 9, 201, 18, 18), RED, 9)?;
                center(f, 340, 47, "山色入帘", self.book.size(), INK)?;
                center(f, 390, 24, "拖动调整", 15, MUTED)?
            }
            Play => self.dialogue(f)?,
            Library(g) => {
                if g {
                    center(f, 36, 37, "画廊", 24, RED)?;
                    let count = (0..ALBUMS.len())
                        .filter(|&i| self.photos(i).next().is_some())
                        .count();
                    fraction(f, Rect::new(58, 74, 96, 29), count, ALBUMS.len(), JADE)?
                } else {
                    heading(f, "章节选择")?
                }
                if self.list_len() == 0 {
                    center(f, 220, 40, "暂无内容", 20, MUTED)?
                } else if !g {
                    center(f, 367, 24, "从章节初始值进入", 16, MUTED)?
                }
            }
            Gallery(i) => {
                if !self.art_clean {
                    let count = self.photos(i).count();
                    if count > 1 {
                        f.fill_with(
                            Rect::new(73, 426, 66, 34),
                            DEEP,
                            17,
                            &Style {
                                alpha: 204,
                                ..Style::default()
                            },
                        )?;
                        fraction(
                            f,
                            Rect::new(73, 426, 66, 34),
                            self.variant + 1,
                            count,
                            PAPER,
                        )?
                    }
                    let width = SCENES[self.scene() as usize].panorama;
                    if width > 212 {
                        let thumb = (120 * 212 / width).max(1);
                        let range = width as i32 - 212;
                        let delta = (range / 2 - self.pan as i32) * (120 - thumb as i32) / range;
                        f.round(Rect::new(46, 399, 120, 5), 0x493931, 3)?;
                        f.round(Rect::new(46 + delta as i16, 399, thumb, 5), PAPER, 3)?;
                        if self.time < 2050 {
                            f.fill_with(
                                Rect::new(36, 350, 140, 32),
                                DEEP,
                                16,
                                &Style {
                                    alpha: 182,
                                    ..Style::default()
                                },
                            )?;
                            center(f, 350, 32, "左右拖动画面", 17, PAPER)?
                        }
                    }
                }
            }
            Delete(i, _) => {
                heading(f, "删除存档？")?;
                center(f, 176, 38, self.book.notes[i].text(), 19, MUTED)?
            }
            Menu => {
                center(f, 31, 38, "阅读菜单", 24, INK)?;
                let (first, end) = self.chapter();
                let name = chapter_name(first);
                let short = &name[..name.char_indices().nth(4).map_or(name.len(), |(i, _)| i)];
                text(
                    f,
                    Rect::new(16, 73, 90, 29),
                    if short.is_empty() { "本章" } else { short },
                    18,
                    RED,
                    Align::Center,
                )?;
                fraction(
                    f,
                    Rect::new(104, 73, 92, 29),
                    self.point.pc as usize - first + 1,
                    end - first,
                    JADE,
                )?;
            }
            Slots(write) => {
                center(
                    f,
                    31,
                    40,
                    if write {
                        "保存进度"
                    } else {
                        "读取进度"
                    },
                    24,
                    INK,
                )?;
                center(f, 74, 28, "长按手动档可删除", 16, MUTED)?;
                if write {
                    center(f, 121, 33, "自动档独立保存", 17, JADE)?
                }
                fraction(f, Rect::new(77, 382, 58, 43), self.scroll / 4 + 1, 4, RED)?
            }
            History => {
                heading(f, "回溯")?;
                if self.len == 0 {
                    center(f, 239, 37, "暂无记录", 20, MUTED)?
                }
            }
            Settings => center(f, 30, 42, "阅读设置", 24, INK)?,
            Confirm(i) => {
                heading(f, "覆盖存档？")?;
                center(f, 176, 38, self.book.notes[i].text(), 19, MUTED)?
            }
            Hidden => {}
        }
        for b in self.controls().items.into_iter().flatten() {
            let r = b.rect;
            let down = self.press.is_some_and(|(x, y)| r.contains(x, y));
            let color = match b.kind {
                1 => PAPER,
                2 => MUTED,
                3 => RED,
                5 => 0x857864,
                _ => INK,
            };
            if matches!(b.action, Branch(_)) {
                f.fill_with(
                    r,
                    if b.kind == 1 { RED } else { DEEP },
                    12,
                    &Style {
                        alpha: if down || b.kind == 1 { 240 } else { 196 },
                        node: 4,
                        ..Style::default()
                    },
                )?;
            } else if b.kind == 8 {
                f.fill_with(
                    r,
                    DEEP,
                    21,
                    &Style {
                        alpha: if down { 255 } else { 190 },
                        ..Style::default()
                    },
                )?;
            } else if down || !matches!(b.kind, 2 | 3) {
                let bg = match (b.kind, down) {
                    (1, true) => 0x782519,
                    (1, false) => RED,
                    (_, true) => 0xd4c1a2,
                    (5, _) => 0xeae4d8,
                    _ => SAND,
                };
                if matches!(self.mode, Title | Menu) && b.kind == 0 && !down {
                    f.fill(
                        Rect::new(r.x + 6, r.y + r.h as i16 - 1, r.w - 12, 1),
                        0xcbbda6,
                    )?
                } else {
                    f.round(r, bg, if b.kind == 1 { 8 } else { 6 })?
                }
            }
            match b.kind {
                7 => {
                    if let Inspect(i) = b.action {
                        let first = self.photos(i).next().unwrap().scene;
                        self.art.thumb(f, i % 4, first, r.x + 7, r.y + 7)?;
                        text(
                            f,
                            Rect::new(r.x + 62, r.y + 3, 119, 28),
                            b.label,
                            18,
                            INK,
                            Align::Left,
                        )?;
                        text(
                            f,
                            Rect::new(r.x + 62, r.y + 29, 40, 27),
                            "差分",
                            16,
                            MUTED,
                            Align::Left,
                        )?;
                        fraction(
                            f,
                            Rect::new(r.x + 103, r.y + 29, 74, 27),
                            self.photos(i).count(),
                            ALBUMS[i].photos.len(),
                            JADE,
                        )?;
                    }
                }
                8 => text(
                    f,
                    r,
                    b.label,
                    if b.action == Back { 18 } else { 30 },
                    PAPER,
                    Align::Center,
                )?,
                5 if b.detail.is_empty() => text(f, r, b.label, 18, MUTED, Align::Center)?,
                4 | 5 => {
                    let (label, detail) = match b.action {
                        Recall(i) => {
                            let (name, line) = &self.notes[i];
                            (
                                if name.text().is_empty() {
                                    b.label
                                } else {
                                    name.text()
                                },
                                line.text(),
                            )
                        }
                        Load(i) | Save(i) if self.book.slots[i].pc != NONE => {
                            (b.label, self.book.notes[i].text())
                        }
                        _ => (b.label, b.detail),
                    };
                    text(
                        f,
                        Rect::new(r.x + 13, r.y + 3, r.w - 23, 25),
                        label,
                        16,
                        if b.kind == 5 { MUTED } else { JADE },
                        Align::Left,
                    )?;
                    text(
                        f,
                        Rect::new(r.x + 13, r.y + 27, r.w - 23, 31),
                        detail,
                        18,
                        color,
                        Align::Left,
                    )?
                }
                6 => {
                    text(
                        f,
                        Rect::new(r.x + 12, r.y, 98, r.h),
                        b.label,
                        19,
                        color,
                        Align::Left,
                    )?;
                    if let Setting(i @ (0 | 1 | 5)) = b.action {
                        number(
                            f,
                            Rect::new(r.x + 91, r.y, 51, r.h),
                            self.range(i).0 as usize,
                            17,
                            RED,
                        )?;
                        text(
                            f,
                            Rect::new(r.x + 141, r.y, 35, r.h),
                            if i == 1 { "px" } else { "ms" },
                            14,
                            MUTED,
                            Align::Left,
                        )?;
                    } else {
                        text(
                            f,
                            Rect::new(r.x + 108, r.y, 68, r.h),
                            b.detail,
                            18,
                            JADE,
                            Align::Right,
                        )?
                    }
                }
                _ => text(
                    f,
                    r,
                    b.label,
                    match b.kind {
                        1 => 22,
                        2 | 3 => 18,
                        _ => 19,
                    },
                    if matches!(b.action, Branch(_)) {
                        PAPER
                    } else {
                        color
                    },
                    Align::Center,
                )?,
            }
        }
        if self.toast_ms > 0 {
            f.round(Rect::new(28, 94, 156, 41), DEEP, 20)?;
            center(f, 94, 41, self.toast, 18, PAPER)?
        }
        Ok(())
    }
}
