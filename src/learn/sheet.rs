//! Drawing the Learn worksheet, and the hit map that comes back from drawing.
//!
//! The one genuinely new piece of machinery the anthink design asks for: the
//! rendered regions of the current page with what each one means, built as a
//! RETURNED VALUE of drawing so a region can never drift from what was painted
//! (docs/anthink-interaction.md). A child's mark is then a bbox lookup, never
//! shape recognition.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};

use crate::fb::{BBox, SCREEN_H, SCREEN_W};
use crate::script;
use crate::surface::{Surface, BLACK, FADED, WHITE};

use super::problems::{Blank, Chain, Kind, Op, Set, Shape, UnitAsk, SCENE_CELLS, SKIP_SHOWN};

const W: usize = SCREEN_W;
const H: usize = SCREEN_H;
const MARGIN: usize = W * 8 / 100;

/// Where the tutor's spoken feedback is written. Everything above belongs to
/// the exercise; everything below to the action boxes.
pub fn feedback_y() -> i32 {
    (H * 70 / 100) as i32
}

pub fn feedback_region() -> BBox {
    let mut b = BBox::empty();
    b.add(0, feedback_y() - 10, 0);
    b.add(W as i32 - 1, box_top() - 12, 0);
    b
}

pub fn box_top() -> i32 {
    (H - H * 8 / 100 - 40) as i32
}

/// What a mark can land on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Answer,
    Done,
    New,
    /// The MENU footer box: opens the topic-and-game picker.
    Menu,
    /// A choice box — a story path, or a picker entry — by index.
    Choice(usize),
}

/// The rendered regions of the current sheet.
#[derive(Clone, Debug)]
pub struct HitMap {
    /// The graded blank: on a practice sheet, the LAST question's box. The
    /// oracle marks only this one (the multi-question MVP); a mark and the
    /// verdict both anchor here.
    pub answer: BBox,
    pub done: BBox,
    pub new: BBox,
    /// The MENU footer box; empty only on the menu page itself.
    pub menu: BBox,
    /// Choice boxes (story paths, menu entries); empty elsewhere.
    pub choices: Vec<BBox>,
    /// Every answer box on the sheet, in question order (the last one is
    /// `answer`). DONE requires ink in each before the page commits.
    pub blanks: Vec<BBox>,
}

impl HitMap {
    /// A picker page's map: choice boxes and nothing else.
    pub fn choices_only(choices: Vec<BBox>) -> HitMap {
        HitMap {
            answer: BBox::empty(),
            done: BBox::empty(),
            new: BBox::empty(),
            menu: BBox::empty(),
            choices,
            blanks: Vec::new(),
        }
    }

    /// Which element a point (a stroke's centroid) landed on.
    pub fn hit(&self, x: i32, y: i32) -> Option<Target> {
        let inside = |b: &BBox| !b.is_empty() && x >= b.x0 && x <= b.x1 && y >= b.y0 && y <= b.y1;
        if inside(&self.done) {
            return Some(Target::Done);
        }
        if inside(&self.new) {
            return Some(Target::New);
        }
        if inside(&self.menu) {
            return Some(Target::Menu);
        }
        for (i, c) in self.choices.iter().enumerate() {
            if inside(c) {
                return Some(Target::Choice(i));
            }
        }
        if inside(&self.answer) {
            return Some(Target::Answer);
        }
        None
    }
}

/// Draw only the page footer — the NEW, MENU, and DONE decision boxes — and
/// return a hit map with everything else empty. The play pages start from
/// this and declare their own regions.
pub fn draw_footer(surf: &mut Surface, ui_font: &FontRef) -> HitMap {
    let done = draw_action_box(surf, ui_font, ActionBox::Done);
    let new = draw_action_box(surf, ui_font, ActionBox::New);
    let menu = draw_action_box(surf, ui_font, ActionBox::Menu);
    HitMap { answer: BBox::empty(), done, new, menu, choices: Vec::new(), blanks: Vec::new() }
}

/// A question's slice of the exercise area, top to bottom.
#[derive(Clone, Copy)]
struct Band {
    y0: i32,
    y1: i32,
}

impl Band {
    fn h(self) -> i32 {
        self.y1 - self.y0
    }
    fn mid(self) -> i32 {
        (self.y0 + self.y1) / 2
    }
}

/// What the sheet header shows: who is playing, their level, the streak
/// dots, and the session score.
pub struct Header<'a> {
    pub player: &'a str,
    pub level: u8,
    pub streak: u32,
    pub score: u32,
}

impl Header<'static> {
    /// A header with no player: tests and previews.
    #[cfg(test)]
    pub fn plain(level: u8, streak: u32, score: u32) -> Self {
        Header { player: "LEARN", level, streak, score }
    }
}

/// Draw the whole sheet for `set` onto a white page and return its hit map.
/// One question keeps the classic full-page figure; two to four stack in
/// numbered bands, each with its own blank — the LAST blank is the graded
/// `answer`. The header is the child's only visible progress chrome.
pub fn draw(surf: &mut Surface, ui_font: &FontRef, set: &Set, header: &Header) -> HitMap {
    let Header { player, level, streak, score } = *header;
    surf.fill_rect(0, 0, W, H, WHITE);

    // Header: what this page is, the session score, and the streak dots.
    // Quiet, top corners — the score takes the free top-center and only once
    // it exists, so the first page opens as calm as ever.
    print(surf, ui_font, &format!("{player} · LEVEL {level}"), 32.0, MARGIN, 40, BLACK);
    if score > 0 {
        let txt = format!("{score}");
        let px = 40.0;
        let r = 15;
        let tw = tight_width(ui_font, &txt, px);
        let left = (W as i32 - (2 * r + 14 + tw)) / 2;
        draw_star(surf, left + r, 56, r);
        print_tight_at(surf, ui_font, &txt, px, left + 2 * r + 14, 56, BLACK);
    }
    let dots = streak.min(5) as i32;
    for i in 0..dots {
        surf.stamp((W - MARGIN) as i32 - 20 - i * 44, 56, 11, BLACK);
    }

    // The instruction line, printed large enough for an early reader.
    print_centered(surf, ui_font, set.prompt, 46.0, (W / 2) as i32, (H * 13 / 100) as i32, BLACK);
    // A page from an old schoolbook names the book, quietly, for the grown-up.
    if let Some(source) = set.graded().source() {
        print_centered(surf, ui_font, source, 24.0, (W / 2) as i32, (H * 163 / 1000) as i32, FADED);
    }

    let n = set.items.len().max(1) as i32;
    let (top, bottom) = ((H * 18 / 100) as i32, feedback_y() - 24);
    let mut blanks = Vec::new();
    // Tick boxes, on a page answered by ticking: marked on the tablet.
    let mut choices = Vec::new();
    for (i, problem) in set.items.iter().enumerate() {
        let band = Band {
            y0: top + (bottom - top) * i as i32 / n,
            y1: top + (bottom - top) * (i as i32 + 1) / n,
        };
        if n > 1 {
            // The question number, out in the margin where figures never go.
            print_tight_centered(surf, ui_font, &format!("{}", i + 1), 38.0, (MARGIN / 2) as i32, band.mid(), BLACK);
        }
        let boxes: Vec<BBox> = match &problem.kind {
            // The full-page figures: always alone on their sheet.
            Kind::Bond { parts, blank, whole } => vec![draw_bond(surf, ui_font, *whole, *parts, *blank)],
            Kind::TenFrame { shown, make_ten } => vec![draw_ten_frame(surf, ui_font, *shown, *make_ten)],
            Kind::Array { rows, cols } => vec![draw_array(surf, ui_font, *rows, *cols)],
            Kind::Share { total, groups } => vec![draw_share(surf, ui_font, *total, *groups)],
            Kind::Trace { word } => vec![draw_trace(surf, ui_font, word)],
            Kind::Copy { line, cursive } => vec![draw_copy(surf, ui_font, line, *cursive)],
            Kind::Story { text, .. } => vec![draw_story(surf, ui_font, text)],
            Kind::BondChain(chain) => vec![draw_bond_chain(surf, ui_font, chain)],
            Kind::BridgeTen { a, b } => vec![draw_bridge_ten(surf, ui_font, *a, *b)],
            Kind::TraceNumber { number } => vec![draw_trace(surf, ui_font, &number.to_string())],
            Kind::Groups { groups, each } => vec![draw_groups(surf, ui_font, *groups, *each)],
            Kind::ShapeSides { shape, corners } => vec![draw_shape_sides(surf, ui_font, *shape, *corners)],
            Kind::CountShapes { target, scene } => vec![draw_count_shapes(surf, ui_font, *target, scene)],
            Kind::ShapePattern { cycle, shown } => vec![draw_shape_pattern(surf, cycle, *shown)],
            Kind::DrawShape { .. } => vec![draw_shape_frame(surf)],
            Kind::NameShape { shape, options } => {
                choices = draw_name_shape(surf, ui_font, *shape, options);
                vec![span(&choices)]
            }
            Kind::FindShape { options, .. } => {
                choices = draw_find_shape(surf, options);
                vec![span(&choices)]
            }
            Kind::QuickSum { a, op, b, options } => {
                choices = draw_quick_sum(surf, ui_font, *a, *op, *b, options);
                vec![span(&choices)]
            }
            Kind::NameFraction { parts, circle, options } => {
                choices = draw_name_fraction(surf, ui_font, *parts, *circle, options);
                vec![span(&choices)]
            }
            Kind::SumHunt { cells } => {
                choices = draw_sum_hunt(surf, ui_font, cells);
                vec![span(&choices)]
            }
            Kind::UnitBars { units, value, ask, names, thing, faded } => {
                draw_unit_bars(surf, ui_font, *units, *value, *ask, *names, thing, *faded)
            }
            Kind::FractionOf { num, den, whole } => vec![draw_fraction_of(surf, ui_font, *num, *den, *whole)],
            Kind::SmartCount { full, extra, ringed, gaps } => vec![draw_smart_count(surf, *full, *extra, *ringed, *gaps)],
            // The strategies: the answer box, after a faded step's box.
            Kind::TakeFromTen { a, b, faded } => draw_take_from_ten(surf, ui_font, *a, *b, *faded),
            Kind::Doubles { a, b, faded } => draw_doubles(surf, ui_font, *a, *b, *faded),
            Kind::Nine { a, op, faded } => draw_nine(surf, ui_font, *a, *op, *faded),
            Kind::SplitArray { rows, cols, faded } => draw_split_array(surf, ui_font, *rows, *cols, *faded),
            // The band figures: scale to their slice of the page.
            Kind::Equation { a, op, b } => vec![draw_equation(surf, ui_font, *a, *op, *b, band)],
            Kind::Bar { whole, parts, blank } => vec![draw_bar(surf, ui_font, *whole, *parts, *blank, band)],
            Kind::NumberLine { from, delta, top } => vec![draw_number_line(surf, ui_font, *from, *delta, *top, band)],
            Kind::PlaceValue { tens, ones } => vec![draw_place_value(surf, ui_font, *tens, *ones, band)],
            Kind::HundredWindow { center } => vec![draw_hundred_window(surf, ui_font, *center, band)],
            Kind::Compare { left, right } => vec![draw_compare(surf, ui_font, *left, *right, band)],
            Kind::CompareBars { big, small } => vec![draw_compare_bars(surf, ui_font, *big, *small, band)],
            Kind::SkipCount { start, step } => vec![draw_skip_count(surf, ui_font, *start, *step, band)],
            Kind::Column { a, op, b } => vec![draw_column(surf, ui_font, *a, *op, *b, band)],
            Kind::MissingFactor { a, product } => vec![equation_with_box_sized(
                surf, ui_font, &format!("{a} x "), &format!(" = {product}"), band.mid(), band_sizes(band),
            )],
        };
        // Every box DONE wants, in order; the last is the answer.
        blanks.extend(boxes);
    }

    // A tick-box page has no DONE: the tick is the answer, and nothing on
    // it is ever sent to the tutor.
    let done = if choices.is_empty() { draw_action_box(surf, ui_font, ActionBox::Done) } else { BBox::empty() };
    let new = draw_action_box(surf, ui_font, ActionBox::New);
    let menu = draw_action_box(surf, ui_font, ActionBox::Menu);
    let answer = blanks.last().copied().unwrap_or_else(BBox::empty);
    HitMap { answer, done, new, menu, choices, blanks }
}

/// The smallest box holding all of `boxes`.
fn span(boxes: &[BBox]) -> BBox {
    let mut b = BBox::empty();
    for c in boxes {
        b.add(c.x0, c.y0, 0);
        b.add(c.x1, c.y1, 0);
    }
    b
}

/// Three equal tick boxes in a row, `h` tall, starting at `y`.
fn choice_row(y: i32, h: i32) -> [(i32, i32, i32, i32); 3] {
    let gap = (W * 4 / 100) as i32;
    let w = ((W - 2 * MARGIN) as i32 - 2 * gap) / 3;
    [0, 1, 2].map(|i| (MARGIN as i32 + i * (w + gap), y, w, h))
}

/// One big shape, and its name to tick among three.
fn draw_name_shape(surf: &mut Surface, font: &FontRef, shape: Shape, options: &[Shape; 3]) -> Vec<BBox> {
    draw_shape(surf, shape, (W / 2) as i32, (H * 35 / 100) as i32, (H * 13 / 100) as i32, 5);
    choice_row((H * 54 / 100) as i32, (H * 9 / 100) as i32)
        .iter()
        .zip(options)
        .map(|(&(x, y, w, h), o)| label_box(surf, font, o.name(), x, y, w, h))
        .collect()
}

/// A bar or a circle in `parts` equal parts, the first shaded, and its
/// fraction to tick among three.
fn draw_name_fraction(surf: &mut Surface, font: &FontRef, parts: u32, circle: bool, options: &[u32; 3]) -> Vec<BBox> {
    let (cx, cy) = ((W / 2) as i32, (H * 34 / 100) as i32);
    if circle {
        let r = (H * 12 / 100) as i32;
        shade_sector(surf, cx, cy, r, parts);
        ring(surf, cx, cy, r, 5, BLACK);
        for k in 0..parts {
            let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::TAU / parts as f32;
            line(surf, cx, cy, cx + (a.cos() * r as f32) as i32, cy + (a.sin() * r as f32) as i32, 4, BLACK);
        }
    } else {
        let (w, h) = ((W * 64 / 100) as i32, (H * 9 / 100) as i32);
        let x0 = cx - w / 2;
        shade_rect(surf, x0, cy - h / 2, w / parts as i32, h);
        rect_outline(surf, x0, cy - h / 2, w, h, 5, BLACK);
        for k in 1..parts as i32 {
            let x = x0 + k * w / parts as i32;
            line(surf, x, cy - h / 2, x, cy + h / 2, 4, BLACK);
        }
    }
    choice_row((H * 54 / 100) as i32, (H * 10 / 100) as i32)
        .iter()
        .zip(options)
        .map(|(&(x, y, w, h), o)| {
            rect_outline(surf, x, y, w, h, 5, BLACK);
            print_tight_centered(surf, font, &format!("1/{o}"), 100.0, x + w / 2, y + h / 2, BLACK);
            let mut bb = BBox::empty();
            bb.add(x, y, 0);
            bb.add(x + w, y + h, 0);
            bb
        })
        .collect()
}

/// A SUM HUNT grid: each number in its own tick box, two across for four
/// numbers, three across for more, rows clear of the feedback line.
fn draw_sum_hunt(surf: &mut Surface, font: &FontRef, cells: &[u32]) -> Vec<BBox> {
    let cols = if cells.len() <= 4 { 2 } else { 3 };
    let rows = cells.len().div_ceil(cols) as i32;
    let gap = (W * 4 / 100) as i32;
    let w = ((W - 2 * MARGIN) as i32 - (cols as i32 - 1) * gap) / cols as i32;
    let (top, bottom) = ((H * 26 / 100) as i32, feedback_y() - 40);
    let h = ((bottom - top - (rows - 1) * gap) / rows).min((H * 12 / 100) as i32);
    cells
        .iter()
        .enumerate()
        .map(|(k, n)| {
            let (r, c) = ((k / cols) as i32, (k % cols) as i32);
            let (x, y) = (MARGIN as i32 + c * (w + gap), top + r * (h + gap));
            rect_outline(surf, x, y, w, h, 5, BLACK);
            print_tight_centered(surf, font, &n.to_string(), 100.0, x + w / 2, y + h / 2, BLACK);
            let mut b = BBox::empty();
            b.add(x, y, 0);
            b.add(x + w, y + h, 0);
            b
        })
        .collect()
}

