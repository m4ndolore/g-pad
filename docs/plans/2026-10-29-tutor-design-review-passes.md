# Tutor service design review: pass ratings (2026-10-29)

A second /plan-design-review run on the same day as the "Design review (2026-10-29)" section of `2026-10-23-tutor-service-design.md`, saved from an uncommitted worktree on 2026-12-22. Its decisions use a separate numbering (DR3…) and have not been reconciled with the DR-D3 to DR-D19 decisions in the plan. Reconcile before building the parent app or the lesson page.

Target: this file at 6a28297 (design plus eng review). Reviewer:
/plan-design-review, text only (the gstack designer had no OpenAI key, so no
mockups). Outside voices: Codex (gpt-6-astra, completed) and an independent
Claude subagent. Answers below amend the design; where one conflicts with an
earlier eng-review answer, the later answer here names it.

Initial rating: 3/10. The plan specified pipeline and protocol, not what the
parent or child sees.

Geometry used throughout (measured in `src/learn/sheet.rs`): page 1404×1872;
`MARGIN` 112; `feedback_y()` 1310; `box_top()` 1683; footer boxes 308×149 at
42 px labels; practice prompt 46 px; practice header 32 px at y 40-56.

## Pass 1: Information architecture (2/10 → 8/10)

**DR3 (1A) Parent app is learner-first.** Every screen is framed by one child.

```
┌ Anthink tutor          For: Ava · FOX ▾ ┐   header: learner selector
│ LESSONS                     [New lesson]│   1st: this child's lessons
│ Sharks · 4 pages     Checking answers   │   2nd: state + next action
│ Short a · 3 pages    On the pad 4:12 PM │
│ Bugs · 2 pages       Done · 2 skipped   │
│                                         │
│ Learners · Usage                        │   3rd: secondary nav
└─────────────────────────────────────────┘
```

- Screens: **Lessons** (home, per learner), **Lesson** (one lesson: status,
  pages, results), **Chat** (opened by New lesson, one thread per learner,
  learner shown in its header), **Learners** (add/edit, pad player link),
  **Usage** (read-only, per D3 of the eng review).
- The tutor's proposed outline is saved as a draft lesson row the moment it
  appears, so leaving chat never loses it. **Create lesson** turns the draft
  into a generating lesson.

**DR4 (1B) Lesson templates get a fixed body and capacity caps.** Part of the
T1 contract.

```
y    0 ┌ FOX · SHARKS · 2 OF 4 (pad)        ★ 40 ┐
   140 │ body: x 112-1292                         │
       │ [picture ≤ 600×450]                      │
       │ passage 48 px (ages 4-5) / 40 px (6-8),  │
       │ 1.5 leading, flush left                  │
       │ 1. question                              │
       │ ┌──────────────────────────────┐ stamp   │
       │ │ ≥ 200 px tall                │ gutter  │
       │ └──────────────────────────────┘ 140 px  │
  1300 └──────────────────────────────────────────┘
  1310   feedback band (pad)
  1683   footer (pad)
```

- Handwriting boxes are at least 200 px tall and span the measure minus a
  140 px stamp gutter on the right. Tick boxes are at least 120×120 px with
  48 px gaps.
- Read and answer holds 1 handwritten question per page for ages 4-5 and 2
  for ages 6-8 (replaces "1-3 questions", plan line 150). Extra questions
  flow to a following page under the same lesson.
- Content never shrinks to fit. The renderer test fails on any slot outside
  the body or any text below the age-band size.

**DR5 (1C) Lesson pages use a four-box footer.** NEW · MENU · HINT · DONE,
each 277×149 px with 24 px gutters at `box_top()`, DONE rightmost. Practice
pages keep three boxes (D16 contract). HINT helps the first question on the
page not yet YES and prints `QUESTION 2 · HINT 1 OF 3` in the band; each
question keeps its own hint count; a spent question prints `NO MORE HINTS`.
The web preview overlays the same four boxes.

