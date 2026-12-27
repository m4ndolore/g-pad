# Learn mode: fact strategies, break-apart times, unit bars, fractions

## The ask

Expand Kids mode's math with more of Singapore Math and with the fact
strategies Greg Tang teaches.

Learn already has the Singapore pictorial toolbox (`docs/learn-mode.md`):
number bonds and chains, part-whole and comparison bar models, make-ten,
adding by making ten, number lines, place value, arrays, equal groups, and
the 2, 3, 4, 5, and 10 tables. What it lacks is the *strategy* layer: how a
child who knows the bonds to ten gets every other fact without counting.
That layer is where Singapore's Primary 1 to 3 and Tang's method agree.

## Decisions

Made with the grown-up on 2026-12-22:

1. **All eight additions are in scope** (listed below), built as separate
   PRs in the order at the end.
2. **Printed, then fade.** A strategy first appears with every step printed
   and only the answer blank (as ADD BY MAKING TEN works today). Once that
   child has answered three printed ones right, the middle step becomes a
   blank too (R6). The count is kept per player per strategy in the players
   file; the level only decides which strategies are dealt. Whether a
   problem is faded is fixed when it is dealt (`faded: bool` on the kind).
   A faded drawing returns its boxes in order, answer last, and the page
   loop adds them all to `HitMap::blanks` (R1): DONE wants ink in every
   blank, only the last is graded, and grading does not change. After
   ALMOST or NO the page redraws as today, and the child writes the step
   again (R3).
3. **A sixth level.** Level 5 stays as it is. Level 6 holds the 6, 7, 8,
   and 9 tables, the faded break-apart facts, and the two-step bar models.
   `MAX_LEVEL` goes to 6. The LEVEL row and the players file clamp follow
   the constant; `rotation()`, `times_table()`, Story's pool, and four test
   loops hard-code level 5 and get explicit level 6 arms (findings 3, 4).

Made here, to undo if wrong:

4. **Tang's methods, our own names and pictures.** Teaching methods are
   free to use. His product and puzzle names (Kakooma, NumTanga, and the
   titles of his books) and his book art are not. Every label below is
   named for what the child does, the rule the skills page already follows.
5. **Fractions are named by ticking, not writing.** A handwritten `1/4` is
   a hard read for the oracle and a hard write at six. NAME THE FRACTION is
   three tick boxes marked on the tablet, like NAME THE SHAPE. A fraction
   *of a number* (`1/3 of 12`) has a whole-number answer and is written.

## The eight additions

"Faded" below is what changes once the child has earned it (decision 2).
The strategy hint goes into the kind's `brief()`, which the oracle turns
into the adult line after a wrong answer; it names the move, never the
answer. Every new generator clamps the level into its own range, so the
skills latch can deal it at any level (O6).

### 1. TAKE FROM TEN (`Kind::TakeFromTen { a, b }`)

`13 − 8 = ☐`. Under the 13, a bond splits it into 10 and 3. Beside it,
`10 − 8 = 2` and `2 + 3 = ☐`. The subtraction partner of BridgeTen.

- Dealt from level 3. `a` in 11..=18, `b` in 6..=9, `b > a − 10` so the
  ones alone cannot pay (else the strategy is pointless).
- Faded: the `10 − b` result is blank as well.
- Hint: "Take it from the ten, then add what is left."

### 2. DOUBLES (`Kind::NearDouble { a, b }`)

`6 + 7 = ☐`, printed as `6 + 6 + 1`. A pair of equal ten-frame rows sits
above, the extra dot ringed.

- Level 2: plain doubles to `5 + 5`, drawn as two equal rows. Never
  faded. Hint: "Two the same: count one row, then double it."
- From level 3: near doubles to `9 + 10`, the `6 + 6 = 12` step printed.
  Faded: that step blank. Hint: "Find the double, then add one more."

### 3. ADD OR TAKE 9 (`Kind::Nine { a, op }`)

`34 + 9 = ☐`, printed as `34 + 10 − 1`; `52 − 9` as `52 − 10 + 1`. A
number line under it shows one +10 (or −10) arc and a one-step arc back
(O7: a hundred-chart strip breaks at row ends).

