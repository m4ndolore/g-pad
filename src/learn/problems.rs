//! What Learn mode asks: graded exercises in the Singapore Math spirit —
//! concrete (count the dots), pictorial (number bonds, ten-frames, arrays),
//! abstract (equations) — plus handwriting practice on ruled lines.
//!
//! Generation is local and deterministic. The oracle is only ever asked to
//! READ a child's answer, never to invent the curriculum: a misread word costs
//! a retry, but a hallucinated lesson would cost the child's trust in the page.

/// One exercise, fully determined before it is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Part-whole number bond: two parts joined to a whole, one circle blank.
    Bond { whole: u32, parts: [u32; 2], blank: Blank },
    /// A ten-frame with `shown` dots. `make_ten` asks for the missing count
    /// to complete ten; otherwise the child counts the dots.
    TenFrame { shown: u32, make_ten: bool },
    /// A bare equation with the answer blank: the abstract stage.
    Equation { a: u32, op: Op, b: u32 },
    /// Multiplication as equal rows of dots.
    Array { rows: u32, cols: u32 },
    /// Division as sharing: `total` dots dealt into `groups` equal rows.
    Share { total: u32, groups: u32 },
    /// Handwriting: trace the dashed word, then write it again below.
    Trace { word: &'static str },
    /// Part-whole bar model: one bar split into two segments, the whole
    /// bracketed beneath. One of the three numbers is the blank.
    Bar { whole: u32, parts: [u32; 2], blank: Blank },
    /// A number-line walk: start at `from`, take `delta.abs()` unit hops
    /// (right when positive), on a line labeled 0..=`top`.
    NumberLine { from: u32, delta: i32, top: u32 },
    /// A place-value chart: `tens` ten-discs and `ones` one-dots; the child
    /// writes the number they make.
    PlaceValue { tens: u32, ones: u32 },
    /// A hundred-chart window: the 3×3 neighborhood of `center` with the
    /// middle cell blank.
    HundredWindow { center: u32 },
    /// Two numbers with an empty box between: the child writes <, =, or >.
    Compare { left: u32, right: u32 },
    /// Chained number bonds with several blanks, filled one at a time in an
    /// order where each blank is the only unknown left in some bond.
    BondChain(Chain),
    /// The make-ten strategy for adding: `a + b` with a bond under `b`
    /// splitting it into `10 - a` and the rest. The child writes the sum.
    BridgeTen { a: u32, b: u32 },
    /// A comparison bar model: a long bar over a short one, the gap
    /// bracketed. The child writes how many more the long bar has.
    CompareBars { big: u32, small: u32 },
    /// Skip counting: four terms of `start, start + step, …` and a box for
    /// the fifth.
    SkipCount { start: u32, step: u32 },
    /// Number writing: trace the dashed numeral, then write it again below.
    TraceNumber { number: u32 },
    /// Two-digit adding or taking away in column form: the numbers stacked
    /// under T and O headings, one answer box beneath both columns.
    Column { a: u32, op: Op, b: u32 },
    /// Multiplication as equal groups: `groups` rings of `each` dots.
    Groups { groups: u32, each: u32 },
    /// Division as the inverse of a fact: `a x ☐ = product`.
    MissingFactor { a: u32, product: u32 },
    /// One big shape: the child writes how many sides, or corners, it has.
    ShapeSides { shape: Shape, corners: bool },
    /// A scatter of mixed shapes on a 4×3 grid of cells, each `(shape,
    /// cell)`; the child writes how many of `target` there are.
    CountShapes { target: Shape, scene: Vec<(Shape, u8)> },
    /// A repeating row of shapes, `shown` long, then an empty box: the child
    /// draws the shape that comes next.
    ShapePattern { cycle: Vec<Shape>, shown: u32 },
    /// An empty frame: the child draws the named shape.
    DrawShape { shape: Shape },
    /// One big shape and three name boxes: the child ticks its name. Marked
    /// on the tablet, never by the tutor.
    NameShape { shape: Shape, options: [Shape; 3] },
    /// Three shapes in three boxes: the child ticks the `target`. Marked on
    /// the tablet.
    FindShape { target: Shape, options: [Shape; 3] },
    /// A sum or fact with three answers to tick among. Marked on the tablet:
    /// the race's arithmetic.
    QuickSum { a: u32, op: Op, b: u32, options: [u32; 3] },
    /// A word problem from Ray's New Primary Arithmetic (1877), printed as
    /// the book prints it; the child writes the number that answers it.
    Story { text: &'static str, answer: u32 },
    /// Copywork from McGuffey's First Eclectic Reader: trace the dashed
    /// sentence, then copy it below, in print or in cursive.
    Copy { line: &'static str, cursive: bool },
    /// Taking away across ten: `a - b` with a bond under `a` splitting it
    /// into 10 and its ones, and the step `10 - b` printed under the ten (a
    /// blank once `faded`). The child writes the difference.
    TakeFromTen { a: u32, b: u32, faded: bool },
    /// A double or a near double: `a + b` with one addend equal to the other
    /// or one more, drawn as two rows of dots. A near double prints its double
    /// as a step (a blank once `faded`); the child writes the sum.
    Doubles { a: u32, b: u32, faded: bool },
    /// Adding or taking away 9 as ten and one back: `a ± 9` over a number
    /// line with a ten-jump and a one-step back. The step `a ± 10` is printed
    /// (a blank once `faded`); the child writes the answer.
    Nine { a: u32, op: Op, faded: bool },
    /// A break-apart times fact: `rows x cols` as a dot array cut into two
    /// arrays the child knows (`split_of(rows)`), each labeled with its fact.
    /// Once `faded`, the two part products are blanks.
    SplitArray { rows: u32, cols: u32, faded: bool },
    /// Singapore's unit bars for "times as many": a bar of one unit over a
    /// bar of `units` units, `value` in each. `ask` says what the child finds;
    /// the two-step asks print one unit's value (a blank once `faded`).
    UnitBars { units: u32, value: u32, ask: UnitAsk, names: [&'static str; 2], thing: &'static str, faded: bool },
    /// A bar or circle in `parts` equal parts, one shaded; the child ticks
    /// its name among `options` (each a denominator: 2 is 1/2).
    NameFraction { parts: u32, circle: bool, options: [u32; 3] },
    /// `num/den of whole`, drawn as a bar of `whole` cut into `den` equal
    /// parts with `num` shaded. The child writes the number.
    FractionOf { num: u32, den: u32, whole: u32 },
    /// Dots laid out so grouping beats counting by ones: `full` rows of five
    /// (paired into tens) and `extra` dots after them, each row ringed when
    /// `ringed`. Set bits of `gaps` are empty spots in the full rows, cell
    /// `row * 5 + col`. The child writes how many dots.
    SmartCount { full: u32, extra: u32, ringed: bool, gaps: u64 },
    /// A SUM HUNT grid: exactly one cell is the sum of two others, and the
    /// child ticks it. Only dealt in a race.
    SumHunt { cells: Vec<u32> },
}

/// What a TIMES AS MANY question asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitAsk {
    /// One step: the big bar, given one unit.
    Whole,
    /// One step: one unit, given the big bar.
    Unit,
    /// Two steps: both bars together, given the big bar.
    Total,
    /// Two steps: how many more in the big bar, given the big bar.
    More,
}

/// The children and things a TIMES AS MANY sentence is built from. Fixed
/// lists, like Ray's stories: nothing here is written by the oracle.
const UNIT_NAMES: &[&str] = &["ANA", "BEN", "MIA", "SAM", "LILY", "TOM", "ZOE", "MAX"];
const UNIT_THINGS: &[&str] = &["STICKERS", "MARBLES", "SHELLS", "BEADS", "STAMPS", "CARDS"];

/// Printed strategy steps a child must get right before one becomes a
/// blank of their own to fill.
pub const FADE_AFTER: u32 = 3;

/// Every strategy whose step can fade, by the key `Problem::strategy` gives.
pub const STRATEGIES: &[&str] = &[
    "take_ten", "near_double", "nine", "parts_3", "parts_4", "parts_6", "parts_7", "parts_8", "parts_9", "unit_bars",
];

/// The flat shapes Learn draws and asks about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Circle,
    Triangle,
    Square,
    Rectangle,
    Pentagon,
    Hexagon,
}

impl Shape {
    pub fn name(self) -> &'static str {
        match self {
            Shape::Circle => "CIRCLE",
            Shape::Triangle => "TRIANGLE",
            Shape::Square => "SQUARE",
            Shape::Rectangle => "RECTANGLE",
            Shape::Pentagon => "PENTAGON",
            Shape::Hexagon => "HEXAGON",
        }
    }

    /// Sides, and so corners: a circle has none of either.
    pub fn sides(self) -> u32 {
        match self {
            Shape::Circle => 0,
            Shape::Triangle => 3,
            Shape::Square | Shape::Rectangle => 4,
            Shape::Pentagon => 5,
            Shape::Hexagon => 6,
        }
    }

    fn count_prompt(self) -> &'static str {
        match self {
            Shape::Circle => "HOW MANY CIRCLES?",
            Shape::Triangle => "HOW MANY TRIANGLES?",
            Shape::Square => "HOW MANY SQUARES?",
            Shape::Rectangle => "HOW MANY RECTANGLES?",
            Shape::Pentagon => "HOW MANY PENTAGONS?",
            Shape::Hexagon => "HOW MANY HEXAGONS?",
        }
    }

    fn find_prompt(self) -> &'static str {
        match self {
            Shape::Circle => "MARK THE CIRCLE",
            Shape::Triangle => "MARK THE TRIANGLE",
            Shape::Square => "MARK THE SQUARE",
            Shape::Rectangle => "MARK THE RECTANGLE",
            Shape::Pentagon => "MARK THE PENTAGON",
            Shape::Hexagon => "MARK THE HEXAGON",
        }
    }

    fn draw_prompt(self) -> &'static str {
        match self {
            Shape::Circle => "DRAW A CIRCLE",
            Shape::Triangle => "DRAW A TRIANGLE",
            Shape::Square => "DRAW A SQUARE",
            Shape::Rectangle => "DRAW A RECTANGLE",
            Shape::Pentagon => "DRAW A PENTAGON",
            Shape::Hexagon => "DRAW A HEXAGON",
        }
    }
}

/// Shapes by level: the four every young child meets, then the pentagon
/// and hexagon from level 3.
fn shapes_for(level: u8) -> &'static [Shape] {
    use Shape::*;
    if level <= 2 {
        &[Circle, Triangle, Square, Rectangle]
    } else {
        &[Circle, Triangle, Square, Rectangle, Pentagon, Hexagon]
    }
}

fn apply(a: u32, op: Op, b: u32) -> u32 {
    match op {
        Op::Add => a + b,
        Op::Sub => a - b,
        Op::Mul => a * b,
        Op::Div => a / b,
    }
}

/// A sum or fact for a tick-box question, from what `level` is learning:
/// within 10, then 20, then column sums and the times tables.
fn quick_sum(level: u8, rng: &mut Rng) -> (u32, Op, u32) {
    let small = |rng: &mut Rng, max: u32| {
        if rng.range(0, 1) == 0 {
            let a = rng.range(1, max - 1);
            (a, Op::Add, rng.range(1, max - a))
        } else {
            let a = rng.range(2, max);
            (a, Op::Sub, rng.range(1, a - 1))
        }
    };
    match level {
        1 => {
            let a = rng.range(1, 4);
            (a, Op::Add, rng.range(1, 5 - a))
        }
        2 => small(rng, 10),
        3 => match rng.range(0, 2) {
            0 => small(rng, 20),
            1 => {
                let (a, b) = column_add(3, rng);
                (a, Op::Add, b)
            }
            _ => {
                let (a, b) = column_sub(3, rng);
                (a, Op::Sub, b)
            }
        },
        _ => match rng.range(0, 2) {
            0 => {
                let t = times_table(level, rng);
                (rng.range(1, 10), Op::Mul, t)
            }
            1 if level >= 5 => {
                let t = times_table(level, rng);
                (t * rng.range(2, 10), Op::Div, t)
            }
            _ => {
                let (a, b) = column_add(level, rng);
                (a, Op::Add, b)
            }
        },
    }
}

/// The right answer and two near misses, shuffled: one or two off, ten off
/// for a two-digit answer, a table step off for a fact. Never negative,
/// never the same twice.
fn sum_options(answer: u32, op: Op, b: u32, rng: &mut Rng) -> [u32; 3] {
    let mut near: Vec<i64> = vec![1, -1, 2, -2];
    if answer >= 20 {
        near.extend([10, -10]);
    }
    if op == Op::Mul {
        near.extend([b as i64, -(b as i64)]);
    }
    let mut options = vec![answer];
    for _ in 0..40 {
        if options.len() == 3 {
            break;
        }
        let d = near[rng.range(0, near.len() as u32 - 1) as usize];
        let v = answer as i64 + d;
        if v >= 0 && !options.contains(&(v as u32)) {
            options.push(v as u32);
        }
    }
    // Two more always exist above the answer.
    let mut up = answer + 1;
    while options.len() < 3 {
        if !options.contains(&up) {
            options.push(up);
        }
        up += 1;
    }
    let mut options = [options[0], options[1], options[2]];
    for i in (1..3).rev() {
        options.swap(i, rng.range(0, i as u32) as usize);
    }
    options
}

/// Questions in a race.
pub const RACE_LEN: usize = 10;

/// The target of a tick-box question, independent of the three choices.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fact {
    Shape(Shape),
    Sum(u32, Op, u32),
}

impl Fact {
    fn sum(a: u32, op: Op, b: u32) -> Self {
        if matches!(op, Op::Add | Op::Mul) && a > b {
            Self::Sum(b, op, a)
        } else {
            Self::Sum(a, op, b)
        }
    }

    fn of(q: &Problem) -> Self {
        match q.kind {
            Kind::FindShape { target, .. } | Kind::NameShape { shape: target, .. } => Self::Shape(target),
            Kind::QuickSum { a, op, b, .. } => Self::sum(a, op, b),
            _ => unreachable!("only tick-box questions in a race"),
        }
    }
}

/// The cells of a SUM HUNT grid that equal the sum of two other cells.
pub fn hunt_sums(cells: &[u32]) -> Vec<usize> {
    let n = cells.len();
    (0..n)
        .filter(|&k| (0..n).any(|i| (i + 1..n).any(|j| i != k && j != k && cells[i] + cells[j] == cells[k])))
        .collect()
}

/// A SUM HUNT grid sized to `level`: four numbers to 10 at level 1, six to
/// 20 at levels 2 and 3, six to nine to 100 from level 4. Built backward: two
/// addends and their sum, then distractors that make no second sum.
fn sum_hunt(level: u8, rng: &mut Rng) -> Problem {
    let (n, top) = match level {
        ..=1 => (4, 10),
        2 | 3 => (6, 20),
        _ => (rng.range(6, 9) as usize, 100),
    };
    for _ in 0..50 {
        let a = rng.range(1, top - 2);
        let b = rng.range(1, top - a);
        if a == b {
            continue;
        }
        let mut cells = vec![a, b, a + b];
        for _ in 0..200 {
            if cells.len() == n {
                break;
            }
            let d = rng.range(1, top);
            cells.push(d);
            let fair = !cells[..cells.len() - 1].contains(&d) && hunt_sums(&cells).len() == 1;
            if !fair {
                cells.pop();
            }
        }
        if cells.len() == n {
            rng.shuffle(&mut cells);
            return Problem { kind: Kind::SumHunt { cells }, prompt: "FIND THE SUM OF TWO" };
        }
    }
    Problem { kind: Kind::SumHunt { cells: hunt_fallback(level) }, prompt: "FIND THE SUM OF TWO" }
}

/// A fixed grid per level with exactly one sum, for a seed that never
/// builds one.
fn hunt_fallback(level: u8) -> Vec<u32> {
    match level {
        ..=1 => vec![2, 3, 5, 9],
        2 | 3 => vec![19, 9, 10, 4, 3, 8],
        _ => vec![14, 27, 41, 9, 66, 83, 30],
    }
}

/// A SUM HUNT race: `RACE_LEN` grids at `level`, no answer twice when the
/// level's range allows it.
pub fn hunt_race(level: u8, rng: &mut Rng) -> Vec<Problem> {
    let level = level.clamp(MIN_LEVEL, MAX_LEVEL);
    let mut qs: Vec<Problem> = Vec::with_capacity(RACE_LEN);
    let mut tries = 0;
    while qs.len() < RACE_LEN {
        let q = sum_hunt(level, rng);
        tries += 1;
        if tries < 200 && qs.iter().any(|p| p.expected() == q.expected()) {
            continue;
        }
        qs.push(q);
    }
    qs
}