/// Gray in a rectangle: the shaded part of a fraction bar.
fn shade_rect(surf: &mut Surface, x: i32, y: i32, w: i32, h: i32) {
    surf.fill_rect(x.max(0) as usize, y.max(0) as usize, w.max(0) as usize, h.max(0) as usize, FADED);
}

/// Gray in the first of `parts` equal sectors of a circle, clockwise from
/// twelve o'clock.
fn shade_sector(surf: &mut Surface, cx: i32, cy: i32, r: i32, parts: u32) {
    let span = std::f32::consts::TAU / parts as f32;
    for y in -r..=r {
        for x in -r..=r {
            if x * x + y * y > r * r {
                continue;
            }
            // Angle clockwise from straight up, in 0..TAU.
            let a = (x as f32).atan2(-y as f32).rem_euclid(std::f32::consts::TAU);
            if a < span {
                surf.put_px(cx + x, cy + y, FADED);
            }
        }
    }
}

/// Unit bars for "times as many": the sentence, then the small bar of one
/// unit over the big bar of `units` units on the same unit width, names to
/// the left. What is known is labeled; the answer box sits under the bars.
/// A two-step ask prints one unit's value over the small bar, or leaves a
/// box there once `faded`.
#[allow(clippy::too_many_arguments)]
fn draw_unit_bars(surf: &mut Surface, font: &FontRef, units: u32, value: u32, ask: UnitAsk, names: [&str; 2],
    thing: &str, faded: bool) -> Vec<BBox> {
    use super::problems::unit_sentence;
    let px = 48.0;
    let mut y = (H * 20 / 100) as i32;
    for row in script::wrap(font, &unit_sentence(units, value, ask, names, thing), px, (W - 2 * MARGIN) as f32) {
        print(surf, font, &row, px, MARGIN, y as usize, BLACK);
        y += (px * 1.4) as i32;
    }

    let (bw, bh) = box_size();
    let (sw, sh) = (bw * 3 / 5, bh / 2);
    let name_w = (W * 16 / 100) as i32;
    let x0 = MARGIN as i32 + name_w;
    let unit = ((W - MARGIN) as i32 - x0 - (W * 8 / 100) as i32) / 5;
    let bar_h = (H * 5 / 100) as i32;
    // The small bar sits under the sentence with room above it for one
    // unit's value or its box.
    let small_y = (y + 20 + sh + 30).max((H * 33 / 100) as i32);
    let big_y = small_y + bar_h + (H * 4 / 100) as i32;
    for (name, n, top) in [(names[0], 1, small_y), (names[1], units as i32, big_y)] {
        print_tight_at(surf, font, name, 44.0, MARGIN as i32, top + bar_h / 2, BLACK);
        rect_outline(surf, x0, top, n * unit, bar_h, 4, BLACK);
        for k in 1..n {
            line(surf, x0 + k * unit, top, x0 + k * unit, top + bar_h, 3, BLACK);
        }
    }

    // What the sentence gives: one unit (over the small bar), or the big
    // bar's total (bracketed under it).
    let whole = units * value;
    let over_small = small_y - 44;
    let mut steps = Vec::new();
    match ask {
        UnitAsk::Whole => print_tight_centered(surf, font, &value.to_string(), 52.0, x0 + unit / 2, over_small, BLACK),
        UnitAsk::Unit => {}
        UnitAsk::Total | UnitAsk::More => {
            if faded {
                steps.push(answer_box(surf, x0 + unit / 2 - sw / 2, small_y - 14 - sh, sw, sh));
            } else {
                print_tight_centered(surf, font, &value.to_string(), 52.0, x0 + unit / 2, over_small, BLACK);
            }
        }
    }
    if ask != UnitAsk::Whole {
        let under = big_y + bar_h + 22;
        let x1 = x0 + units as i32 * unit;
        line(surf, x0, under, x1, under, 3, BLACK);
        line(surf, x0, under - 12, x0, under, 3, BLACK);
        line(surf, x1, under - 12, x1, under, 3, BLACK);
        print_tight_centered(surf, font, &whole.to_string(), 52.0, (x0 + x1) / 2, under + 44, BLACK);
    }

    // The answer row clears the total's label under the big bar.
    let cy = (big_y + bar_h + 100 + bh * 2 / 5 + 40).min(feedback_y() - 30 - bh * 2 / 5);
    let (lead, tail) = match ask {
        UnitAsk::Whole => (format!("{} HAS ", names[1]), String::new()),
        UnitAsk::Unit => (format!("{} HAS ", names[0]), String::new()),
        UnitAsk::Total => ("IN ALL ".to_string(), String::new()),
        UnitAsk::More => (format!("{} HAS ", names[1]), " MORE".to_string()),
    };
    steps.push(equation_with_box_sized(surf, font, &lead, &tail, cy, (64.0, bw, bh * 4 / 5)));
    steps
}

/// Dots in rows of five, two rows to a ten, tens side by side, then the
/// extra dots on a row of their own; the answer box below. With `gaps` the
/// tens are drawn as ten-frames and a gap is an empty cell; `ringed` boxes
/// each row of five.
fn draw_smart_count(surf: &mut Surface, full: u32, extra: u32, ringed: bool, gaps: u64) -> BBox {
    let cell = (W * 15 / 200) as i32;
    let frame_w = 5 * cell;
    let tens = full.div_ceil(2) as i32;
    let across = tens.min(2);
    let x_start = (W as i32 - (across * frame_w + (across - 1) * cell / 2)) / 2;
    let y_start = (H * 24 / 100) as i32;
    let line_h = 2 * cell + cell / 2;
    let r = cell * 30 / 100;
    for row in 0..full as i32 {
        let ten = row / 2;
        let fx = x_start + (ten % 2) * (frame_w + cell / 2);
        let fy = y_start + (ten / 2) * line_h + (row % 2) * cell;
        if gaps != 0 {
            rect_outline(surf, fx, fy, frame_w, cell, 3, BLACK);
            for c in 1..5 {
                line(surf, fx + c * cell, fy, fx + c * cell, fy + cell, 2, BLACK);
            }
        } else if ringed {
            rect_outline(surf, fx + cell / 8, fy + cell / 8, frame_w - cell / 4, cell - cell / 4, 3, BLACK);
        }
        for c in 0..5 {
            if gaps & (1 << (row * 5 + c)) == 0 {
                surf.stamp(fx + c * cell + cell / 2, fy + cell / 2, r, BLACK);
            }
        }
    }
    let lines = (tens + 1) / 2;
    let mut bottom = y_start + lines * line_h - cell / 2;
    if extra > 0 {
        let fy = y_start + lines * line_h;
        for c in 0..extra as i32 {
            surf.stamp(x_start + c * cell + cell / 2, fy + cell / 2, r, BLACK);
        }
        bottom = fy + cell;
    }
    let (_, bh) = box_size();
    let cy = (bottom + 70 + bh / 2).min(feedback_y() - 30 - bh / 2);
    answer_box_centered(surf, (W / 2) as i32, cy)
}

/// `num/den of whole = [ ]` over a bar of `whole` cut into `den` equal
/// parts, `num` of them shaded and bracketed; the whole bracketed above.
fn draw_fraction_of(surf: &mut Surface, font: &FontRef, num: u32, den: u32, whole: u32) -> BBox {
    let answer = equation_with_box(surf, font, &format!("{num}/{den} of {whole} = "), "", (H * 25 / 100) as i32);
    let (w, h) = ((W * 76 / 100) as i32, (H * 8 / 100) as i32);
    let x0 = (W as i32 - w) / 2;
    let top = (H * 44 / 100) as i32;
    let part = w / den as i32;
    shade_rect(surf, x0, top, part * num as i32, h);
    rect_outline(surf, x0, top, w, h, 5, BLACK);
    for k in 1..den as i32 {
        line(surf, x0 + k * part, top, x0 + k * part, top + h, 4, BLACK);
    }
    // The whole, bracketed above the bar.
    let over = top - 24;
    line(surf, x0, over, x0 + w, over, 3, BLACK);
    line(surf, x0, over, x0, over + 12, 3, BLACK);
    line(surf, x0 + w, over, x0 + w, over + 12, 3, BLACK);
    print_tight_centered(surf, font, &whole.to_string(), 56.0, x0 + w / 2, over - 44, BLACK);
    // The shaded parts, bracketed below with no number: that is the answer.
    let under = top + h + 24;
    let x1 = x0 + part * num as i32;
    line(surf, x0, under, x1, under, 3, BLACK);
    line(surf, x0, under - 12, x0, under, 3, BLACK);
    line(surf, x1, under - 12, x1, under, 3, BLACK);
    answer
}

/// A sum with a question mark for its answer, and three answers to tick.
fn draw_quick_sum(surf: &mut Surface, font: &FontRef, a: u32, op: Op, b: u32, options: &[u32; 3]) -> Vec<BBox> {
    let sum = format!("{a} {} {b} = ?", op.glyph());
    print_tight_centered(surf, font, &sum, 130.0, (W / 2) as i32, (H * 33 / 100) as i32, BLACK);
    choice_row((H * 47 / 100) as i32, (H * 12 / 100) as i32)
        .iter()
        .zip(options)
        .map(|(&(x, y, w, h), o)| {
            rect_outline(surf, x, y, w, h, 5, BLACK);
            print_tight_centered(surf, font, &o.to_string(), 110.0, x + w / 2, y + h / 2, BLACK);
            let mut bb = BBox::empty();
            bb.add(x, y, 0);
            bb.add(x + w, y + h, 0);
            bb
        })
        .collect()
}

/// Three shapes, each in its own tick box.
fn draw_find_shape(surf: &mut Surface, options: &[Shape; 3]) -> Vec<BBox> {
    let rows = choice_row((H * 26 / 100) as i32, 0);
    rows.iter()
        .zip(options)
        .map(|(&(x, y, w, _), &o)| {
            rect_outline(surf, x, y, w, w, 4, BLACK);
            draw_shape(surf, o, x + w / 2, y + w / 2, w * 36 / 100, 4);
            let mut b = BBox::empty();
            b.add(x, y, 0);
            b.add(x + w, y + w, 0);
            b
        })
        .collect()
}

/// Repaint the decision boxes: called after an absorbed mark's white-out,
/// which may have clipped a box edge or label.
pub fn refresh_boxes(surf: &mut Surface, ui_font: &FontRef) {
    let _ = draw_action_box(surf, ui_font, ActionBox::Done);
    let _ = draw_action_box(surf, ui_font, ActionBox::New);
    let _ = draw_action_box(surf, ui_font, ActionBox::Menu);
}

// ---- the figures ----------------------------------------------------------

fn draw_bond(surf: &mut Surface, font: &FontRef, whole: u32, parts: [u32; 2], blank: Blank) -> BBox {
    let r = (W * 9 / 100) as i32;
    let cx = (W / 2) as i32;
    let (wy, py) = ((H * 30 / 100) as i32, (H * 52 / 100) as i32);
    let dx = (W * 18 / 100) as i32;
    let centers = [(cx, wy), (cx - dx, py), (cx + dx, py)]; // whole, part 0, part 1

    // Connectors first so the rings sit on top of their ends.
    for &(px, py2) in &centers[1..] {
        line(surf, cx, wy, px, py2, 4, BLACK);
    }

    let blank_i = match blank {
        Blank::Whole => 0,
        Blank::Part(i) => 1 + i,
    };
    let values = [whole, parts[0], parts[1]];
    let mut answer = BBox::empty();
    for (i, &(x, y)) in centers.iter().enumerate() {
        // Blot the connector out of the circle's interior.
        surf.stamp(x, y, r - 3, WHITE);
        ring(surf, x, y, r, if i == blank_i { 9 } else { 5 }, BLACK);
        if i == blank_i {
            answer.add(x - r + 12, y - r + 12, 0);
            answer.add(x + r - 12, y + r - 12, 0);
        } else {
            print_tight_centered(surf, font, &values[i].to_string(), 130.0, x, y, BLACK);
        }
    }
    answer
}

/// Chained bonds: each bond's whole above its two parts, rows down the page.
/// Solved blanks print like the given numbers; the blank being filled now
/// wears a heavy ring and an outer halo; blanks still to come are empty
/// rings. Seven circles draw a size smaller than five.
fn draw_bond_chain(surf: &mut Surface, font: &FontRef, chain: &Chain) -> BBox {
    let small = chain.values.len() > 5;
    let r = (W * if small { 7 } else { 8 } / 100) as i32;
    let px = if small { 86.0 } else { 100.0 };
    let deep = chain.at.iter().any(|&(row, _)| row >= 3);
    let rows: &[usize] = if deep { &[25, 37, 49, 61] } else { &[25, 41, 57] };
    let place = |i: usize| {
        let (row, x) = chain.at[i];
        ((W * x as usize / 1000) as i32, (H * rows[row as usize] / 100) as i32)
    };

    // Connectors first so the rings sit on top of their ends.
    for &(w, parts) in &chain.bonds {
        let (wx, wy) = place(w);
        for p in parts {
            let (x, y) = place(p);
            line(surf, wx, wy, x, y, 4, BLACK);
        }
    }

    let mut answer = BBox::empty();
    for (i, &value) in chain.values.iter().enumerate() {
        let (x, y) = place(i);
        if i == chain.blank() {
            surf.stamp(x, y, r + 16, WHITE);
            ring(surf, x, y, r, 9, BLACK);
            ring(surf, x, y, r + 16, 3, BLACK);
            answer.add(x - r + 12, y - r + 12, 0);
            answer.add(x + r - 12, y + r - 12, 0);
            continue;
        }
        surf.stamp(x, y, r - 3, WHITE);
        ring(surf, x, y, r, 5, BLACK);
        let open = chain.order.contains(&i) && !chain.is_solved(i);
        if !open {
            print_tight_centered(surf, font, &value.to_string(), px, x, y, BLACK);
        }
    }
    answer
}

/// Adding by making ten: `a + b = [ ]` with a bond hanging from `b` that
/// splits it into what `a` needs to reach ten and the rest. The bond is
/// printed in full; it is the strategy shown, and the sum is the question.
fn draw_bridge_ten(surf: &mut Surface, font: &FontRef, a: u32, b: u32) -> BBox {
    let px = 120.0;
    let gap = 36;
    let cy = (H * 30 / 100) as i32;
    let (bw, bh) = box_size();
    let tokens = [a.to_string(), "+".to_string(), b.to_string(), "=".to_string()];
    let widths: Vec<i32> = tokens.iter().map(|t| tight_width(font, t, px)).collect();
    let total = widths.iter().sum::<i32>() + gap * tokens.len() as i32 + bw;
    let mut x = (W as i32 - total) / 2;
    let mut b_cx = x;
    for (i, (t, w)) in tokens.iter().zip(&widths).enumerate() {
        print_tight_at(surf, font, t, px, x, cy, BLACK);
        if i == 2 {
            b_cx = x + w / 2;
        }
        x += w + gap;
    }
    let answer = answer_box(surf, x, cy - bh / 2, bw, bh);

    let r = (W * 6 / 100) as i32;
    let top = cy + tight_text_height(font, &b.to_string(), px) / 2 + 24;
    let by = cy + (H * 17 / 100) as i32;
    let dx = (W * 9 / 100) as i32;
    let need = 10 - a;
    for (x, value) in [(b_cx - dx, need), (b_cx + dx, b - need)] {
        line(surf, b_cx, top, x, by, 4, BLACK);
        surf.stamp(x, by, r - 3, WHITE);
        ring(surf, x, by, r, 5, BLACK);
        print_tight_centered(surf, font, &value.to_string(), 90.0, x, by, BLACK);
    }
    answer
}