- Dealt from level 4, `a` in 11..=89 (at least 10 for taking away).
- Faded: the `34 + 10` (or `52 − 10`) result blank.
- Hint: adding, "Add ten, then take one back"; taking away, "Take ten,
  then add one back."

### 4. TIMES BY PARTS (`Kind::SplitArray { rows, cols, split }`)

Tang's break-apart facts, drawn as a dot array cut by a dashed line into two
smaller arrays the child already knows:

| Table | Break | Picture |
|---|---|---|
| 3 | 2s + one more group | 2 rows, then 1 |
| 4 | double the 2s | 2 rows, then 2 |
| 6 | 5s + one more group | 5 rows, then 1 |
| 7 | 5s + 2s | 5 rows, then 2 |
| 8 | double, double, double | 4 rows, then 4 |
| 9 | 10s − one group | 10 rows, the last crossed out |

Each part is labeled with its fact (`5 x 7 = 35`, `1 x 7 = 7`), then
`35 + 7 = ☐`.

- Level 5: the 3s, 4s, and 6s. Level 6: the 6, 7, 8, and 9 tables.
- Printed until earned, per table family; faded, the two part products
  are blank.
- TIMES FACTS, MISSING NUMBER, and DIVIDE add the 6 to 9 tables at level 6,
  in the same PR as TIMES BY PARTS, so the bare facts never arrive before
  the strategy.
- Hint: per table, from the Break column ("Five sixes and one more six.").

### 5. TIMES AS MANY (`Kind::UnitBars { units, value, ask }`)

Singapore's unit bar model for multiplication and division. "Ben has 3
times as many stickers as Ana. Ana has 4." One bar of one unit over a bar
of three equal units, the unit labeled 4, the whole bracketed with ☐.

- Level 5: one step. Find the whole (`units x value`) or the unit
  (`whole ÷ units`). `units` 2..=5, `value` 2..=10.
- Level 6: two steps. Find the total of both bars, or how many more.
  Faded: the unit's value is a blank above the bar.
- The sentence is generated from a fixed list of names and things, the way
  Story is taken from a fixed list: no oracle-written text.
- Hint: "Find one unit first."

### 6. FRACTIONS (`Kind::NameFraction`, `Kind::FractionOf`)

- Level 4, NAME THE FRACTION: a bar or circle in 2, 3, or 4 equal parts,
  one shaded. Three tick boxes (`1/2`, `1/3`, `1/4`), marked on the tablet.
  The tick-box path NAME THE SHAPE uses.
- Level 5, PART OF A NUMBER: `1/3 of 12 = ☐`, the bar of 12 cut into 3
  equal parts, one shaded, each part bracketed blank-free.
- Level 6: non-unit fractions, `2/3 of 12`, the parts unlabeled.
- Hint: "Share it into equal parts first."

### 7. COUNT SMART (`Kind::SmartCount { layout }`)

Dots arranged so grouping beats counting by ones: rows of five, pairs, a
full ten-frame with gaps. The child writes how many.

- Level 2: full rows of five and a few extra, groups ringed.
- Level 3: no rings; the child finds the groups.
- Level 4: a full block with a few dots missing, so the fast count is the
  whole minus the gaps.
- Hint: "Look for fives and tens, or count the empty spots."
- Layouts are generated, never copied from a book.

### 8. SUM HUNT (a GAMES entry)

A grid of numbers. Exactly one of them is the sum of two others; the
child ticks it. Ten rounds against the clock, marked on the tablet. It is a
`Race` with a kind (R2): the same clock, header, stars, and finish line;
both tick paths bound the index by the question's box count instead of 3;
the players file keeps a separate best time (`NAME.hunt_ms`), shown on the
leaderboard. SUM HUNT takes TROPHIES' box under GAMES, and TROPHIES moves
to the end of the PLAYER row (R7).

- Grid size and range by level (R4): 4 numbers to 10 at level 1, 6 to 20
  at levels 2 and 3, 6 to 9 numbers to 100 from level 4.