/// A race: `RACE_LEN` tick-box questions at `level`, mostly quick sums with
/// a few shapes, in a shuffled order. Every one is marked on the tablet.
pub fn race(level: u8, rng: &mut Rng, previous: &[Problem]) -> Vec<Problem> {
    let recent: Vec<_> = previous.iter().rev().map(Fact::of).collect();
    let level = level.clamp(MIN_LEVEL, MAX_LEVEL);
    let shapes = match level {
        1 => 4,
        2 => 3,
        3 | 4 => 2,
        _ => 1,
    };
    let mut pool = shapes_for(level).to_vec();
    let mut qs = Vec::with_capacity(RACE_LEN);
    // Draw without replacement, preferring shapes missing from the last race.
    rng.shuffle(&mut pool);
    pool.sort_by_key(|&shape| recent.contains(&Fact::Shape(shape)));
    for target in pool.into_iter().take(shapes) {
        qs.push(shape_question(level, target, level == 1, rng));
    }

    // Level one has exactly six addition facts within five, ignoring order.
    // Deal them directly so even the last one needs no lucky random draw.
    if level == 1 {
        for a in 1..=2 {
            for b in a..=5 - a {
                let (a, b) = if rng.range(0, 1) == 0 { (a, b) } else { (b, a) };
                qs.push(sum_question((a, Op::Add, b), rng));
            }
        }
    } else {
        let mut seen = recent.clone();
        while qs.len() < RACE_LEN {
            let (a, op, b) = quick_sum(level, rng);
            let key = Fact::sum(a, op, b);
            if !seen.contains(&key) {
                seen.push(key);
                qs.push(sum_question((a, op, b), rng));
            }
        }
    }
    rng.shuffle(&mut qs);
    // Small pools force some overlap. Keep the most recent half out of
    // the opening half, preserving the shuffle within each group.
    let last = &recent[..recent.len().min(RACE_LEN / 2)];
    qs.sort_by_key(|q| last.contains(&Fact::of(q)));
    qs
}

/// A shape and three distinct options holding it, shuffled. Square and
/// rectangle never share a question before level 3: telling them apart is
/// its own lesson.
fn shape_question(level: u8, target: Shape, find: bool, rng: &mut Rng) -> Problem {
    let pool = shapes_for(level);
    let pick = |rng: &mut Rng| pool[rng.range(0, pool.len() as u32 - 1) as usize];
    let clash = |a: Shape, b: Shape| {
        a == b || (level <= 2 && matches!((a, b), (Shape::Square, Shape::Rectangle) | (Shape::Rectangle, Shape::Square)))
    };
    let mut options = vec![target];
    for step in 0..pool.len() * 4 {
        if options.len() == 3 {
            break;
        }
        // Random first, then walk the pool so a short one always fills.
        let s = if step < pool.len() * 2 { pick(rng) } else { pool[step % pool.len()] };
        if !options.iter().any(|&o| clash(o, s)) {
            options.push(s);
        }
    }
    let mut options = [options[0], options[1], options[2]];
    for i in (1..3).rev() {
        options.swap(i, rng.range(0, i as u32) as usize);
    }
    if find {
        Problem { kind: Kind::FindShape { target, options }, prompt: target.find_prompt() }
    } else {
        Problem { kind: Kind::NameShape { shape: target, options }, prompt: "WHAT SHAPE IS THIS?" }
    }
}

fn sum_question((a, op, b): (u32, Op, u32), rng: &mut Rng) -> Problem {
    let options = sum_options(apply(a, op, b), op, b, rng);
    Problem { kind: Kind::QuickSum { a, op, b, options }, prompt: "MARK THE ANSWER" }
}

/// Cells in a shape scene: four across, three down.
pub const SCENE_CELLS: u8 = 12;

/// Number bonds linked into a chain: a part of one bond is the whole of the
/// next. `order` lists the blank circles in the order they can be solved, so
/// each is the only unknown in some bond once the ones before it are filled;
/// `step` is the blank the child is on. Earlier blanks print as solved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chain {
    pub values: Vec<u32>,
    /// Each bond as (whole, [part, part]), indices into `values`; a whole
    /// always comes before its parts.
    pub bonds: Vec<(usize, [usize; 2])>,
    /// Each circle's place: its row from the top, and x in thousandths of the
    /// page width.
    pub at: Vec<(u8, u16)>,
    pub order: Vec<usize>,
    pub step: usize,
}

impl Chain {
    /// The circle being filled now.
    pub fn blank(&self) -> usize {
        self.order[self.step]
    }

    pub fn is_solved(&self, i: usize) -> bool {
        self.order[..self.step].contains(&i)
    }

    /// Move to the next blank; false when the one just filled was the last.
    pub fn advance(&mut self) -> bool {
        if self.step + 1 < self.order.len() {
            self.step += 1;
            true
        } else {
            false
        }
    }

    /// The order `blanks` can be solved in, bond by bond, with `true` when
    /// some step leans on an earlier answer. None when some blank is never
    /// the only unknown in a bond.
    fn solve_order(bonds: &[(usize, [usize; 2])], blanks: &[usize]) -> Option<(Vec<usize>, bool)> {
        let mut unknown: Vec<usize> = blanks.to_vec();
        let mut order: Vec<usize> = Vec::new();
        let mut linked = false;
        while !unknown.is_empty() {
            let (next, bond) = bonds.iter().find_map(|&(w, [a, b])| {
                let open: Vec<usize> = [w, a, b].into_iter().filter(|i| unknown.contains(i)).collect();
                (open.len() == 1).then(|| (open[0], [w, a, b]))
            })?;
            linked |= bond.iter().any(|i| order.contains(i));
            unknown.retain(|&i| i != next);
            order.push(next);
        }
        Some((order, linked))
    }
}

type ChainShape = (&'static [(u8, u16)], &'static [(usize, [usize; 2])]);

/// Chain shapes: circle places and bonds, drawn for a right-hand split and
/// mirrored for a left-hand one. Splits go inward so circles stay on the page.
const CHAIN_TWO: ChainShape = (
    &[(0, 500), (1, 280), (1, 720), (2, 600), (2, 840)],
    &[(0, [1, 2]), (2, [3, 4])],
);
const CHAIN_TREE: ChainShape = (
    &[(0, 500), (1, 280), (1, 720), (2, 160), (2, 400), (2, 600), (2, 840)],
    &[(0, [1, 2]), (1, [3, 4]), (2, [5, 6])],
);
const CHAIN_LADDER: ChainShape = (
    &[(0, 500), (1, 280), (1, 720), (2, 600), (2, 840), (3, 480), (3, 720)],
    &[(0, [1, 2]), (2, [3, 4]), (3, [5, 6])],
);
/// Four bonds for four blanks: n bonds are n equations, so a chain never
/// has more solvable blanks than bonds.
const CHAIN_TREE_PLUS: ChainShape = (
    &[(0, 500), (1, 280), (1, 720), (2, 160), (2, 400), (2, 600), (2, 840), (3, 300), (3, 500)],
    &[(0, [1, 2]), (1, [3, 4]), (2, [5, 6]), (4, [7, 8])],
);
const CHAIN_LADDER_PLUS: ChainShape = (
    &[(0, 500), (1, 280), (1, 720), (2, 600), (2, 840), (3, 480), (3, 720), (2, 160), (2, 400)],
    &[(0, [1, 2]), (1, [7, 8]), (2, [3, 4]), (3, [5, 6])],
);

/// A chain sized by level: two bonds and two blanks to 10, then three bonds
/// and three blanks to 20, then four of each to 50.
fn chain(level: u8, rng: &mut Rng) -> Chain {
    let either = |rng: &mut Rng, a: ChainShape, b: ChainShape| if rng.range(0, 1) == 0 { a } else { b };
    let (shape, blanks, max_whole) = match level {
        0..=2 => (CHAIN_TWO, 2, 10),
        3 => (either(rng, CHAIN_TREE, CHAIN_LADDER), 3, 20),
        _ => (either(rng, CHAIN_TREE_PLUS, CHAIN_LADDER_PLUS), 4, 50),
    };
    let (places, bonds) = shape;
    let mirror = rng.range(0, 1) == 1;
    let at: Vec<(u8, u16)> = places.iter().map(|&(r, x)| (r, if mirror { 1000 - x } else { x })).collect();
    let n = places.len();

    // The least each circle can hold: 1 for a leaf, the sum of its parts'
    // least for a circle that splits, so every circle gets a number.
    let mut least = vec![1u32; n];
    for &(w, [a, b]) in bonds.iter().rev() {
        least[w] = least[a] + least[b];
    }
    let mut values = vec![0u32; n];
    values[0] = rng.range(least[0].max(4), max_whole);
    for &(w, [a, b]) in bonds {
        values[a] = rng.range(least[a], values[w] - least[b]);
        values[b] = values[w] - values[a];
    }

    // Blanks: random picks until one set solves in order and at least one
    // step needs an earlier answer, which is what makes it a chain.
    for _ in 0..500 {
        let mut set: Vec<usize> = Vec::new();
        while set.len() < blanks {
            let i = rng.range(0, n as u32 - 1) as usize;
            if !set.contains(&i) {
                set.push(i);
            }
        }
        if let Some((order, true)) = Chain::solve_order(bonds, &set) {
            return Chain { values, bonds: bonds.to_vec(), at, order, step: 0 };
        }
    }
    // One part of each bond, solved bottom-up, always chains; the random
    // search above finds a set long before this.
    let set: Vec<usize> = bonds.iter().take(blanks).map(|&(_, [a, _])| a).collect();
    let (order, _) = Chain::solve_order(bonds, &set).expect("one part per bond solves");
    Chain { values, bonds: bonds.to_vec(), at, order, step: 0 }
}