**DR6 (1D) Box marks beside boxes, one cheer for the page.** As each reply
lands, its box gets a mark in its stamp gutter only: a check for YES, the
look-again underline for ALMOST/NO, `?` for Unknown, a small dot while
checking. The band waits until every box has settled, then prints one cheer
for the page and the hint for the first non-YES question, prefixed
`QUESTION 2:`. A HINT tap writes to the band; the next DONE result replaces
it.

**DR7 (1E) The pad's header carries lesson identity and progress.** On lesson
pages the header reads `FOX · SHARKS · 2 OF 4` (32 px, flush left) in place
of `LEVEL`; the score star stays top center; streak dots hide. Templates
print no title or page number. The manifest carries the title, capped at 24
characters.

Remaining gap: the Lesson screen's layout (closed by DR14; phone layout in
Pass 6).

## Pass 2: Interaction states (2/10 → 9/10)

**DR8 (2A) Generation shows real steps and is safe to leave.** The lesson
row exists the moment Create is pressed. It shows the current step (Writing
pages, Drawing pictures, Checking answers, Revising, Preparing pages), the
elapsed time, "usually about N min" from the call log, and "You can leave
this page." Create disables after one press; a reload restores the state;
**Stop** cancels. A failure names its step and offers **Try again** from that
step, never a second lesson. Status enum (replaces plan line 119):
`generating → verifying → revising → rendering → ready | needs_review |
failed → sent → on_pad → in_progress → done`.

**DR9 (2B) "Needs your eyes" is fix or discard, no override.** The review
view puts each reason beside its page, question, key and hints, and labels
the cause: **Content needs a fix** or **No independent checker available**
(R22). Actions: **Edit and re-check**, **Rewrite this page**, **Check
again**, **Delete**. No path sends a lesson whose key was not verified.

**DR10 (2C) Delivery is tracked to the pad.** After Send: "Waiting for the
pad · Open Learn as FOX", then "Downloading", then "On the pad since 4:12 PM"
once the pad acknowledges a complete download (new device call). "Pad last
seen" is always shown. A rejected token or failing connection shows in the
parent app with the fix. Send becomes "Sent" and cannot be pressed twice.

**DR11 (2D) Finished and checked are separate.** Page outcomes: **checked**
(every handwriting box YES, ticks graded), **seen** (Draw and label answered
with SEEN), **waiting to check** (submitted offline), **skipped**. Any
outcome ends the page; the lesson is done when every page has one. The
parent sees "Done · 1 page waiting to check" until the outbox drains; stars
for a waiting page arrive when it is graded. Amends D23 (page done only when
every box is YES) and D24 (outcomes done or skipped).

**DR12 (2E) The child always knows what to do next.** While any box is
checking, the band shows `CHECKING…` (40 px) and DONE ignores marks until
every box settles. An unreadable or timed-out box keeps its ink, shows `?`
in its gutter, and the band hint reads "QUESTION 2: I couldn't read it.
Press DONE to send it again." After two misses on one box the hint reads
"Ask a grown-up to look." Offline keeps "SAVED! WE'LL CHECK IT SOON" and the
page ends as waiting to check.

**DR13 (2F) First run is guided.** No learners: the first screen is **Add a
child** (name, age band, reading level, interests, pad player chosen from
the roster), and a player is required. No lessons: "No lessons yet for Ava",
**New lesson**, and one example request built from her interests; an empty
chat shows three such examples. A pad that has never connected shows a
banner on Lessons with the token setup steps. The pad's LESSONS entry stays
hidden when nothing is waiting.

**DR14 (2G) Pages are previewed as images and edited as fields.** Lesson
screen, top to bottom: status line and primary action, pages as fit-width
images with the pad's header, band and footer hatched as "pad area", then
results (DR15). Tapping a page opens its editor: instruction, passage, each
question with key and three hints, picture (**Remove**, **Redraw**). Edits
batch behind **Save and re-check**; the page shows Saving, Preparing page,
Checking, Ready. On a failed render the last good image stays, labeled
"Previous version", with **Retry**. Send waits until every page is Ready.
When a later revision exists, the screen says which revision is on the pad.

**DR15 (2H) A small results block closes the loop in v1.** Under the pages:
each page's outcome, each question's verdict word, hints used, tries, and the
time finished. No ink, charts or cross-lesson progress (phase 2). Plan line
193 and line 234 now agree.