- Built backward: pick two addends and their sum, then add distractors
  that make no second sum. Bounded retries, then a fixed fallback grid per
  level. A test enumerates level 1 grids for exactly one answer.
- Like the race, it moves neither the ladder nor the session score.
- A wrong tick says TRY AGAIN with no hint, as the race does today.

## Where they rotate

| Level | Added to the Math and Mix rotations |
|---|---|
| 2 | Doubles, Count smart |
| 3 | Take from ten, Near doubles, Count smart |
| 4 | Take from ten, Near doubles, Add or take 9, Name the fraction, Count smart (gaps) |
| 5 | Add or take 9, Times by parts (3, 4, 6), Times as many, Part of a number |
| 6 | Times by parts (6 to 9), Times facts to 9, Missing number to 9, Divide to 9, Times as many (two steps), Part of a number (non-unit), Bar, Compare bars, Column sums with regrouping, Story |

Printed or faded is the child's own (decision 2), not the row's. Level 6
Story draws from the level 5 problems (`clamp(2, 5)`) until Ray's has
harder ones tagged; without that clamp the level 6 pool is empty and
`pool.len() - 1` underflows (finding 3).

## The skills page

A sixth strand, **SMART STRATEGIES**: TAKE FROM TEN, DOUBLES, ADD OR TAKE 9,
TIMES BY PARTS, COUNT SMART. TIMES AS MANY joins STORIES & BAR MODELS.
NAME THE FRACTION and PART OF A NUMBER form a seventh strand, **FRACTIONS**.

Today's page is full (31 boxes end at y≈1640, the footer starts at 1683),
so the skills picker becomes two pages (R5). Page 1: COUNTING & NUMBERS,
ADDING & TAKING AWAY, SMART STRATEGIES. Page 2: STORIES & BAR MODELS,
TIMES & SHARING, FRACTIONS, SHAPES. A MORE box flips between them; MATH
SKILLS opens page 1.

## The oracle brief

Each new kind gets a `brief()` line saying what is printed, what the
blank holds, and the strategy hint. Faded middle blanks are never sent.
`ink_png` sends every stroke whose bbox meets the answer's margin
(`src/ink.rs:369-373`), so a scaffold blank sits on a different row from
the answer, at least 120 px clear of its box (O5).

## Tests

Per kind, in `problems.rs`, the way the existing kinds are tested:

- The generator stays in its level's range over 200 deals.
- `expected()` agrees with the arithmetic the page prints.
- Take from ten never deals a subtraction the ones can pay alone.
- Sum Hunt never deals a grid with zero or two answers.
- Sum Hunt's level 1 grids, enumerated, each have exactly one answer;
  generation at every level ends within its retry bound.
- Level 6 clamps, round-trips through the players file, shows in the LEVEL
  row, and deals level 6 (not level 5) rotations; Story at level 6 deals.
- Every new skill deals at levels 1 and 6 through the skills latch.
- Fade counts: three printed rights flip a strategy to faded for that
  player only, and survive a save and load.
- Race: a tick on box 4 or later counts in Sum Hunt; Speed Race tests stay
  green; `hunt_ms` round-trips.

Per page, in `sheet.rs`: every kind draws inside the page with its blanks
in order, the answer last; a stroke written in a scaffold blank is outside
the answer's 30 px crop; every skills box (both pages) and the LEVEL row
sit above the footer. The tests that equate blank count with problem count
count blanks per kind instead. `--learn-sheets` renders every new kind
printed and faded at each level it deals at, plus both skills pages and the
menu; each is looked at before its PR.

## Order of work

Each step is its own PR, tested, rendered, and deployed to the rM2:

1. Level 6 (rotations, Story clamp, tests) and the two skills pages (R5).
   Level 6 reuses level 5 content until step 3.
2. The multi-blank drawing (R1) and the per-player fade counts (R6), with
   their first users: take from ten, doubles and near doubles, add or take
   9, and the SMART STRATEGIES strand. (Moved from step 1 during the build:
   without a fading kind they would ship as unused code.)
3. Times by parts, with the 6 to 9 tables in TIMES FACTS, MISSING NUMBER,
   and DIVIDE.