/// Terms shown before the box on a skip-counting row.
pub const SKIP_SHOWN: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blank {
    Whole,
    Part(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
}

impl Op {
    pub fn glyph(self) -> char {
        match self {
            Op::Add => '+',
            Op::Sub => '-',
            Op::Mul => 'x',
            Op::Div => '/',
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub kind: Kind,
    /// The printed instruction line at the top of the sheet.
    pub prompt: &'static str,
}

impl Problem {
    /// What should appear in the blank, as the child would write it.
    pub fn expected(&self) -> String {
        match &self.kind {
            Kind::Bond { whole, parts, blank } => match blank {
                Blank::Whole => whole.to_string(),
                Blank::Part(i) => parts[*i].to_string(),
            },
            Kind::TenFrame { shown, make_ten } => {
                if *make_ten { (10 - shown).to_string() } else { shown.to_string() }
            }
            Kind::Equation { a, op, b } => match op {
                Op::Add => (a + b).to_string(),
                Op::Sub => (a - b).to_string(),
                Op::Mul => (a * b).to_string(),
                Op::Div => (a / b).to_string(),
            },
            Kind::Array { rows, cols } => (rows * cols).to_string(),
            Kind::Share { total, groups } => (total / groups).to_string(),
            Kind::Trace { word } => (*word).to_string(),
            Kind::Bar { whole, parts, blank } => match blank {
                Blank::Whole => whole.to_string(),
                Blank::Part(i) => parts[*i].to_string(),
            },
            Kind::NumberLine { from, delta, .. } => (*from as i32 + delta).to_string(),
            Kind::PlaceValue { tens, ones } => (tens * 10 + ones).to_string(),
            Kind::HundredWindow { center } => center.to_string(),
            Kind::Compare { left, right } => match left.cmp(right) {
                std::cmp::Ordering::Less => "<".to_string(),
                std::cmp::Ordering::Equal => "=".to_string(),
                std::cmp::Ordering::Greater => ">".to_string(),
            },
            Kind::BondChain(c) => c.values[c.blank()].to_string(),
            Kind::BridgeTen { a, b } => (a + b).to_string(),
            Kind::CompareBars { big, small } => (big - small).to_string(),
            Kind::SkipCount { start, step } => (start + SKIP_SHOWN * step).to_string(),
            Kind::TraceNumber { number } => number.to_string(),
            Kind::Column { a, op, b } => match op {
                Op::Sub => (a - b).to_string(),
                _ => (a + b).to_string(),
            },
            Kind::Groups { groups, each } => (groups * each).to_string(),
            Kind::MissingFactor { a, product } => (product / a).to_string(),
            Kind::ShapeSides { shape, .. } => shape.sides().to_string(),
            Kind::CountShapes { target, scene } => scene.iter().filter(|(s, _)| s == target).count().to_string(),
            Kind::ShapePattern { cycle, shown } => cycle[*shown as usize % cycle.len()].name().to_string(),
            Kind::DrawShape { shape } => shape.name().to_string(),
            Kind::NameShape { shape, .. } => shape.name().to_string(),
            Kind::FindShape { target, .. } => target.name().to_string(),
            Kind::QuickSum { a, op, b, .. } => apply(*a, *op, *b).to_string(),
            Kind::Story { answer, .. } => answer.to_string(),
            Kind::Copy { line, .. } => (*line).to_string(),
            Kind::TakeFromTen { a, b, .. } => (a - b).to_string(),
            Kind::Doubles { a, b, .. } => (a + b).to_string(),
            Kind::Nine { a, op, .. } => apply(*a, *op, 9).to_string(),
            Kind::SplitArray { rows, cols, .. } => (rows * cols).to_string(),
            Kind::UnitBars { units, value, ask, .. } => match ask {
                UnitAsk::Whole => units * value,
                UnitAsk::Unit => *value,
                UnitAsk::Total => (units + 1) * value,
                UnitAsk::More => (units - 1) * value,
            }
            .to_string(),
            Kind::NameFraction { parts, .. } => format!("1/{parts}"),
            Kind::FractionOf { num, den, whole } => (whole / den * num).to_string(),
            Kind::SmartCount { full, extra, gaps, .. } => (full * 5 + extra - gaps.count_ones()).to_string(),
            Kind::SumHunt { cells } => hunt_sums(cells).first().map(|&k| cells[k].to_string()).unwrap_or_default(),
        }
    }

    /// The strategy a problem teaches, as the players file names it, when
    /// its step can fade. Plain doubles have no step, so never fade.
    pub fn strategy(&self) -> Option<&'static str> {
        match self.kind {
            Kind::TakeFromTen { .. } => Some("take_ten"),
            Kind::Doubles { a, b, .. } if a != b => Some("near_double"),
            Kind::Nine { .. } => Some("nine"),
            Kind::SplitArray { rows, .. } => Some(match rows {
                3 => "parts_3",
                4 => "parts_4",
                6 => "parts_6",
                7 => "parts_7",
                8 => "parts_8",
                _ => "parts_9",
            }),
            Kind::UnitBars { ask: UnitAsk::Total | UnitAsk::More, .. } => Some("unit_bars"),
            _ => None,
        }
    }

    /// Is the strategy's step a blank for the child to fill?
    pub fn is_faded(&self) -> bool {
        matches!(
            self.kind,
            Kind::TakeFromTen { faded: true, .. }
                | Kind::Doubles { faded: true, .. }
                | Kind::Nine { faded: true, .. }
                | Kind::SplitArray { faded: true, .. }
                | Kind::UnitBars { faded: true, .. }
        )
    }

    /// Boxes the page draws for this problem: the answer, after any faded
    /// steps (a break-apart fact fades both of its part products).
    #[cfg(test)]
    pub fn blank_count(&self) -> usize {
        match self.kind {
            Kind::SplitArray { faded: true, .. } => 3,
            _ => 1 + usize::from(self.is_faded()),
        }
    }

    /// The old schoolbook a page is taken from, credited under the prompt.
    pub fn source(&self) -> Option<&'static str> {
        match self.kind {
            Kind::Story { .. } => Some("FROM RAY'S NEW PRIMARY ARITHMETIC, 1877"),
            Kind::Copy { .. } => Some("FROM McGUFFEY'S FIRST ECLECTIC READER"),
            _ => None,
        }
    }

    /// For a problem answered by ticking one of its boxes: the right box.
    /// None for everything the child writes or draws.
    pub fn choice_answer(&self) -> Option<usize> {
        match &self.kind {
            Kind::NameShape { shape, options } => options.iter().position(|o| o == shape),
            Kind::FindShape { target, options } => options.iter().position(|o| o == target),
            Kind::QuickSum { a, op, b, options } => options.iter().position(|&o| o == apply(*a, *op, *b)),
            Kind::NameFraction { parts, options, .. } => options.iter().position(|o| o == parts),
            Kind::SumHunt { cells } => hunt_sums(cells).first().copied(),
            _ => None,
        }
    }

    /// How many boxes a tick-box question offers.
    pub fn choice_count(&self) -> usize {
        match &self.kind {
            Kind::SumHunt { cells } => cells.len(),
            _ => 3,
        }
    }

    /// The grown-up's line after a wrong tick: how to look again, never the
    /// answer.
    pub fn choice_hint(&self) -> &'static str {
        match &self.kind {
            Kind::NameShape { .. } => "Count its sides together, then look again.",
            Kind::FindShape { .. } => "Count the sides on each one.",
            Kind::QuickSum { .. } => "Work it out on your fingers or with dots.",
            Kind::NameFraction { .. } => "Count the equal parts together, then look again.",
            Kind::SumHunt { .. } => "Add two numbers, then look for what they make.",
            _ => "Look at each box again.",
        }
    }

    /// The exercise described for the tutor, so the oracle can judge the ink
    /// without ever being shown the whole sheet.
    pub fn brief(&self) -> String {
        let expected = self.expected();
        match &self.kind {
            Kind::Bond { whole, parts, blank } => match blank {
                Blank::Whole => format!(
                    "a number bond with parts {} and {}; the child wrote the whole (correct answer {expected})",
                    parts[0], parts[1]
                ),
                Blank::Part(i) => format!(
                    "a number bond with whole {whole} and one part {}; the child wrote the missing part (correct answer {expected})",
                    parts[1 - i]
                ),
            },
            Kind::TenFrame { shown, make_ten } => {
                if *make_ten {
                    format!("a ten-frame showing {shown} dots; the child wrote how many more make ten (correct answer {expected})")
                } else {
                    format!("a ten-frame; the child counted its dots and wrote the count (correct answer {expected})")
                }
            }
            Kind::Equation { a, op, b } => {
                format!("the equation {a} {} {b} = ___; the child wrote the answer (correct answer {expected})", op.glyph())
            }
            Kind::Array { rows, cols } => format!(
                "an array of {rows} rows of {cols} dots; the child wrote how many dots in all (correct answer {expected})"
            ),
            Kind::Share { total, groups } => format!(
                "{total} dots shared into {groups} equal groups; the child wrote how many in each group (correct answer {expected})"
            ),
            Kind::Trace { word } => format!(
                "handwriting practice for the word \"{word}\": the child traced it over guide letters on the upper lines, then wrote it freehand on the lower lines. \
                 Only the child's own pen strokes are shown — the printed guides are not. \
                 YES if the lower freehand copy is readable as \"{word}\", ALMOST if shaky but recognizable, NO if missing or unreadable"
            ),
            Kind::Bar { whole, parts, blank } => match blank {
                Blank::Whole => format!(
                    "a bar model with parts {} and {}; the child wrote the whole bar's total (correct answer {expected})",
                    parts[0], parts[1]
                ),
                Blank::Part(i) => format!(
                    "a bar model with whole {whole} and one part {}; the child wrote the missing part (correct answer {expected})",
                    parts[1 - i]
                ),
            },
            Kind::NumberLine { from, delta, .. } => {
                let (sign, n) = if *delta >= 0 { ('+', *delta) } else { ('-', -delta) };
                format!(
                    "the equation {from} {sign} {n} = ___ shown as hops on a number line; the child wrote the landing number (correct answer {expected})"
                )
            }
            Kind::PlaceValue { tens, ones } => format!(
                "a place-value chart with {tens} tens and {ones} ones; the child wrote the number they make (correct answer {expected})"
            ),
            Kind::HundredWindow { .. } => format!(
                "a hundred-chart window around a blank middle cell; the child wrote the missing middle number (correct answer {expected})"
            ),
            Kind::Compare { left, right } => format!(
                "the numbers {left} and {right} with an empty box between them; the child wrote a comparison symbol, one of < or = or > (correct answer {expected})"
            ),
            Kind::BondChain(c) => {
                let links: Vec<String> = c.bonds.iter()
                    .map(|&(w, [a, b])| format!("{} splits into {} and {}", c.values[w], c.values[a], c.values[b]))
                    .collect();
                format!(
                    "chained number bonds ({}), filled one empty circle at a time; the child wrote the number for blank {} of {} (correct answer {expected})",
                    links.join(", "), c.step + 1, c.order.len()
                )
            }
            Kind::BridgeTen { a, b } => format!(
                "the sum {a} + {b} = ___ with {b} split into {} and {} to make ten; the child wrote the sum (correct answer {expected})",
                10 - a, b - (10 - a)
            ),
            Kind::CompareBars { big, small } => format!(
                "a comparison bar model: a bar of {big} over a bar of {small}; the child wrote how many more the longer bar has (correct answer {expected})"
            ),
            Kind::SkipCount { start, step } => format!(
                "skip counting by {step}s from {start}, four numbers shown; the child wrote the next number (correct answer {expected})"
            ),
            Kind::TraceNumber { number } => format!(
                "handwriting practice for the number {number}: the child traced it over guide digits on the upper lines, then wrote it freehand on the lower lines. \
                 Only the child's own pen strokes are shown — the printed guides are not. \
                 YES if the lower freehand copy reads as {number}, ALMOST if a digit is written backwards or shaky but recognizable, NO if missing or unreadable"
            ),
            Kind::Column { a, op, b } => format!(
                "the sum {a} {} {b} written in tens and ones columns, one number above the other; the child wrote the answer under the line (correct answer {expected})",
                op.glyph()
            ),
            Kind::Groups { groups, each } => format!(
                "{groups} equal groups of {each} dots with the equation {groups} x {each} = ___; the child wrote how many dots in all (correct answer {expected})"
            ),
            Kind::MissingFactor { a, product } => format!(
                "the equation {a} x ___ = {product}; the child wrote the missing number (correct answer {expected})"
            ),
            Kind::ShapeSides { shape, corners } => format!(
                "a large {}; the child wrote how many {} it has (correct answer {expected})",
                shape.name().to_lowercase(),
                if *corners { "corners" } else { "sides" }
            ),
            Kind::CountShapes { target, scene } => {
                let mut tally: Vec<String> = Vec::new();
                for s in [Shape::Circle, Shape::Triangle, Shape::Square, Shape::Rectangle, Shape::Pentagon, Shape::Hexagon] {
                    let n = scene.iter().filter(|(k, _)| *k == s).count();
                    if n > 0 {
                        tally.push(format!("{n} {}", s.name().to_lowercase()));
                    }
                }
                format!(
                    "a picture of scattered shapes ({}); the child wrote how many {}s there are (correct answer {expected})",
                    tally.join(", "),
                    target.name().to_lowercase()
                )
            }
            Kind::ShapePattern { cycle, shown } => {
                let row: Vec<&str> = (0..*shown as usize).map(|i| cycle[i % cycle.len()].name()).collect();
                format!(
                    "a repeating pattern of shapes ({}), then an empty box; the child drew the shape that comes next. \
                     The page shows only the child's drawing. YES if it is recognizably a {lower} (wobbly lines and rounded corners are fine \
                     for a young child), ALMOST if nearly (a {lower} left open, or one side too many), NO if a different shape or empty \
                     (correct answer {expected})",
                    row.join(", ").to_lowercase(),
                    lower = expected.to_lowercase()
                )
            }
            Kind::NameShape { .. }
            | Kind::FindShape { .. }
            | Kind::QuickSum { .. }
            | Kind::NameFraction { .. }
            | Kind::SumHunt { .. } => format!(
                "a tick-box question marked on the tablet (correct answer {expected})"
            ),
            Kind::DrawShape { shape } => format!(
                "the child was asked to draw a {lower} in an empty frame. The page shows only the child's drawing. \
                 YES if it is recognizably a {lower} (wobbly lines and rounded corners are fine for a young child), \
                 ALMOST if nearly (a {lower} left open, or one side too many), NO if a different shape or empty \
                 (correct answer {expected})",
                lower = shape.name().to_lowercase()
            ),
            Kind::Story { text, .. } => format!(
                "the word problem \"{text}\" printed on the page, read aloud by a grown-up; \
                 the child wrote the number that answers it in a box (correct answer {expected}). \
                 A unit written after the number, like \"cents\", is fine"
            ),
            Kind::Copy { line, cursive } => format!(
                "copywork of the sentence \"{line}\"{style}: the child traced it over guide letters on the upper lines, \
                 then copied it freehand on the lower lines. Only the child's own pen strokes are shown — the printed guides are not. \
                 YES if the lower copy is readable as the sentence (missing punctuation is fine), \
                 ALMOST if a word is missing or shaky but recognizable, NO if missing or unreadable",
                style = if *cursive { " in cursive" } else { "" }
            ),
            Kind::TakeFromTen { a, b, faded } => format!(
                "the take-away {a} - {b} = ___ with {a} split into 10 and {ones}, and the step 10 - {b} = {step} {shown}; \
                 the child wrote the answer in the box beside the take-away (correct answer {expected}). \
                 If a hint is needed: Take it from the ten, then add what is left",
                ones = a - 10,
                step = 10 - b,
                shown = if *faded { "left for the child to fill" } else { "printed" }
            ),
            Kind::Doubles { a, b, faded } if a != b => format!(
                "the sum {a} + {b} = ___ drawn as two rows of dots, with the double {d} + {d} = {dd} {shown}; \
                 the child wrote the sum in the box beside it (correct answer {expected}). \
                 If a hint is needed: Find the double, then add one more",
                d = a.min(b),
                dd = 2 * a.min(b),
                shown = if *faded { "left for the child to fill" } else { "printed" }
            ),
            Kind::Doubles { a, b, .. } => format!(
                "the double {a} + {b} = ___ drawn as two equal rows of dots; the child wrote the sum (correct answer {expected}). \
                 If a hint is needed: Two the same: count one row, then double it"
            ),
            Kind::Nine { a, op, faded } => format!(
                "the equation {a} {g} 9 = ___ over a number line with a jump of ten and one step back, and the step \
                 {a} {g} 10 = {step} {shown}; the child wrote the answer in the box beside the equation (correct answer {expected}). \
                 If a hint is needed: {hint}",
                g = op.glyph(),
                step = apply(*a, *op, 10),
                shown = if *faded { "left for the child to fill" } else { "printed" },
                hint = if *op == Op::Add { "Add ten, then take one back" } else { "Take ten, then add one back" }
            ),
            Kind::SplitArray { rows, cols, faded } => {
                let (first, second, take) = split_of(*rows);
                let (p1, p2) = (first * cols, second * cols);
                format!(
                    "the times fact {rows} x {cols} = ___ drawn as {rows} rows of {cols} dots, cut into {first} rows \
                     and {second} {more} row{s}, labeled {first} x {cols} = {p1} and {second} x {cols} = {p2} \
                     ({shown}); the child wrote the product in the box beside the fact (correct answer {expected}). \
                     If a hint is needed: {hint}",
                    more = if take { "crossed-out" } else { "more" },
                    s = if second == 1 { "" } else { "s" },
                    shown = if *faded { "the two part products left for the child to fill" } else { "both printed" },
                    hint = match rows {
                        3 => "Two groups, then one more group",
                        4 => "Double it, then double again",
                        6 => "Five groups, then one more group",
                        7 => "Five groups, then two more groups",
                        8 => "Four groups, then four more groups",
                        _ => "Ten groups, then take one group away",
                    }
                )
            }
            Kind::UnitBars { units, value, ask, names, thing, faded } => {
                let step = match ask {
                    UnitAsk::Total | UnitAsk::More => format!(
                        ", with one unit's value {}",
                        if *faded { "left for the child to fill" } else { "printed" }
                    ),
                    _ => String::new(),
                };
                format!(
                    "the word problem \"{text}\" drawn as unit bars: {small}'s bar of one unit and {big}'s bar of \
                     {units} equal units{step}; the child wrote the answer in the box under the bars (correct answer \
                     {expected}). If a hint is needed: Find one unit first",
                    text = unit_sentence(*units, *value, *ask, *names, thing),
                    small = names[0],
                    big = names[1],
                )
            }
            Kind::SmartCount { full, extra, ringed, gaps } => format!(
                "{full} rows of five dots{tens}{rings}{extra_text}{gap_text}; the child wrote how many dots in the box \
                 (correct answer {expected}). If a hint is needed: Look for fives and tens, or count the empty spots",
                tens = if *gaps != 0 { " drawn as ten-frames" } else { ", paired into tens" },
                rings = if *ringed { ", each row of five ringed" } else { "" },
                extra_text = if *extra > 0 { format!(", then {extra} more dots") } else { String::new() },
                gap_text = if *gaps != 0 { format!(", with {} empty spots", gaps.count_ones()) } else { String::new() },
            ),
            Kind::FractionOf { num, den, whole } => format!(
                "{num}/{den} of {whole} = ___, drawn as a bar of {whole} cut into {den} equal parts with {num} \
                 shaded; the child wrote the number in the box (correct answer {expected}). If a hint is needed: \
                 Share it into equal parts first"
            ),
        }
    }
}

/// A tiny deterministic generator — no dependency, stable across builds.
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed | 1)
    }
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        self.0 >> 8
    }
    fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.range(0, i as u32) as usize);
        }
    }
    /// Uniform in `lo..=hi`.
    pub fn range(&mut self, lo: u32, hi: u32) -> u32 {
        lo + self.next() % (hi - lo + 1)
    }
}

/// Adaptive difficulty: three right in a row steps up, two wrong steps down.
/// Small on purpose — the interesting reporting problem is deferred; this is
/// just enough tailoring that a bored child gets harder pages and a stuck
/// child gets easier ones without anyone touching a setting.
pub struct Ladder {
    pub level: u8,
    streak: i32,
}

pub const MIN_LEVEL: u8 = 1;
pub const MAX_LEVEL: u8 = 6;

/// The top rung Ray's stories are tagged for. Level 6 deals these until
/// harder ones are tagged.
const STORY_TOP: u8 = 5;

impl Ladder {
    pub fn new(level: u8) -> Self {
        Self { level: level.clamp(MIN_LEVEL, MAX_LEVEL), streak: 0 }
    }

    /// Record a marked answer; the level moves at +3 / -2.
    pub fn record(&mut self, correct: bool) {
        if correct {
            self.streak = (self.streak.max(0)) + 1;
            if self.streak >= 3 && self.level < MAX_LEVEL {
                self.level += 1;
                self.streak = 0;
            }
        } else {
            self.streak = (self.streak.min(0)) - 1;
            if self.streak <= -2 && self.level > MIN_LEVEL {
                self.level -= 1;
                self.streak = 0;
            }
        }
    }

    /// Consecutive correct answers, for the header's streak dots.
    pub fn streak(&self) -> u32 {
        self.streak.max(0) as u32
    }
}

/// Words by level: single letters, then CVC words, then sight words, then
/// longer words. Everything stays short enough to trace at a large size.
const TRACE_L1: &[&str] = &["a", "b", "c", "d", "e", "m", "o", "s", "t"];
const TRACE_L2: &[&str] = &["cat", "dog", "sun", "hat", "pig", "bed", "cup", "fox"];
const TRACE_L3: &[&str] = &["the", "and", "you", "see", "play", "look", "here"];
const TRACE_L4: &[&str] = &["jump", "ship", "rain", "star", "frog", "moon", "tree"];

/// Word problems from Ray's New Primary Arithmetic (1877, public domain),
/// as `(level, text, answer)`. The text is the book's, with the scan's OCR
/// slips mended; the level is the arithmetic each asks for: sums and
/// take-aways within 10, then within 20, then small times and sharing, then
/// bigger ones.
const STORIES: &[(u8, &str, u32)] = &[
    (2, "James had 4 pens, and he found 2 more: how many had he then?", 6),
    (2, "A hen has 5 black chickens and 2 white ones: how many chickens has she?", 7),
    (2, "Frank had 3 apples, and gave 1 to his brother: how many had he left?", 2),
    (2, "If you have 5 nuts, and give away 4 of them, how many will you then have?", 1),
    (2, "Daniel caught 6 mice, but 2 of them got away: how many were left?", 4),
    (2, "Francis bought 7 oranges, and ate 2 of them: how many had he then?", 5),
    (2, "There were 7 ducks in a pond: 4 flew away: how many were left?", 3),
    (2, "Charles had 7 marbles, and lost 6 of them: how many marbles had he left?", 1),
    (2, "If you place 7 marbles by the side of 2 marbles, how many will there be altogether?", 9),
    (2, "There are 5 horses in 1 field, and 4 in another: how many are there in both fields?", 9),
    (2, "Henry had 9 raisins: after eating 6 of them, how many had he left?", 3),
    (2, "Mary has 9 pecans: after eating 1 of them, how many will she have left?", 8),
    (2, "I think of two numbers that together make 8: one of them is 5: what is the other?", 3),
    (3, "Harry caught 2 fishes, and Edward caught 9: how many did both catch?", 11),
    (3, "Charles caught 8 rabbits, and Samuel caught 3: how many did both catch?", 11),
    (3, "My pencil cost 10 cents, and my pen 3 cents: how much did both cost?", 13),
    (3, "If a lemon cost 4 cents, and an orange 8 cents, how much will both cost?", 12),
    (3, "There are 5 pigs in one pen, and 6 in another: how many pigs in both pens?", 11),
    (3, "Fanny had 7 roses, and she plucked 9 more: how many had she then?", 16),
    (3, "Thomas had 5 marbles, and has found 8 more: how many marbles has he now?", 13),
    (3, "Charles had 7 plums, and John gave him 9: how many did he then have?", 16),
    (3, "Joseph caught 6 fishes, Samuel 3, and Henry 5: how many fishes did they all catch?", 14),
    (3, "Six peaches and 3 peaches and 6 peaches are how many peaches?", 15),
    (3, "Susan bought 11 peaches, and gave Emma 8: how many had she left?", 3),
    (3, "Frank had 13 oranges, and gave 5 to Charles: how many did Frank then have?", 8),
    (3, "Samuel, having 14 marbles, lost 8 of them: how many marbles had he left?", 6),
    (3, "Mary had 15 plums, and gave her brother 6: how many had she then?", 9),
    (3, "George had 16 marbles, and lost 9 of them: how many did he then have?", 7),
    (3, "A man had 17 horses, and sold 8 of them: how many had he then?", 9),
    (3, "I owed 13 dollars, and paid all but 5 dollars: how much did I pay?", 8),
    (3, "Three numbers together make 18: the first number is 9, the second is 4: what is the third?", 5),
    (4, "If apples cost 1 cent apiece, what will be the cost of 4 apples?", 4),
    (4, "James bought 3 tops, at 3 cents each: what did he pay for them?", 9),
    (4, "Lucy has 2 kittens, and each one has 4 feet: how many feet have both?", 8),
    (4, "Daniel bought 4 tops, at 4 cents each: what did they cost?", 16),
    (4, "Francis bought 7 oranges, at 4 cents each: what did they cost?", 28),
    (4, "Lucy has 5 hens, and each hen has 5 chickens: how many chickens have all the hens?", 25),
    (4, "Mary has 3 hens, and each hen has 6 chickens: how many chickens are there in all?", 18),
    (4, "If there are 6 panes of glass in one window, how many panes are there in 4 windows?", 24),
    (4, "If 1 dress can be made from 6 yards of calico, how many yards will it take to make 2 dresses?", 12),
    (4, "If 16 apples be divided equally among 4 boys, how many will each have?", 4),
    (4, "If you divide 14 apples into piles, containing 7 apples each, how many piles will there be?", 2),
    (4, "If twenty ducks were divided into four flocks, each having the same number, how many ducks would there be in each flock?", 5),
    (5, "If a pound of starch cost 9 cents, what will 4 pounds cost?", 36),
    (5, "At 10 cents apiece, what will be the cost of 4 lead-pencils?", 40),
    (5, "What will be the cost of 8 kites, at 5 cents apiece?", 40),
    (5, "If 1 pound of flour cost 5 cents, what will 9 pounds cost?", 45),
    (5, "What will be the cost of 6 lead-pencils, at 9 cents each?", 54),
    (5, "There are 5 houses, each having 8 windows: how many windows in all the houses?", 40),
    (5, "If 7 boys share 35 peaches equally, how many will each boy receive?", 5),
    (5, "A father divided 45 cents equally among his 5 children: how much did each child get?", 9),
    (5, "I bought 6 dozen eggs, at 10 cents a dozen: how much did they cost?", 60),
];