/// A printed strategy step, `lead` then its result, centered on `cy`: the
/// result printed, or, once the child has earned it, a box for them to fill.
/// Returns the box when there is one. A step sits on its own row, well clear
/// of the answer box, so ink in it never reaches the answer's crop.
fn step_row(surf: &mut Surface, font: &FontRef, lead: &str, result: u32, faded: bool, cy: i32) -> Option<BBox> {
    let px = 84.0;
    if faded {
        let (bw, bh) = box_size();
        Some(equation_with_box_sized(surf, font, lead, "", cy, (px, bw * 3 / 4, bh * 3 / 4)))
    } else {
        print_tight_centered(surf, font, &format!("{lead}{result}"), px, (W / 2) as i32, cy, BLACK);
        None
    }
}

/// The step box, if any, then the answer: the order `HitMap::blanks` wants.
fn step_then_answer(step: Option<BBox>, answer: BBox) -> Vec<BBox> {
    step.into_iter().chain([answer]).collect()
}

/// `tokens` then an answer box as one centered row at the full-page size.
/// Returns the box and each token's center x.
fn row_with_box(surf: &mut Surface, font: &FontRef, tokens: &[String], cy: i32) -> (BBox, Vec<i32>) {
    let px = 120.0;
    let gap = 36;
    let (bw, bh) = box_size();
    let widths: Vec<i32> = tokens.iter().map(|t| tight_width(font, t, px)).collect();
    let total = widths.iter().sum::<i32>() + gap * tokens.len() as i32 + bw;
    let mut x = (W as i32 - total) / 2;
    let mut centers = Vec::new();
    for (t, w) in tokens.iter().zip(&widths) {
        print_tight_at(surf, font, t, px, x, cy, BLACK);
        centers.push(x + w / 2);
        x += w + gap;
    }
    (answer_box(surf, x, cy - bh / 2, bw, bh), centers)
}

/// Taking away across ten: `a - b = [ ]`, a bond under `a` splitting it into
/// 10 and its ones, and under the ten the step `10 - b`, printed or a box.
fn draw_take_from_ten(surf: &mut Surface, font: &FontRef, a: u32, b: u32, faded: bool) -> Vec<BBox> {
    let cy = (H * 28 / 100) as i32;
    let tokens = [a.to_string(), "-".to_string(), b.to_string(), "=".to_string()];
    let (answer, centers) = row_with_box(surf, font, &tokens, cy);
    let a_cx = centers[0];
    let r = (W * 6 / 100) as i32;
    let top = cy + tight_text_height(font, &a.to_string(), 120.0) / 2 + 24;
    let by = cy + (H * 16 / 100) as i32;
    let dx = (W * 9 / 100) as i32;
    let ten_x = a_cx - dx;
    for (x, value) in [(ten_x, 10), (a_cx + dx, a - 10)] {
        line(surf, a_cx, top, x, by, 4, BLACK);
        surf.stamp(x, by, r - 3, WHITE);
        ring(surf, x, by, r, 5, BLACK);
        print_tight_centered(surf, font, &value.to_string(), 90.0, x, by, BLACK);
    }
    let step = step_row(surf, font, &format!("10 - {b} = "), 10 - b, faded, by + (H * 17 / 100) as i32);
    step_then_answer(step, answer)
}

/// A double or a near double: `a + b = [ ]` over two rows of dots, the
/// first `a`, the second `b`, lined up so the pairs show; a near double's
/// extra dot is ringed, and its double printed as a step (or a box).
fn draw_doubles(surf: &mut Surface, font: &FontRef, a: u32, b: u32, faded: bool) -> Vec<BBox> {
    let cy = (H * 26 / 100) as i32;
    let (answer, _) = row_with_box(surf, font, &[a.to_string(), "+".to_string(), b.to_string(), "=".to_string()], cy);
    let gap = (W * 7 / 100) as i32;
    let x0 = (W as i32 - (a.max(b) as i32 - 1) * gap) / 2;
    let rows = [(a, (H * 41 / 100) as i32), (b, (H * 49 / 100) as i32)];
    let double = a.min(b);
    for (n, y) in rows {
        for k in 0..n as i32 {
            let x = x0 + k * gap;
            surf.stamp(x, y, gap * 24 / 100, BLACK);
            if k as u32 == double {
                ring(surf, x, y, gap * 42 / 100, 4, BLACK);
            }
        }
    }
    if a == b {
        return vec![answer];
    }
    let step_y = (H * 61 / 100) as i32;
    let step = step_row(surf, font, &format!("{double} + {double} = "), 2 * double, faded, step_y);
    print_centered(surf, font, "AND 1 MORE", 40.0, (W / 2) as i32, step_y + (W * 14 / 100) as i32 * 3 / 8 + 50, BLACK);
    step_then_answer(step, answer)
}

/// A break-apart times fact: `rows x cols = [ ]` over a dot array cut by a
/// dashed line into the two parts `split_of` names, each labeled with its
/// fact. Printed, the top row reads `6 x 7 = 35 + 7 = [ ]`; faded, the part
/// products are boxes and the top row is the bare fact. The 9s draw ten
/// rows with the last crossed out: ten groups less one.
fn draw_split_array(surf: &mut Surface, font: &FontRef, rows: u32, cols: u32, faded: bool) -> Vec<BBox> {
    let (first, second, take) = crate::learn::problems::split_of(rows);
    let (p1, p2) = (first * cols, second * cols);
    let cy = (H * 24 / 100) as i32;
    let mut tokens = vec![rows.to_string(), "x".into(), cols.to_string(), "=".into()];
    if !faded {
        let g = if take { "-" } else { "+" };
        tokens.extend([p1.to_string(), g.into(), p2.to_string(), "=".into()]);
    }
    let (answer, _) = row_with_box(surf, font, &tokens, cy);

    // The array: `drawn` rows, cut after `drawn - second`.
    let drawn = if take { first } else { first + second } as i32;
    let cut = drawn - second as i32;
    let (y_top, y_bot) = ((H * 37 / 100) as i32, (H * 66 / 100) as i32);
    // Capped so the widest array stops a dot short of the part labels.
    let gap = ((y_bot - y_top) / (drawn + 1)).min(90).min((W * 36 / 100) as i32 / (cols as i32 - 1).max(1));
    let x0 = (W * 12 / 100) as i32;
    let x_last = x0 + (cols as i32 - 1) * gap;
    let row_y = |k: i32| y_top + gap / 2 + k * gap + if k >= cut { gap } else { 0 };
    for k in 0..drawn {
        for c in 0..cols as i32 {
            surf.stamp(x0 + c * gap, row_y(k), gap * 26 / 100, BLACK);
        }
    }
    let cut_y = (row_y(cut - 1) + row_y(cut)) / 2;
    dashed_hline(surf, x0 - gap / 2, x_last + gap / 2, cut_y, 2, BLACK);
    if take {
        let y = row_y(drawn - 1);
        line(surf, x0 - gap / 2, y, x_last + gap / 2, y, 5, BLACK);
    }

    // Each part's fact, to the right of its rows: printed, or a box to fill.
    let (bw, bh) = box_size();
    let (sw, sh) = (bw * 3 / 5, bh * 3 / 5);
    let lx = (W * 56 / 100) as i32;
    let c1 = ((row_y(0) + row_y(cut - 1)) / 2).max(answer.y1 + 130 + sh / 2);
    let c2 = ((row_y(cut) + row_y(drawn - 1)) / 2).max(c1 + sh + 24);
    let mut steps = Vec::new();
    for (n, product, y) in [(first, p1, c1), (second, p2, c2)] {
        let lead = format!("{n} x {cols} = ");
        if faded {
            print_tight_at(surf, font, &lead, 72.0, lx, y, BLACK);
            let x = lx + tight_width(font, &lead, 72.0) + 16;
            steps.push(answer_box(surf, x, y - sh / 2, sw, sh));
        } else {
            print_tight_at(surf, font, &format!("{lead}{product}"), 72.0, lx, y, BLACK);
        }
    }
    steps.push(answer);
    steps
}

/// Adding or taking 9: `a ± 9 = [ ]`, the step `a ± 10` printed (or a box),
/// and a number line with a ten-jump from `a` and one step back. The landing
/// number, the answer, is never labeled; nor is `a ± 10` once it is a box.
fn draw_nine(surf: &mut Surface, font: &FontRef, a: u32, op: Op, faded: bool) -> Vec<BBox> {
    let cy = (H * 25 / 100) as i32;
    let g = op.glyph();
    let (answer, _) = row_with_box(surf, font, &[a.to_string(), g.to_string(), "9".to_string(), "=".to_string()], cy);
    let ten = if op == Op::Add { a + 10 } else { a - 10 };
    let step = step_row(surf, font, &format!("{a} {g} 10 = "), ten, faded, (H * 44 / 100) as i32);

    // Twelve unit steps, from one before the start to one past the jump.
    let (x0, x1) = (MARGIN as i32, (W - MARGIN) as i32);
    let unit = (x1 - x0) / 12;
    let line_y = (H * 62 / 100) as i32;
    line(surf, x0, line_y, x1, line_y, 3, BLACK);
    let (lo, dir) = if op == Op::Add { (a - 1, 1i32) } else { (a - 11, -1) };
    let x_of = |n: u32| x0 + (n - lo) as i32 * unit;
    for k in 0..=12 {
        let x = x0 + k * unit;
        line(surf, x, line_y - 12, x, line_y + 12, 2, BLACK);
    }
    // The labels sit above the line, outside the ten-jump, so the step back
    // below the line never runs through them.
    let label = |surf: &mut Surface, n: u32, out: i32| {
        print_tight_centered(surf, font, &n.to_string(), 34.0, x_of(n) + out * unit / 2, line_y - 36, BLACK);
    };
    label(surf, a, -dir);
    if !faded {
        label(surf, ten, dir);
    }
    let (start, jump) = (x_of(a), x_of(ten));
    arc(surf, start, jump, line_y - 6, (H * 9 / 100) as i32);
    print_tight_centered(surf, font, if dir > 0 { "+10" } else { "-10" }, 40.0, (start + jump) / 2, line_y - (H * 11 / 100) as i32, BLACK);
    let back = jump - dir * unit;
    arc(surf, jump, back, line_y + 6, -((H * 4 / 100) as i32));
    print_tight_centered(surf, font, if dir > 0 { "-1" } else { "+1" }, 40.0, (jump + back) / 2, line_y + (H * 8 / 100) as i32, BLACK);
    step_then_answer(step, answer)
}

/// The comparison bar model: the long bar over the short one on a shared
/// unit, the short bar's missing length outlined dashed and bracketed, the
/// box under the bracket.
fn draw_compare_bars(surf: &mut Surface, font: &FontRef, big: u32, small: u32, band: Band) -> BBox {
    let h = band.h();
    let (x0, x1) = (MARGIN as i32, (W - MARGIN) as i32);
    let bar_h = (h * 20 / 100).min(110);
    let y_big = band.y0 + h * 6 / 100;
    let y_small = y_big + bar_h + h * 8 / 100;
    let unit = (x1 - x0) / big.max(1) as i32;
    let (big_end, small_end) = (x0 + unit * big as i32, x0 + unit * small as i32);
    rect_outline(surf, x0, y_big, big_end - x0, bar_h, 5, BLACK);
    rect_outline(surf, x0, y_small, small_end - x0, bar_h, 5, BLACK);
    let label_px = (bar_h as f32 * 0.6).min(72.0);
    print_tight_centered(surf, font, &big.to_string(), label_px, (x0 + big_end) / 2, y_big + bar_h / 2, BLACK);
    print_tight_centered(surf, font, &small.to_string(), label_px, (x0 + small_end) / 2, y_small + bar_h / 2, BLACK);

    // The difference: where the short bar would have to grow to.
    dashed_hline(surf, small_end, big_end, y_small + 1, 2, BLACK);
    dashed_hline(surf, small_end, big_end, y_small + bar_h - 2, 2, BLACK);
    dashed_vline(surf, big_end - 2, y_small, y_small + bar_h, 2, BLACK);

    let brk_y = y_small + bar_h + h * 6 / 100;
    line(surf, small_end, brk_y, big_end, brk_y, 3, BLACK);
    line(surf, small_end, brk_y - 14, small_end, brk_y, 3, BLACK);
    line(surf, big_end, brk_y - 14, big_end, brk_y, 3, BLACK);
    let side = (h * 32 / 100).min(160);
    let bx = ((small_end + big_end) / 2 - side / 2).clamp(x0, x1 - side);
    answer_box(surf, bx, brk_y + 16, side, side)
}

/// Skip counting: four terms and a box for the fifth, shrunk to the
/// content width when the numbers run long.
fn draw_skip_count(surf: &mut Surface, font: &FontRef, start: u32, step: u32, band: Band) -> BBox {
    let terms: Vec<String> = (0..SKIP_SHOWN).map(|k| (start + k * step).to_string()).collect();
    let lead = format!("{},", terms.join(",  "));
    let (mut px, bw, bh) = band_sizes(band);
    let max_w = (W - 2 * MARGIN) as i32 - 24 - bw;
    let lead_w = tight_width(font, &lead, px);
    if lead_w > max_w {
        px *= max_w as f32 / lead_w as f32;
    }
    equation_with_box_sized(surf, font, &lead, "", band.mid(), (px, bw, bh))
}

fn draw_ten_frame(surf: &mut Surface, font: &FontRef, shown: u32, make_ten: bool) -> BBox {
    let cell = (W * 9 / 100) as i32;
    let x0 = (W as i32 - 5 * cell) / 2;
    let y0 = (H * 22 / 100) as i32;
    for row in 0..=2 {
        line(surf, x0, y0 + row * cell, x0 + 5 * cell, y0 + row * cell, 2, BLACK);
    }
    for col in 0..=5 {
        line(surf, x0 + col * cell, y0, x0 + col * cell, y0 + 2 * cell, 2, BLACK);
    }
    for i in 0..shown.min(10) as i32 {
        let (row, col) = (i / 5, i % 5);
        surf.stamp(x0 + col * cell + cell / 2, y0 + row * cell + cell / 2, cell * 30 / 100, BLACK);
    }

    let eq_y = y0 + 2 * cell + (H * 12 / 100) as i32;
    if make_ten {
        equation_with_box(surf, font, &format!("{shown} + "), " = 10", eq_y)
    } else {
        answer_box_centered(surf, (W / 2) as i32, eq_y)
    }
}

fn draw_equation(surf: &mut Surface, font: &FontRef, a: u32, op: Op, b: u32, band: Band) -> BBox {
    equation_with_box_sized(surf, font, &format!("{a} {} {b} = ", op.glyph()), "", band.mid(), band_sizes(band))
}

/// Print, box, and box sizes that fit a band: the full-page sizes, shrunk
/// only when the slice is too short for them.
fn band_sizes(band: Band) -> (f32, i32, i32) {
    let h = band.h();
    let (bw, bh) = box_size();
    let px = (120.0f32).min(h as f32 * 0.42).max(56.0);
    (px, bw.min(h * 78 / 100), bh.min(h * 70 / 100))
}

/// Two numbers with an empty box between: the child writes <, =, or >.
fn draw_compare(surf: &mut Surface, font: &FontRef, left: u32, right: u32, band: Band) -> BBox {
    equation_with_box_sized(surf, font, &format!("{left} "), &format!(" {right}"), band.mid(), band_sizes(band))
}