4. Times as many and the fractions.
5. Count smart.
6. Sum Hunt: the race kind, the box-count bound, `hunt_ms`, and the menu
   move (R2, R4, R7).

## Eng review (2026-12-22)

Target: this document, at 7e74cea. Scope Challenge: 6 files touched
(`problems.rs`, `sheet.rs`, `mod.rs`, `players.rs`, `main.rs`,
`docs/learn-mode.md`), at most one new type (Sum Hunt); complexity gate not
tripped. Scope accepted as-is.

### Findings

1. [CRITICAL] (confidence: 9/10) `src/learn/sheet.rs:194-238`: every draw
   function returns one `BBox` and the loop pushes one blank per problem
   (`blanks.push(blank);`). A faded middle step needs the drawing to
   declare more than one blank. Decision R1.
2. [CRITICAL] (confidence: 9/10) `src/learn/mod.rs:607` and `:343`: both
   tick paths refuse `if i >= 3 { return None; }`. Sum Hunt's 6 to 9 numbers
   cannot be ticked through either. Decision R2.
3. [CRITICAL] (confidence: 9/10) `src/learn/problems.rs:1248-1250`:
   `let rung = level.clamp(2, MAX_LEVEL);` then `pool.len() as u32 - 1`. At
   level 6 the pool is empty and the subtraction underflows. The plan
   already says level 6 Story draws from level 5; the clamp to 5 and a test
   are required work, no decision.
4. [INFORMATIONAL] (confidence: 8/10) `src/learn/problems.rs:887-905,
   1469-1475`, tests at `:1685, :1700, :1710, :1984`: the `_` arms of
   `rotation()` and `times_table()` and four `1..=5` test loops. Level 6
   would silently deal level 5. Required work: explicit level 6 arms, tests
   over `1..=MAX_LEVEL`.
5. [INFORMATIONAL] (confidence: 7/10) `src/main.rs:2643-2672` (prior
   learning gpad-grades-last-blank-only): ALMOST and NO redraw the whole
   sheet, wiping the child's middle-step ink. Decision R3.
6. [INFORMATIONAL] (confidence: 6/10) `src/learn/sheet.rs:1072`: the skills
   grid grows from 10 to about 14 rows and 7 headings. Medium confidence,
   verify with a render. Required work: a test that every skills box sits
   above the footer, and the four-column fallback the plan names.

### Decision ledger

#### R1: How a drawing declares a faded middle blank
Finding: 1, CRITICAL, 9/10, `src/learn/sheet.rs:194-238`, native review.
Plan baseline: decision 2, "printed, then fade", approved 2026-12-22; mechanism unspecified.
Runtime evidence: each `draw_*` returns one `BBox`; `HitMap.answer = blanks.last()`; DONE checks every entry of `blanks` (`src/main.rs:2251-2252`).
Comparison grid:
| Choice | Current | A | B |
|---|---|---|---|
| R1 mechanism | one box per drawing | fading kinds' draw fns return `Vec<BBox>`, answer last; loop extends `blanks` | new `HitMap.steps` list beside `blanks` |
| R2, R3 | pending | pending | pending |
Question D1: Faded steps need a page to have more than one blank per problem. Recommendation: A because `blanks` already means "every box DONE wants, last one graded", so nothing downstream changes.
Header: Fade blanks
Options:
A) Return a list (recommended)
Fading kinds' draw functions return their boxes in order, answer last; the page loop extends `blanks`. No change to DONE or grading. ~1 hour of CC work, low risk.
B) Separate steps list
A new `HitMap.steps` field; DONE and redraw code learn about it. More code, two lists to keep in step.
State: approved
Actual answer: A, D1, 2026-12-22
Accepted scope: fading kinds' draw functions return their boxes in order, answer last; the page loop extends `blanks`; DONE and grading unchanged; a sheet test asserts the answer is the last blank.
History: none