/// Copywork from McGuffey's First Eclectic Reader (public domain), shortest
/// first: the early lessons' sentences in print, then longer ones in print,
/// then sentences to copy in cursive.
const COPY_PRINT_SHORT: &[&str] = &[
    "The dog ran.", "The cat is on the mat.", "The man has a pen.", "A fat hen.", "A big rat.",
    "Can the hen run?", "Ann can catch Rab.", "She has the hat.", "Ned has fed the hen.",
    "Let us run and jump.", "The sun is up.", "Look at Tom and his dog.",
];
const COPY_PRINT_LONG: &[&str] = &[
    "She is a black hen.", "Kitty has a nice pet.", "This is a fine day.", "The sun shines bright.",
    "Here comes the band!", "Now the ball is lost.", "Where can it be?", "Ponto has found it.",
    "Frank has a pretty boat.", "Thank you, my boy.", "Try again, Mary.", "The air is pure.",
];
const COPY_CURSIVE: &[&str] = &[
    "I will not let it fall.", "What a bright June day!", "Brave old dog!", "How happy they are!",
    "Let us go and see them.", "Here he comes with it.", "Do let me try.", "He is always so polite.",
    "Give me your paw, Fido.", "They like the sport.", "See the boys and girls!",
];

/// What the menu narrows practice to: the full mix (default), math only,
/// handwriting only, or one math skill chosen by name. A topic changes which
/// activities rotate, never how any one activity is generated.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Topic {
    #[default]
    Mix,
    Math,
    Writing,
    /// Number writing only: the WRITE NUMBERS entry.
    Numbers,
    /// Shapes only: the SHAPES entry.
    Shapes,
    /// One activity, dealt every page: the skills picker's latch.
    Skill(Activity),
}

/// The activity rotation per level and topic. Rotating (rather than sampling)
/// guarantees variety: a math page is always followed by something different.
fn rotation(level: u8, topic: Topic) -> &'static [Activity] {
    use Activity::*;
    match (topic, level) {
        (Topic::Skill(a), _) => a.alone(),
        (Topic::Writing, 1) => &[Trace],
        (Topic::Writing, 2 | 3) => &[Trace, Copy],
        (Topic::Writing, _) => &[Copy, Trace],
        (Topic::Numbers, _) => &[WriteNumbers],
        (Topic::Shapes, 1) => &[FindShape, DrawShape, CountShapes, NameShape, ShapePattern],
        (Topic::Shapes, 2) => &[NameShape, DrawShape, CountShapes, FindShape, ShapeSides, ShapePattern],
        (Topic::Shapes, _) => &[ShapeSides, NameShape, CountShapes, ShapePattern, FindShape, DrawShape],
        (Topic::Math, 1) => &[Count, Bond, QuickSums, Compare],
        (Topic::Math, 2) => &[Bond, MakeTen, Equation, CountSmart, BondChain, QuickSums, Doubles, Compare, NumberLine,
            Bar, BridgeTen, Story],
        (Topic::Math, 3) => &[Bond, ColumnAdd, Equation, TakeFromTen, BondChain, CountSmart, NumberLine, Bar,
            BridgeTen, Doubles, ColumnSub, MakeTen, PlaceValue, CompareBars, SkipCount, Story],
        (Topic::Math, 4) => &[Array, Groups, TimesFacts, TakeFromTen, ColumnAdd, CountSmart, Equation, AddNine,
            BondChain, Share,
            NameFraction, ColumnSub, Doubles, PlaceValue, HundredWindow, DivideFacts, Bar, CompareBars, SkipCount,
            Story],
        (Topic::Math, 5) => &[ColumnAdd, TimesParts, TimesFacts, TimesAsMany, MissingFactor, AddNine, ColumnSub,
            FractionOf, Groups, DivideFacts, BondChain, Bar, CompareBars, HundredWindow, SkipCount, Story],
        // Level 6 (the clamp ends here): the 6 to 9 tables, by parts first.
        (Topic::Math, _) => &[TimesParts, ColumnAdd, TimesAsMany, TimesFacts, MissingFactor, FractionOf, TimesParts,
            ColumnSub, DivideFacts, TimesAsMany, Groups, BondChain, Bar, CompareBars, HundredWindow, Story],
        (Topic::Mix, 1) => &[Count, Bond, WriteNumbers, FindShape, Trace, Compare, DrawShape, CountShapes],
        (Topic::Mix, 2) => &[Bond, MakeTen, WriteNumbers, Equation, CountShapes, CountSmart, Trace, Doubles,
            BondChain, NameShape, Compare, NumberLine, ShapePattern, Bar, BridgeTen],
        (Topic::Mix, 3) => &[Bond, ColumnAdd, Equation, TakeFromTen, ShapeSides, Trace, BondChain, CountSmart,
            WriteNumbers, NumberLine, Doubles, Bar, BridgeTen, ColumnSub, ShapePattern, PlaceValue, CompareBars,
            SkipCount, Story],
        (Topic::Mix, 4) => &[Array, ColumnAdd, Trace, TakeFromTen, Groups, CountSmart, TimesFacts, BondChain, AddNine,
            ShapeSides, NameFraction, ColumnSub, Doubles, PlaceValue, Share, HundredWindow, DivideFacts, CountShapes,
            Bar, CompareBars, SkipCount, Story, Copy],
        (Topic::Mix, 5) => &[ColumnAdd, TimesParts, TimesFacts, Copy, TimesAsMany, AddNine, ColumnSub,
            MissingFactor, ShapeSides, FractionOf, Groups, DivideFacts, BondChain, Bar, CountShapes, CompareBars,
            HundredWindow, SkipCount, Story],
        // Level 6, as for Math above.
        (Topic::Mix, _) => &[TimesParts, ColumnAdd, TimesAsMany, TimesFacts, Copy, ColumnSub, FractionOf,
            MissingFactor, TimesParts, ShapeSides, DivideFacts, TimesAsMany, Groups, BondChain, Bar, CountShapes,
            CompareBars, HundredWindow, Story],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    Count,
    Bond,
    MakeTen,
    Equation,
    Array,
    Share,
    Trace,
    Bar,
    NumberLine,
    PlaceValue,
    HundredWindow,
    Compare,
    BondChain,
    BridgeTen,
    CompareBars,
    SkipCount,
    WriteNumbers,
    ColumnAdd,
    ColumnSub,
    Groups,
    TimesFacts,
    MissingFactor,
    DivideFacts,
    ShapeSides,
    CountShapes,
    ShapePattern,
    DrawShape,
    NameShape,
    FindShape,
    QuickSums,
    Story,
    Copy,
    TakeFromTen,
    Doubles,
    AddNine,
    TimesParts,
    TimesAsMany,
    NameFraction,
    FractionOf,
    CountSmart,
}

/// The skills picker's pages, each a list of strands of the curriculum, in
/// box order. Two pages, because one has no room left above the footer.
/// `Trace` and `Copy` stay out: handwriting is already the WRITING topic.
pub const SKILL_PAGES: &[&[(&str, &[Activity])]] = &[
    &[
        (
            "COUNTING & NUMBERS",
            &[Activity::Count, Activity::Compare, Activity::PlaceValue, Activity::HundredWindow, Activity::SkipCount],
        ),
        (
            "ADDING & TAKING AWAY",
            &[
                Activity::Bond,
                Activity::BondChain,
                Activity::MakeTen,
                Activity::BridgeTen,
                Activity::Equation,
                Activity::NumberLine,
                Activity::ColumnAdd,
                Activity::ColumnSub,
                Activity::QuickSums,
            ],
        ),
        ("SMART STRATEGIES", &[Activity::TakeFromTen, Activity::Doubles, Activity::AddNine, Activity::CountSmart]),
    ],
    &[
        ("STORIES & BAR MODELS", &[Activity::Story, Activity::Bar, Activity::CompareBars, Activity::TimesAsMany]),
        (
            "TIMES & SHARING",
            &[
                Activity::Array,
                Activity::Groups,
                Activity::TimesFacts,
                Activity::TimesParts,
                Activity::Share,
                Activity::MissingFactor,
                Activity::DivideFacts,
            ],
        ),
        (
            "SHAPES",
            &[
                Activity::NameShape,
                Activity::FindShape,
                Activity::ShapeSides,
                Activity::CountShapes,
                Activity::ShapePattern,
                Activity::DrawShape,
            ],
        ),
        ("FRACTIONS", &[Activity::NameFraction, Activity::FractionOf]),
    ],
];

/// The activities on skills page `page`, in box order.
pub fn skills_on_page(page: usize) -> Vec<Activity> {
    SKILL_PAGES.get(page).map_or_else(Vec::new, |groups| {
        groups.iter().flat_map(|(_, acts)| acts.iter().copied()).collect()
    })
}

/// Every math activity, page by page, in the skills picker's box order.
pub fn math_skills() -> Vec<Activity> {
    (0..SKILL_PAGES.len()).flat_map(skills_on_page).collect()
}

/// Which skills page holds `act`, and its box there.
pub fn skill_place(act: Activity) -> Option<(usize, usize)> {
    (0..SKILL_PAGES.len()).find_map(|page| skills_on_page(page).iter().position(|&a| a == act).map(|i| (page, i)))
}

impl Activity {
    /// A rotation of just this activity, for the skills latch.
    fn alone(self) -> &'static [Activity] {
        use Activity::*;
        match self {
            Count => &[Count],
            Bond => &[Bond],
            MakeTen => &[MakeTen],
            Equation => &[Equation],
            Array => &[Array],
            Share => &[Share],
            Trace => &[Trace],
            Bar => &[Bar],
            NumberLine => &[NumberLine],
            PlaceValue => &[PlaceValue],
            HundredWindow => &[HundredWindow],
            Compare => &[Compare],
            BondChain => &[BondChain],
            BridgeTen => &[BridgeTen],
            CompareBars => &[CompareBars],
            SkipCount => &[SkipCount],
            WriteNumbers => &[WriteNumbers],
            ColumnAdd => &[ColumnAdd],
            ColumnSub => &[ColumnSub],
            Groups => &[Groups],
            TimesFacts => &[TimesFacts],
            MissingFactor => &[MissingFactor],
            DivideFacts => &[DivideFacts],
            ShapeSides => &[ShapeSides],
            CountShapes => &[CountShapes],
            ShapePattern => &[ShapePattern],
            DrawShape => &[DrawShape],
            NameShape => &[NameShape],
            FindShape => &[FindShape],
            QuickSums => &[QuickSums],
            Story => &[Story],
            Copy => &[Copy],
            TakeFromTen => &[TakeFromTen],
            Doubles => &[Doubles],
            AddNine => &[AddNine],
            TimesParts => &[TimesParts],
            TimesAsMany => &[TimesAsMany],
            NameFraction => &[NameFraction],
            FractionOf => &[FractionOf],
            CountSmart => &[CountSmart],
        }
    }

    /// The skills picker's label: named for what the child does, not for the
    /// pedagogy ("TENS & ONES", never "place-value chart").
    pub fn label(self) -> &'static str {
        use Activity::*;
        match self {
            Count => "COUNT DOTS",
            Bond => "NUMBER BONDS",
            MakeTen => "MAKE TEN",
            Equation => "NUMBER SENTENCES",
            Array => "TIMES TABLES",
            Share => "SHARING",
            Trace => "WRITING",
            Bar => "BAR MODELS",
            NumberLine => "NUMBER LINE",
            PlaceValue => "TENS & ONES",
            HundredWindow => "HUNDRED CHART",
            Compare => "BIGGER OR SMALLER",
            BondChain => "BOND CHAINS",
            BridgeTen => "ADD BY MAKING TEN",
            CompareBars => "HOW MANY MORE",
            SkipCount => "SKIP COUNTING",
            WriteNumbers => "WRITE NUMBERS",
            ColumnAdd => "BIG SUMS",
            ColumnSub => "BIG TAKE-AWAYS",
            Groups => "EQUAL GROUPS",
            TimesFacts => "TIMES FACTS",
            MissingFactor => "MISSING NUMBER",
            DivideFacts => "DIVIDE",
            ShapeSides => "SIDES & CORNERS",
            CountShapes => "COUNT SHAPES",
            ShapePattern => "SHAPE PATTERNS",
            DrawShape => "DRAW SHAPES",
            NameShape => "NAME THE SHAPE",
            FindShape => "FIND THE SHAPE",
            QuickSums => "QUICK SUMS",
            Story => "STORY SUMS",
            Copy => "COPYWORK",
            TakeFromTen => "TAKE FROM TEN",
            Doubles => "DOUBLES",
            AddNine => "ADD OR TAKE 9",
            TimesParts => "TIMES BY PARTS",
            TimesAsMany => "TIMES AS MANY",
            NameFraction => "NAME THE FRACTION",
            FractionOf => "PART OF A NUMBER",
            CountSmart => "COUNT SMART",
        }
    }
}

/// A dealt page: one to four problems of a single activity, like a paper
/// worksheet's row of sums. Dot-heavy figures and handwriting keep the page
/// to themselves; the compact kinds deal two to four to a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Set {
    /// Never empty. The LAST item is the graded one: the MVP marks only the
    /// final answer — right moves on, wrong flags the page for a grown-up.
    pub items: Vec<Problem>,
    /// The printed instruction line for the whole page.
    pub prompt: &'static str,
}

impl Set {
    /// The one problem the oracle is asked to mark: the last on the page.
    pub fn graded(&self) -> &Problem {
        self.items.last().expect("a set is never empty")
    }
}

/// How many of `act` share a page.
fn per_page(act: Activity, rng: &mut Rng) -> usize {
    use Activity::*;
    match act {
        Equation | Compare | TimesFacts | DivideFacts | MissingFactor => rng.range(3, 4) as usize,
        PlaceValue | SkipCount => rng.range(2, 3) as usize,
        NumberLine | Bar | HundredWindow | CompareBars | ColumnAdd | ColumnSub => 2,
        _ => 1,
    }
}

/// The page's instruction line, agreeing in number with its questions.
fn page_prompt(act: Activity, n: usize) -> &'static str {
    use Activity::*;
    let many = n > 1;
    match act {
        Equation | TimesFacts | DivideFacts => {
            if many { "WRITE THE ANSWERS" } else { "WRITE THE ANSWER" }
        }
        MissingFactor => {
            if many { "WRITE THE MISSING NUMBERS" } else { "WRITE THE MISSING NUMBER" }
        }
        ColumnAdd => "ADD THE ONES FIRST",
        ColumnSub => "TAKE AWAY THE ONES FIRST",
        Groups => "HOW MANY IN ALL?",
        WriteNumbers => "TRACE IT, THEN WRITE IT",
        // One to a page: each problem names its own shape or question.
        ShapeSides => "HOW MANY SIDES?",
        CountShapes => "HOW MANY?",
        ShapePattern => "DRAW WHAT COMES NEXT",
        DrawShape => "DRAW THE SHAPE",
        NameShape => "WHAT SHAPE IS THIS?",
        FindShape => "MARK THE SHAPE",
        QuickSums => "MARK THE ANSWER",
        Compare => "WRITE <, =, OR >",
        NumberLine => "COUNT THE HOPS",
        BondChain => "FILL THE CIRCLES, ONE AT A TIME",
        Bar | Bond => {
            if many { "WRITE THE MISSING NUMBERS" } else { "WRITE THE MISSING NUMBER" }
        }
        BridgeTen => "MAKE TEN, THEN ADD",
        CompareBars => "HOW MANY MORE?",
        SkipCount => "WHAT COMES NEXT?",
        PlaceValue => {
            if many { "WRITE THE NUMBERS" } else { "WRITE THE NUMBER" }
        }
        HundredWindow => {
            if many { "FILL THE MIDDLE BOXES" } else { "FILL THE MIDDLE BOX" }
        }
        Count => "HOW MANY DOTS?",
        MakeTen => "HOW MANY MORE MAKE 10?",
        Array => "HOW MANY DOTS IN ALL?",
        Share => "HOW MANY IN EACH GROUP?",
        Trace => "TRACE IT, THEN WRITE IT",
        Story => "READ IT, THEN WRITE THE ANSWER",
        Copy => "TRACE IT, THEN COPY IT",
        TakeFromTen => "TAKE IT FROM THE TEN",
        Doubles => "USE A DOUBLE",
        AddNine => "USE TEN, THEN ONE BACK",
        TimesParts => "BREAK IT INTO FACTS YOU KNOW",
        TimesAsMany => "DRAW THE UNITS, THEN SOLVE",
        NameFraction => "MARK THE FRACTION",
        FractionOf => "SHARE IT INTO EQUAL PARTS",
        CountSmart => "COUNT IN FIVES AND TENS",
    }
}