| Feature | Loading | Empty | Error | Success | Partial |
|---|---|---|---|---|---|
| Lessons list | rows from cache, then refresh | "No lessons yet for Ava" + example | banner, last list kept | rows with state + next action | rows mid-generation show step |
| Chat | "Thinking…" under the last message | three example requests | message kept, **Retry** | outline saved as draft row | streaming reply |
| Generation | step + elapsed + typical time | n/a | step named, **Try again** | Ready | needs_review with reasons |
| Page editor | Saving / Preparing / Checking | n/a | "Previous version" + **Retry** | Ready | some pages Ready, Send waits |
| Delivery | Waiting for the pad / Downloading | pad never seen banner | token or connection fix shown | On the pad since … | n/a |
| Results | n/a | "Not started" | n/a | per-page outcomes | waiting to check |
| Pad lesson page | `CHECKING…`, pending dots | LESSONS hidden | `?` + DONE again; grown-up after 2 | check marks + one cheer | some boxes YES, others reopened |

## Pass 3: Journey and emotional arc (3/10 → 9/10)

**DR16 (3A) A lesson has a door, a position and a finish.** Lessons are dealt
only on Learn entry or from LESSONS, never in the middle of a game or
practice run (replaces "dealt before generated ones", plan line 173). The
LESSONS row shows a count (`LESSONS 2`) and opens a list, oldest first, with
**START** or **CONTINUE** per lesson. A mark on NEW asks `SKIP THIS PAGE?`
with **KEEP WORKING** and **SKIP**; MENU pauses and keeps ink. After the last
page a finish page shows `LESSON DONE!` (64 px), the stars earned in this
lesson, and **MENU**; practice does not resume on its own.

**DR17 (3B) A wrong answer keeps its ink.** ALMOST/NO keeps the child's ink,
adds the look-again underline and gutter mark, and the band hint names the
question. The child clears the box with the pen's eraser end, or by marking a
**CLEAR** target that appears in the gutter of reopened boxes only, then
rewrites. The next DONE resends only boxes whose ink changed. Amends D23
(which whited out the box).

**DR18 (3C) Ages 4-5 assume an adult reads aloud.** The plan states this as
the use case; their hint line is written for that adult. The age band shapes
generation: ages 4-5 get picture-first prompts, instructions of at most 8
words, passages of at most 3 short sentences, and answers of one word, a
number or a tick; their cheers come from a fixed list (`YES!`, `GREAT!`,
`WOW!`). The verifier rejects pages that break the band's limits.

Storyboard (accepted behavior):

| Step | Who does | Feels | Plan specifies |
|---|---|---|---|
| 1 | Parent opens the app for the first time | Unsure where to start | DR13 Add a child, player required |
| 2 | Parent asks for a lesson in chat | Hopeful | DR3 chat per learner; outline saved as draft |
| 3 | Parent presses Create, waits minutes | Impatient, may leave | DR8 real steps, "you can leave" |
| 4 | Parent checks pages and keys | Cautious | DR14 images + field editor; DR9 fix or discard |
| 5 | Parent sends; hands over the tablet | Wants certainty | DR10 "On the pad since …" |
| 6 | Child opens Learn as FOX, sees LESSONS 1 | Curious | DR16 list with START |
| 7 | Child reads (or hears) page 1 and writes | Focused | DR4 big boxes; DR18 adult reads aloud |
| 8 | Child presses DONE | Expectant | DR12 `CHECKING…`, DONE locked |
| 9 | One answer right, one wrong | Proud, then deflated | DR6 marks + one cheer; DR17 ink kept, hint named |
| 10 | Child fixes and finishes the lesson | Proud | DR16 `LESSON DONE!` with stars |
| 11 | Parent reads how it went | Informed | DR15 results block |

Time horizons: the first five seconds on the pad are the header and the
page's one picture or passage (DR4, DR7); the five-minute arc ends on a
finish page instead of a silent deal (DR16); the long-term relationship
rests on never losing a child's work (DR17) and never sending an unchecked
key (DR9).