#### R2: Sum Hunt's tick boxes and page
Finding: 2, CRITICAL, 9/10, `src/learn/mod.rs:343, :607`, native review.
Plan baseline: section 8, "the Speed Race's machinery", approved 2026-12-22.
Runtime evidence: `race_answer` and `answer_choice` refuse index 3 and up; `Roster` keeps one `best_race_ms` (`src/learn/players.rs:30`).
Comparison grid:
| Choice | Current | A | B |
|---|---|---|---|
| R2 structure | n/a | `Race` gains a kind (Speed, SumHunt); cap becomes the question's option count; players file gains `hunt_ms` | separate `Page::SumHunt` with its own tick, clock and record code |
| R1, R3 | pending | pending | pending |
Question D2: Sum Hunt cannot reuse the race as-is because ticks past the third box are dropped. Recommendation: A because the clock, stars, finish line and record code are shared, and one race path is easier to keep right than two.
Header: Sum Hunt
Options:
A) Race with a kind (recommended)
`Race` gets a kind field; the 3-box cap becomes the question's option count in both tick paths; a separate best time per kind. ~2 hours CC, touches race code that Speed Race also uses, so its tests must stay green.
B) Its own page
`Page::SumHunt` duplicates the clock, stars and finish line. Speed Race untouched; about 150 more lines to maintain.
State: approved
Actual answer: A, D2, 2026-12-22
Accepted scope: `Race` gains a kind (Speed, SumHunt); both tick paths bound the index by the question's option count instead of 3; players file gains a per-kind best time (`hunt_ms`); Speed Race tests stay green.
History: none

#### R3: A wrong answer on a faded page
Finding: 5, INFORMATIONAL, 7/10, `src/main.rs:2643-2672`, native review.
Plan baseline: not addressed.
Runtime evidence: ALMOST and NO clear the page and redraw it; worksheet pages lose every answer the same way today.
Comparison grid:
| Choice | Current | A | B |
|---|---|---|---|
| R3 middle-step ink after ALMOST/NO | wiped with the page | wiped, child writes the step again | kept; only the answer box is cleared |
| R1, R2 | pending | pending | pending |
Question D3: After a wrong answer the page redraws, so the child's middle step is erased too. Recommendation: A because it matches every worksheet page today and redoing the step is practice of the strategy itself.
Header: Wrong answer
Options:
A) Redraw, as today (recommended)
No new code. The child rewrites the middle step and the answer.
B) Keep the step
Clear only the answer box's ink after ALMOST/NO. Needs per-box ink tracking the pad does not have (~half a day CC, new state in main.rs).
State: approved
Actual answer: A, D3, 2026-12-22
Accepted scope: none (current redraw kept).
History: none

### Outside voice (Codex, completed)

Nine findings, VERDICT: FINDINGS. Verified here: the skills grid has no
room today (10 rows of ~104 px from y=262 reach ~1640; the footer starts at
1683), and `ink_png` sends every stroke whose bbox meets the margin
(`src/ink.rs:369-373`). Dispositions:

- O1 Sum Hunt infeasible at level 1: decision R4.
- O2 skills page and menu overflow: decision R5.
- O3 fade can be skipped; 7-9 never printed: decision R6.
- O4 fade state not in the problem: required work under R1. Each fading
  kind carries `faded: bool`, fixed when dealt; drawing and `brief()` read
  it, never the live level.
- O5 answer ink isolation: required work. Scaffold blanks sit on a
  different row from the answer, at least 120 px clear of its box; a test
  writes a stroke in each scaffold blank and asserts `crop_for(answer, 30)`
  excludes it.
- O6 skills latch at any level: required work. Each new generator clamps
  the level into its own range (the Story pattern), tested at levels 1 and
  6 for every new skill.
- O7 teaching text: corrected. TAKE 9 is "take ten, then add one back".
  Plain doubles hint "Two the same: count one row, then double it." The
  hundred-chart strip is replaced by a number line with a +10 (or −10) arc
  and a 1-step arc back.
- O8 hint delivery: required work. Each new kind's strategy hint goes into
  its `brief()`, which the oracle already turns into the adult line; tick
  pages use `choice_hint()`. Race and Sum Hunt misses keep today's
  TRY AGAIN with no hint.
- O9 verification: required work. `--learn-sheets` renders every new kind
  in both printed and faded form at every level it deals at; the tests
  that equate blanks with problems count blanks per kind instead.