/// Generate the `rot`-th page at `level`, within `topic`'s rotation, for a
/// child who has earned the faded step of each strategy in `earned`.
pub fn generate_set(level: u8, topic: Topic, rot: usize, rng: &mut Rng, earned: &[&str]) -> Set {
    let acts = rotation(level.clamp(MIN_LEVEL, MAX_LEVEL), topic);
    let act = acts[rot % acts.len()];
    let n = per_page(act, rng);
    let items: Vec<Problem> = (0..n).map(|_| deal(act, level, rng, earned)).collect();
    // A page of one says its own problem's line ("HOW MANY TRIANGLES?"); a
    // worksheet row says the activity's.
    let prompt = if n == 1 { items[0].prompt } else { page_prompt(act, n) };
    Set { items, prompt }
}

/// Generate the `rot`-th problem at `level`, within `topic`'s rotation.
#[cfg(test)]
pub fn generate(level: u8, topic: Topic, rot: usize, rng: &mut Rng) -> Problem {
    let acts = rotation(level.clamp(MIN_LEVEL, MAX_LEVEL), topic);
    problem_for(acts[rot % acts.len()], level, rng)
}

/// One problem of `act`, sized to `level`, every strategy step printed.
#[cfg(test)]
fn problem_for(act: Activity, level: u8, rng: &mut Rng) -> Problem {
    deal(act, level, rng, &[])
}

/// One problem of `act`, sized to `level`. A strategy whose key is in
/// `earned` deals with its step as a blank.
fn deal(act: Activity, level: u8, rng: &mut Rng, earned: &[&str]) -> Problem {
    let faded = |key: &str| earned.contains(&key);
    match act {
        Activity::Count => {
            let shown = rng.range(1, 5);
            Problem { kind: Kind::TenFrame { shown, make_ten: false }, prompt: "HOW MANY DOTS?" }
        }
        Activity::MakeTen => {
            let shown = rng.range(3, 9);
            Problem { kind: Kind::TenFrame { shown, make_ten: true }, prompt: "HOW MANY MORE MAKE 10?" }
        }
        Activity::Bond => {
            let max_whole = match level {
                1 => 5,
                2 => 10,
                _ => 20,
            };
            let whole = rng.range(3, max_whole);
            let p0 = rng.range(1, whole - 1);
            let parts = [p0, whole - p0];
            let blank = match rng.range(0, 2) {
                0 => Blank::Whole,
                1 => Blank::Part(0),
                _ => Blank::Part(1),
            };
            Problem { kind: Kind::Bond { whole, parts, blank }, prompt: "WRITE THE MISSING NUMBER" }
        }
        Activity::Equation => {
            let (a, op, b) = if level >= 4 {
                if rng.range(0, 1) == 0 {
                    let a = rng.range(2, 5);
                    (a, Op::Mul, rng.range(2, 6))
                } else {
                    let b = rng.range(2, 5);
                    let q = rng.range(2, 5);
                    (b * q, Op::Div, b)
                }
            } else {
                let max = if level <= 2 { 10 } else { 20 };
                if rng.range(0, 1) == 0 {
                    let a = rng.range(1, max - 1);
                    (a, Op::Add, rng.range(1, max - a))
                } else {
                    let a = rng.range(2, max);
                    (a, Op::Sub, rng.range(1, a - 1))
                }
            };
            Problem { kind: Kind::Equation { a, op, b }, prompt: "WRITE THE ANSWER" }
        }
        Activity::Array => {
            let rows = rng.range(2, 4);
            let cols = rng.range(2, 6);
            Problem { kind: Kind::Array { rows, cols }, prompt: "HOW MANY DOTS IN ALL?" }
        }
        Activity::Share => {
            let groups = rng.range(2, 4);
            let each = rng.range(2, 5);
            Problem { kind: Kind::Share { total: groups * each, groups }, prompt: "HOW MANY IN EACH GROUP?" }
        }
        Activity::Trace => {
            let words = match level {
                1 => TRACE_L1,
                2 => TRACE_L2,
                3 => TRACE_L3,
                _ => TRACE_L4,
            };
            let word = words[rng.range(0, words.len() as u32 - 1) as usize];
            Problem { kind: Kind::Trace { word }, prompt: "TRACE IT, THEN WRITE IT" }
        }
        Activity::Story => {
            // Level 1 has no stories in its rotation; the skills latch there
            // deals the easiest ones.
            let rung = level.clamp(2, STORY_TOP);
            let pool: Vec<_> = STORIES.iter().filter(|(l, ..)| *l == rung).collect();
            let &(_, text, answer) = pool[rng.range(0, pool.len() as u32 - 1) as usize];
            Problem { kind: Kind::Story { text, answer }, prompt: "READ IT, THEN WRITE THE ANSWER" }
        }
        Activity::Copy => {
            let (lines, cursive) = match level {
                ..=2 => (COPY_PRINT_SHORT, false),
                3 => (COPY_PRINT_LONG, false),
                _ => (COPY_CURSIVE, true),
            };
            let line = lines[rng.range(0, lines.len() as u32 - 1) as usize];
            Problem { kind: Kind::Copy { line, cursive }, prompt: "TRACE IT, THEN COPY IT" }
        }
        Activity::Bar => {
            // Segments must stay wide enough to write in: each part at least
            // a sixth of the whole, so no sliver ever has to hold a box.
            let whole = if level <= 2 { rng.range(5, 10) } else { rng.range(8, 20) };
            let lo = whole.div_ceil(6);
            let p0 = rng.range(lo, whole - lo);
            let parts = [p0, whole - p0];
            let blank = match rng.range(0, 2) {
                0 => Blank::Whole,
                1 => Blank::Part(0),
                _ => Blank::Part(1),
            };
            Problem { kind: Kind::Bar { whole, parts, blank }, prompt: "WRITE THE MISSING NUMBER" }
        }
        Activity::NumberLine => {
            let top = if level <= 2 { 10 } else { 20 };
            let hops = rng.range(2, 4) as i32;
            if rng.range(0, 1) == 0 {
                let from = rng.range(1, top - hops as u32);
                Problem { kind: Kind::NumberLine { from, delta: hops, top }, prompt: "COUNT THE HOPS" }
            } else {
                let from = rng.range(hops as u32 + 1, top);
                Problem { kind: Kind::NumberLine { from, delta: -hops, top }, prompt: "COUNT THE HOPS" }
            }
        }
        Activity::PlaceValue => {
            let (tens, ones) = if level <= 3 {
                (1, rng.range(1, 9))
            } else {
                (rng.range(2, 9), rng.range(0, 9))
            };
            Problem { kind: Kind::PlaceValue { tens, ones }, prompt: "WRITE THE NUMBER" }
        }
        Activity::HundredWindow => {
            // Row and column both 2..=9 so every neighbor stays on the chart
            // and in the same row/column as a real hundred chart.
            let center = (rng.range(2, 9) - 1) * 10 + rng.range(2, 9);
            Problem { kind: Kind::HundredWindow { center }, prompt: "FILL THE MIDDLE BOX" }
        }
        Activity::Compare => {
            let top = match level {
                1 => 5,
                2 => 10,
                _ => 20,
            };
            // Equal pairs only by choice: consecutive LCG draws correlate
            // under small moduli, so an independent `right` came out equal
            // to `left` far too often. An offset-and-wrap never can.
            let left = rng.range(1, top);
            let right = if rng.range(0, 3) == 0 {
                left
            } else {
                let stepped = left + rng.range(1, top - 1);
                if stepped > top { stepped - top } else { stepped }
            };
            Problem { kind: Kind::Compare { left, right }, prompt: "WRITE <, =, OR >" }
        }
        Activity::BondChain => Problem {
            kind: Kind::BondChain(chain(level, rng)),
            prompt: "FILL THE CIRCLES, ONE AT A TIME",
        },
        Activity::BridgeTen => {
            // `b` must be bigger than what `a` needs to reach ten, so the
            // sum crosses ten and the bond has a nonzero rest.
            let a = if level <= 2 { rng.range(8, 9) } else { rng.range(6, 9) };
            let b = rng.range(11 - a, 9);
            Problem { kind: Kind::BridgeTen { a, b }, prompt: "MAKE TEN, THEN ADD" }
        }
        Activity::CompareBars => {
            let top = if level <= 2 { 10 } else { 20 };
            let big = rng.range(3, top);
            let small = rng.range(1, big - 1);
            Problem { kind: Kind::CompareBars { big, small }, prompt: "HOW MANY MORE?" }
        }
        Activity::SkipCount => {
            let step = if level <= 3 {
                [2, 5, 10][rng.range(0, 2) as usize]
            } else {
                [2, 3, 4, 5, 10][rng.range(0, 4) as usize]
            };
            // Start on a multiple of the step, low enough that the answer
            // stays under 100. A step above 19 would underflow this bound.
            let k = rng.range(0, (99 / step - SKIP_SHOWN).min(6));
            Problem { kind: Kind::SkipCount { start: k * step, step }, prompt: "WHAT COMES NEXT?" }
        }
        Activity::WriteNumbers => {
            // Digits first, then the teens and twenty, then any two digits.
            let number = match level {
                1 => rng.range(0, 9),
                2 => rng.range(10, 20),
                _ => rng.range(21, 99),
            };
            Problem { kind: Kind::TraceNumber { number }, prompt: "TRACE IT, THEN WRITE IT" }
        }
        Activity::ColumnAdd => {
            let (a, b) = column_add(level, rng);
            Problem { kind: Kind::Column { a, op: Op::Add, b }, prompt: "ADD THE ONES FIRST" }
        }
        Activity::ColumnSub => {
            let (a, b) = column_sub(level, rng);
            Problem { kind: Kind::Column { a, op: Op::Sub, b }, prompt: "TAKE AWAY THE ONES FIRST" }
        }
        Activity::Groups => {
            let each = times_table(level, rng);
            let groups = rng.range(2, 5);
            Problem { kind: Kind::Groups { groups, each }, prompt: "HOW MANY IN ALL?" }
        }
        Activity::TimesFacts => {
            // Either order: 3 x 5 and 5 x 3 are the same fact, and the
            // child should meet both.
            let t = times_table(level, rng);
            let n = rng.range(1, 10);
            let (a, b) = if rng.range(0, 1) == 0 { (t, n) } else { (n, t) };
            Problem { kind: Kind::Equation { a, op: Op::Mul, b }, prompt: "WRITE THE ANSWER" }
        }
        Activity::DivideFacts => {
            let t = times_table(level, rng);
            let n = rng.range(2, 10);
            Problem { kind: Kind::Equation { a: t * n, op: Op::Div, b: t }, prompt: "WRITE THE ANSWER" }
        }
        Activity::MissingFactor => {
            let t = times_table(level, rng);
            let n = rng.range(2, 10);
            Problem { kind: Kind::MissingFactor { a: t, product: t * n }, prompt: "WRITE THE MISSING NUMBER" }
        }
        Activity::ShapeSides => {
            // A circle (none at all) is the best trick question, but only
            // once the child has met sides on shapes that have them.
            let pool = shapes_for(level);
            let pool = if level <= 2 { &pool[1..] } else { pool };
            let shape = pool[rng.range(0, pool.len() as u32 - 1) as usize];
            let corners = rng.range(0, 1) == 1;
            let prompt = if corners { "HOW MANY CORNERS?" } else { "HOW MANY SIDES?" };
            Problem { kind: Kind::ShapeSides { shape, corners }, prompt }
        }
        Activity::CountShapes => {
            let pool = shapes_for(level);
            let target = pool[rng.range(0, pool.len() as u32 - 1) as usize];
            let want = if level <= 2 { rng.range(2, 5) } else { rng.range(3, 7) } as usize;
            let others = rng.range(3, 5) as usize;
            // Shuffle the cells, then deal: targets first, distractors after.
            let mut cells: Vec<u8> = (0..SCENE_CELLS).collect();
            for i in (1..cells.len()).rev() {
                cells.swap(i, rng.range(0, i as u32) as usize);
            }
            let mut scene: Vec<(Shape, u8)> = cells[..want].iter().map(|&c| (target, c)).collect();
            for &c in &cells[want..want + others] {
                let mut s = pool[rng.range(0, pool.len() as u32 - 1) as usize];
                if s == target {
                    s = pool[(pool.iter().position(|&p| p == target).unwrap_or(0) + 1) % pool.len()];
                }
                // A square among rectangles (or the reverse) is a fair
                // distractor only once the child can tell them apart.
                if level <= 2 && matches!((s, target), (Shape::Square, Shape::Rectangle) | (Shape::Rectangle, Shape::Square)) {
                    s = Shape::Circle;
                }
                scene.push((s, c));
            }
            scene.sort_by_key(|&(_, c)| c);
            Problem { kind: Kind::CountShapes { target, scene }, prompt: target.count_prompt() }
        }
        Activity::ShapePattern => {
            // Patterns use the shapes a child can draw: circle, triangle,
            // square. Never square beside rectangle: a wobbly drawing of one
            // reads as the other.
            use Shape::*;
            let patterns: &[&[Shape]] = if level <= 1 {
                &[&[Circle, Square], &[Triangle, Circle], &[Square, Triangle]]
            } else {
                &[
                    &[Circle, Square],
                    &[Triangle, Circle],
                    &[Circle, Circle, Triangle],
                    &[Square, Triangle, Triangle],
                    &[Circle, Triangle, Square],
                    &[Triangle, Square, Circle],
                ]
            };
            let cycle = patterns[rng.range(0, patterns.len() as u32 - 1) as usize].to_vec();
            // At least one whole repeat and one more shape, at most seven.
            let shown = rng.range(cycle.len() as u32 + 1, 7);
            Problem { kind: Kind::ShapePattern { cycle, shown }, prompt: "DRAW WHAT COMES NEXT" }
        }
        Activity::NameShape | Activity::FindShape => {
            let pool = shapes_for(level);
            let target = pool[rng.range(0, pool.len() as u32 - 1) as usize];
            shape_question(level, target, act == Activity::FindShape, rng)
        }
        Activity::QuickSums => sum_question(quick_sum(level, rng), rng),
        Activity::TakeFromTen => {
            // The ones alone cannot pay: `b` is more than `a`'s ones, so the
            // take-away must cross the ten.
            let a = rng.range(11, 18);
            let b = rng.range((a - 9).max(6), 9);
            Problem { kind: Kind::TakeFromTen { a, b, faded: faded("take_ten") }, prompt: "TAKE IT FROM THE TEN" }
        }
        Activity::Doubles => {
            // Plain doubles to 5 + 5 first; from level 3, near doubles to
            // 9 + 10, the bigger addend on either side.
            if level <= 2 {
                let a = rng.range(1, 5);
                Problem { kind: Kind::Doubles { a, b: a, faded: false }, prompt: "DOUBLE IT" }
            } else {
                let d = rng.range(3, 9);
                let (a, b) = if rng.range(0, 1) == 0 { (d, d + 1) } else { (d + 1, d) };
                Problem { kind: Kind::Doubles { a, b, faded: faded("near_double") }, prompt: "USE A DOUBLE" }
            }
        }
        Activity::AddNine => {
            if rng.range(0, 1) == 0 {
                let a = rng.range(11, 89);
                Problem { kind: Kind::Nine { a, op: Op::Add, faded: faded("nine") }, prompt: "ADD 10, THEN TAKE 1 BACK" }
            } else {
                let a = rng.range(19, 99);
                Problem { kind: Kind::Nine { a, op: Op::Sub, faded: faded("nine") }, prompt: "TAKE 10, THEN ADD 1 BACK" }
            }
        }
        Activity::TimesParts => {
            // The 3s, 4s and 6s first; level 6 brings the 6s to the 9s.
            let tables: &[u32] = if level <= 5 { &[3, 4, 6] } else { &[6, 7, 8, 9] };
            let rows = tables[rng.range(0, tables.len() as u32 - 1) as usize];
            let cols = rng.range(2, 9);
            let key = Problem { kind: Kind::SplitArray { rows, cols, faded: false }, prompt: "" }.strategy();
            let faded = key.is_some_and(faded);
            Problem { kind: Kind::SplitArray { rows, cols, faded }, prompt: "BREAK IT INTO FACTS YOU KNOW" }
        }
        Activity::TimesAsMany => {
            // One step to level 5, two from level 6; the bars stay countable.
            let units = rng.range(2, 5);
            let value = rng.range(2, 10);
            let ask = match (level >= 6, rng.range(0, 1)) {
                (false, 0) => UnitAsk::Whole,
                (false, _) => UnitAsk::Unit,
                (true, 0) => UnitAsk::Total,
                (true, _) => UnitAsk::More,
            };
            let small = rng.range(0, UNIT_NAMES.len() as u32 - 1) as usize;
            let big = (small + 1 + rng.range(0, UNIT_NAMES.len() as u32 - 2) as usize) % UNIT_NAMES.len();
            let thing = UNIT_THINGS[rng.range(0, UNIT_THINGS.len() as u32 - 1) as usize];
            let two_step = matches!(ask, UnitAsk::Total | UnitAsk::More);
            let faded = two_step && faded("unit_bars");
            Problem {
                kind: Kind::UnitBars { units, value, ask, names: [UNIT_NAMES[small], UNIT_NAMES[big]], thing, faded },
                prompt: "DRAW THE UNITS, THEN SOLVE",
            }
        }
        Activity::NameFraction => {
            let parts = rng.range(2, 4);
            let mut options = [2, 3, 4];
            for i in (1..3).rev() {
                options.swap(i, rng.range(0, i as u32) as usize);
            }
            Problem {
                kind: Kind::NameFraction { parts, circle: rng.range(0, 1) == 0, options },
                prompt: "WHAT PART IS SHADED?",
            }
        }
        Activity::FractionOf => {
            // Unit fractions to level 5; from level 6, more than one part.
            let den = if level >= 6 { rng.range(3, 5) } else { rng.range(2, 4) };
            // In lowest terms: 2/4 waits for equivalent fractions.
            let num = match (level >= 6, den) {
                (false, _) => 1,
                (true, 4) => 3,
                (true, _) => rng.range(2, den - 1),
            };
            let whole = den * rng.range(2, 6);
            Problem { kind: Kind::FractionOf { num, den, whole }, prompt: "SHARE IT INTO EQUAL PARTS" }
        }
        Activity::CountSmart => {
            // Ringed rows of five first, then bare ones, then full
            // ten-frames with a few empty spots to take away.
            let kind = if level <= 3 {
                let full = rng.range(2, if level <= 2 { 3 } else { 4 });
                Kind::SmartCount { full, extra: rng.range(1, 4), ringed: level <= 2, gaps: 0 }
            } else {
                let full = 2 * rng.range(2, 4);
                let mut gaps = 0u64;
                let want = rng.range(1, 4);
                while gaps.count_ones() < want {
                    gaps |= 1 << rng.range(0, full * 5 - 1);
                }
                Kind::SmartCount { full, extra: 0, ringed: false, gaps }
            };
            Problem { kind, prompt: "HOW MANY DOTS?" }
        }
        Activity::DrawShape => {
            use Shape::*;
            let pool: &[Shape] = if level <= 2 { &[Circle, Triangle, Square, Rectangle] } else { &[Triangle, Square, Rectangle, Pentagon, Hexagon] };
            let shape = pool[rng.range(0, pool.len() as u32 - 1) as usize];
            Problem { kind: Kind::DrawShape { shape }, prompt: shape.draw_prompt() }
        }
    }
}