/// The part-whole bar model: one bar split proportionally into two segments,
/// the whole bracketed beneath. The blank number's place holds the box.
fn draw_bar(surf: &mut Surface, font: &FontRef, whole: u32, parts: [u32; 2], blank: Blank, band: Band) -> BBox {
    let h = band.h();
    let (x0, x1) = (MARGIN as i32, (W - MARGIN) as i32);
    let bar_h = (h * 32 / 100).min(150);
    let bar_y = band.y0 + h * 8 / 100;
    let split = x0 + (x1 - x0) * parts[0] as i32 / whole.max(1) as i32;
    rect_outline(surf, x0, bar_y, x1 - x0, bar_h, 5, BLACK);
    line(surf, split, bar_y, split, bar_y + bar_h, 3, BLACK);

    let label_px = (bar_h as f32 * 0.55).min(80.0);
    let box_side = (bar_h - 24).min(130);
    let mut answer = BBox::empty();
    let seg_mid = [(x0 + split) / 2, (split + x1) / 2];
    for (i, &cx) in seg_mid.iter().enumerate() {
        if blank == Blank::Part(i) {
            answer = answer_box(surf, cx - box_side / 2, bar_y + (bar_h - box_side) / 2, box_side, box_side);
        } else {
            print_tight_centered(surf, font, &parts[i].to_string(), label_px, cx, bar_y + bar_h / 2, BLACK);
        }
    }

    // The whole: a bracket under the full bar, its number (or box) beneath.
    let brk_y = bar_y + bar_h + h * 8 / 100;
    line(surf, x0, brk_y, x1, brk_y, 3, BLACK);
    line(surf, x0, brk_y - 14, x0, brk_y, 3, BLACK);
    line(surf, x1, brk_y - 14, x1, brk_y, 3, BLACK);
    let cx = (x0 + x1) / 2;
    let whole_y = brk_y + h * 10 / 100 + box_side / 2;
    if blank == Blank::Whole {
        answer = answer_box(surf, cx - box_side / 2, whole_y - box_side / 2, box_side, box_side);
    } else {
        print_tight_centered(surf, font, &whole.to_string(), label_px, cx, whole_y, BLACK);
    }
    answer
}

/// A number-line walk: the sum printed with its box above, the line below
/// with a labeled tick per number and one arc per unit hop.
fn draw_number_line(surf: &mut Surface, font: &FontRef, from: u32, delta: i32, top: u32, band: Band) -> BBox {
    let h = band.h();
    let (sign, n) = if delta >= 0 { ('+', delta) } else { ('-', -delta) };
    let (_, bw, bh) = band_sizes(band);
    let eq_px = (h as f32 * 0.28).min(100.0);
    let answer = equation_with_box_sized(
        surf,
        font,
        &format!("{from} {sign} {n} = "),
        "",
        band.y0 + h * 28 / 100,
        (eq_px, (bw * 3 / 4).max(110), (bh * 3 / 4).max(110)),
    );

    let (x0, x1) = (MARGIN as i32, (W - MARGIN) as i32);
    let line_y = band.y1 - h * 18 / 100;
    line(surf, x0, line_y, x1, line_y, 3, BLACK);
    let step = (x1 - x0) / top as i32;
    for t in 0..=top as i32 {
        let x = x0 + t * step;
        line(surf, x, line_y - 12, x, line_y + 12, 2, BLACK);
        print_tight_centered(surf, font, &t.to_string(), 26.0, x, line_y + 40, BLACK);
    }
    // One arc per unit hop, from `from` toward the landing number.
    let hop_h = (h * 14 / 100).min(64);
    let dir = if delta >= 0 { 1 } else { -1 };
    for k in 0..n {
        let a = x0 + (from as i32 + dir * k) * step;
        let b = a + dir * step;
        arc(surf, a, b, line_y - 6, hop_h);
    }
    answer
}

/// An arch from `xa` to `xb` rising `rise` above `y`, drawn as a polyline.
fn arc(surf: &mut Surface, xa: i32, xb: i32, y: i32, rise: i32) {
    let steps = 10;
    let mut prev = (xa, y);
    for s in 1..=steps {
        let t = s as f32 / steps as f32;
        let x = xa as f32 + (xb - xa) as f32 * t;
        let ang = std::f32::consts::PI * t;
        let py = y as f32 - ang.sin() * rise as f32;
        let cur = (x as i32, py as i32);
        surf.brush_line(prev.0, prev.1, cur.0, cur.1, 3, BLACK);
        prev = cur;
    }
}

/// The place-value chart: TENS and ONES columns of discs, the number box to
/// the right. Ten-discs are rings labeled 10; one-discs are dots.
fn draw_place_value(surf: &mut Surface, font: &FontRef, tens: u32, ones: u32, band: Band) -> BBox {
    let h = band.h();
    let cw = ((W as i32 - 2 * MARGIN as i32) * 22 / 100).min(280);
    let ch = (h * 78 / 100).min(560);
    let box_side = (h * 34 / 100).min(150);
    let total_w = 2 * cw + 60 + box_side + 60;
    let x0 = (W as i32 - total_w) / 2;
    let y0 = band.y0 + (h - ch) / 2;

    rect_outline(surf, x0, y0, 2 * cw, ch, 4, BLACK);
    line(surf, x0 + cw, y0, x0 + cw, y0 + ch, 3, BLACK);
    let head_h = (ch * 16 / 100).min(70);
    line(surf, x0, y0 + head_h, x0 + 2 * cw, y0 + head_h, 2, BLACK);
    print_tight_centered(surf, font, "TENS", 30.0, x0 + cw / 2, y0 + head_h / 2, BLACK);
    print_tight_centered(surf, font, "ONES", 30.0, x0 + cw + cw / 2, y0 + head_h / 2, BLACK);

    // Discs, three to a row inside their column; up to nine of a kind means
    // three rows, so the pitch also fits the column's height.
    let disc = |surf: &mut Surface, font: &FontRef, col_x: i32, i: i32, ten: bool| {
        let (row, col) = (i / 3, i % 3);
        let gap = (cw / 3).min((ch - head_h) / 3);
        let cx = col_x + gap / 2 + col * gap;
        let cy = y0 + head_h + gap / 2 + row * gap;
        if ten {
            ring(surf, cx, cy, gap * 36 / 100, 4, BLACK);
            print_tight_centered(surf, font, "10", (gap as f32 * 0.32).max(20.0), cx, cy, BLACK);
        } else {
            surf.stamp(cx, cy, gap * 18 / 100, BLACK);
        }
    };
    for i in 0..tens.min(9) as i32 {
        disc(surf, font, x0, i, true);
    }
    for i in 0..ones.min(9) as i32 {
        disc(surf, font, x0 + cw, i, false);
    }

    let eq_x = x0 + 2 * cw + 30;
    let cy = y0 + ch / 2;
    print_tight_at(surf, font, "=", (box_side as f32 * 0.5).max(40.0), eq_x, cy, BLACK);
    answer_box(surf, eq_x + 60, cy - box_side / 2, box_side, box_side)
}

/// The hundred-chart window: a 3×3 grid holding `center`'s cross neighbors —
/// one less, one more, ten less, ten more — with the middle cell blank.
fn draw_hundred_window(surf: &mut Surface, font: &FontRef, center: u32, band: Band) -> BBox {
    let h = band.h();
    let cell = (h * 28 / 100).min(140);
    let x0 = (W as i32 - 3 * cell) / 2;
    let y0 = band.y0 + (h - 3 * cell) / 2;
    for i in 0..=3 {
        line(surf, x0, y0 + i * cell, x0 + 3 * cell, y0 + i * cell, 2, BLACK);
        line(surf, x0 + i * cell, y0, x0 + i * cell, y0 + 3 * cell, 2, BLACK);
    }
    let c = center as i32;
    let num_px = (cell as f32 * 0.42).max(30.0);
    for (row, col, v) in [(0, 1, c - 10), (1, 0, c - 1), (1, 2, c + 1), (2, 1, c + 10)] {
        let (cx, cy) = (x0 + col * cell + cell / 2, y0 + row * cell + cell / 2);
        print_tight_centered(surf, font, &v.to_string(), num_px, cx, cy, BLACK);
    }
    // The middle cell is the blank: a bold outline says "write here".
    answer_box(surf, x0 + cell, y0 + cell, cell, cell)
}

fn draw_array(surf: &mut Surface, font: &FontRef, rows: u32, cols: u32) -> BBox {
    let gap = (W * 7 / 100) as i32;
    let x0 = (W as i32 - (cols as i32 - 1) * gap) / 2;
    let y0 = (H * 24 / 100) as i32;
    for r in 0..rows as i32 {
        for c in 0..cols as i32 {
            surf.stamp(x0 + c * gap, y0 + r * gap, gap * 22 / 100, BLACK);
        }
    }
    let eq_y = y0 + rows as i32 * gap + (H * 8 / 100) as i32;
    equation_with_box(surf, font, &format!("{rows} x {cols} = "), "", eq_y)
}

/// Multiplication as equal groups: `groups` rings, each holding `each` dots,
/// then the fact with its box. Up to three rings share a row; four or five
/// take two rows, so every ring stays big enough to count inside.
fn draw_groups(surf: &mut Surface, font: &FontRef, groups: u32, each: u32) -> BBox {
    let groups = groups.max(1) as i32;
    let per_row = if groups <= 3 { groups } else { (groups + 1) / 2 };
    let rows = (groups + per_row - 1) / per_row;
    let cell = ((W - 2 * MARGIN) as i32 / per_row).min((H * 17 / 100) as i32);
    let r = cell * 42 / 100;
    let y0 = (H * 19 / 100) as i32;
    // Dots sit in a small grid inside each ring: ten is four, four, two.
    let cols = match each {
        0..=2 => each.max(1),
        3..=4 => 2,
        5..=6 => 3,
        _ => 4,
    } as i32;
    let drows = (each as i32 + cols - 1) / cols;
    let pitch = r * 2 * 62 / 100 / cols.max(drows).max(1);
    for g in 0..groups {
        let (row, col) = (g / per_row, g % per_row);
        let in_row = if row == rows - 1 { groups - row * per_row } else { per_row };
        let cx = (W as i32 - in_row * cell) / 2 + col * cell + cell / 2;
        let cy = y0 + row * cell + cell / 2;
        ring(surf, cx, cy, r, 5, BLACK);
        let gx = cx - (cols - 1) * pitch / 2;
        let gy = cy - (drows - 1) * pitch / 2;
        for i in 0..each as i32 {
            surf.stamp(gx + (i % cols) * pitch, gy + (i / cols) * pitch, (pitch * 30 / 100).max(6), BLACK);
        }
    }
    let (_, bh) = box_size();
    let eq_y = y0 + rows * cell + bh / 2 + 20;
    equation_with_box(surf, font, &format!("{groups} x {each} = "), "", eq_y)
}

/// Two-digit adding or taking away in column form: a T and an O heading,
/// the numbers stacked digit under digit with the sign to their left, a
/// rule, and one answer box under both columns. A dashed line splits tens
/// from ones down to the rule; the box itself stays blank paper. The child
/// writes the whole answer in it.
fn draw_column(surf: &mut Surface, font: &FontRef, a: u32, op: Op, b: u32, band: Band) -> BBox {
    let h = band.h();
    let row = h * 22 / 100;
    let px = (row as f32 * 0.9).min(120.0);
    let cw = (px * 1.5) as i32;
    let x_t = W as i32 / 2 - cw;
    let x_o = x_t + cw;
    let head_y = band.y0 + h * 6 / 100;
    print_tight_centered(surf, font, "T", 30.0, x_t + cw / 2, head_y, BLACK);
    print_tight_centered(surf, font, "O", 30.0, x_o + cw / 2, head_y, BLACK);
    let y_a = band.y0 + h * 13 / 100 + row / 2;
    let y_b = y_a + row;
    let number = |surf: &mut Surface, n: u32, cy: i32| {
        if n >= 10 {
            print_tight_centered(surf, font, &(n / 10).to_string(), px, x_t + cw / 2, cy, BLACK);
        }
        print_tight_centered(surf, font, &(n % 10).to_string(), px, x_o + cw / 2, cy, BLACK);
    };
    number(surf, a, y_a);
    number(surf, b, y_b);
    let sign = if op == Op::Sub { "-" } else { "+" };
    print_tight_centered(surf, font, sign, px, x_t - cw * 6 / 10, y_b, BLACK);
    let rule_y = y_b + row / 2 + h * 3 / 100;
    line(surf, x_t - cw, rule_y, x_o + cw + cw / 5, rule_y, 4, BLACK);
    let box_y = rule_y + h * 4 / 100;
    let box_h = h * 30 / 100;
    dashed_vline(surf, x_o, head_y + 20, box_y - 8, 2, FADED);
    answer_box(surf, x_t, box_y, 2 * cw, box_h)
}

/// One flat shape, outlined, filling a circle of radius `r` around (cx, cy).
/// Polygons stand on a flat base, the way a child draws them; `thick` is the
/// pen's radius.
fn draw_shape(surf: &mut Surface, shape: Shape, cx: i32, cy: i32, r: i32, thick: i32) {
    let regular = |n: u32, start: f32, drop: i32| -> Vec<(i32, i32)> {
        (0..n)
            .map(|i| {
                let a = start + i as f32 * std::f32::consts::TAU / n as f32;
                (cx + (r as f32 * a.cos()) as i32, cy + drop + (r as f32 * a.sin()) as i32)
            })
            .collect()
    };
    let up = -std::f32::consts::FRAC_PI_2;
    let pts: Vec<(i32, i32)> = match shape {
        Shape::Circle => {
            ring(surf, cx, cy, r * 85 / 100, 2 * thick, BLACK);
            return;
        }
        Shape::Square => {
            let a = r * 72 / 100;
            vec![(cx - a, cy - a), (cx + a, cy - a), (cx + a, cy + a), (cx - a, cy + a)]
        }
        Shape::Rectangle => {
            let (a, b) = (r * 95 / 100, r * 55 / 100);
            vec![(cx - a, cy - b), (cx + a, cy - b), (cx + a, cy + b), (cx - a, cy + b)]
        }
        // A triangle's circumcenter sits high in it: drop it a quarter so
        // the shape, not its circle, is centered.
        Shape::Triangle => regular(3, up, r / 4),
        Shape::Pentagon => regular(5, up, r / 10),
        // A vertex at the right puts flat edges on top and bottom.
        Shape::Hexagon => regular(6, 0.0, 0),
    };
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        line(surf, a.0, a.1, b.0, b.1, thick, BLACK);
    }
}

/// One big shape and SIDES = ☐ (or CORNERS = ☐) beneath it.
fn draw_shape_sides(surf: &mut Surface, font: &FontRef, shape: Shape, corners: bool) -> BBox {
    draw_shape(surf, shape, (W / 2) as i32, (H * 37 / 100) as i32, (H * 15 / 100) as i32, 5);
    let lead = if corners { "CORNERS = " } else { "SIDES = " };
    equation_with_box(surf, font, lead, "", (H * 60 / 100) as i32)
}

/// A scatter of shapes, one per cell of a 4×3 grid, nudged off the grid so
/// it reads as a picture rather than a table. Below a rule, the count row
/// names what is counted ("CIRCLES = ☐"): a bare box under a picture of
/// squares would look like one more square.
fn draw_count_shapes(surf: &mut Surface, font: &FontRef, target: Shape, scene: &[(Shape, u8)]) -> BBox {
    let cols = 4i32;
    let rows = (SCENE_CELLS as i32 + cols - 1) / cols;
    let (x0, y0) = (MARGIN as i32, (H * 18 / 100) as i32);
    let cw = (W - 2 * MARGIN) as i32 / cols;
    let ch = (H * 37 / 100) as i32 / rows;
    let r = cw.min(ch) * 36 / 100;
    for &(shape, cell) in scene {
        let c = cell as i32;
        // The same cell always nudges the same way: a scene redraws exactly.
        let jx = ((c * 37) % 9 - 4) * cw / 40;
        let jy = ((c * 53) % 7 - 3) * ch / 30;
        draw_shape(surf, shape, x0 + (c % cols) * cw + cw / 2 + jx, y0 + (c / cols) * ch + ch / 2 + jy, r, 3);
    }
    let rule_y = y0 + rows * ch + 16;
    dashed_hline(surf, MARGIN as i32, (W - MARGIN) as i32, rule_y, 2, FADED);
    let lead = format!("{}S = ", target.name());
    let (bw, bh) = box_size();
    let px = fit_px(font, &lead, 96.0, ((W - 2 * MARGIN) as i32 - bw - 40) as f32);
    equation_with_box_sized(surf, font, &lead, "", rule_y + 40 + bh / 2, (px, bw, bh))
}