#### R4: Sum Hunt grid sizes
Finding: O1, High, Codex; arithmetic checked by hand ({2, 3, 5, 9} works at size 4).
Plan baseline: 6 to 9 numbers; sums to 10 at level 1 (section 8).
Runtime evidence: no generator yet.
Comparison grid:
| Choice | Current | A | B |
|---|---|---|---|
| R4 sizes | 6-9 cells, to 10 at L1 | 4 cells to 10 at L1; 6 to 20 at L2-3; 6-9 to 100 at L4+; built backward from a chosen sum, bounded retries, fixed fallback grid; exhaustive test at L1 | Sum Hunt opens at level 2 |
Question D4: as asked below.
Header: Sum Hunt size
Options:
A) Grid grows by level (recommended)
B) Starts at level 2
State: approved
Actual answer: A, D4, 2026-12-22
Accepted scope: 4 numbers to 10 at L1, 6 to 20 at L2-3, 6-9 to 100 at L4+; built backward from a chosen sum; bounded retries with a fixed fallback grid; test enumerates level 1 grids for exactly one answer.
History: none

#### R5: Fitting the skills page
Finding: O2, High, Codex, confirmed by arithmetic on `sheet.rs:1072` and `draw_picker`.
Plan baseline: one skills page, four columns if needed (section "The skills page").
Comparison grid:
| Choice | Current | A | B |
|---|---|---|---|
| R5 layout | one page, 31 boxes, full | two skills pages (NUMBERS & ADDING / TIMES, BARS & FRACTIONS) with a MORE box | one page showing only skills dealt at the player's level |
Question D5: as asked below.
Header: Skills page
Options:
A) Two pages (recommended)
B) Level-filtered page
State: approved
Actual answer: A, D5, 2026-12-22
Accepted scope: two skills pages (page 1 counting, adding, smart strategies; page 2 times, bars, fractions) with a MORE box; MATH SKILLS opens page 1; a test asserts every skills box sits above the footer.
History: none

#### R6: When a strategy fades
Finding: O3, High, Codex; `problems.rs:751-765` moves the ladder on any three right.
Plan baseline: decision 2, fade by level.
Comparison grid:
| Choice | Current | A | B |
|---|---|---|---|
| R6 fade trigger | by level | per player per strategy: printed until 3 printed ones answered right, kept in the players file; level only unlocks a strategy | first 2 of each strategy per session printed, then faded; nothing saved |
Question D6: as asked below.
Header: Fade trigger
Options:
A) Earned per child (recommended)
B) Each session
State: approved
Actual answer: A, D6, 2026-12-22
Accepted scope: per player per strategy, printed until 3 printed ones are answered right; counts in the players file (`NAME.fade.<strategy>=n`); level only unlocks a strategy; `faded` fixed on the problem when dealt (O4).
History: none

#### R7: Room for SUM HUNT on the menu
Finding: O2 (menu half), High, Codex; checked: `MENU_GRID` rows of ~187 px put LEVEL at ~1685 today (`sheet.rs:1068`, `mod.rs:126-147`).
Plan baseline: SUM HUNT as a GAMES entry.
Comparison grid:
| Choice | Current | A | B |
|---|---|---|---|
| R7 placement | 6 GAMES boxes, 2 rows | TROPHIES moves to the end of the PLAYER row; SUM HUNT takes its GAMES box | one RACES box opens a picker of SPEED RACE and SUM HUNT |
Question D7: as asked.
Header: Menu room
Options:
A) Trophies on player row (recommended)
B) A RACES picker
State: approved
Actual answer: A, D7, 2026-12-22
Accepted scope: TROPHIES becomes the last box of the PLAYER row; SUM HUNT takes its GAMES box; `MENU` table and menu tests follow; a test asserts the LEVEL row sits above the page bottom.
History: none

Approval readiness: PASS. R1-R7 approved (D1-D7, 2026-12-22); findings 3,
4, 6 and O4-O9 are required work under the approved plan, no new choices.

### Review sections