/// The times table a fact comes from, in Singapore's Primary 2 order: 2, 5,
/// and 10 first, then 3 and 4 join them at level 5, and 6 to 9 at level 6,
/// where TIMES BY PARTS teaches them.
fn times_table(level: u8, rng: &mut Rng) -> u32 {
    match level {
        ..=4 => [2, 5, 10][rng.range(0, 2) as usize],
        5 => [2, 3, 4, 5, 10][rng.range(0, 4) as usize],
        _ => rng.range(2, 10),
    }
}

/// How TIMES BY PARTS breaks each table: the rows of the first part, the
/// rows of the second, and whether the second is taken away (the 9s are ten
/// groups less one). The child knows both parts' facts already.
pub fn split_of(table: u32) -> (u32, u32, bool) {
    match table {
        3 => (2, 1, false),
        4 => (2, 2, false),
        6 => (5, 1, false),
        7 => (5, 2, false),
        8 => (4, 4, false),
        _ => (10, 1, true),
    }
}

/// The TIMES AS MANY question as one sentence, for the page and the tutor.
/// `names[0]` has one unit, `names[1]` has `units` of them.
pub fn unit_sentence(units: u32, value: u32, ask: UnitAsk, names: [&str; 2], thing: &str) -> String {
    let [small, big] = names;
    let whole = units * value;
    match ask {
        UnitAsk::Whole => format!("{small} HAS {value} {thing}. {big} HAS {units} TIMES AS MANY. HOW MANY DOES {big} HAVE?"),
        UnitAsk::Unit => format!("{big} HAS {whole} {thing}, {units} TIMES AS MANY AS {small}. HOW MANY DOES {small} HAVE?"),
        UnitAsk::Total => format!("{big} HAS {whole} {thing}, {units} TIMES AS MANY AS {small}. HOW MANY DO THEY HAVE IN ALL?"),
        UnitAsk::More => format!("{big} HAS {whole} {thing}, {units} TIMES AS MANY AS {small}. HOW MANY MORE DOES {big} HAVE?"),
    }
}

/// Draws a pair for `keep` up to a few hundred times, then takes the
/// fallback. Every condition here is met by a large share of draws, so the
/// fallback only guards against a pathological seed.
fn draw_pair(rng: &mut Rng, mut draw: impl FnMut(&mut Rng) -> (u32, u32), keep: impl Fn(u32, u32) -> bool,
    fallback: (u32, u32)) -> (u32, u32) {
    for _ in 0..400 {
        let (a, b) = draw(rng);
        if keep(a, b) {
            return (a, b);
        }
    }
    fallback
}

/// A column sum at `level`: two digits plus one at level 3, two plus two at
/// level 4, both with no new ten made; at level 5 the ones always make a new
/// ten (regrouping). The sum stays under 100.
fn column_add(level: u8, rng: &mut Rng) -> (u32, u32) {
    let regroup = level >= 5;
    let keep = move |a: u32, b: u32| a + b <= 99 && (a % 10 + b % 10 >= 10) == regroup;
    if level <= 3 {
        draw_pair(rng, |r| (r.range(11, 89), r.range(1, 9)), keep, (23, 4))
    } else {
        draw_pair(rng, |r| (r.range(11, 79), r.range(11, 79)), keep, if regroup { (38, 47) } else { (23, 14) })
    }
}

