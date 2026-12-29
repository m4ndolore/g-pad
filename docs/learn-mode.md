# Learn mode — the kids' tutor

The third anthink mode (`docs/anthink-interaction.md` names Agent, Pad,
Learn). A challenge renders, a child aged four to eight answers in their own
hand, and the pad marks it with warmth and a next step. This document records
what shipped, why it is shaped this way, and what is deliberately deferred.

## The premise, inherited

Learn mode is the first surface built end to end on the anchored-marks
vocabulary. Everything consequential is a bbox lookup against a hit map the
sheet returned when it was drawn; nothing is shape recognition:

- **The answer regions.** Every sheet declares one blank per question — the
  blank circle of a number bond, the outlined box after each equation, the
  ruled writing lines. A worksheet page carries up to four (see "Worksheet
  pages" below); the LAST one is the graded blank. Ink in a blank is the
  child's answer and stays on the page.
- **DONE** (bottom right). Any mark inside it — check, scribble, "x" —
  commits *only the graded blank* to the oracle for marking. The mark is
  absorbed, never sent.
- **NEW** (bottom left). Any mark inside it deals a fresh page.
- **MENU** (bottom center). Any mark inside it deals the picker: every
  topic and game as its own tick box (see "The menu" below).

A child cannot commit by accident: an empty blank answers locally ("Write
your answer first" — "Answer every box" on a worksheet page), and the
whole-page commit paths of Pad mode — the send
rule, idle-send, page flips — are all disabled while Learn is open. Fingers
navigate nothing here; the pen does everything.

## The pedagogy

Singapore Math's concrete → pictorial → abstract ladder, six levels:

| Level | Activities |
|---|---|
| 1 | count the ten-frame dots (≤5), number bonds to 5, compare to 5 (<, =, >), trace digits 0–9, trace single letters |
| 2 | bonds to 10, bond chains to 10, make-ten, adding 8 or 9 by making ten, doubles to 5 + 5, counting dots in ringed fives, + and − within 10, compare to 10, number-line hops, bar models to 10, trace 10–20, trace CVC words |
| 3 | bonds to 20, bond chains to 20, adding 6–9 by making ten, taking away from the ten, near doubles, counting dots in fives and tens, + and − within 20, column sums (two digits and one, no regrouping), number lines to 20, bar models and comparison bars to 20, skip counting by 2, 5, 10, place value (teens), trace two-digit numbers, sight words |
| 4 | taking away from the ten, near doubles, adding or taking 9, counting full ten-frames less their gaps, naming a fraction (1/2, 1/3, 1/4), multiplication as dot arrays and equal groups, times facts for 2, 5, 10, division facts and sharing, column sums of two two-digit numbers (no regrouping), bond chains, place value to 99, hundred-chart windows, bar models, comparison bars, skip counting by 2, 3, 4, 5, 10, longer words |
| 5 | adding or taking 9, times by parts for 3, 4, 6, times as many (one step), a unit fraction of a number, column sums with regrouping (a new ten, or a borrowed one), times facts for 2, 3, 4, 5, 10, missing factors (`4 x ☐ = 12`), division facts, equal groups, bond chains to 50, bar models |
| 6 | times by parts for 6 to 9, times as many (two steps), fractions like 2/3 of a number, times facts, missing factors, division and equal groups to 9 x 10, column sums with regrouping, bond chains, bar models, comparison bars, story sums |

The full Singapore Math toolbox is on the page: part-whole **bar models**
(one bar split proportionally, the whole bracketed beneath, one number
blank), **comparison bar models** (a long bar over a short one on a shared
unit, the gap dashed and bracketed; the child writes how many more),
**chained number bonds** (a whole splits into two parts and one part splits
again; any of the five circles can be the blank, so the child works one or
two links), **adding by making ten** (`8 + 5 = ☐` with a printed bond under
the 5 splitting it into 2 and 3: the strategy is shown and the sum is
asked), **skip counting** (four terms and a box for the fifth), **number
lines** with one arc per unit hop under the printed equation,
**place-value charts** (ten-discs and one-dots in labeled columns),
**hundred-chart windows** (the 3×3 neighborhood of a blank middle cell), and
**comparison boxes** (write <, =, or >).

Three **fact strategies** from Singapore Math and Greg Tang print their
step under the question, and the child writes the answer:

- **Take from ten** (`13 - 8 = ☐`): a bond splits 13 into 10 and 3, and
  `10 - 8 = 2` is printed under the ten. The ones alone never pay, so the
  take-away always crosses the ten.
- **Doubles**: at level 2 a plain double (`3 + 3`) as two equal dot rows.
  From level 3 a near double (`7 + 6`): the extra dot is ringed and the
  double `6 + 6 = 12` printed, "and 1 more".
- **Add or take 9** (`34 + 9 = ☐`): the step `34 + 10 = 44` and a number
  line with a ten-jump and one step back.
- **Times by parts** (`7 x 6 = ☐`): seven rows of six dots cut by a dashed
  line into facts the child knows, each labeled (`5 x 6 = 30`, `2 x 6 =
  12`), and the top row reads `7 x 6 = 30 + 12 = ☐`. The 3s break as 2 + 1
  rows, the 4s as 2 + 2, the 6s as 5 + 1, the 7s as 5 + 2, the 8s as 4 + 4,
  and the 9s as ten rows with the last crossed out (`80 - 8`). Level 5
  deals the 3s, 4s, and 6s; level 6 the 6s to the 9s. Each table fades on
  its own, and faded, both part products are boxes.

**Count smart** lays dots out so grouping beats counting by ones: rows of
five paired into tens, then a few extra. Level 2 rings each five, level 3
leaves the child to see them, and level 4 draws two to four full
ten-frames with one to four empty cells, so the fast count is the tens less
the gaps.

**Times as many** draws Singapore's unit bars under a sentence built from
fixed lists of names and things ("BEN HAS 12 STAMPS, 3 TIMES AS MANY AS
ANA. HOW MANY DOES ANA HAVE?"): one unit over three, the known number
labeled. Level 5 asks one step (the big bar, or one unit); level 6 asks two
(both together, or how many more), with one unit's value printed over the
small bar until it fades. **Fractions**: NAME THE FRACTION shades one of 2,
3, or 4 equal parts of a bar or circle and the child ticks 1/2, 1/3, or 1/4
(no handwritten fractions); PART OF A NUMBER asks `1/3 of 12 = ☐` over a
bar of 12 cut into three, one part shaded, and level 6 deals fractions like
`2/3` and `3/4`, always in lowest terms.

Each strategy's step **fades**: after a child gets three of that strategy
right with the step printed, the step becomes a box of its own for that
child to fill. The page then wants both boxes before DONE, but only the
answer is graded; the step box sits a row below the answer, so its ink
never reaches the answer's crop. Counts are per player, per strategy
(`FADE_AFTER` in `problems.rs`). A plain double has no step and never fades.
Times facts, missing factors, and division reach the 6 to 9 tables only at
level 6, alongside the strategy that teaches them.

Difficulty adapts locally: three right in a row steps up, two wrong steps
down, silently. Activities rotate rather than sample, so a math page is
always followed by something different. The menu's LEVEL row can re-seat the
ladder by hand at any time; the automatic walk continues from the new rung.

## Old schoolbooks

Two activities come from public-domain American schoolbooks, set by Learn
rather than shown as scans, so every answer region is exact and the tutor
still only reads ink:

- **STORY SUMS** (levels 2–6, the Math rotation and the skills page): word
  problems from *Ray's New Primary Arithmetic* (1877) as the book prints
  them, OCR slips mended, each tagged with the level its arithmetic needs
  (within 10, within 20, small times and sharing, bigger ones). One per
  page, a wide box under the sentence; a unit written after the number is
  fine.
- **COPYWORK** (the WRITING rotation from level 2): sentences from
  *McGuffey's First Eclectic Reader* to trace and copy, short ones in print
  at level 2, longer ones at 3, cursive from 4. Cursive is Dancing Script
  (OFL), drawn through the same trace pipeline. A sentence too wide for
  the full size shrinks, and its rules shrink with it.

Both pages name their book in small grey type under the prompt.

## Speed race

**SPEED RACE** (a GAMES entry) is ten tick-box questions against the clock,
at the player's level: QUICK SUMS (a sum with three answers to tick, drawn
from what the level is learning, down to `77 - 2` and `4 x 10`) with one to
four shape questions among them (FIND THE SHAPE before reading, NAME THE
SHAPE after). Each shape and arithmetic fact appears at most once per race.
Swapping the numbers in addition or multiplication counts as the same fact.
Level 1 uses all four shapes and the six addition facts within five.
On NEW, the last five questions stay out of the first five slots. From level
2 up, all sums are fresh compared with the previous race. The header counts
`3 / 10` over a bar of ten cells, with completed cells filled.

Every tick is marked on the tablet and deals at once: a right tick the next
question, a wrong one TRY AGAIN under the ticked box, on the same question.
The clock starts when the race is dealt and stops on the last right tick; a
miss is never counted out loud, its cost is the time. The finish line shows
the time, YOUR FIRST RACE! or NEW RECORD! or the player's best, NO MISSES!
when there were none, and the stars earned: 3 for finishing, 2 more for no
misses, 2 more for beating your own best. NEW races again. Races move
neither the ladder nor the session score: the race is the game, the ladder
is the lesson. Each player's best time is on the leaderboard.

**SUM HUNT** (a GAMES entry) runs on the same clock, stars, and finish line:
ten grids of numbers, and in each exactly one number is the sum of two
others; the child ticks it. Four numbers to 10 at level 1, six to 20 at
levels 2 and 3, six to nine to 100 from level 4. Each grid is built
backward (two addends and their sum, then numbers that make no second sum),
with a fixed grid per level for a seed that never builds one, and no
answer repeats within a hunt where the range allows. A hunt keeps its own
best time (`NAME.hunt_ms`), apart from the speed race's.

## Players, stars, and trophies

The menu's PLAYER row lists who can play: FOX, OWL, and BEAR, or the names
in `RIDDLE_LEARN_PLAYERS` (comma-separated, at most four). The current
player's box is filled solid. Picking a player switches to their own level;
a LEVEL pick sets the current player's level. The sheet header names who is
playing ("FOX · LEVEL 2").

Each player keeps lifetime **stars**: one per right answer, one more on a
run of three or more. Stars do not depend on the level, on purpose: a
younger sibling on level 1 earns them as fast as an older one on level 5, so
the board is a fair race. Every 25 stars is a **trophy**, and a right answer
that wins one says NEW TROPHY! in place of the tutor's cheer; reaching a
level for the first time says LEVEL UP!.

**TROPHIES** (the last box of the menu's PLAYER row) is the leaderboard:
every player, most stars first, with a 1ST/2ND/3RD medal (ties share a
place), their stars, best level, best race and hunt times, and a cup per
trophy. Its MENU box goes back.

Everything persists on the tablet in `$RIDDLE_DATA_DIR/learn-players`
(`/home/root/g-pad-data` by default): plain `NAME.field=value` lines, keyed
by name, written to a temporary file and renamed so a flat battery cannot
lose a child's stars. `NAME.fade.STRATEGY=n` lines count the strategy
steps each child has got right while printed. `RIDDLE_LEARN_LEVEL` seeds only
a player who has not played yet.

## Scoring

Math practice keeps a session score — the one piece of gamification beyond
the streak dots. A correct answer is worth `10 × level`, plus `5` per streak
dot already showing (capped at four): harder pages and runs both pay more,
and the award is settled *before* the ladder moves, so a level-up never
inflates the answer that caused it. ALMOST and NO score nothing; Unknown
moves nothing at all, same as the ladder. The total shows as a star and
number in the sheet header's top center (absent until the first point, so a
fresh page opens calm), and each YES stamps its own `+N` beside the cheer's
right star. The score lives in the session only and resets every boot — the
game is today's game. Play pages neither earn nor show points.

## Worksheet pages

The compact kinds — equations, comparisons, number lines, bar models,
place-value charts, hundred-chart windows — deal like a paper worksheet: two
to four questions of one activity, stacked in numbered bands, each with its
own blank (`problems::Set`; the dot-heavy figures and handwriting keep the
page to themselves). DONE wants ink in *every* box before the page commits,
but the MVP grades **only the last question**: right moves on, wrong flags
that answer with the look-again underline and the grown-up reviews the rest
of the page. The graded blank's ink travels alone, cropped with a tight
catchment so a neighbor row's digit stays home.

**Problems are generated locally** (`src/learn/problems.rs`, a seeded LCG, no
dependencies). The oracle is only ever asked to *read* the child's ink, never
to invent curriculum: a misread word costs a retry; a hallucinated lesson
would cost the child's trust in the page. Every generator is invariant-tested
(bond parts sum to the whole, subtraction never goes negative, division is
exact).

The handwriting sheets take this seriously in the other direction: the dashed
template letters come from the same rasterize → thin → trace pipeline as the
pad's own hand, scaled so a 'd' ascender spans the full writing height, with
the dashed midline placed at the font's *measured* x-height — the guide
letters genuinely touch the lines the child is told to reach.

## The menu

A mark in MENU deals the picker, three boxes across: two labeled sections,
**PRACTICE** (Math, Math Skills, Writing, Write Numbers, Shapes, Surprise
Mix) and **GAMES** (Speed Race, Sum Hunt, Chess, Doodle Critter, Guessing
Game, Story Time), then a **PLAYER** row (each player, then TROPHIES) and a
**LEVEL** row of six numbered boxes, the current player and level filled solid. A mark in an entry deals that
page at once, and the choice is *sticky*: a picked game deals itself again on
every NEW, a picked topic narrows the practice rotation (math only, or tracing
only) until the menu says otherwise. Surprise Mix restores the default deck.
A mark in a LEVEL box re-seats the adaptive ladder there and keeps the menu
open, redrawn with the pick filled, so a topic can still be chosen.

**Math Skills** opens a second picker listing every math activity by its own
name, grouped by strand, on two pages. MORE (where NEW sits on a sheet)
turns to the second page, and BACK returns to the first:

| Page | Strand | Skills |
|---|---|---|
| 1 | Counting & numbers | Count Dots, Bigger or Smaller, Tens & Ones, Hundred Chart, Skip Counting |
| 1 | Adding & taking away | Number Bonds, Bond Chains, Make Ten, Add by Making Ten, Number Sentences, Number Line, Big Sums, Big Take-Aways, Quick Sums |
| 1 | Smart strategies | Take from Ten, Doubles, Add or Take 9, Count Smart |
| 2 | Stories & bar models | Story Sums, Bar Models, How Many More, Times as Many |
| 2 | Times & sharing | Times Tables, Equal Groups, Times Facts, Times by Parts, Sharing, Missing Number, Divide |
| 2 | Shapes | Name the Shape, Find the Shape, Sides & Corners, Count Shapes, Shape Patterns, Draw Shapes |
| 2 | Fractions | Name the Fraction, Part of a Number |

**Shapes** are drawn by the pad as outlines: circle, triangle, square, and
rectangle from level 1, pentagon and hexagon from level 3. SIDES & CORNERS
asks about one big shape (the circle, with none, waits for level 3). COUNT
SHAPES scatters a dozen cells' worth and asks for one kind, with the count
row named ("CIRCLES = ☐") below a rule so the box never reads as one more
square. SHAPE PATTERNS repeats a cycle of circles, triangles, and squares,
never squares beside rectangles, and the child draws what comes next; DRAW
SHAPES asks for one shape in an empty frame. The tutor judges drawings
leniently: wobbly lines and rounded corners are fine.

## Tick-box questions

NAME THE SHAPE (one big shape, three names), FIND THE SHAPE (three shapes
in boxes, MARK THE CIRCLE), and NAME THE FRACTION (a shaded bar or circle,
three fractions) are answered with a tick, and marked on the
tablet: `Problem::choice_answer` knows the right box, and nothing on the page
is ever sent to the tutor. These pages have no DONE box; NEW and MENU work
as everywhere.

A tick stays on the page as the child's answer. The verdict is built as a
tutor-shaped reply (`YES` and a rotating cheer, or `NO TRY AGAIN!` and a
hint for the grown-up) and fed through the same channel an oracle reply
arrives on, so the check (drawn under the ticked box, where a row of boxes
leaves room), the cheer, the score, the ladder, and the next-page dwell are
the code every other answer already uses.

**Column sums** (Big Sums, Big Take-Aways) stack the numbers under T and O
headings with a dashed line between the columns, and one answer box under
the rule. Whether a sum regroups is decided by the generator, not left to
chance: levels 3 and 4 never make or borrow a ten, levels 5 and 6 always do.
**Times facts** follow Singapore's Primary 2 order, the 2, 5 and 10 tables
first, then 3 and 4 at level 5; division and missing factors are drawn from
the same tables, so every quotient is exact.

**Write Numbers** traces a numeral and asks for it again freehand: digits at
level 1, 10 to 20 at level 2, two-digit numbers after. Digits are sized to
fill the writing height, top line to baseline, the way numbers are taught. A
digit written backwards is ALMOST, never NO.

A mark latches that one skill: every page deals it (at the current level,
still adapting) until the menu says otherwise, and like any named pick, a
latched skill is never interrupted by earned play pages. The skills page
carries the footer's MENU box, so a child can go back without picking.

One table per page holds the box order and its meaning: `learn::MENU` (each
entry a label and a `Pick`) is what `sheet::draw_menu` draws and
`Session::choose_menu` reads, and `problems::SKILL_PAGES` does the same for
the skills pages. The menu has no DONE or NEW; a mark in an entry is the only
thing it understands.

## Chess

**Chess** opens the chess board over the menu (`Page::Chess`). It is the
same trainer as the grown-up CHESS PUZZLES in the corner menu, with kids'
kinds and kids' words. Pieces move by tap, pen or finger: tap a piece, then
its square.

| Kind | What the child does | Where it comes from |
|---|---|---|
| MOVES | Three white pieces and a star; move the one piece that can reach it | Generated (`chess::lesson`), exactly one piece reaches the star |
| CAPTURE | Two white pieces, three black; make the one capture there is | Generated, exactly one capture on the board |
| CHECKMATE | Checkmate in one move | 300 Lichess puzzles rated 449–998, fewest pieces first, each with a single mating move |

The board opens on the kind the child's level suits (level 1 MOVES, level 2
CAPTURE, level 3 and up CHECKMATE) and keeps the child's kind across visits.
The question is the page header in big letters; a solve reads YES! GREAT
MOVE! and the next lesson deals itself after the same dwell as a Learn YES
(`RIDDLE_LEARN_NEXT_MS`). HINT marks the piece to move. MENU returns to the
Learn menu. Kids' results never move the grown-up trainer's rating.

Lessons ignore check, and black never has a king in one; the white king is
one of the pieces taught. A lesson teaches how one piece moves. `g-pad --render-chess [DIR]` renders
every kind, grown-up and kids, as PNGs.

## The marking round trip

On a DONE mark, the answer region (only) is rasterized by `ink::region_png`
— same crop-and-downscale as the pad's page — and sent through the existing
oracle with a per-turn instruction (`TurnContext::instruction`, which rides
as user text and therefore works on both the HTTP and pi backends without
touching the persona).

The tutor's asks never use the pad's default model blindly: a capture sink
there (Vellum's `vellum-capture`) would archive the worksheet and answer
"Saved to Vellum" instead of marking it. Learn asks go to
`RIDDLE_LEARN_MODEL`, else `RIDDLE_OPENAI_ASK_MODEL`, else the base model —
on Vellum, `vellum-tutor` is the straight vision chat built for this.

The tutor's protocol is one leading word — **YES**, **ALMOST**, or **NO** —
then one to three capital **cheer words** on the same line, then (after
ALMOST or NO only) one short **hint line**. The verdict word is for the
sheet; the cheer is the child's channel; the hint is the grown-up's, read
aloud. The session assumes an adult nearby, but the child must get the
payload — right, almost, try again — with zero reading help:

- **YES** → a drawn check beside the answer, stars flanking the cheer, the
  ladder credits it, and — after a dwell long enough to enjoy the stamp
  (`RIDDLE_LEARN_NEXT_MS`, default 5000 ms, 0 disables) — the next page
  deals itself, so a child on a roll never taps NEW. While the praise is
  on show, a deliberate pen tap deals the next page at once — no waiting
  out the dwell. Writing cancels only the timed auto-deal (the child went
  back to the page); the tap stays live for a tap landing clear of their
  own ink, so a dot in a word never tears the page away but a deliberate
  tap in open space always turns it. Marking NEW works as everywhere.
- **ALMOST / NO** → a gentle underline ("look here again"), the ladder
  debits it. The hint suggests, never tells the answer.
- **Anything else** → `Verdict::Unknown`: the text still shows small, but
  no mark is drawn and the ladder holds still. A misread verdict must
  never move consequence — the same rule the marking vocabulary lives by.

The parser enforces the register the model is asked for: a "cheer" longer
than three words is demoted to the hint and a fixed cheer stands in
(GREAT JOB! / SO CLOSE! / TRY AGAIN!), so what the child reads alone is
always at most three capital words. Feedback is stamped in print — the
cheer huge and centered, the hint small beneath — in a reserved strip
above the decision boxes, wiped before each new reply so encouragement
never stacks into clutter. Practice verdicts skip the handwriting
animation entirely; a child should not wait to learn they were right.
Learn turns never enter the diary's memory.

## The play deck

Every couple of correct answers earns a **play page** — the treat that keeps
the worksheets moving (`RIDDLE_LEARN_PLAY` = `earned` (default) | `always` |
`never`). Treats interrupt only the default mix: a topic chosen from the
menu was asked for by name, and its pages keep coming until the menu says
otherwise. Three games rotate, all on the same marks, all shaped by one
hardware truth: the pad cannot fetch pictures, but it can draw geometry
anchored to the child's ink, and it can write.

- **Doodle critter** — turn-taking drawing. The child doodles anything and
  marks DONE; the model picks ONE decoration from a fixed menu (googly eyes,
  stick legs, arms, a party hat, antennae, a curly tail, sun rays, a crown, a
  mustache, a speech bubble with a word of its choosing), the pad draws it
  anchored to the ink bbox and writes a one-line christening ("His name is
  Kevin and he is late for soup."). Add more, mark again, it escalates. The
  model's choice travels as a leading menu word — the same
  parse-a-word-or-degrade-gracefully protocol as the verdicts, so a chatty
  model still lands its caption and the game never stalls.
- **The pad guesses** — reverse Pictionary. The child draws, marks DONE, and
  the pad guesses — starting sensible, getting sillier — then asks for one
  more detail. Pure prose; nothing to parse.
- **Story paths** — a choose-your-own-adventure. The child draws the hero
  first (an empty page just means the pad invents one); each beat writes
  itself and ends in three choice boxes, new anchored targets in the hit map.
  A mark in one picks the path; prior beats ride the oracle's existing
  history transport so the tale stays coherent. A model that forgets its
  choices degrades to GO ON / LOOK AROUND / GO HOME — a beat can never
  render without a way onward. The child can doodle each scene; the ink goes
  along with the next choice.

## Entry and exit

Settings gains a **KIDS LEARN MODE** row, and the control strip a **KIDS
ON/OFF** cell that flips the same switch. The page choice persists
(`page=learn` in the preferences file) — Anthink remembers the last mode per
boot — and `RIDDLE_PAGE=learn` dedicates a boot to the tutor regardless, for
a tablet handed to a child. `RIDDLE_LEARN_LEVEL` seeds the starting level
(default 1). The control strip in Learn keeps ERASE (same sheet, clean) and
NEW PAGE (fresh problem); SEND and DISMISS do nothing.

## Verifying without a tablet

- `g-pad --learn-sheets [DIR]` renders four sample worksheets per level as
  full-page PNGs.
- `g-pad --learn-test [ANSWER]` runs one whole round trip against a
  simulated child: draws a bond sheet, handwrites ANSWER (default: the
  correct one) into the blank, sends the region, prints verdict and
  feedback. Exit 1 if the verdict came back unreadable.

## Deferred, deliberately

- **Progress reporting.** The ladder is the only memory, and it lives for
  one sitting. The interesting problem — mastery models, a parent's view,
  what the pad remembers of a child — is pedagogical and privacy-laden, and
  `docs/anthink-interaction.md:159` was right to defer it until it is next.
- **Local ink-vs-template scoring for tracing.** The skeleton to compare
  against already exists (`script::trace`); a Hausdorff/DTW score would give
  instant local feedback. Today the vision model judges legibility instead.
- **Eraser-proof sheet furniture.** The eraser whites the page, so a
  determined child can erase the printed circles. ERASE (or NEW) restores
  everything; sheet-aware erasing is not worth its complexity yet.
- **Multi-blank sheets.** The hit map carries one answer region; fact
  families and bar models want several. The `Target::Answer` variant is
  already shaped for it.