**Architecture.** No new module or public boundary: new `Kind` variants,
one `Race` field, one `Roster` field. Design-twice not needed. Red flags:
the 3-box cap was a hand-synced literal in two tick paths (flag 8); R2
replaces both with the question's box count. Finding 1, resolved by R1.

**Code quality.** Findings 3, 4, 6. One addition: Sum Hunt's generator
must follow `draw_pair`'s bounded-retry-then-fallback pattern
(`problems.rs:1477-1481`), never an open `loop` (INFORMATIONAL, 8/10).

**Tests.**

```
CODE PATHS                                         USER FLOWS
problems.rs                                        Practice page
 ├ problem_for(new kinds) [GAP] ranges, L1+L6       ├ printed page → answer → YES [GAP]
 ├ expected() new kinds  [GAP]                       ├ faded page, step empty → "Answer every box" [★★ main.rs:2251]
 ├ rotation(L6)          [GAP] today falls to L5     ├ faded page, ALMOST → redraw, step rewritten [GAP]
 ├ Story at L6           [GAP] underflow             └ 3 printed rights → faded next deal [GAP]
 └ sum_hunt grid         [GAP] exactly one answer   Skills
sheet.rs                                             ├ MORE flips pages [GAP]
 ├ draw_page multi-blank [GAP] answer last           └ pick on page 2 deals that skill [GAP]
 ├ scaffold ink vs crop  [GAP]                      Sum Hunt
 └ skills/menu in bounds [GAP]                       ├ tick box 4+ right/wrong [GAP]
mod.rs race_answer       [★★ mod.rs:1001] Speed      └ finish → hunt_ms record [GAP]
players.rs fade counts, hunt_ms [GAP]
COVERAGE: 2/17 paths tested today (all new). Every GAP is in "Tests" above.
```

Test plan artifact: written to the gstack project dir.

**Performance.** No issues. Generation is local; the largest new figure is
a 10 x 9 dot array (90 dots), smaller than today's 12-cell shape scenes in
draw cost. Players file grows by at most 9 lines per player.

### NOT in scope

- Harder Ray's stories tagged for level 6: level 6 reuses level 5's.
- Per-box ink kept across ALMOST/NO (R3 B).
- Grading the faded middle steps: only the answer is graded.

### What already exists

`BridgeTen` drawing (`sheet.rs:401-432`) is the template for take from ten
and add or take 9; `draw_array`, `draw_bar`, `draw_compare_bars` for split
arrays, unit bars and fraction bars; the NameShape tick path for NAME THE
FRACTION; `Race` for Sum Hunt; `draw_pair` for bounded generation;
`Roster`'s key=value file for fade counts and `hunt_ms`.

### Failure modes

| Path | Realistic failure | Covered by | Seen by user |
|---|---|---|---|
| Story at L6 | empty pool, underflow panic | Story L6 test | app crash; critical without the test |
| Sum Hunt gen | no valid grid | bounded retries + fallback, L1 enumeration | none |
| Faded page | scaffold ink reaches the oracle | crop test, 120 px layout | wrong verdict |
| Skills page 2 | box under the footer | bounds test | box can't be ticked |
| Fade counts | old players file has no keys | parse defaults to 0 (printed) | none |

No critical gaps once the listed tests land.

### Worktree parallelization

Sequential implementation, no parallelization opportunity: every step
edits `problems.rs` and `sheet.rs`.

## Implementation Tasks

- [ ] **T1 (P1, human: ~1d / CC: ~1h)** — learn — Level 6 arms, Story clamp, tests over `1..=MAX_LEVEL`
  - Surfaced by: findings 3, 4
  - Files: src/learn/problems.rs, src/learn/sheet.rs, src/main.rs
  - Verify: `cargo test learn`
- [ ] **T2 (P1, human: ~1d / CC: ~1h)** — sheet — multi-blank drawing, answer last; crop isolation test
  - Surfaced by: finding 1, R1, O5
  - Files: src/learn/sheet.rs
  - Verify: `cargo test sheet`
- [ ] **T3 (P1, human: ~1d / CC: ~1h)** — players — per-player fade counts, `faded` fixed at deal
  - Surfaced by: R6, O4
  - Files: src/learn/players.rs, src/learn/mod.rs, src/learn/problems.rs
  - Verify: `cargo test players`