/// A column take-away at `level`: one digit from two at level 3, two from
/// two at level 4, never borrowing; at level 5 the ones always borrow a ten.
/// The answer is never zero or less.
fn column_sub(level: u8, rng: &mut Rng) -> (u32, u32) {
    let regroup = level >= 5;
    let keep = move |a: u32, b: u32| b < a && (b % 10 > a % 10) == regroup;
    if level <= 3 {
        draw_pair(rng, |r| (r.range(11, 99), r.range(1, 9)), keep, (47, 5))
    } else {
        draw_pair(rng, |r| (r.range(21, 99), r.range(11, 89)), keep, if regroup { (52, 27) } else { (68, 25) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bond_parts_always_sum_to_the_whole() {
        let mut rng = Rng::new(7);
        for level in 1..=4 {
            for rot in 0..40 {
                if let Kind::Bond { whole, parts, .. } = generate(level, Topic::Mix, rot, &mut rng).kind {
                    assert_eq!(parts[0] + parts[1], whole);
                    assert!(parts[0] >= 1 && parts[1] >= 1, "a zero part teaches nothing");
                }
            }
        }
    }

    #[test]
    fn level_one_stays_within_five_and_level_two_within_ten() {
        let mut rng = Rng::new(3);
        for rot in 0..60 {
            if let Kind::Bond { whole, .. } = generate(1, Topic::Mix, rot, &mut rng).kind {
                assert!(whole <= 5, "level 1 whole {whole} > 5");
            }
            if let Kind::Bond { whole, .. } = generate(2, Topic::Mix, rot, &mut rng).kind {
                assert!(whole <= 10, "level 2 whole {whole} > 10");
            }
        }
    }

    #[test]
    fn subtraction_never_goes_negative_and_division_is_exact() {
        let mut rng = Rng::new(11);
        for level in 1..=4 {
            for rot in 0..80 {
                match generate(level, Topic::Mix, rot, &mut rng).kind {
                    Kind::Equation { a, op: Op::Sub, b } => assert!(a > b),
                    Kind::Equation { a, op: Op::Div, b } => assert_eq!(a % b, 0),
                    Kind::Share { total, groups } => assert_eq!(total % groups, 0),
                    _ => {}
                }
            }
        }
    }

    #[test]
    fn expected_answers_are_what_a_child_would_write() {
        let p = Problem { kind: Kind::Bond { whole: 7, parts: [3, 4], blank: Blank::Part(1) }, prompt: "" };
        assert_eq!(p.expected(), "4");
        let p = Problem { kind: Kind::TenFrame { shown: 6, make_ten: true }, prompt: "" };
        assert_eq!(p.expected(), "4");
        let p = Problem { kind: Kind::Array { rows: 3, cols: 4 }, prompt: "" };
        assert_eq!(p.expected(), "12");
        let p = Problem { kind: Kind::Trace { word: "cat" }, prompt: "" };
        assert_eq!(p.expected(), "cat");
    }

    #[test]
    fn the_ladder_steps_up_at_three_and_down_at_two() {
        let mut l = Ladder::new(2);
        l.record(true);
        l.record(true);
        assert_eq!(l.level, 2);
        l.record(true);
        assert_eq!(l.level, 3, "three in a row steps up");
        l.record(false);
        assert_eq!(l.level, 3);
        l.record(false);
        assert_eq!(l.level, 2, "two misses step down");
        // The floor and ceiling hold.
        let mut l = Ladder::new(1);
        l.record(false);
        l.record(false);
        l.record(false);
        assert_eq!(l.level, 1);
        let mut l = Ladder::new(MAX_LEVEL);
        for _ in 0..9 {
            l.record(true);
        }
        assert_eq!(l.level, MAX_LEVEL);
    }

    #[test]
    fn every_level_rotates_through_more_than_one_activity() {
        let mut rng = Rng::new(5);
        for level in 1..=4 {
            let kinds: Vec<_> = (0..4).map(|rot| {
                std::mem::discriminant(&generate(level, Topic::Mix, rot, &mut rng).kind)
            }).collect();
            let first = kinds[0];
            assert!(kinds.iter().any(|k| *k != first), "level {level} repeats one activity");
        }
    }

    #[test]
    fn topics_narrow_the_rotation() {
        let mut rng = Rng::new(5);
        for level in 1..=4 {
            for rot in 0..8 {
                let math = generate(level, Topic::Math, rot, &mut rng).kind;
                assert!(!matches!(math, Kind::Trace { .. }), "math topic dealt {math:?}");
                let writing = generate(level, Topic::Writing, rot, &mut rng).kind;
                assert!(matches!(writing, Kind::Trace { .. } | Kind::Copy { .. }), "writing topic dealt {writing:?}");
            }
        }
    }

    #[test]
    fn a_skill_topic_deals_only_its_own_activity_at_every_level() {
        let mut rng = Rng::new(13);
        for act in math_skills() {
            for level in 1..=4 {
                for rot in 0..6 {
                    let p = generate(level, Topic::Skill(act), rot, &mut rng);
                    let same = matches!(
                        (&p.kind, act),
                        (Kind::TenFrame { make_ten: false, .. }, Activity::Count)
                            | (Kind::TenFrame { make_ten: true, .. }, Activity::MakeTen)
                            | (Kind::Bond { .. }, Activity::Bond)
                            | (Kind::Equation { .. }, Activity::Equation)
                            | (Kind::Array { .. }, Activity::Array)
                            | (Kind::Share { .. }, Activity::Share)
                            | (Kind::Bar { .. }, Activity::Bar)
                            | (Kind::NumberLine { .. }, Activity::NumberLine)
                            | (Kind::PlaceValue { .. }, Activity::PlaceValue)
                            | (Kind::HundredWindow { .. }, Activity::HundredWindow)
                            | (Kind::Compare { .. }, Activity::Compare)
                            | (Kind::BondChain(_), Activity::BondChain)
                            | (Kind::BridgeTen { .. }, Activity::BridgeTen)
                            | (Kind::CompareBars { .. }, Activity::CompareBars)
                            | (Kind::SkipCount { .. }, Activity::SkipCount)
                            | (Kind::Column { op: Op::Add, .. }, Activity::ColumnAdd)
                            | (Kind::Column { op: Op::Sub, .. }, Activity::ColumnSub)
                            | (Kind::Groups { .. }, Activity::Groups)
                            | (Kind::Equation { op: Op::Mul, .. }, Activity::TimesFacts)
                            | (Kind::Equation { op: Op::Div, .. }, Activity::DivideFacts)
                            | (Kind::MissingFactor { .. }, Activity::MissingFactor)
                            | (Kind::ShapeSides { .. }, Activity::ShapeSides)
                            | (Kind::CountShapes { .. }, Activity::CountShapes)
                            | (Kind::ShapePattern { .. }, Activity::ShapePattern)
                            | (Kind::DrawShape { .. }, Activity::DrawShape)
                            | (Kind::NameShape { .. }, Activity::NameShape)
                            | (Kind::FindShape { .. }, Activity::FindShape)
                            | (Kind::QuickSum { .. }, Activity::QuickSums)
                            | (Kind::Story { .. }, Activity::Story)
                            | (Kind::TakeFromTen { .. }, Activity::TakeFromTen)
                            | (Kind::Doubles { .. }, Activity::Doubles)
                            | (Kind::Nine { .. }, Activity::AddNine)
                            | (Kind::SplitArray { .. }, Activity::TimesParts)
                            | (Kind::UnitBars { .. }, Activity::TimesAsMany)
                            | (Kind::NameFraction { .. }, Activity::NameFraction)
                            | (Kind::FractionOf { .. }, Activity::FractionOf)
                            | (Kind::SmartCount { .. }, Activity::CountSmart)
                    );
                    assert!(same, "skill {act:?} at level {level} dealt {:?}", p.kind);
                }
            }
        }
    }

    #[test]
    fn every_math_skill_has_a_short_readable_label() {
        for act in math_skills() {
            let label = act.label();
            assert!(!label.is_empty() && label.len() <= 18, "label {label:?} won't fit its box");
            assert!(!matches!(act, Activity::Trace), "writing is a topic, not a math skill");
        }
        let skills = math_skills();
        for (i, a) in skills.iter().enumerate() {
            assert!(!skills[..i].contains(a), "{a:?} sits in two skill groups");
        }
        assert_eq!(skills.len(), 37, "every math activity has a box");
    }

    #[test]
    fn rays_stories_cover_levels_two_to_five_within_each_levels_numbers() {
        for level in 2..=5u8 {
            let pool: Vec<_> = STORIES.iter().filter(|(l, ..)| *l == level).collect();
            assert!(pool.len() >= 9, "level {level} has only {} stories", pool.len());
            for (_, text, answer) in pool {
                assert!(text.ends_with('?'), "{text:?} is not a question");
                assert!(*answer > 0);
                let cap = match level {
                    2 => 10,
                    3 => 20,
                    _ => 100,
                };
                assert!(*answer <= cap, "{text:?} answers {answer}, past level {level}'s numbers");
            }
        }
        let mut rng = Rng::new(3);
        for level in 1..=MAX_LEVEL {
            let p = problem_for(Activity::Story, level, &mut rng);
            assert!(matches!(p.kind, Kind::Story { .. }));
            assert!(p.source().unwrap().contains("RAY'S"));
        }
    }

    #[test]
    fn copywork_is_mcguffeys_and_turns_cursive_at_level_four() {
        let mut rng = Rng::new(9);
        for level in 1..=MAX_LEVEL {
            for _ in 0..10 {
                let p = problem_for(Activity::Copy, level, &mut rng);
                let Kind::Copy { line, cursive } = p.kind else { panic!("copy dealt {:?}", p.kind) };
                assert_eq!(cursive, level >= 4);
                assert_eq!(p.expected(), line);
                assert!(p.source().unwrap().contains("McGUFFEY"));
                assert!(line.len() <= 26, "{line:?} is too long to trace at a readable size");
            }
        }
    }

    #[test]
    fn bar_models_sum_and_every_segment_can_hold_a_box() {
        let mut rng = Rng::new(21);
        for level in 2..=4 {
            for rot in 0..60 {
                if let Kind::Bar { whole, parts, .. } = generate(level, Topic::Math, rot, &mut rng).kind {
                    assert_eq!(parts[0] + parts[1], whole);
                    let lo = whole.div_ceil(6);
                    assert!(parts[0] >= lo && parts[1] >= lo, "a sliver segment cannot hold a box: {parts:?} of {whole}");
                    assert!(whole <= if level == 2 { 10 } else { 20 });
                }
            }
        }
    }

    #[test]
    fn number_line_walks_stay_on_the_line() {
        let mut rng = Rng::new(23);
        for level in 2..=4 {
            for rot in 0..60 {
                if let Kind::NumberLine { from, delta, top } = generate(level, Topic::Math, rot, &mut rng).kind {
                    assert_eq!(top, if level == 2 { 10 } else { 20 });
                    let land = from as i32 + delta;
                    assert!(land >= 1 && land <= top as i32, "walk falls off the line: {from} {delta:+}");
                    assert!((2..=4).contains(&delta.abs()), "hops must stay countable");
                    assert!(from >= 1 && from <= top);
                }
            }
        }
    }

    #[test]
    fn place_value_charts_read_as_real_two_digit_numbers() {
        let mut rng = Rng::new(29);
        for level in 3..=4 {
            for rot in 0..60 {
                if let Kind::PlaceValue { tens, ones } = generate(level, Topic::Math, rot, &mut rng).kind {
                    assert!((1..=9).contains(&tens) && ones <= 9);
                    if level == 3 {
                        assert_eq!(tens, 1, "level 3 stays in the teens");
                        assert!(ones >= 1, "10 alone teaches nothing about ones");
                    }
                }
            }
        }
    }

    #[test]
    fn hundred_windows_keep_every_neighbor_on_the_chart() {
        let mut rng = Rng::new(31);
        for rot in 0..60 {
            if let Kind::HundredWindow { center } = generate(4, Topic::Math, rot, &mut rng).kind {
                let (row, col) = ((center - 1) / 10 + 1, (center - 1) % 10 + 1);
                assert!((2..=9).contains(&row) && (2..=9).contains(&col),
                    "center {center} pushes a neighbor off the chart or across a row edge");
            }
        }
    }

    #[test]
    fn compare_expects_the_true_symbol_and_deals_equals_sometimes() {
        let p = Problem { kind: Kind::Compare { left: 7, right: 4 }, prompt: "" };
        assert_eq!(p.expected(), ">");
        let p = Problem { kind: Kind::Compare { left: 3, right: 3 }, prompt: "" };
        assert_eq!(p.expected(), "=");
        let p = Problem { kind: Kind::Compare { left: 2, right: 9 }, prompt: "" };
        assert_eq!(p.expected(), "<");
        let mut rng = Rng::new(37);
        let (mut saw_eq, mut saw_ne) = (false, false);
        for rot in 0..80 {
            if let Kind::Compare { left, right } = generate(1, Topic::Math, rot, &mut rng).kind {
                assert!((1..=5).contains(&left) && (1..=5).contains(&right), "level 1 compares within 1..=5");
                if left == right { saw_eq = true } else { saw_ne = true }
            }
        }
        assert!(saw_eq && saw_ne, "equals must appear, but not always");
    }

    #[test]
    fn sets_deal_worksheet_pages_and_keep_big_figures_alone() {
        let mut rng = Rng::new(41);
        for level in 1..=4 {
            for topic in [Topic::Mix, Topic::Math, Topic::Writing] {
                for rot in 0..10 {
                    let set = generate_set(level, topic, rot, &mut rng, &[]);
                    assert!((1..=4).contains(&set.items.len()));
                    let d = std::mem::discriminant(&set.items[0].kind);
                    assert!(set.items.iter().all(|p| std::mem::discriminant(&p.kind) == d),
                        "a page is one activity, like a worksheet");
                    let solo_only = matches!(set.items[0].kind,
                        Kind::Bond { .. } | Kind::TenFrame { .. } | Kind::Array { .. }
                        | Kind::Share { .. } | Kind::Trace { .. } | Kind::BondChain(_)
                        | Kind::BridgeTen { .. } | Kind::TraceNumber { .. } | Kind::Groups { .. }
                        | Kind::ShapeSides { .. } | Kind::CountShapes { .. } | Kind::ShapePattern { .. }
                        | Kind::DrawShape { .. } | Kind::NameShape { .. } | Kind::FindShape { .. }
                        | Kind::QuickSum { .. } | Kind::Story { .. } | Kind::Copy { .. }
                        | Kind::TakeFromTen { .. } | Kind::Doubles { .. } | Kind::Nine { .. }
                        | Kind::SplitArray { .. } | Kind::UnitBars { .. } | Kind::NameFraction { .. }
                        | Kind::FractionOf { .. } | Kind::SmartCount { .. });
                    if solo_only {
                        assert_eq!(set.items.len(), 1, "{:?} needs the whole page", set.items[0].kind);
                    } else {
                        assert!(set.items.len() >= 2, "{:?} deals a worksheet row", set.items[0].kind);
                    }
                    assert!(!set.prompt.is_empty());
                    assert_eq!(set.graded().expected(), set.items.last().unwrap().expected());
                }
            }
        }
    }

    #[test]
    fn every_chain_bond_adds_up_and_its_blanks_solve_in_order() {
        let mut rng = Rng::new(43);
        for level in 1..=4u8 {
            for rot in 0..60 {
                let p = generate(level, Topic::Skill(Activity::BondChain), rot, &mut rng);
                let Kind::BondChain(c) = p.kind else { panic!("{:?}", p.kind) };
                for &(w, [a, b]) in &c.bonds {
                    assert_eq!(c.values[a] + c.values[b], c.values[w], "a bond that does not add up");
                }
                assert!(c.values.iter().all(|&v| v >= 1), "a zero circle teaches nothing");
                let (want, max) = match level { 1 | 2 => (2, 10), 3 => (3, 20), _ => (4, 50) };
                assert_eq!(c.order.len(), want, "blanks at level {level}");
                assert!(c.values[0] <= max);
                // Replay the order: each blank is the only unknown in a bond
                // when its turn comes, and some turn uses an earlier answer.
                let mut open = c.order.clone();
                let mut leaned = false;
                for (k, &next) in c.order.iter().enumerate() {
                    let bond = c.bonds.iter().find(|&&(w, [a, b])| {
                        let left: Vec<_> = [w, a, b].into_iter().filter(|i| open.contains(i)).collect();
                        left == [next]
                    });
                    let &(w, [a, b]) = bond.unwrap_or_else(|| panic!("blank {next} is not solvable at its turn in {c:?}"));
                    leaned |= [w, a, b].iter().any(|i| c.order[..k].contains(i));
                    open.retain(|&i| i != next);
                }
                assert!(leaned, "no step uses an earlier answer in {c:?}");
                assert!(c.at.iter().all(|&(_, x)| (100..=900).contains(&x)), "circles stay on the page");
            }
        }
    }

    #[test]
    fn a_chain_steps_through_its_blanks_then_stops() {
        let mut c = Chain {
            values: vec![9, 4, 5, 2, 3],
            bonds: vec![(0, [1, 2]), (2, [3, 4])],
            at: vec![(0, 500), (1, 280), (1, 720), (2, 600), (2, 840)],
            order: vec![3, 2],
            step: 0,
        };
        let p = Problem { kind: Kind::BondChain(c.clone()), prompt: "" };
        assert_eq!(p.expected(), "2");
        assert!(c.advance());
        assert!(c.is_solved(3) && !c.is_solved(2));
        assert_eq!(Problem { kind: Kind::BondChain(c.clone()), prompt: "" }.expected(), "5");
        assert!(!c.advance(), "the last blank ends the chain");
        assert_eq!(Chain::solve_order(&c.bonds, &[0, 1]), None, "a whole and its own part never solve alone");
    }

    #[test]
    fn making_ten_always_crosses_ten() {
        let mut rng = Rng::new(47);
        for level in 1..=4 {
            for rot in 0..40 {
                let p = generate(level, Topic::Skill(Activity::BridgeTen), rot, &mut rng);
                let Kind::BridgeTen { a, b } = p.kind else { panic!("{:?}", p.kind) };
                assert!(b > 10 - a, "{a} + {b} does not cross ten");
                assert!(a <= 9 && b <= 9, "both addends are single digits");
                assert_eq!(p.expected(), (a + b).to_string());
            }
        }
    }

    #[test]
    fn comparison_bars_and_skip_counts_stay_positive_and_under_a_hundred() {
        let mut rng = Rng::new(53);
        for level in 1..=4 {
            for rot in 0..60 {
                if let Kind::CompareBars { big, small } =
                    generate(level, Topic::Skill(Activity::CompareBars), rot, &mut rng).kind
                {
                    assert!(small >= 1 && big > small);
                    assert!(big <= if level <= 2 { 10 } else { 20 });
                }
                let p = generate(level, Topic::Skill(Activity::SkipCount), rot, &mut rng);
                let Kind::SkipCount { start, step } = p.kind else { panic!("{:?}", p.kind) };
                assert_eq!(start % step, 0, "counting starts on the step's own ladder");
                assert!(start + SKIP_SHOWN * step < 100, "{start} by {step}s runs past 99");
            }
        }
    }

    fn dealt(level: u8, act: Activity, n: usize) -> Vec<Kind> {
        let mut rng = Rng::new(17 + level as u32);
        (0..n).map(|_| problem_for(act, level, &mut rng).kind).collect()
    }

    #[test]
    fn column_sums_regroup_from_level_five() {
        for level in 3..=MAX_LEVEL {
            for kind in dealt(level, Activity::ColumnAdd, 200) {
                let Kind::Column { a, op: Op::Add, b } = kind else { panic!("not a column sum: {kind:?}") };
                assert!(a + b <= 99, "{a} + {b} leaves two digits");
                assert!((10..=99).contains(&a), "{a} is not two digits");
                assert_eq!(a % 10 + b % 10 >= 10, level >= 5, "regrouping wrong at level {level}: {a} + {b}");
                if level == 3 {
                    assert!(b <= 9, "level 3 adds one digit, got {b}");
                } else {
                    assert!(b >= 10, "level {level} adds two digits, got {b}");
                }
            }
            for kind in dealt(level, Activity::ColumnSub, 200) {
                let Kind::Column { a, op: Op::Sub, b } = kind else { panic!("not a column take-away: {kind:?}") };
                assert!(b < a, "{a} - {b} is not positive");
                assert_eq!(b % 10 > a % 10, level >= 5, "borrowing wrong at level {level}: {a} - {b}");
            }
        }
    }

    #[test]
    fn times_facts_come_from_the_level_tables_and_division_is_exact() {
        for (level, tables) in [(4u8, vec![2u32, 5, 10]), (5, vec![2, 3, 4, 5, 10]), (6, (2..=10).collect())] {
            for kind in dealt(level, Activity::TimesFacts, 200) {
                let Kind::Equation { a, op: Op::Mul, b } = kind else { panic!("{kind:?}") };
                assert!(tables.contains(&a) || tables.contains(&b), "{a} x {b} is off the level {level} tables");
                assert!(a.min(b) >= 1 && a.max(b) <= 10);
            }
            for kind in dealt(level, Activity::DivideFacts, 200) {
                let Kind::Equation { a, op: Op::Div, b } = kind else { panic!("{kind:?}") };
                assert!(tables.contains(&b) && a % b == 0 && a / b >= 2, "{a} / {b}");
            }
            for kind in dealt(level, Activity::MissingFactor, 200) {
                let Kind::MissingFactor { a, product } = kind else { panic!("{kind:?}") };
                assert!(tables.contains(&a) && product % a == 0 && product / a >= 2, "{a} x ? = {product}");
            }
            for kind in dealt(level, Activity::Groups, 200) {
                let Kind::Groups { groups, each } = kind else { panic!("{kind:?}") };
                assert!(tables.contains(&each) && (2..=5).contains(&groups));
            }
        }
        // The 3 and 4 tables wait for level 5.
        assert!(dealt(4, Activity::TimesFacts, 200).iter().all(|k| !matches!(
            k, Kind::Equation { a: 3 | 4, b: 3 | 4, .. }
        )));
    }

    #[test]
    fn number_writing_grows_from_digits_to_two_digit_numbers() {
        for (level, lo, hi) in [(1u8, 0u32, 9u32), (2, 10, 20), (3, 21, 99), (5, 21, 99)] {
            for kind in dealt(level, Activity::WriteNumbers, 100) {
                let Kind::TraceNumber { number } = kind else { panic!("{kind:?}") };
                assert!((lo..=hi).contains(&number), "level {level} wrote {number}");
            }
        }
        let p = Problem { kind: Kind::TraceNumber { number: 7 }, prompt: "" };
        assert_eq!(p.expected(), "7");
        assert!(p.brief().contains("backwards"), "a reversed digit must read as ALMOST");
    }

    #[test]
    fn the_numbers_topic_deals_only_number_writing() {
        let mut rng = Rng::new(9);
        for level in 1..=MAX_LEVEL {
            for rot in 0..10 {
                let set = generate_set(level, Topic::Numbers, rot, &mut rng, &[]);
                assert!(set.items.iter().all(|p| matches!(p.kind, Kind::TraceNumber { .. })));
            }
        }
    }

    #[test]
    fn shape_answers_follow_the_shapes() {
        for level in 1..=MAX_LEVEL {
            for kind in dealt(level, Activity::ShapeSides, 100) {
                let Kind::ShapeSides { shape, .. } = kind else { panic!("{kind:?}") };
                assert!(shapes_for(level).contains(&shape));
                if level <= 2 {
                    assert_ne!(shape, Shape::Circle, "no trick circle before level 3");
                }
            }
            for kind in dealt(level, Activity::CountShapes, 100) {
                let Kind::CountShapes { target, scene } = &kind else { panic!("{kind:?}") };
                let mut cells: Vec<u8> = scene.iter().map(|&(_, c)| c).collect();
                cells.dedup();
                assert_eq!(cells.len(), scene.len(), "two shapes share a cell");
                assert!(cells.iter().all(|&c| c < SCENE_CELLS));
                let n = scene.iter().filter(|(s, _)| s == target).count();
                assert!(n >= 2 && n < scene.len(), "{n} targets in {scene:?}");
                assert!(scene.iter().all(|(s, _)| shapes_for(level).contains(s)));
                let p = Problem { kind: kind.clone(), prompt: "" };
                assert_eq!(p.expected(), n.to_string());
            }
            for kind in dealt(level, Activity::ShapePattern, 100) {
                let Kind::ShapePattern { cycle, shown } = &kind else { panic!("{kind:?}") };
                assert!(*shown as usize > cycle.len() && *shown <= 7, "{shown} shown of a {}-cycle", cycle.len());
                let has = |s: Shape| cycle.contains(&s);
                assert!(!(has(Shape::Square) && has(Shape::Rectangle)));
                assert!(cycle.iter().all(|s| matches!(s, Shape::Circle | Shape::Triangle | Shape::Square)));
            }
        }
        let p = Problem { kind: Kind::ShapePattern { cycle: vec![Shape::Circle, Shape::Square], shown: 5 }, prompt: "" };
        assert_eq!(p.expected(), "SQUARE");
        assert_eq!(Problem { kind: Kind::ShapeSides { shape: Shape::Hexagon, corners: true }, prompt: "" }.expected(), "6");
    }

    #[test]
    fn tick_box_questions_hold_their_answer_once() {
        for level in 1..=MAX_LEVEL {
            for act in [Activity::NameShape, Activity::FindShape] {
                for kind in dealt(level, act, 200) {
                    let p = Problem { kind: kind.clone(), prompt: "" };
                    let (Kind::NameShape { options, .. } | Kind::FindShape { options, .. }) = &kind else {
                        panic!("{kind:?}")
                    };
                    let right = p.choice_answer().expect("a tick-box question has a right box");
                    assert_eq!(options[right].name(), p.expected());
                    for i in 0..3 {
                        for j in i + 1..3 {
                            assert_ne!(options[i], options[j], "two boxes say the same: {options:?}");
                        }
                    }
                    if level <= 2 {
                        let has = |s| options.contains(&s);
                        assert!(!(has(Shape::Square) && has(Shape::Rectangle)), "{options:?} at level {level}");
                    }
                }
            }
        }
        // The right box moves around.
        let spots: std::collections::HashSet<usize> = dealt(3, Activity::NameShape, 60).iter()
            .filter_map(|k| Problem { kind: k.clone(), prompt: "" }.choice_answer())
            .collect();
        assert_eq!(spots.len(), 3);
        assert_eq!(Problem { kind: Kind::Equation { a: 1, op: Op::Add, b: 1 }, prompt: "" }.choice_answer(), None);
    }

    #[test]
    fn quick_sums_offer_the_answer_once_among_near_misses() {
        for level in 1..=MAX_LEVEL {
            for kind in dealt(level, Activity::QuickSums, 300) {
                let p = Problem { kind: kind.clone(), prompt: "" };
                let Kind::QuickSum { a, op, b, options } = kind else { panic!() };
                let answer: u32 = p.expected().parse().unwrap();
                assert_eq!(options[p.choice_answer().unwrap()], answer);
                assert_eq!(options.iter().filter(|&&o| o == answer).count(), 1, "{options:?}");
                assert!(options[0] != options[1] && options[1] != options[2] && options[0] != options[2]);
                match op {
                    Op::Sub => assert!(b < a, "{a} - {b}"),
                    Op::Div => assert!(a % b == 0 && b > 0, "{a} / {b}"),
                    _ => {}
                }
                if level == 1 {
                    assert!(op == Op::Add && answer <= 5, "{a} {op:?} {b}");
                }
                if level <= 3 {
                    assert!(!matches!(op, Op::Mul | Op::Div), "times wait for level 4");
                }
            }
        }
    }

    fn race_key(q: &Problem) -> String {
        match q.kind {
            Kind::QuickSum { a, op: op @ (Op::Add | Op::Mul), b, .. } =>
                format!("{}{}{}", a.min(b), op.glyph(), a.max(b)),
            Kind::QuickSum { a, op, b, .. } => format!("{a}{}{b}", op.glyph()),
            Kind::FindShape { target, .. } | Kind::NameShape { shape: target, .. } =>
                target.name().to_string(),
            _ => panic!("unexpected race question"),
        }
    }

    #[test]
    fn race_never_repeats_a_fact_or_shape_even_with_different_choices() {
        for level in 1..=MAX_LEVEL {
            let mut rng = Rng::new(7);
            for _ in 0..256 {
                let qs = race(level, &mut rng, &[]);
                let mut seen = Vec::new();
                for q in &qs {
                    let key = race_key(q);
                    assert!(!seen.contains(&key), "level {level} repeated {key}");
                    seen.push(key);
                }
            }
        }
    }

    #[test]
    fn replay_keeps_recent_questions_out_of_the_opening_half() {
        for level in 1..=MAX_LEVEL {
            let mut rng = Rng::new(7);
            let mut previous = race(level, &mut rng, &[]);
            for _ in 0..32 {
                let qs = race(level, &mut rng, &previous);
                assert_eq!(qs.len(), 10);
                if level > 1 {
                    for q in qs.iter().filter(|q| matches!(q.kind, Kind::QuickSum { .. })) {
                        assert!(!previous.iter().any(|old| race_key(old) == race_key(q)));
                    }
                }
                for q in &qs[..5] {
                    assert!(!previous[5..].iter().any(|old| race_key(old) == race_key(q)));
                }
                previous = qs;
            }
        }
    }

    #[test]
    fn a_race_is_ten_tick_boxes_at_the_level() {
        for level in 1..=MAX_LEVEL {
            let mut rng = Rng::new(level as u32);
            let qs = race(level, &mut rng, &[]);
            assert_eq!(qs.len(), RACE_LEN);
            assert!(qs.iter().all(|q| q.choice_answer().is_some()), "every race question is marked here");
            let shapes = qs.iter().filter(|q| matches!(q.kind, Kind::NameShape { .. } | Kind::FindShape { .. })).count();
            assert_eq!(shapes, match level { 1 => 4, 2 => 3, 3 | 4 => 2, _ => 1 });
            if level == 1 {
                assert!(!qs.iter().any(|q| matches!(q.kind, Kind::NameShape { .. })), "no reading before level 2");
            }
        }
    }

    #[test]
    fn a_shape_page_says_its_own_question() {
        let mut rng = Rng::new(4);
        for rot in 0..12 {
            let set = generate_set(3, Topic::Shapes, rot, &mut rng, &[]);
            assert_eq!(set.items.len(), 1);
            assert_eq!(set.prompt, set.items[0].prompt);
            if let Kind::CountShapes { target, .. } = set.items[0].kind {
                assert!(set.prompt.contains(&target.name()[..4]), "{} for {target:?}", set.prompt);
            }
        }
    }

    #[test]
    fn briefs_carry_the_expected_answer_for_the_tutor() {
        let mut rng = Rng::new(9);
        for level in 1..=4 {
            for rot in 0..8 {
                let p = generate(level, Topic::Mix, rot, &mut rng);
                assert!(
                    p.brief().contains(&p.expected()),
                    "brief must tell the tutor the correct answer: {}",
                    p.brief()
                );
            }
        }
    }

    #[test]
    fn level_six_is_a_real_rung() {
        assert_eq!(MAX_LEVEL, 6);
        let mut l = Ladder::new(5);
        for _ in 0..3 {
            l.record(true);
        }
        assert_eq!(l.level, 6, "three right at level 5 climb to 6");
        assert_eq!(Ladder::new(9).level, 6, "levels clamp at 6");
    }

    #[test]
    fn every_topic_deals_at_level_six() {
        let mut rng = Rng::new(17);
        for topic in [Topic::Mix, Topic::Math, Topic::Writing, Topic::Numbers, Topic::Shapes] {
            for rot in 0..30 {
                let set = generate_set(6, topic, rot, &mut rng, &[]);
                assert!(!set.items.is_empty());
            }
        }
        for act in math_skills() {
            for rot in 0..5 {
                assert!(!generate_set(6, Topic::Skill(act), rot, &mut rng, &[]).items.is_empty());
            }
        }
    }

    #[test]
    fn level_six_story_draws_from_the_level_five_book() {
        let mut rng = Rng::new(5);
        for _ in 0..50 {
            let Kind::Story { text, .. } = problem_for(Activity::Story, 6, &mut rng).kind else { panic!("not a story") };
            assert!(STORIES.iter().any(|&(l, t, _)| l == 5 && t == text));
        }
    }

    #[test]
    fn take_from_ten_always_crosses_the_ten() {
        for level in 1..=MAX_LEVEL {
            for kind in dealt(level, Activity::TakeFromTen, 200) {
                let Kind::TakeFromTen { a, b, faded } = kind else { panic!("{kind:?}") };
                assert!((11..=18).contains(&a) && (6..=9).contains(&b), "{a} - {b}");
                assert!(b > a - 10, "{a} - {b}: the ones alone can pay");
                assert!(!faded, "nothing fades unless earned");
                let p = Problem { kind, prompt: "" };
                assert_eq!(p.expected(), (a - b).to_string());
            }
        }
    }

    #[test]
    fn doubles_are_plain_to_five_then_near_doubles_to_nine_and_ten() {
        for level in 1..=MAX_LEVEL {
            for kind in dealt(level, Activity::Doubles, 200) {
                let Kind::Doubles { a, b, .. } = kind else { panic!("{kind:?}") };
                if level <= 2 {
                    assert!(a == b && (1..=5).contains(&a), "level {level}: {a} + {b}");
                } else {
                    assert_eq!(a.abs_diff(b), 1, "level {level}: {a} + {b} is not a near double");
                    assert!(a.min(b) >= 3 && a.max(b) <= 10, "{a} + {b}");
                }
                assert_eq!(Problem { kind, prompt: "" }.expected(), (a + b).to_string());
            }
        }
    }

    #[test]
    fn adding_or_taking_nine_stays_in_two_digits() {
        let mut ops = (0, 0);
        for level in 1..=MAX_LEVEL {
            for kind in dealt(level, Activity::AddNine, 200) {
                let Kind::Nine { a, op, .. } = kind else { panic!("{kind:?}") };
                let answer = match op {
                    Op::Add => {
                        ops.0 += 1;
                        assert!((11..=89).contains(&a));
                        a + 9
                    }
                    Op::Sub => {
                        ops.1 += 1;
                        assert!((19..=99).contains(&a));
                        a - 9
                    }
                    _ => panic!("{op:?}"),
                };
                assert!((10..=98).contains(&answer));
                assert_eq!(Problem { kind, prompt: "" }.expected(), answer.to_string());
            }
        }
        assert!(ops.0 > 100 && ops.1 > 100, "both adding and taking away deal");
    }

    #[test]
    fn a_strategy_deals_faded_only_when_earned_and_plain_doubles_never() {
        let mut rng = Rng::new(3);
        for (act, key) in [(Activity::TakeFromTen, "take_ten"), (Activity::Doubles, "near_double"), (Activity::AddNine, "nine")] {
            for _ in 0..20 {
                let printed = deal(act, 4, &mut rng, &["other"]);
                assert!(!printed.is_faded() && printed.strategy() == Some(key));
                let faded = deal(act, 4, &mut rng, &[key]);
                assert!(faded.is_faded() && faded.blank_count() == 2);
            }
            assert!(STRATEGIES.contains(&key));
        }
        for _ in 0..20 {
            let p = deal(Activity::Doubles, 2, &mut rng, STRATEGIES);
            assert!(!p.is_faded() && p.strategy().is_none(), "a plain double has no step to fade");
        }
    }

    #[test]
    fn each_strategy_brief_carries_its_hint() {
        let cases = [
            (Kind::TakeFromTen { a: 13, b: 8, faded: false }, "Take it from the ten"),
            (Kind::Doubles { a: 4, b: 4, faded: false }, "Two the same"),
            (Kind::Doubles { a: 6, b: 7, faded: true }, "Find the double"),
            (Kind::Nine { a: 34, op: Op::Add, faded: false }, "Add ten, then take one back"),
            (Kind::Nine { a: 52, op: Op::Sub, faded: false }, "Take ten, then add one back"),
        ];
        for (kind, hint) in cases {
            let p = Problem { kind, prompt: "" };
            let brief = p.brief();
            assert!(brief.contains(hint), "{brief}");
            assert!(brief.contains(&format!("correct answer {}", p.expected())), "{brief}");
        }
    }

    #[test]
    fn the_strategies_rotate_at_their_levels() {
        let has = |level, topic, act| rotation(level, topic).contains(&act);
        for topic in [Topic::Math, Topic::Mix] {
            assert!(has(2, topic, Activity::Doubles));
            assert!(has(3, topic, Activity::TakeFromTen) && has(3, topic, Activity::Doubles));
            assert!(has(4, topic, Activity::TakeFromTen) && has(4, topic, Activity::Doubles) && has(4, topic, Activity::AddNine));
            assert!(has(5, topic, Activity::AddNine));
            assert!(!has(1, topic, Activity::Doubles) && !has(2, topic, Activity::AddNine));
            assert!((2..=4).all(|l| has(l, topic, Activity::CountSmart)) && !has(5, topic, Activity::CountSmart));
        }
        assert_eq!(skill_place(Activity::TakeFromTen).map(|(page, _)| page), Some(0), "SMART STRATEGIES is on page 1");
    }

    #[test]
    fn times_by_parts_breaks_three_four_six_then_six_to_nine() {
        let mut seen = std::collections::BTreeSet::new();
        for level in 1..=MAX_LEVEL {
            for kind in dealt(level, Activity::TimesParts, 300) {
                let Kind::SplitArray { rows, cols, faded } = kind else { panic!("{kind:?}") };
                let tables: &[u32] = if level <= 5 { &[3, 4, 6] } else { &[6, 7, 8, 9] };
                assert!(tables.contains(&rows), "level {level}: the {rows}s");
                assert!((2..=9).contains(&cols) && !faded);
                if level == MAX_LEVEL {
                    seen.insert(rows);
                }
                let (first, second, take) = split_of(rows);
                let parts = if take { first - second } else { first + second };
                assert_eq!(parts, rows, "the {rows}s break into {first} and {second}");
                assert!([1, 2, 4, 5, 10].contains(&first) && [1, 2, 4].contains(&second), "parts are known facts");
                let p = Problem { kind, prompt: "" };
                assert_eq!(p.expected(), (rows * cols).to_string());
                assert!(STRATEGIES.contains(&p.strategy().unwrap()));
                assert!(p.brief().contains("If a hint is needed"), "{}", p.brief());
            }
        }
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), vec![6, 7, 8, 9]);
    }

    #[test]
    fn each_table_fades_on_its_own() {
        let mut rng = Rng::new(9);
        for _ in 0..100 {
            let p = deal(Activity::TimesParts, 6, &mut rng, &["parts_7"]);
            let Kind::SplitArray { rows, faded, .. } = p.kind else { panic!() };
            assert_eq!(faded, rows == 7, "only the 7s were earned");
            assert_eq!(p.blank_count(), if faded { 3 } else { 1 });
        }
    }

    #[test]
    fn times_as_many_asks_one_step_then_two_and_fades_only_the_two_step() {
        let mut asks = std::collections::BTreeSet::new();
        for level in 1..=MAX_LEVEL {
            for kind in dealt(level, Activity::TimesAsMany, 200) {
                let Kind::UnitBars { units, value, ask, names, thing, faded } = kind else { panic!("{kind:?}") };
                assert!((2..=5).contains(&units) && (2..=10).contains(&value));
                assert_ne!(names[0], names[1], "two different children");
                assert!(!faded);
                let two = matches!(ask, UnitAsk::Total | UnitAsk::More);
                assert_eq!(two, level >= 6, "level {level}: {ask:?}");
                asks.insert(format!("{ask:?}"));
                let p = Problem { kind, prompt: "" };
                let want = match ask {
                    UnitAsk::Whole => units * value,
                    UnitAsk::Unit => value,
                    UnitAsk::Total => units * value + value,
                    UnitAsk::More => units * value - value,
                };
                assert_eq!(p.expected(), want.to_string());
                assert_eq!(p.strategy().is_some(), two);
                let text = unit_sentence(units, value, ask, names, thing);
                let given = if ask == UnitAsk::Whole { value } else { units * value };
                assert!(text.contains(&format!("{given} {thing}")) && text.ends_with('?'), "{text}");
                assert!(p.brief().contains("Find one unit first"));
            }
        }
        assert_eq!(asks.len(), 4, "every ask is dealt");
        let mut rng = Rng::new(4);
        for _ in 0..40 {
            assert!(deal(Activity::TimesAsMany, 6, &mut rng, &["unit_bars"]).is_faded());
            assert!(!deal(Activity::TimesAsMany, 5, &mut rng, &["unit_bars"]).is_faded(), "one step has no step to fade");
        }
    }

    #[test]
    fn name_the_fraction_ticks_its_own_denominator() {
        for level in 1..=MAX_LEVEL {
            for kind in dealt(level, Activity::NameFraction, 100) {
                let Kind::NameFraction { parts, options, .. } = kind else { panic!("{kind:?}") };
                let mut sorted = options;
                sorted.sort();
                assert_eq!(sorted, [2, 3, 4]);
                let p = Problem { kind, prompt: "" };
                assert_eq!(options[p.choice_answer().unwrap()], parts);
                assert_eq!(p.expected(), format!("1/{parts}"));
                assert!(p.choice_hint().contains("equal parts"));
            }
        }
    }

    #[test]
    fn part_of_a_number_shares_evenly_and_goes_past_one_part_at_level_six() {
        for level in 1..=MAX_LEVEL {
            for kind in dealt(level, Activity::FractionOf, 200) {
                let Kind::FractionOf { num, den, whole } = kind else { panic!("{kind:?}") };
                assert_eq!(whole % den, 0, "{num}/{den} of {whole}");
                assert!(whole / den >= 2 && whole <= 30);
                if level >= 6 {
                    assert!(num >= 2 && num < den, "level 6 deals {num}/{den}");
                    assert!((2..=num).all(|d| num % d != 0 || den % d != 0), "{num}/{den} is not in lowest terms");
                } else {
                    assert!(num == 1 && (2..=4).contains(&den));
                }
                assert_eq!(Problem { kind, prompt: "" }.expected(), (whole / den * num).to_string());
            }
        }
    }

    #[test]
    fn count_smart_rings_fives_then_drops_rings_then_counts_the_gaps() {
        for level in 1..=MAX_LEVEL {
            for kind in dealt(level, Activity::CountSmart, 200) {
                let Kind::SmartCount { full, extra, ringed, gaps } = kind else { panic!("{kind:?}") };
                assert_eq!(ringed, level <= 2, "rings only to level 2");
                if level <= 3 {
                    assert!(gaps == 0 && (1..=4).contains(&extra) && (2..=4).contains(&full));
                    assert!(level > 2 || full <= 3);
                } else {
                    assert!(extra == 0 && [4, 6, 8].contains(&full), "level {level}: full ten-frames");
                    assert!((1..=4).contains(&gaps.count_ones()) && gaps >> (full * 5) == 0, "{gaps:b}");
                }
                let p = Problem { kind, prompt: "" };
                let n: u32 = p.expected().parse().unwrap();
                assert_eq!(n, full * 5 + extra - gaps.count_ones());
                assert!((11..=39).contains(&n));
                assert!(p.brief().contains("count the empty spots"));
            }
        }
    }

    /// The cells that are a sum of two others, by plain triple loop: an
    /// independent check of `hunt_sums`.
    fn sums_by_hand(c: &[u32]) -> Vec<usize> {
        let mut out = Vec::new();
        for k in 0..c.len() {
            let mut hit = false;
            for i in 0..c.len() {
                for j in 0..c.len() {
                    hit |= i != j && i != k && j != k && c[i] + c[j] == c[k];
                }
            }
            if hit {
                out.push(k);
            }
        }
        out
    }

    #[test]
    fn every_sum_hunt_grid_has_exactly_one_sum() {
        for level in 1..=MAX_LEVEL {
            let mut rng = Rng::new(100 + level as u32);
            let (sizes, top): (std::ops::RangeInclusive<usize>, u32) = match level {
                1 => (4..=4, 10),
                2 | 3 => (6..=6, 20),
                _ => (6..=9, 100),
            };
            // Level 1's grids are few: deal enough to meet nearly all of them.
            for _ in 0..if level == 1 { 2000 } else { 300 } {
                let p = sum_hunt(level, &mut rng);
                let Kind::SumHunt { cells } = &p.kind else { panic!() };
                assert!(sizes.contains(&cells.len()), "level {level}: {cells:?}");
                assert!(cells.iter().all(|&n| (1..=top).contains(&n)), "level {level}: {cells:?}");
                let mut sorted = cells.clone();
                sorted.sort();
                sorted.dedup();
                assert_eq!(sorted.len(), cells.len(), "no number twice: {cells:?}");
                let sums = sums_by_hand(cells);
                assert_eq!(sums.len(), 1, "level {level}: {cells:?} has sums at {sums:?}");
                assert_eq!(p.choice_answer(), Some(sums[0]));
                assert_eq!(p.choice_count(), cells.len());
            }
            assert_eq!(sums_by_hand(&hunt_fallback(level)).len(), 1, "level {level}'s fallback grid");
        }
    }

    #[test]
    fn a_hunt_race_is_ten_grids_without_a_repeated_answer() {
        for level in 1..=MAX_LEVEL {
            let qs = hunt_race(level, &mut Rng::new(7));
            assert_eq!(qs.len(), RACE_LEN);
            let mut answers: Vec<String> = qs.iter().map(|q| q.expected()).collect();
            answers.sort();
            answers.dedup();
            assert!(answers.len() >= if level == 1 { 5 } else { RACE_LEN }, "level {level}: {answers:?}");
        }
    }
}