/// A pattern row: `shown` shapes repeating `cycle`, then a wider empty box
/// for the next one, drawn by the child.
fn draw_shape_pattern(surf: &mut Surface, cycle: &[Shape], shown: u32) -> BBox {
    let usable = (W - 2 * MARGIN) as f32;
    let slot = (usable / (shown as f32 + 1.6)) as i32;
    let r = (slot * 40 / 100).min(110);
    let cy = (H * 38 / 100) as i32;
    for i in 0..shown as i32 {
        let shape = cycle[i as usize % cycle.len().max(1)];
        draw_shape(surf, shape, MARGIN as i32 + i * slot + slot / 2, cy, r, 4);
    }
    let side = (slot * 16 / 10).min(330);
    let bx = MARGIN as i32 + shown as i32 * slot + (usable as i32 - shown as i32 * slot - side) / 2;
    answer_box(surf, bx, cy - side / 2, side, side)
}

/// The empty frame the child draws a named shape in.
fn draw_shape_frame(surf: &mut Surface) -> BBox {
    let side = (W * 58 / 100) as i32;
    answer_box(surf, (W as i32 - side) / 2, (H * 19 / 100) as i32, side, side)
}

fn draw_share(surf: &mut Surface, font: &FontRef, total: u32, groups: u32) -> BBox {
    let each = (total / groups.max(1)).max(1);
    let gap = (W * 7 / 100) as i32;
    let x0 = (W as i32 - (each as i32 - 1) * gap) / 2;
    let y0 = (H * 24 / 100) as i32;
    for g in 0..groups as i32 {
        for i in 0..each as i32 {
            surf.stamp(x0 + i * gap, y0 + g * gap, gap * 22 / 100, BLACK);
        }
    }
    let eq_y = y0 + groups as i32 * gap + (H * 8 / 100) as i32;
    equation_with_box(surf, font, &format!("{total} / {groups} = "), "", eq_y)
}

/// Handwriting practice: dashed skeleton letters on the upper rule group to
/// trace, an empty rule group below to write on. The guide is drawn from the
/// same rasterize→thin→trace pipeline the pad's own hand uses.
///
/// The rules are the classic equal-spaced trio — top line, dashed midline at
/// exactly half the writing height, heavy baseline — and the glyphs are
/// sized FROM the midline: the template is scaled so the font's true
/// x-height lands on the dashed line, because "small letters stop at the
/// middle" is the lesson. Tall letters then rise above the midline toward
/// the top line without quite touching it — the print-font compromise every
/// paper worksheet set in a regular font makes. Numbers are the exception:
/// digits fill the whole writing height, top line to baseline.
///
/// A sentence too wide for the full size shrinks to the content width, and
/// its rules shrink with it, so the small letters still stop at the midline.
fn draw_trace(surf: &mut Surface, font: &FontRef, word: &str) -> BBox {
    let gap = (H * 55 / 1000) as i32; // half the writing height
    let base1 = (H * 34 / 100) as i32;
    let base2 = (H * 56 / 100) as i32;

    // Fit: x-height → gap (the midline), capped by the content width.
    // Numerals have no x-height: a digit is taught top line to baseline, so
    // an all-digit template is sized by an 8 to fill the writing height.
    let probe = 100.0f32;
    let numeral = !word.is_empty() && word.chars().all(|c| c.is_ascii_digit());
    let (reference, target) = if numeral { ("8", 2 * gap - 8) } else { ("x", gap) };
    let ref_h = tight_text_height(font, reference, probe).max(1) as f32;
    let mut px = probe * target as f32 / ref_h;
    let max_w = (W - 2 * MARGIN) as f32;
    let w = script::measure(font, word, px);
    let mut rule_gap = gap;
    if w > max_w {
        px *= max_w / w;
        rule_gap = (gap as f32 * max_w / w).round() as i32;
    }

    for &base in &[base1, base2] {
        rule_group(surf, base, 2 * rule_gap, rule_gap);
    }

    let scaled = font.as_scaled(PxScale::from(px));
    let ascent = scaled.ascent().ceil() as i32;
    let mut raster = script::rasterize_line(font, word, px);
    script::thin(&mut raster);
    let x0 = ((W as i32 - raster.width as i32) / 2).max(MARGIN as i32);
    let y0 = base1 - ascent; // glyph baseline onto the writing baseline
    for stroke in script::trace(&raster) {
        for (i, &(sx, sy)) in stroke.iter().enumerate() {
            if (i / 7) % 2 == 0 {
                surf.stamp(x0 + sx, y0 + sy, 2, BLACK);
            }
        }
    }

    let mut answer = BBox::empty();
    answer.add(MARGIN as i32, base1 - 2 * gap - 20, 0);
    answer.add((W - MARGIN) as i32, base2 + gap + 30, 0);
    answer
}

/// The cursive copywork face: Dancing Script (OFL, fonts/OFL.txt), joined
/// letters drawn through the same trace pipeline as print.
const CURSIVE_TTF: &[u8] = include_bytes!("../../fonts/DancingScript.ttf");

/// Copywork: a sentence to trace and copy, in print or cursive.
fn draw_copy(surf: &mut Surface, ui_font: &FontRef, line: &str, cursive: bool) -> BBox {
    match cursive.then(|| FontRef::try_from_slice(CURSIVE_TTF).ok()).flatten() {
        Some(font) => draw_trace(surf, &font, line),
        None => draw_trace(surf, ui_font, line),
    }
}

/// A word problem as an old schoolbook prints it: the sentence set in
/// reading-size type across the page, a wide answer box beneath (two digits,
/// and room for a unit if the child writes one).
fn draw_story(surf: &mut Surface, font: &FontRef, text: &str) -> BBox {
    let px = 56.0;
    let lead = (px * 1.45) as i32;
    let mut y = (H * 21 / 100) as i32;
    for row in script::wrap(font, text, px, (W - 2 * MARGIN) as f32) {
        print(surf, font, &row, px, MARGIN, y as usize, BLACK);
        y += lead;
    }
    let (_, bh) = box_size();
    let bw = (W * 30 / 100) as i32;
    let cy = (y + 60 + bh / 2).min(feedback_y() - 40 - bh / 2);
    answer_box(surf, (W as i32 - bw) / 2, cy - bh / 2, bw, bh)
}

/// One handwriting rule group: top line at `top_h` above the heavy
/// baseline, dashed midline at `mid_off` above it (half the writing
/// height — where the small letters stop).
fn rule_group(surf: &mut Surface, baseline: i32, top_h: i32, mid_off: i32) {
    let (x0, x1) = (MARGIN as i32, (W - MARGIN) as i32);
    line(surf, x0, baseline - top_h, x1, baseline - top_h, 1, FADED);
    dashed_hline(surf, x0, x1, baseline - mid_off, 2, FADED);
    line(surf, x0, baseline, x1, baseline, 3, BLACK);
}

/// Height of the inked pixels of `text` at `px` — true glyph metrics, not em.
fn tight_text_height(font: &FontRef, text: &str, px: f32) -> i32 {
    let raster = script::rasterize_line(font, text, px);
    tight_bounds(&raster).map(|(_, _, _, h)| h).unwrap_or(0)
}

// ---- shared pieces --------------------------------------------------------

/// `lead` + answer box + `tail`, tight-centered as one row at the full-page
/// size. Returns the box's interior as the answer region.
fn equation_with_box(surf: &mut Surface, font: &FontRef, lead: &str, tail: &str, cy: i32) -> BBox {
    let (bw, bh) = box_size();
    equation_with_box_sized(surf, font, lead, tail, cy, (120.0, bw, bh))
}

/// The same row at any size: `px` for the print, `bw`×`bh` for the box.
fn equation_with_box_sized(
    surf: &mut Surface,
    font: &FontRef,
    lead: &str,
    tail: &str,
    cy: i32,
    (px, bw, bh): (f32, i32, i32),
) -> BBox {
    let gap = 24i32;
    let lead_w = tight_width(font, lead, px);
    let tail_w = tight_width(font, tail, px);
    let total = lead_w + gap + bw + if tail_w > 0 { gap + tail_w } else { 0 };
    let mut x = (W as i32 - total) / 2;
    if !lead.trim().is_empty() {
        print_tight_at(surf, font, lead, px, x, cy, BLACK);
    }
    x += lead_w + gap;
    let b = answer_box(surf, x, cy - bh / 2, bw, bh);
    x += bw + gap;
    if !tail.trim().is_empty() {
        print_tight_at(surf, font, tail, px, x, cy, BLACK);
    }
    b
}

fn box_size() -> (i32, i32) {
    ((W * 16 / 100) as i32, (W * 14 / 100) as i32)
}

fn answer_box_centered(surf: &mut Surface, cx: i32, cy: i32) -> BBox {
    let (bw, bh) = box_size();
    answer_box(surf, cx - bw / 2, cy - bh / 2, bw, bh)
}