- [ ] **T4 (P1, human: ~1d / CC: ~1h)** — sheet — two skills pages with MORE; bounds tests
  - Surfaced by: R5, finding 6
  - Files: src/learn/sheet.rs, src/learn/problems.rs, src/learn/mod.rs
  - Verify: `cargo test`; `--learn-sheets` render
- [ ] **T5 (P1, human: ~2d / CC: ~2h)** — learn — Take from ten, doubles, add or take 9 with corrected hints
  - Surfaced by: O7, O8
  - Files: src/learn/problems.rs, src/learn/sheet.rs
  - Verify: `cargo test`; render printed and faded
- [ ] **T6 (P1, human: ~2d / CC: ~2h)** — learn — Times by parts + 6-9 tables together
  - Surfaced by: O3
  - Files: src/learn/problems.rs, src/learn/sheet.rs
- [ ] **T7 (P2, human: ~2d / CC: ~2h)** — learn — Times as many, fractions
- [ ] **T8 (P2, human: ~1d / CC: ~1h)** — learn — Count smart
- [ ] **T9 (P2, human: ~2d / CC: ~2h)** — race — Sum Hunt: race kind, box-count bound, generator, `hunt_ms`, menu move
  - Surfaced by: R2, R4, R7, finding 2
  - Files: src/learn/mod.rs, src/learn/problems.rs, src/learn/players.rs, src/learn/sheet.rs, src/main.rs
  - Verify: `cargo test`; Speed Race tests green

### Completion summary

- Step 0: Scope Challenge — scope accepted as-is
- Reality rows: 7/7 applicable rows emitted, 0 unverified premises
- Architecture Review: 1 issue found
- Code Quality Review: 4 issues found
- Test Review: diagram produced, 15 gaps identified
- Performance Review: 0 issues found
- NOT in scope: written
- What already exists: written
- TODOS.md updates: 0 items proposed to user
- Failure modes: 0 critical gaps flagged
- Unresolved decisions: 0 in this review
- Outside voice: codex, completed (9 findings)
- Parallelization: 1 lane, 0 parallel / 1 sequential
- Lake Score: 7/7

REALITY: premise-table pass plan claims checked against code; two corrected (MAX_LEVEL follow-through, one blank per drawing) src/learn/problems.rs:887
REALITY: already-done pass origin/main has no strategy kinds since 2026-12-22 src/learn/problems.rs:11
REALITY: surface-check pass `--learn-sheets` exists src/main.rs:482
REALITY: binding-decisions pass D1-D7 recorded; grownup decisions 1-3 kept docs/plans/2026-12-22-learn-strategies-design.md:15
REALITY: numbers pass skills/menu geometry re-derived from MENU_GRID/SKILLS_GRID src/learn/sheet.rs:1068
REALITY: deferred-asks pass no linked issue docs/plans/2026-12-22-learn-strategies-design.md:3
REALITY: pr-count pass six PRs, as the 2026-10-22 plan did docs/plans/2026-10-22-learn-singapore-progression-design.md:1

## GSTACK REVIEW REPORT

| Review | Trigger | Why | Runs | Status | Findings |
|--------|---------|-----|------|--------|----------|
| CEO Review | `/plan-ceo-review` | Scope & strategy | 0 | — | — |
| Outside Review | codex, automatic | Independent 2nd opinion | 1 | completed | 9 findings, all dispositioned |
| Eng Review | `/plan-eng-review` | Architecture & tests (required) | 1 | ISSUES OPEN | 20 issues, 0 critical gaps |
| Design Review | `/plan-design-review` | UI/UX gaps | 0 | — | — |
| DX Review | `/plan-devex-review` | Developer experience gaps | 0 | — | — |

- **OUTSIDE COVERAGE:** codex, plan-review, completed, 9 findings (5 High, 4 Medium), all accepted as decisions R4-R7 or required work.
- **VERDICT:** Eng review complete; every finding has an approved remedy in the plan. Status stays ISSUES OPEN because the remedies are mapped work, not yet built.

NO UNRESOLVED DECISIONS
