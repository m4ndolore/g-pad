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
   and only the answer blank (as ADD BY MAKING TEN works today). One level
   up, the middle step becomes a blank too. DONE wants ink in every blank;
   only the last, the answer, is graded. That is the worksheet rule already
   in place (`HitMap::blanks`, `Set::graded`), so grading does not change.
3. **A sixth level.** Level 5 stays as it is. Level 6 holds the 6, 7, 8,
   and 9 tables, the faded break-apart facts, and the two-step bar models.
   `MAX_LEVEL` goes to 6; the menu's LEVEL row, the players file clamp, and
   the tests already follow the constant.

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

The fade column is what changes one level up. The strategy hint is the
adult line after a wrong answer; it names the move, never the answer.

### 1. TAKE FROM TEN (`Kind::TakeFromTen { a, b }`)

`13 − 8 = ☐`. Under the 13, a bond splits it into 10 and 3. Beside it,
`10 − 8 = 2` and `2 + 3 = ☐`. The subtraction partner of BridgeTen.

- Level 3: everything printed but the answer. `a` in 11..=18, `b` in
  6..=9, `b > a − 10` so the ones alone cannot pay (else the strategy is
  pointless).
- Level 4: the `10 − b` result is blank as well.
- Hint: "Take it from the ten, then add what is left."

### 2. DOUBLES (`Kind::NearDouble { a, b }`)

`6 + 7 = ☐`, printed as `6 + 6 + 1`. A pair of equal ten-frame rows sits
above, the extra dot ringed.

- Level 2: plain doubles to `5 + 5`, drawn as two equal rows.
- Level 3: near doubles to `9 + 10`, the `6 + 6 = 12` step printed.
- Level 4: that step blank.
- Hint: "Find the double, then add one more."

### 3. ADD OR TAKE 9 (`Kind::Nine { a, op }`)

`34 + 9 = ☐`, printed as `34 + 10 − 1`, with a hundred-chart strip that
shows the jump down a row and the step back.

- Level 4: printed, `a` in 11..=89, adding and taking away.
- Level 5: the `34 + 10` result blank.
- Hint: "Add ten, then take one back."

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

- Level 5: the 3s and 4s, and a first look at 6s, printed.
- Level 6: the 6, 7, 8, and 9 tables with the two part products blank.
- TIMES FACTS, MISSING NUMBER, and DIVIDE add the 6 to 9 tables at level 6.
- Hint: per table, from the Break column ("Five sixes and one more six.").

### 5. TIMES AS MANY (`Kind::UnitBars { units, value, ask }`)

Singapore's unit bar model for multiplication and division. "Ben has 3
times as many stickers as Ana. Ana has 4." One bar of one unit over a bar
of three equal units, the unit labeled 4, the whole bracketed with ☐.

- Level 5: one step. Find the whole (`units x value`) or the unit
  (`whole ÷ units`). `units` 2..=5, `value` 2..=10.
- Level 6: two steps. Find the total of both bars, or how many more.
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

A grid of 6 to 9 numbers. Exactly one of them is the sum of two others;
the child ticks it. Ten rounds against the clock, marked on the tablet. The
Speed Race's machinery, header, stars, and best-time record, with a separate
best time on the leaderboard.

- The numbers scale with the level: sums to 10 at level 1, to 20 at levels
  2 and 3, to 100 at 4 and up.
- The generator rejects a grid with two answers.
- Like the race, it moves neither the ladder nor the session score.
- Hint after a wrong tick: "Pick a number, then look for two that make it."

## Where they rotate

| Level | Added to the Math and Mix rotations |
|---|---|
| 2 | Doubles, Count smart |
| 3 | Take from ten, Near doubles, Count smart |
| 4 | Take from ten (faded), Near doubles (faded), Add or take 9, Name the fraction, Count smart (gaps) |
| 5 | Add or take 9 (faded), Times by parts (3, 4, 6), Times as many, Part of a number |
| 6 | Times by parts (6 to 9, faded), Times facts to 9, Missing number to 9, Divide to 9, Times as many (two steps), Part of a number (non-unit), Bar, Compare bars, Column sums with regrouping, Story |

Level 6 Story draws from the level 5 problems until Ray's has harder ones
tagged.

## The skills page

A sixth strand, **SMART STRATEGIES**: TAKE FROM TEN, DOUBLES, ADD OR TAKE 9,
TIMES BY PARTS, COUNT SMART. TIMES AS MANY joins STORIES & BAR MODELS.
NAME THE FRACTION and PART OF A NUMBER form a seventh strand, **FRACTIONS**.

Today's grid is three columns and ten rows. Eight more boxes add four rows
and two headings. If the render overflows, the grid goes to four columns
with the labels' font fit to the box, which `fit_px` already does.

## The oracle brief

Each new kind gets a `brief()` line saying what is printed and what the
blank holds, as every kind has now. The faded middle blanks are never sent:
only the graded answer's ink travels, as today.

## Tests

Per kind, in `problems.rs`, the way the existing kinds are tested:

- The generator stays in its level's range over 200 deals.
- `expected()` agrees with the arithmetic the page prints.
- Take from ten never deals a subtraction the ones can pay alone.
- Sum Hunt never deals a grid with zero or two answers.
- Level 6 clamps, round-trips through the players file, and shows in the
  LEVEL row.

Per page, in `sheet.rs`: every kind draws inside the page with its blanks
in question order, the last one graded. Each new page is rendered with
`--learn-sheets` and looked at before its PR.

## Order of work

Each step is its own PR, tested, rendered, and deployed to the rM2:

1. Level 6 and the 6 to 9 tables in the existing TIMES FACTS, MISSING
   NUMBER, and DIVIDE. The faded-blank support in the sheet (a middle
   blank that is required but not graded).
2. Take from ten, doubles and near doubles, add or take 9. The SMART
   STRATEGIES strand.
3. Times by parts.
4. Times as many and the fractions.
5. Count smart.
6. Sum Hunt.