/// The blank the child writes in: a bold outlined box, interior returned.
fn answer_box(surf: &mut Surface, x: i32, y: i32, w: i32, h: i32) -> BBox {
    rect_outline(surf, x, y, w, h, 7, BLACK);
    let mut b = BBox::empty();
    b.add(x + 10, y + 10, 0);
    b.add(x + w - 10, y + h - 10, 0);
    b
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActionBox {
    New,
    Menu,
    Done,
}

/// NEW (left), MENU (center), DONE (right) at the foot of every sheet: the
/// anchored decision boxes. Any mark inside one is a command — form never
/// matters.
fn draw_action_box(surf: &mut Surface, font: &FontRef, which: ActionBox) -> BBox {
    let bw = (W * 22 / 100) as i32;
    let bh = (H * 8 / 100) as i32;
    let y = box_top();
    let x = match which {
        ActionBox::New => MARGIN as i32,
        ActionBox::Menu => (W as i32 - bw) / 2,
        ActionBox::Done => (W - MARGIN) as i32 - bw,
    };
    rect_outline(surf, x, y, bw, bh, 4, BLACK);
    let label = match which {
        ActionBox::New => "NEW",
        ActionBox::Menu => "MENU",
        ActionBox::Done => "DONE",
    };
    print_tight_centered(surf, font, label, 42.0, x + bw / 2, y + bh / 2, BLACK);
    let mut b = BBox::empty();
    b.add(x, y, 0);
    b.add(x + bw, y + bh, 0);
    b
}

// ---- the picker pages -----------------------------------------------------

/// Box sizes for a picker grid.
struct Grid {
    cols: usize,
    box_h: i32,
    row_gap: i32,
    section_gap: i32,
}

/// The menu has room for big boxes, three across.
const MENU_GRID: Grid = Grid { cols: 3, box_h: (H * 8 / 100) as i32, row_gap: (H * 2 / 100) as i32, section_gap: (H * 35 / 1000) as i32 };

/// The skills page fits every strand above the footer: three columns, and
/// shorter boxes.
const SKILLS_GRID: Grid = Grid { cols: 3, box_h: (H * 46 / 1000) as i32, row_gap: (H * 10 / 1000) as i32, section_gap: (H * 12 / 1000) as i32 };

/// Draw a picker page: a title, a prompt, and each section as a heading over
/// a two-column grid of outlined boxes. Returns the boxes in order and the y
/// where the next section would start.
fn draw_picker(
    surf: &mut Surface,
    font: &FontRef,
    title: &str,
    prompt: &str,
    sections: &[(&str, Vec<&str>)],
    grid: &Grid,
) -> (Vec<BBox>, i32) {
    let cols = grid.cols as i32;
    surf.fill_rect(0, 0, W, H, WHITE);
    print(surf, font, title, 32.0, MARGIN, 40, BLACK);
    print_centered(surf, font, prompt, 46.0, (W / 2) as i32, (H * 8 / 100) as i32, BLACK);
    let gap_x = (W * 4 / 100) as i32;
    let bw = ((W - 2 * MARGIN) as i32 - (cols - 1) * gap_x) / cols;
    let row_h = grid.box_h + grid.row_gap;
    let mut choices = Vec::new();
    let mut y = (H * 14 / 100) as i32;
    for (heading, items) in sections {
        print(surf, font, heading, 30.0, MARGIN, y as usize, BLACK);
        let top = y + 50;
        for (i, item) in items.iter().enumerate() {
            let i = i as i32;
            let x = MARGIN as i32 + (i % cols) * (bw + gap_x);
            choices.push(label_box(surf, font, item, x, top + (i / cols) * row_h, bw, grid.box_h));
        }
        y = top + (items.len() as i32 + cols - 1) / cols * row_h + grid.section_gap;
    }
    (choices, y)
}

/// An outlined box with its label centered, shrunk to fit; returns the box.
fn label_box(surf: &mut Surface, font: &FontRef, label: &str, x: i32, y: i32, w: i32, h: i32) -> BBox {
    rect_outline(surf, x, y, w, h, 4, BLACK);
    let px = fit_px(font, label, 40.0, (w - 40) as f32);
    print_tight_centered(surf, font, label, px, x + w / 2, y + h / 2, BLACK);
    let mut b = BBox::empty();
    b.add(x, y, 0);
    b.add(x + w, y + h, 0);
    b
}

/// Draw the menu, `super::MENU` section by section, then a PLAYER row and a
/// LEVEL row, and return its hit map: every entry is a choice box, and there
/// is deliberately no DONE, NEW, or MENU here. The current player's box and
/// the current level's box are filled solid, so both read at a glance.
pub fn draw_menu(surf: &mut Surface, ui_font: &FontRef, level: u8, players: &[&str], current: usize) -> HitMap {
    let sections: Vec<(&str, Vec<&str>)> = super::MENU
        .iter()
        .map(|(heading, items)| (*heading, items.iter().map(|(label, _)| *label).collect()))
        .collect();
    let (mut choices, y) = draw_picker(surf, ui_font, "LEARN · MENU", "MARK A BOX TO CHOOSE", &sections, &MENU_GRID);
    // The PLAYER and LEVEL rows: marking a player or level re-seats the
    // ladder and keeps the menu open; their indices continue after the named
    // entries. TROPHIES ends the PLAYER row: the board of every player.
    let mut row: Vec<&str> = players.to_vec();
    row.push("TROPHIES");
    let (boxes, y) = filled_row(surf, ui_font, "PLAYER", &row, current, 40.0, y);
    choices.extend(boxes);
    let levels: Vec<String> = (1..=super::MENU_LEVELS).map(|k| k.to_string()).collect();
    let labels: Vec<&str> = levels.iter().map(String::as_str).collect();
    let (boxes, _) = filled_row(surf, ui_font, "LEVEL", &labels, (level as usize).saturating_sub(1), 52.0, y);
    choices.extend(boxes);
    HitMap::choices_only(choices)
}

/// A headed row of equal boxes, the `filled` one solid black with white
/// print. Returns the boxes and the y where the next section starts.
fn filled_row(surf: &mut Surface, font: &FontRef, heading: &str, labels: &[&str], filled: usize, px: f32, y: i32)
    -> (Vec<BBox>, i32) {
    print(surf, font, heading, 30.0, MARGIN, y as usize, BLACK);
    let top = y + 50;
    let gap_x = (W * 4 / 100) as i32;
    let n = labels.len().max(1) as i32;
    let w = ((W - 2 * MARGIN) as i32 - (n - 1) * gap_x) / n;
    let h = MENU_GRID.box_h;
    let mut boxes = Vec::new();
    for (k, label) in labels.iter().enumerate() {
        let x = MARGIN as i32 + k as i32 * (w + gap_x);
        let ink = if k == filled {
            surf.fill_rect(x.max(0) as usize, top.max(0) as usize, w as usize, h as usize, BLACK);
            WHITE
        } else {
            rect_outline(surf, x, top, w, h, 4, BLACK);
            BLACK
        };
        let px = fit_px(font, label, px, (w - 30) as f32);
        print_tight_centered(surf, font, label, px, x + w / 2, top + h / 2, ink);
        let mut b = BBox::empty();
        b.add(x, top, 0);
        b.add(x + w, top + h, 0);
        boxes.push(b);
    }
    (boxes, top + h + MENU_GRID.section_gap)
}

/// The leaderboard: one row per player, most stars first, each with a rank
/// medal, their stars, best level and best race, and a cup per trophy. The
/// footer's MENU box goes back to the menu.
pub fn draw_trophies(surf: &mut Surface, ui_font: &FontRef, roster: &super::players::Roster) -> HitMap {
    surf.fill_rect(0, 0, W, H, WHITE);
    print(surf, ui_font, "LEARN · TROPHIES", 32.0, MARGIN, 40, BLACK);
    print_centered(surf, ui_font, "WHO HAS THE MOST STARS?", 46.0, (W / 2) as i32, (H * 8 / 100) as i32, BLACK);
    let order = roster.ranking();
    let top = (H * 14 / 100) as i32;
    let row_h = ((box_top() - 30 - top) / order.len().max(1) as i32).min((H * 24 / 100) as i32);
    for (slot, &i) in order.iter().enumerate() {
        let p = &roster.players[i];
        let y0 = top + slot as i32 * row_h;
        // Ties share a place: rank is one more than how many have more.
        let rank = 1 + roster.players.iter().filter(|o| o.stars > p.stars).count();
        let (mx, my, mr) = (MARGIN as i32 + 55, y0 + 75, 52);
        if rank == 1 {
            surf.stamp(mx, my, mr, BLACK);
        } else {
            ring(surf, mx, my, mr, 6, BLACK);
        }
        let ink = if rank == 1 { WHITE } else { BLACK };
        print_tight_centered(surf, ui_font, &ordinal(rank), 34.0, mx, my, ink);
        let x = MARGIN as i32 + 150;
        print_tight_at(surf, ui_font, &p.name, 80.0, x, y0 + 55, BLACK);
        draw_star(surf, x + 26, y0 + 145, 26);
        let mut line2 = format!("{} STARS  ·  BEST LEVEL {}", p.stars, p.best_level);
        if let Some(ms) = p.best_race_ms {
            line2.push_str(&format!("  ·  RACE {}", super::players::race_time(ms)));
        }
        if let Some(ms) = p.best_hunt_ms {
            line2.push_str(&format!("  ·  HUNT {}", super::players::race_time(ms)));
        }
        let px = fit_px(ui_font, &line2, 40.0, ((W - MARGIN) as i32 - x - 70) as f32);
        print_tight_at(surf, ui_font, &line2, px, x + 70, y0 + 145, BLACK);
        // Cups in a row, spaced by their whole width, handles and all.
        let cups = p.trophies();
        let (cup, pitch, room) = (38, 146, 6);
        if cups == 0 {
            let need = super::players::STARS_PER_TROPHY - p.stars % super::players::STARS_PER_TROPHY;
            print_tight_at(surf, ui_font, &format!("{need} MORE STARS TO A TROPHY"), 34.0, x, y0 + 240, BLACK);
        } else {
            for k in 0..cups.min(room) as i32 {
                draw_trophy(surf, x + 60 + k * pitch, y0 + 245, cup);
            }
            if cups > room {
                print_tight_at(surf, ui_font, &format!("+{}", cups - room), 44.0, x + 10 + room as i32 * pitch, y0 + 245, BLACK);
            }
        }
        if slot + 1 < order.len() {
            line(surf, MARGIN as i32, y0 + row_h - 12, (W - MARGIN) as i32, y0 + row_h - 12, 1, FADED);
        }
    }
    let mut map = HitMap::choices_only(Vec::new());
    map.menu = draw_action_box(surf, ui_font, ActionBox::Menu);
    map
}

/// A speed race: who is racing, how far they are (3 / 10, and a bar of ten
/// cells, the done ones filled), and the question with its tick boxes. Once
/// finished, the finish line instead. NEW races again; there is no DONE.
pub fn draw_race(surf: &mut Surface, ui_font: &FontRef, race: &super::Race, player: &str) -> HitMap {
    surf.fill_rect(0, 0, W, H, WHITE);
    print(surf, ui_font, &format!("{player} · {}", race.kind.name()), 32.0, MARGIN, 40, BLACK);
    let mut choices = Vec::new();
    if let Some(res) = race.result {
        draw_race_finish(surf, ui_font, race.kind, race.misses, &res);
    } else if let Some(q) = race.question() {
        let n = race.questions.len().max(1) as i32;
        print_tight_centered(surf, ui_font, &format!("{} / {n}", race.at + 1), 64.0, (W / 2) as i32,
            (H * 8 / 100) as i32, BLACK);
        let gap = 12;
        let cw = ((W - 2 * MARGIN) as i32 - (n - 1) * gap) / n;
        let (cy, ch) = ((H * 12 / 100) as i32, 34);
        for k in 0..n {
            let x = MARGIN as i32 + k * (cw + gap);
            if (k as usize) < race.at {
                surf.fill_rect(x as usize, cy as usize, cw as usize, ch as usize, BLACK);
            } else {
                rect_outline(surf, x, cy, cw, ch, 3, BLACK);
            }
        }
        print_centered(surf, ui_font, q.prompt, 46.0, (W / 2) as i32, (H * 18 / 100) as i32, BLACK);
        choices = match &q.kind {
            Kind::QuickSum { a, op, b, options } => draw_quick_sum(surf, ui_font, *a, *op, *b, options),
            Kind::NameShape { shape, options } => draw_name_shape(surf, ui_font, *shape, options),
            Kind::FindShape { options, .. } => draw_find_shape(surf, options),
            Kind::SumHunt { cells } => draw_sum_hunt(surf, ui_font, cells),
            _ => Vec::new(),
        };
    }
    let new = draw_action_box(surf, ui_font, ActionBox::New);
    let menu = draw_action_box(surf, ui_font, ActionBox::Menu);
    HitMap { answer: span(&choices), done: BBox::empty(), new, menu, choices, blanks: Vec::new() }
}

/// The finish line: the time, how it compares, and what it earned. A miss
/// is never counted out loud; a race with none says so.
fn draw_race_finish(surf: &mut Surface, font: &FontRef, kind: super::RaceKind, misses: u32, res: &super::RaceResult) {
    use super::players::race_time;
    let cx = (W / 2) as i32;
    print_tight_centered(surf, font, "FINISHED!", 110.0, cx, (H * 15 / 100) as i32, BLACK);
    print_tight_centered(surf, font, &race_time(res.ms), 220.0, cx, (H * 31 / 100) as i32, BLACK);
    let line = match res.best_before {
        None if kind == super::RaceKind::Hunt => "YOUR FIRST HUNT!".to_string(),
        None => "YOUR FIRST RACE!".to_string(),
        Some(_) if res.record => "NEW RECORD!".to_string(),
        Some(best) => format!("YOUR BEST IS {}", race_time(best)),
    };
    print_tight_centered(surf, font, &line, 76.0, cx, (H * 45 / 100) as i32, BLACK);
    if misses == 0 {
        print_tight_centered(surf, font, "NO MISSES!", 60.0, cx, (H * 53 / 100) as i32, BLACK);
    }
    let stars = format!("+{} STARS", res.stars);
    let w = tight_width(font, &stars, 64.0);
    let sy = (H * 62 / 100) as i32;
    draw_star(surf, cx - w / 2 - 50, sy, 34);
    print_tight_centered(surf, font, &stars, 64.0, cx + 20, sy, BLACK);
    if res.trophy {
        let ty = (H * 74 / 100) as i32;
        draw_trophy(surf, cx - 260, ty, 48);
        print_tight_centered(surf, font, "NEW TROPHY!", 72.0, cx + 60, ty, BLACK);
    }
}

fn ordinal(n: usize) -> String {
    let suffix = match (n % 10, n % 100) {
        (1, 11) | (2, 12) | (3, 13) => "TH",
        (1, _) => "ST",
        (2, _) => "ND",
        (3, _) => "RD",
        _ => "TH",
    };
    format!("{n}{suffix}")
}

/// A trophy cup, solid, about `2s` wide and tall, centered on (cx, cy): a
/// bowl narrowing to a stem on a base, handles either side.
fn draw_trophy(surf: &mut Surface, cx: i32, cy: i32, s: i32) {
    let top = cy - s;
    ring(surf, cx - s, top + s / 2, s / 2, 5, BLACK);
    ring(surf, cx + s, top + s / 2, s / 2, 5, BLACK);
    let bowl_h = s * 11 / 10;
    for dy in 0..bowl_h {
        let half = s - (s - s / 4) * dy / bowl_h;
        surf.fill_rect((cx - half).max(0) as usize, (top + dy).max(0) as usize, (2 * half) as usize, 1, BLACK);
    }
    let stem_w = (s / 4).max(4);
    surf.fill_rect((cx - stem_w / 2).max(0) as usize, (top + bowl_h).max(0) as usize, stem_w as usize, (s / 2) as usize, BLACK);
    surf.fill_rect((cx - s * 6 / 10).max(0) as usize, (top + bowl_h + s / 2).max(0) as usize, (s * 12 / 10) as usize,
        (s / 4).max(4) as usize, BLACK);
}

/// Draw skills page `page`: each strand on it (`problems::SKILL_PAGES`) as a
/// heading over its skill boxes, then a page-turn box where NEW sits on a
/// practice sheet (MORE on the first page, BACK on the last), and return its
/// hit map: the skills, then the page turn, as choices. The footer's MENU box
/// goes back to the menu, the same box every practice sheet has.
pub fn draw_skills(surf: &mut Surface, ui_font: &FontRef, page: usize) -> HitMap {
    let pages = super::problems::SKILL_PAGES;
    let groups = pages.get(page).copied().unwrap_or_default();
    let sections: Vec<(&str, Vec<&str>)> =
        groups.iter().map(|(heading, acts)| (*heading, acts.iter().map(|a| a.label()).collect())).collect();
    let title = format!("LEARN · SKILLS {} OF {}", page + 1, pages.len());
    let (mut choices, _) = draw_picker(surf, ui_font, &title, "MARK A SKILL TO PRACTICE", &sections, &SKILLS_GRID);
    let turn = if page + 1 < pages.len() { "MORE" } else { "BACK" };
    let (bw, bh) = ((W * 22 / 100) as i32, (H * 8 / 100) as i32);
    choices.push(label_box(surf, ui_font, turn, MARGIN as i32, box_top(), bw, bh));
    let mut map = HitMap::choices_only(choices);
    map.menu = draw_action_box(surf, ui_font, ActionBox::Menu);
    map
}

fn fit_px(font: &FontRef, text: &str, px: f32, max_w: f32) -> f32 {
    let w = script::measure(font, text, px);
    if w > max_w {
        px * max_w / w
    } else {
        px
    }
}

// ---- primitives -----------------------------------------------------------

fn line(surf: &mut Surface, x0: i32, y0: i32, x1: i32, y1: i32, r: i32, c: u16) {
    surf.brush_line(x0, y0, x1, y1, r, c);
}

fn dashed_hline(surf: &mut Surface, x0: i32, x1: i32, y: i32, r: i32, c: u16) {
    let (dash, gap) = (22, 16);
    let mut x = x0;
    while x < x1 {
        let e = (x + dash).min(x1);
        surf.brush_line(x, y, e, y, r, c);
        x = e + gap;
    }
}

fn dashed_vline(surf: &mut Surface, x: i32, y0: i32, y1: i32, r: i32, c: u16) {
    let (dash, gap) = (18, 12);
    let mut y = y0;
    while y < y1 {
        let e = (y + dash).min(y1);
        surf.brush_line(x, y, x, e, r, c);
        y = e + gap;
    }
}

/// An outlined circle: every pixel whose distance to the center falls inside
/// the band `[r - thick, r]`.
fn ring(surf: &mut Surface, cx: i32, cy: i32, r: i32, thick: i32, c: u16) {
    let (lo2, hi2) = ((r - thick) * (r - thick), r * r);
    for dy in -r..=r {
        for dx in -r..=r {
            let d2 = dx * dx + dy * dy;
            if d2 >= lo2 && d2 <= hi2 {
                surf.put_px(cx + dx, cy + dy, c);
            }
        }
    }
}

fn rect_outline(surf: &mut Surface, x: i32, y: i32, w: i32, h: i32, thick: i32, c: u16) {
    let t = thick.max(1) as usize;
    let (x, y, w, h) = (x.max(0) as usize, y.max(0) as usize, w.max(0) as usize, h.max(0) as usize);
    surf.fill_rect(x, y, w, t, c);
    surf.fill_rect(x, y + h - t, w, t, c);
    surf.fill_rect(x, y, t, h, c);
    surf.fill_rect(x + w - t, y, t, h, c);
}

fn print(surf: &mut Surface, font: &FontRef, text: &str, px: f32, x: usize, y: usize, c: u16) {
    let raster = script::rasterize_line(font, text, px);
    blit(surf, &raster, x as i32, y as i32, c);
}

fn print_centered(surf: &mut Surface, font: &FontRef, text: &str, px: f32, cx: i32, y: i32, c: u16) {
    let raster = script::rasterize_line(font, text, px);
    blit(surf, &raster, cx - raster.width as i32 / 2, y, c);
}

/// Draw with the mask's INK (not its em box) centered on (cx, cy) — the only
/// way digits sit visually centered inside a circle.
fn print_tight_centered(surf: &mut Surface, font: &FontRef, text: &str, px: f32, cx: i32, cy: i32, c: u16) {
    let raster = script::rasterize_line(font, text, px);
    if let Some((tx0, ty0, tw, th)) = tight_bounds(&raster) {
        blit(surf, &raster, cx - tx0 - tw / 2, cy - ty0 - th / 2, c);
    }
}

/// Draw with the ink's left edge at `x`, vertically ink-centered on `cy`.
fn print_tight_at(surf: &mut Surface, font: &FontRef, text: &str, px: f32, x: i32, cy: i32, c: u16) {
    let raster = script::rasterize_line(font, text, px);
    if let Some((tx0, ty0, _, th)) = tight_bounds(&raster) {
        blit(surf, &raster, x - tx0, cy - ty0 - th / 2, c);
    }
}

fn tight_width(font: &FontRef, text: &str, px: f32) -> i32 {
    if text.trim().is_empty() {
        return 0;
    }
    let raster = script::rasterize_line(font, text, px);
    tight_bounds(&raster).map(|(_, _, w, _)| w).unwrap_or(0)
}

fn tight_bounds(raster: &script::Line) -> Option<(i32, i32, i32, i32)> {
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for y in 0..raster.height {
        for x in 0..raster.width {
            if raster.mask[y * raster.width + x] {
                x0 = x0.min(x as i32);
                y0 = y0.min(y as i32);
                x1 = x1.max(x as i32);
                y1 = y1.max(y as i32);
            }
        }
    }
    (x0 <= x1).then_some((x0, y0, x1 - x0 + 1, y1 - y0 + 1))
}

fn blit(surf: &mut Surface, raster: &script::Line, x: i32, y: i32, c: u16) {
    for row in 0..raster.height {
        for col in 0..raster.width {
            if raster.mask[row * raster.width + col] {
                surf.put_px(x + col as i32, y + row as i32, c);
            }
        }
    }
}

// ---- marks ----------------------------------------------------------------

/// A drawn check beside the answer region: the sheet agrees with the child.
pub fn draw_check(surf: &mut Surface, answer: &BBox) -> BBox {
    let s = (W * 3 / 100) as i32;
    let cy = (answer.y0 + answer.y1) / 2;
    let cx = if answer.x1 + 4 * s < W as i32 { answer.x1 + 2 * s } else { answer.x0 - 3 * s };
    check_at(surf, cx, cy, s)
}

/// The check for a ticked box in a row of them: centered under the box,
/// where the neighbors' edges cannot be.
pub fn draw_check_under(surf: &mut Surface, answer: &BBox) -> BBox {
    let s = (W * 3 / 100) as i32;
    check_at(surf, (answer.x0 + answer.x1) / 2, answer.y1 + 2 * s, s)
}

fn check_at(surf: &mut Surface, cx: i32, cy: i32, s: i32) -> BBox {
    surf.brush_line(cx - s, cy, cx - s / 4, cy + s * 3 / 4, 5, BLACK);
    surf.brush_line(cx - s / 4, cy + s * 3 / 4, cx + s, cy - s * 3 / 4, 5, BLACK);
    let mut b = BBox::empty();
    b.add(cx, cy, 2 * s);
    b
}

/// The verdict, written for its two readers at once: the cheer huge and
/// centered for the child (stars flank it when `starred`, and the points it
/// scored ride beside the right star when `award` is nonzero), the hint in
/// small print beneath for the grown-up to read aloud. Printed instantly, not
/// handwritten — feedback should land like a teacher's stamp, and a child
/// should never wait through an animation to learn they were right.
pub fn draw_feedback(surf: &mut Surface, font: &FontRef, cheer: &str, hint: &str, starred: bool, award: u32) -> BBox {
    let cx = (W / 2) as i32;
    let cheer_cy = feedback_y() + (H * 4 / 100) as i32;
    if !cheer.is_empty() {
        let reserved = if starred { W * 16 / 100 } else { 0 } + if award > 0 { W * 12 / 100 } else { 0 };
        let max_w = (W - 2 * MARGIN - reserved) as f32;
        let mut px = 120.0;
        let wide = script::measure(font, cheer, px);
        if wide > max_w {
            px = (px * max_w / wide).max(56.0);
        }
        print_tight_centered(surf, font, cheer, px, cx, cheer_cy, BLACK);
        if starred {
            let r = (W * 5 / 200) as i32;
            let half = tight_width(font, cheer, px) / 2;
            draw_star(surf, cx - half - 2 * r, cheer_cy, r);
            draw_star(surf, cx + half + 2 * r, cheer_cy, r);
            if award > 0 {
                print_tight_at(surf, font, &format!("+{award}"), 52.0, cx + half + 4 * r, cheer_cy, BLACK);
            }
        }
    }
    if !hint.is_empty() {
        let hint_px = 40.0;
        let lines = script::wrap(font, hint, hint_px, (W - 2 * MARGIN) as f32);
        let mut y = cheer_cy + (H * 5 / 100) as i32;
        for line in lines.iter().take(3) {
            print_centered(surf, font, line, hint_px, cx, y, BLACK);
            y += (hint_px * 1.3) as i32;
        }
    }
    feedback_region()
}

/// A five-point star, outlined in the brush hand.
fn draw_star(surf: &mut Surface, cx: i32, cy: i32, r: i32) {
    let mut pts = [(0i32, 0i32); 10];
    for (i, p) in pts.iter_mut().enumerate() {
        let ang = std::f32::consts::PI * (i as f32) / 5.0 - std::f32::consts::FRAC_PI_2;
        let rad = if i % 2 == 0 { r as f32 } else { r as f32 * 0.42 };
        *p = (cx + (ang.cos() * rad) as i32, cy + (ang.sin() * rad) as i32);
    }
    for i in 0..10 {
        let (x0, y0) = pts[i];
        let (x1, y1) = pts[(i + 1) % 10];
        surf.brush_line(x0, y0, x1, y1, 4, BLACK);
    }
}

/// A gentle underline beneath the answer region: look here again.
pub fn draw_look_again(surf: &mut Surface, answer: &BBox) -> BBox {
    let y = answer.y1 + 18;
    surf.brush_line(answer.x0, y, answer.x1, y, 3, BLACK);
    let mut b = BBox::empty();
    b.add(answer.x0, y, 8);
    b.add(answer.x1, y, 8);
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::learn::problems::{generate_set, Rng, Set, Topic};
    use crate::surface::PixFmt;

    fn page() -> (Vec<u8>, Surface) {
        let mut buf = vec![0xFFu8; W * H * 4];
        let ptr = buf.as_mut_ptr();
        let s = Surface::new(ptr, buf.len(), W, H, W * 4, PixFmt::Rgb32);
        (buf, s)
    }

    fn ui_font() -> FontRef<'static> {
        FontRef::try_from_slice(crate::ui::UI_FONT_TTF).unwrap()
    }

    /// A one-question set around `p`, as the full-page kinds are dealt.
    fn solo(p: crate::learn::problems::Problem) -> Set {
        Set { prompt: p.prompt, items: vec![p] }
    }

    fn dark_in(surf: &Surface, b: &BBox) -> usize {
        let mut n = 0;
        for y in b.y0..=b.y1 {
            for x in b.x0..=b.x1 {
                if surf.luma(x, y) < 128 {
                    n += 1;
                }
            }
        }
        n
    }

    #[test]
    fn every_sheet_returns_disjoint_regions_inside_the_page() {
        let font = ui_font();
        let (_buf, mut surf) = page();
        let mut rng = Rng::new(42);
        for level in 1..=4 {
            for rot in 0..8 {
                let set = generate_set(level, Topic::Mix, rot, &mut rng, &[]);
                let map = draw(&mut surf, &font, &set, &Header::plain(level, 2, 45));
                // A tick-box page has no DONE; every other page has all four.
                assert_eq!(map.done.is_empty(), !map.choices.is_empty(), "{:?}", set.items);
                for b in [&map.answer, &map.new, &map.menu] {
                    assert!(!b.is_empty(), "empty region for {:?}", set.items);
                    assert!(b.x0 >= 0 && b.y0 >= 0 && b.x1 < W as i32 && b.y1 < H as i32);
                }
                // One blank per question, the last one graded.
                assert_eq!(map.blanks.len(), set.items.iter().map(|p| p.blank_count()).sum::<usize>());
                let last = map.blanks.last().unwrap();
                assert_eq!((last.x0, last.y0, last.x1, last.y1),
                    (map.answer.x0, map.answer.y0, map.answer.x1, map.answer.y1));
                for (i, b) in map.blanks.iter().enumerate() {
                    assert!(!b.is_empty(), "blank {i} empty for {:?}", set.items[i].kind);
                    assert!(b.x0 >= 0 && b.y0 >= 0 && b.x1 < W as i32 && b.y1 < H as i32,
                        "blank {i} off-page for {:?}", set.items[i].kind);
                    // Blanks never overlap the decision boxes...
                    assert!(b.y1 < map.new.y0, "{:?}", set.items[i].kind);
                    // ...or each other: every question's box is its own.
                    for other in &map.blanks[i + 1..] {
                        let apart = b.x1 < other.x0 || other.x1 < b.x0
                            || b.y1 < other.y0 || other.y1 < b.y0;
                        assert!(apart, "blanks overlap for {:?}", set.items[i].kind);
                    }
                }
                assert!(map.done.x0 > map.menu.x1 && map.menu.x0 > map.new.x1);
            }
        }
    }

    #[test]
    fn multi_question_sheets_deal_two_to_four_and_paint_every_figure() {
        let font = ui_font();
        let (_buf, mut surf) = page();
        let mut rng = Rng::new(13);
        let mut saw_multi = false;
        for level in 1..=4 {
            for rot in 0..8 {
                let set = generate_set(level, Topic::Mix, rot, &mut rng, &[]);
                assert!((1..=4).contains(&set.items.len()));
                // A page is one activity, like a worksheet's row of sums.
                let d = std::mem::discriminant(&set.items[0].kind);
                assert!(set.items.iter().all(|p| std::mem::discriminant(&p.kind) == d));
                if set.items.len() > 1 {
                    saw_multi = true;
                    let map = draw(&mut surf, &font, &set, &Header::plain(level, 0, 0));
                    for (i, b) in map.blanks.iter().enumerate() {
                        // Each band painted its figure: ink lands near each blank.
                        let mut around = BBox::empty();
                        around.add(b.x0 - 260, b.y0 - 60, 0);
                        around.add(b.x1 + 260, b.y1 + 60, 0);
                        let mut inside = *b;
                        inside.x0 += 12; inside.y0 += 12; inside.x1 -= 12; inside.y1 -= 12;
                        assert!(dark_in(&surf, &around) > dark_in(&surf, &inside) + 50,
                            "question {i} painted nothing around its blank: {:?}", set.items[i].kind);
                    }
                }
            }
        }
        assert!(saw_multi, "the mix must deal some multi-question pages");
    }

    #[test]
    fn hits_resolve_by_containment_and_boxes_win() {
        let map = HitMap {
            answer: {
                let mut b = BBox::empty();
                b.add(100, 100, 0);
                b.add(400, 400, 0);
                b
            },
            done: {
                let mut b = BBox::empty();
                b.add(900, 1700, 0);
                b.add(1200, 1830, 0);
                b
            },
            new: {
                let mut b = BBox::empty();
                b.add(100, 1700, 0);
                b.add(400, 1830, 0);
                b
            },
            menu: {
                let mut b = BBox::empty();
                b.add(550, 1700, 0);
                b.add(850, 1830, 0);
                b
            },
            choices: Vec::new(),
            blanks: Vec::new(),
        };
        assert_eq!(map.hit(250, 250), Some(Target::Answer));
        assert_eq!(map.hit(1000, 1750), Some(Target::Done));
        assert_eq!(map.hit(200, 1750), Some(Target::New));
        assert_eq!(map.hit(700, 1750), Some(Target::Menu));
        assert_eq!(map.hit(700, 900), None);
    }

    #[test]
    fn every_race_question_draws_three_boxes_clear_of_the_footer_and_the_finish_draws_none() {
        let font = ui_font();
        let (_buf, mut surf) = page();
        for level in 1..=crate::learn::problems::MAX_LEVEL {
            let mut s = crate::learn::Session::start_at(level, 77);
            s.open_menu();
            assert!(s.choose_menu(crate::learn::menu_index(crate::learn::Pick::Race(crate::learn::RaceKind::Speed)).unwrap()));
            for q in 0..crate::learn::problems::RACE_LEN {
                s.draw(&mut surf, &font);
                let map = &s.hits;
                assert_eq!(map.choices.len(), 3, "level {level} question {q}");
                assert!(map.done.is_empty(), "a race has no DONE");
                for (i, b) in map.choices.iter().enumerate() {
                    assert!(b.x0 >= 0 && b.x1 < W as i32 && b.y0 > (H * 13 / 100) as i32, "box {i} off the page or on the bar");
                    assert!(b.y1 < feedback_y(), "box {i} runs into the feedback strip");
                    assert_eq!(map.hit((b.x0 + b.x1) / 2, (b.y0 + b.y1) / 2), Some(Target::Choice(i)));
                }
                let crate::learn::Page::Race(r) = &s.page else { panic!() };
                let right = r.question().unwrap().choice_answer().unwrap();
                s.race_answer(right, std::time::Instant::now());
            }
            s.draw(&mut surf, &font);
            assert!(s.hits.choices.is_empty(), "the finish line takes no ticks");
            assert!(!s.hits.new.is_empty() && !s.hits.menu.is_empty(), "NEW races again, MENU goes back");
        }
    }

    #[test]
    fn the_menu_offers_every_item_as_a_disjoint_box_and_nothing_else() {
        let font = ui_font();
        let (_buf, mut surf) = page();
        let players = ["FOX", "OWL", "BEAR"];
        let map = draw_menu(&mut surf, &font, 2, &players, 1);
        // The named entries, then the PLAYER boxes and TROPHIES, then the
        // LEVEL boxes, all above the footer.
        let named: usize = crate::learn::MENU.iter().map(|(_, items)| items.len()).sum();
        assert_eq!(map.choices.len(), named + players.len() + 1 + crate::learn::MENU_LEVELS as usize);
        assert!(map.choices.iter().all(|b| b.y1 < box_top()), "the LEVEL row runs into the footer");
        assert!(map.done.is_empty() && map.new.is_empty() && map.menu.is_empty() && map.answer.is_empty());
        for (i, b) in map.choices.iter().enumerate() {
            assert!(!b.is_empty());
            assert!(b.x0 >= 0 && b.y0 >= 0 && b.x1 < W as i32 && b.y1 < H as i32);
            assert!(dark_in(&surf, b) > 100, "menu box {i} must be visibly drawn");
            for other in &map.choices[i + 1..] {
                let apart = b.x1 < other.x0 || other.x1 < b.x0 || b.y1 < other.y0 || other.y1 < b.y0;
                assert!(apart, "menu boxes {i} must not overlap");
            }
        }
        // Every box resolves to its own choice index.
        for (i, b) in map.choices.iter().enumerate() {
            let (cx, cy) = ((b.x0 + b.x1) / 2, (b.y0 + b.y1) / 2);
            assert_eq!(map.hit(cx, cy), Some(Target::Choice(i)));
        }
        // The current player's and level's boxes are filled solid; the
        // others are outlines.
        let player = &map.choices[named + 1]; // OWL
        let level = &map.choices[named + players.len() + 2]; // level 2
        for (current, other) in [(player, &map.choices[named]), (level, &map.choices[named + players.len() + 1])] {
            assert!(
                dark_in(&surf, current) > dark_in(&surf, other) * 3,
                "the current player and level must read at a glance"
            );
        }
    }

    #[test]
    fn each_skills_page_offers_its_skills_and_a_page_turn_as_disjoint_boxes() {
        let font = ui_font();
        let pages = crate::learn::problems::SKILL_PAGES.len();
        assert_eq!(pages, 2);
        let mut seen = 0;
        for pg in 0..pages {
            let (_buf, mut surf) = page();
            let map = draw_skills(&mut surf, &font, pg);
            let skills = crate::learn::problems::skills_on_page(pg).len();
            seen += skills;
            // The skills, then the page turn.
            assert_eq!(map.choices.len(), skills + 1);
            assert!(map.done.is_empty() && map.new.is_empty() && map.answer.is_empty());
            // The footer's MENU box leads back, clear of every other box.
            assert!(!map.menu.is_empty());
            let (mx, my) = ((map.menu.x0 + map.menu.x1) / 2, (map.menu.y0 + map.menu.y1) / 2);
            assert_eq!(map.hit(mx, my), Some(Target::Menu));
            let turn = map.choices[skills];
            assert!(turn.y0 >= box_top() && turn.y1 < H as i32, "the page turn sits in the footer");
            for (i, b) in map.choices.iter().enumerate() {
                assert!(!b.is_empty());
                assert!(b.x0 >= 0 && b.y0 >= 0 && b.x1 < W as i32 && b.y1 < H as i32);
                if i < skills {
                    assert!(b.y1 < box_top() - 12, "page {pg} skill box {i} reaches the footer");
                }
                assert!(dark_in(&surf, b) > 100, "page {pg} box {i} must be visibly drawn");
                for other in map.choices[i + 1..].iter().chain([&map.menu]) {
                    let apart = b.x1 < other.x0 || other.x1 < b.x0 || b.y1 < other.y0 || other.y1 < b.y0;
                    assert!(apart, "page {pg} box {i} must not overlap");
                }
                let (cx, cy) = ((b.x0 + b.x1) / 2, (b.y0 + b.y1) / 2);
                assert_eq!(map.hit(cx, cy), Some(Target::Choice(i)));
            }
        }
        assert_eq!(seen, crate::learn::problems::math_skills().len(), "every skill is on some page");
    }

    #[test]
    fn the_score_shows_in_the_header_once_it_exists() {
        let font = ui_font();
        let mut rng = Rng::new(17);
        let set = generate_set(2, Topic::Math, 0, &mut rng, &[]);
        let mut strip = BBox::empty();
        strip.add((W / 3) as i32, 20, 0);
        strip.add((W * 2 / 3) as i32, 90, 0);
        let (_a, mut quiet) = page();
        draw(&mut quiet, &font, &set, &Header::plain(2, 0, 0));
        assert_eq!(dark_in(&quiet, &strip), 0, "a scoreless header stays calm");
        let (_b, mut scored) = page();
        draw(&mut scored, &font, &set, &Header::plain(2, 0, 145));
        assert!(dark_in(&scored, &strip) > 200, "the star and points must be visible");
    }

    #[test]
    fn a_bond_sheet_paints_ink_and_leaves_the_blank_blank() {
        let font = ui_font();
        let (_buf, mut surf) = page();
        let p = crate::learn::problems::Problem {
            kind: Kind::Bond { whole: 7, parts: [3, 4], blank: Blank::Part(1) },
            prompt: "WRITE THE MISSING NUMBER",
        };
        let map = draw(&mut surf, &font, &solo(p), &Header::plain(2, 0, 0));
        // The page is not blank...
        let mut full = BBox::empty();
        full.add(0, 0, 0);
        full.add(W as i32 - 1, H as i32 - 1, 0);
        assert!(dark_in(&surf, &full) > 5000, "the sheet painted almost nothing");
        // ...but the inside of the blank circle is: the child writes there.
        let mut core = BBox::empty();
        core.add((map.answer.x0 + map.answer.x1) / 2, (map.answer.y0 + map.answer.y1) / 2, 40);
        assert_eq!(dark_in(&surf, &core), 0, "the answer blank must be empty paper");
    }

    #[test]
    fn every_math_skill_draws_empty_blanks_clear_of_the_footer_at_every_level() {
        let font = ui_font();
        let (_buf, mut surf) = page();
        let mut rng = Rng::new(59);
        for act in crate::learn::problems::math_skills() {
            for level in 1..=crate::learn::problems::MAX_LEVEL {
                for rot in 0..6 {
                    let set = generate_set(level, Topic::Skill(act), rot, &mut rng, &[]);
                    let map = draw(&mut surf, &font, &set, &Header::plain(level, 0, 0));
                    assert_eq!(map.blanks.len(), set.items.iter().map(|p| p.blank_count()).sum::<usize>());
                    for (i, b) in map.blanks.iter().enumerate() {
                        let kind = &set.items[i].kind;
                        assert!(b.x0 >= 0 && b.y0 >= 0 && b.x1 < W as i32, "{kind:?} blank off-page");
                        assert!(b.y1 < feedback_y(), "{kind:?} blank runs into the feedback strip");
                        if map.choices.is_empty() {
                            let mut core = BBox::empty();
                            core.add((b.x0 + b.x1) / 2, (b.y0 + b.y1) / 2, 30);
                            assert_eq!(dark_in(&surf, &core), 0, "{kind:?} blank is not empty paper");
                        } else {
                            // A tick-box page: three boxes, no DONE.
                            assert_eq!(map.choices.len(), 3, "{kind:?}");
                            assert!(map.done.is_empty(), "{kind:?} has a DONE box");
                        }
                        for other in &map.blanks[i + 1..] {
                            let apart = b.x1 < other.x0 || other.x1 < b.x0
                                || b.y1 < other.y0 || other.y1 < b.y0;
                            assert!(apart, "blanks overlap for {kind:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_trace_sheet_draws_the_guide_inside_the_answer_region() {
        let font = ui_font();
        let (_buf, mut surf) = page();
        let p = crate::learn::problems::Problem {
            kind: Kind::Trace { word: "cat" },
            prompt: "TRACE IT, THEN WRITE IT",
        };
        let map = draw(&mut surf, &font, &solo(p), &Header::plain(1, 0, 0));
        assert!(dark_in(&surf, &map.answer) > 400, "the dashed template must be visible");
    }

    #[test]
    fn marks_land_next_to_the_answer_region() {
        let font = ui_font();
        let (_buf, mut surf) = page();
        let p = crate::learn::problems::Problem {
            kind: Kind::Equation { a: 4, op: Op::Add, b: 3 },
            prompt: "WRITE THE ANSWER",
        };
        let map = draw(&mut surf, &font, &solo(p), &Header::plain(2, 0, 0));
        let before = dark_in(&surf, &map.answer);
        let check = draw_check(&mut surf, &map.answer);
        assert!(!check.is_empty());
        assert_eq!(dark_in(&surf, &map.answer), before, "the check must not cover the child's blank");
        let under = draw_look_again(&mut surf, &map.answer);
        assert!(!under.is_empty());
    }

    #[test]
    fn the_feedback_strip_sits_between_figure_and_boxes() {
        let f = feedback_region();
        assert!(f.y0 > (H / 2) as i32);
        assert!(f.y1 < box_top());
    }

    #[test]
    fn feedback_stamps_inside_the_strip_and_a_hint_adds_ink() {
        let font = ui_font();
        let (_buf, mut surf) = page();
        surf.fill_rect(0, 0, W, H, WHITE);
        let region = draw_feedback(&mut surf, &font, "GREAT JOB!", "", true, 0);
        let cheer_only = dark_in(&surf, &region);
        assert!(cheer_only > 400, "the big cheer and its stars must land in the strip");
        // Everything stays inside the strip: no ink above it or in the boxes.
        let mut whole = BBox::empty();
        whole.add(0, 0, 0);
        whole.add(W as i32 - 1, H as i32 - 1, 0);
        assert_eq!(dark_in(&surf, &whole), cheer_only, "feedback must not spill out of its region");

        let (_b2, mut surf2) = page();
        surf2.fill_rect(0, 0, W, H, WHITE);
        let r2 = draw_feedback(&mut surf2, &font, "SO CLOSE!", "Your 3 is facing the wrong way.", false, 0);
        assert!(dark_in(&surf2, &r2) > cheer_only / 2, "the hint must add readable ink");

        // An award prints beside the stars, and stays inside the strip too.
        let (_b3, mut surf3) = page();
        surf3.fill_rect(0, 0, W, H, WHITE);
        let r3 = draw_feedback(&mut surf3, &font, "GREAT JOB!", "", true, 15);
        let with_award = dark_in(&surf3, &r3);
        assert!(with_award > cheer_only + 100, "the +N toast must add visible ink");
        let mut whole3 = BBox::empty();
        whole3.add(0, 0, 0);
        whole3.add(W as i32 - 1, H as i32 - 1, 0);
        assert_eq!(dark_in(&surf3, &whole3), with_award, "the toast must not spill out of the strip");
    }

    #[test]
    fn book_pages_credit_their_book_and_keep_the_answer_clear_of_the_feedback() {
        use crate::learn::problems::{Kind, Problem};
        let font = ui_font();
        let longest = "If twenty ducks were divided into four flocks, each having the same number, \
                       how many ducks would there be in each flock?";
        let pages = [
            Problem { kind: Kind::Story { text: longest, answer: 5 }, prompt: "READ IT, THEN WRITE THE ANSWER" },
            Problem { kind: Kind::Copy { line: "Look at Tom and his dog.", cursive: false }, prompt: "TRACE IT, THEN COPY IT" },
            Problem { kind: Kind::Copy { line: "He is always so polite.", cursive: true }, prompt: "TRACE IT, THEN COPY IT" },
        ];
        for p in pages {
            let (_buf, mut surf) = page();
            let map = draw(&mut surf, &font, &solo(p.clone()), &Header::plain(4, 0, 0));
            let mut credit = BBox::empty();
            credit.add(MARGIN as i32, (H * 163 / 1000) as i32, 0);
            credit.add((W - MARGIN) as i32, (H * 163 / 1000) as i32 + 30, 0);
            let inked = (credit.y0..=credit.y1)
                .flat_map(|y| (credit.x0..=credit.x1).map(move |x| (x, y)))
                .filter(|&(x, y)| surf.luma(x, y) < 250)
                .count();
            assert!(inked > 50, "{:?} must name its book", p.kind);
            assert!(!map.answer.is_empty());
            assert!(map.answer.y1 < feedback_y(), "{:?} answer region runs into the feedback strip", p.kind);
            assert!(map.answer.x0 >= 0 && map.answer.x1 < W as i32);
        }
    }

    #[test]
    fn a_long_copy_line_shrinks_its_rules_with_its_letters() {
        use crate::learn::problems::{Kind, Problem};
        let font = ui_font();
        let midline_rise = |line: &'static str| {
            let (_buf, mut surf) = page();
            let p = Problem { kind: Kind::Copy { line, cursive: false }, prompt: "TRACE IT, THEN COPY IT" };
            draw(&mut surf, &font, &solo(p), &Header::plain(2, 0, 0));
            // The lower rule group's dashed midline: the first inked row above
            // its baseline, at the left end where every dash pattern starts.
            let base2 = (H * 56 / 100) as i32;
            (1..(H as i32 * 12 / 100))
                .find(|d| surf.luma(MARGIN as i32 + 5, base2 - 4 - d) < 250)
                .unwrap_or(0)
        };
        let short = midline_rise("A big rat.");
        let long = midline_rise("Look at Tom and his dog.");
        assert!(long < short, "the long line's midline ({long}) must sit lower than the short line's ({short})");
    }

    #[test]
    fn a_faded_strategy_step_is_its_own_box_clear_of_the_answers_crop() {
        use crate::learn::problems::{Kind, Op, Problem, UnitAsk};
        let font = ui_font();
        let kinds = |faded| {
            vec![
                Kind::TakeFromTen { a: 13, b: 8, faded },
                Kind::TakeFromTen { a: 18, b: 9, faded },
                Kind::Doubles { a: 7, b: 6, faded },
                Kind::Doubles { a: 9, b: 10, faded },
                Kind::Nine { a: 34, op: Op::Add, faded },
                Kind::Nine { a: 89, op: Op::Add, faded },
                Kind::Nine { a: 19, op: Op::Sub, faded },
                Kind::SplitArray { rows: 3, cols: 9, faded },
                Kind::SplitArray { rows: 4, cols: 2, faded },
                Kind::SplitArray { rows: 6, cols: 7, faded },
                Kind::SplitArray { rows: 7, cols: 9, faded },
                Kind::SplitArray { rows: 8, cols: 9, faded },
                Kind::SplitArray { rows: 9, cols: 9, faded },
                Kind::SplitArray { rows: 9, cols: 2, faded },
                Kind::UnitBars { units: 5, value: 10, ask: UnitAsk::Total, names: ["LILY", "ZOE"], thing: "STICKERS", faded },
                Kind::UnitBars { units: 2, value: 3, ask: UnitAsk::More, names: ["MAX", "MIA"], thing: "MARBLES", faded },
            ]
        };
        for faded in [false, true] {
            for kind in kinds(faded) {
                let (_buf, mut surf) = page();
                let p = Problem { kind: kind.clone(), prompt: "TEST" };
                let map = draw(&mut surf, &font, &solo(p.clone()), &Header::plain(4, 0, 0));
                assert_eq!(map.blanks.len(), p.blank_count(), "{kind:?}");
                let last = map.blanks.last().unwrap();
                assert_eq!((map.answer.x0, map.answer.y0, map.answer.x1, map.answer.y1), (last.x0, last.y0, last.x1, last.y1),
                    "the answer is the last blank");
                for b in &map.blanks {
                    assert!(b.x0 >= 0 && b.x1 < W as i32 && b.y0 > (H * 18 / 100) as i32 && b.y1 < feedback_y(), "{kind:?}");
                }
                if !faded {
                    continue;
                }
                let answer = map.answer;
                for (i, a) in map.blanks.iter().enumerate() {
                    for b in &map.blanks[i + 1..] {
                        let apart = a.x1 < b.x0 || b.x1 < a.x0 || a.y1 < b.y0 || b.y1 < a.y0;
                        assert!(apart, "{kind:?}: two boxes overlap");
                    }
                }
                for step in &map.blanks[..map.blanks.len() - 1] {
                    let step = *step;
                    let gap = (step.y0 - answer.y1).max(answer.y0 - step.y1);
                    assert!(gap >= 120, "{kind:?}: the step must sit a row away from the answer");
                    // A child's digit filling the step box, edge to edge.
                    let mut ink = crate::ink::Ink::new();
                    for x in (step.x0..=step.x1).step_by(8) {
                        ink.pen_point(&mut surf, x, (step.y0 + step.y1) / 2, 4);
                }
                ink.pen_up();
                for y in (step.y0..=step.y1).step_by(8) {
                    ink.pen_point(&mut surf, (step.x0 + step.x1) / 2, y, 4);
                }
                ink.pen_up();
                let crop = ink.crop_for(&answer, 30);
                assert_eq!((crop.x0, crop.y0, crop.x1, crop.y1), (answer.x0, answer.y0, answer.x1, answer.y1),
                    "{kind:?}: step ink leaked into the answer's crop");
                }
            }
        }
        // A plain double has no step at all.
        let (_buf, mut surf) = page();
        let p = Problem { kind: Kind::Doubles { a: 4, b: 4, faded: false }, prompt: "TEST" };
        assert_eq!(draw(&mut surf, &font, &solo(p), &Header::plain(2, 0, 0)).blanks.len(), 1);
    }

    #[test]
    fn fraction_pages_draw_their_boxes() {
        use crate::learn::problems::{Kind, Problem, UnitAsk};
        let font = ui_font();
        for circle in [false, true] {
            for parts in 2..=4 {
                let (_buf, mut surf) = page();
                let p = Problem { kind: Kind::NameFraction { parts, circle, options: [4, 2, 3] }, prompt: "TEST" };
                let map = draw(&mut surf, &font, &solo(p.clone()), &Header::plain(4, 0, 0));
                assert_eq!(map.choices.len(), 3, "three fractions to tick");
                for (i, a) in map.choices.iter().enumerate() {
                    assert!(dark_in(&surf, a) > 0);
                    for b in &map.choices[i + 1..] {
                        assert!(a.x1 < b.x0 || b.x1 < a.x0, "tick boxes overlap");
                    }
                }
                assert!(p.choice_answer().is_some());
            }
        }
        for (num, den, whole) in [(1, 2, 4), (1, 4, 24), (3, 5, 30), (2, 3, 6)] {
            let (_buf, mut surf) = page();
            let p = Problem { kind: Kind::FractionOf { num, den, whole }, prompt: "TEST" };
            let map = draw(&mut surf, &font, &solo(p), &Header::plain(5, 0, 0));
            assert_eq!(map.blanks.len(), 1);
            assert_eq!(dark_in(&surf, &map.answer), 0, "the answer box starts empty");
        }
        for ask in [UnitAsk::Whole, UnitAsk::Unit] {
            let (_buf, mut surf) = page();
            let kind = Kind::UnitBars { units: 5, value: 10, ask, names: ["LILY", "ANA"], thing: "STAMPS", faded: false };
            let map = draw(&mut surf, &font, &solo(Problem { kind, prompt: "TEST" }), &Header::plain(5, 0, 0));
            assert_eq!(map.blanks.len(), 1);
            assert!(map.answer.y1 < feedback_y());
        }
    }

    #[test]
    fn count_smart_keeps_its_dots_clear_of_the_answer_box() {
        use crate::learn::problems::{Kind, Problem};
        let font = ui_font();
        let full_gaps = (1u64 << 40) - 1 - 0b1000_0001; // every cell but two
        for (full, extra, ringed, gaps) in [(2, 1, true, 0), (3, 4, true, 0), (4, 4, false, 0), (8, 0, false, 0b1011), (8, 0, false, !full_gaps & ((1 << 40) - 1)), (4, 0, false, 1)] {
            let (_buf, mut surf) = page();
            let p = Problem { kind: Kind::SmartCount { full, extra, ringed, gaps }, prompt: "TEST" };
            let map = draw(&mut surf, &font, &solo(p), &Header::plain(3, 0, 0));
            assert_eq!(map.blanks.len(), 1);
            assert_eq!(dark_in(&surf, &map.answer), 0, "dots inside the answer box");
            assert!(map.answer.y1 < feedback_y());
        }
    }

    #[test]
    fn a_sum_hunt_grid_is_disjoint_tick_boxes_above_the_feedback() {
        use crate::learn::problems::{Kind, Problem};
        let font = ui_font();
        for cells in [vec![2, 3, 5, 9], vec![19, 9, 10, 4, 3, 8], vec![14, 27, 41, 9, 66, 83, 30, 1, 2]] {
            let (_buf, mut surf) = page();
            let p = Problem { kind: Kind::SumHunt { cells: cells.clone() }, prompt: "TEST" };
            let map = draw(&mut surf, &font, &solo(p), &Header::plain(3, 0, 0));
            assert_eq!(map.choices.len(), cells.len());
            for (i, a) in map.choices.iter().enumerate() {
                assert!(a.y1 < feedback_y() && a.x1 < W as i32 && dark_in(&surf, a) > 100);
                for b in &map.choices[i + 1..] {
                    assert!(a.x1 < b.x0 || b.x1 < a.x0 || a.y1 < b.y0 || b.y1 < a.y0, "hunt boxes overlap");
                }
            }
        }
    }
}
