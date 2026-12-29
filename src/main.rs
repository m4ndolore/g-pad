//! g-pad — an e-ink writing pad for the reMarkable 2.
//!
//! Write on the page with the pen. Rule a line beneath the entry and the pad
//! reads your ink; an answer writes itself in a flowing hand and remains.
//!
//! Two display backends (picked at runtime): windowed via qtfb/AppLoad when
//! QTFB_KEY is set, or full takeover via the vendor engine (quill) when
//! built with --features takeover and launched with xochitl stopped.

mod access;
mod ask;
// The daily brief: the BRIEF tab lists the day's items, a tapped row opens
// the one-page reader, and a poll thread feeds both when RIDDLE_BRIEF_URL
// names a feed. See docs/daily-brief.md.
mod brief;
mod chess;
// Agent mode: the AGENTS tab is the board, a tapped row opens the full turn
// page, and a poll thread feeds both when RIDDLE_BRIDGE_URL names a hub. See
// docs/claude-bridge.md and docs/plans/2026-08-30-anthink-hub-design.md.
#[allow(dead_code)]
mod bridge;
mod display;
mod evdev;
mod fb;
mod gesture;
mod ink;
mod learn;
mod memory;
mod notebook;
mod page;
mod oracle;
mod overrides;
mod pen;
mod power;
mod preferences;
mod presets;
mod qtfb;
#[cfg(all(feature = "rm2", not(feature = "takeover")))]
mod rm2fb;
mod script;
mod select;
mod splash;
mod surface;
mod system;
mod tools;
mod touch;
mod ui;
mod vault;

/// Short git hash of this build, or "dev" when git was unavailable.
pub const BUILD: &str = env!("GPAD_BUILD");

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ab_glyph::FontRef;

use fb::{BBox, SCREEN_H, SCREEN_W};
use oracle::Event;
use surface::{Surface, BLACK, FADED, WHITE};

// Replies default to the same legible sans the chrome uses; the cursive
// hand survives only as an opt-in via RIDDLE_FONT_FILE.
const FONT_TTF: &[u8] = include_bytes!("../fonts/LiberationSans-Regular.ttf");
const PNG_PATH: &str = "/tmp/g-pad-page.png";
/// The marked-up note page as Vellum sees it: print and ink together.
const ANNOTATE_PNG: &str = "/tmp/g-pad-annotate.png";
/// How long the tool menu stays down untouched.
const TOOL_MENU_FOR: Duration = Duration::from_secs(15);

/// How long the diary waits on a silent oracle before giving up on the turn.
/// Generous: thinking models can lead with a long silence.
const ORACLE_PATIENCE: Duration = Duration::from_secs(120);
const REPLY_PX: f32 = 96.0;
const MARGIN_X: i32 = 120;
const THINK_X: i32 = 48;
const THINK_Y: i32 = 120;

const USAGE: &str = "\
g-pad — an e-ink writing pad

usage:
  g-pad                       open the pad (windowed when AppLoad sets
                              QTFB_KEY, otherwise takeover via libquill)
  g-pad --oracle-test [PNG]   run one oracle turn against PNG (default
                              /tmp/g-pad-page.png) and print the streamed
                              reply; verifies key + endpoint + model
  g-pad --learn-sheets [DIR]  render sample Learn-mode worksheets for every
                              level into DIR (default /tmp/learn-sheets) as
                              PNGs; no display or oracle needed
  g-pad --render-cards [DIR]  render the Anthink boot, power-off and restart
                              cards into DIR (default /tmp/g-pad-cards) in
                              the OS's grayscale PNG format; no display needed
  g-pad --render-chess [DIR]  render the chess page for each kind of puzzle,
                              with a piece picked up and a hint shown, into
                              DIR (default /tmp/g-pad-chess) as PNGs
  g-pad --render-tools [DIR]  render the tool menu, every pen, and a moved
                              selection into DIR (default /tmp/g-pad-tools)
                              as PNGs; no display needed
  g-pad --learn-test [ANS]    one Learn-mode tutor round trip with a simulated
                              child answer (default: the correct one); prints
                              the verdict; verifies key + endpoint + model
  g-pad --wifi-test           read the Wi-Fi state and scan through nmcli and
                              print both; verifies the radio path the SYSTEM
                              page uses
  g-pad --version             print the version

configuration lives in oracle.env next to the binary — see
oracle.env.example for every RIDDLE_* variable.
";

type OracleRx = mpsc::Receiver<Result<Event, String>>;

/// A number from the environment, with a default.
fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

/// Like `env_u64`, for the values that are u32 at the oracle.
fn env_u32(name: &str, default: u32) -> u32 {
    u32::try_from(env_u64(name, u64::from(default))).unwrap_or(default)
}

/// Millisecond duration from the environment, with a default.
fn env_ms(name: &str, default: u64) -> Duration {
    Duration::from_millis(env_u64(name, default))
}

/// Learn mode: a YES verdict deals the next page by itself once the
/// feedback has been written and read — no second tap. The dwell leaves
/// time to enjoy the check; pen-down cancels (the child kept writing).
/// RIDDLE_LEARN_NEXT_MS tunes it; 0 turns auto-dealing off.
fn learn_dwell_from_env() -> Option<Duration> {
    match env_u64("RIDDLE_LEARN_NEXT_MS", 5000) {
        0 => None,
        ms => Some(Duration::from_millis(ms)),
    }
}

/// Learn asks must never go to a capture sink (the pad's default model may
/// be one, archiving pages instead of marking them): prefer the dedicated
/// learn model, else the ask model, else whatever the pad uses.
fn learn_model_from_env() -> Option<String> {
    std::env::var("RIDDLE_LEARN_MODEL")
        .ok()
        .or_else(|| std::env::var("RIDDLE_OPENAI_ASK_MODEL").ok())
}

enum State {
    Listening { last_pen: Option<Instant> },
    Drinking { stage: u32, next: Instant, region: BBox, rx: OracleRx },
    /// `wrote` is where the user's (drunk) ink was: that ghost is cleared
    /// before the reply, which always starts at the top writing line.
    Thinking { rx: OracleRx, pulse: Instant, blot_on: bool, since: Instant, wrote: BBox },
    Replying { plan: WritePlan, next: Instant, rx: Option<OracleRx> },
    /// A completed reply stays until an explicit dismissal or new turn.
    /// `more` is leftover reply text that did not fit this page.
    Lingering { region: BBox, more: String },
    /// Learn mode: the child marked DONE and the tutor is reading the answer
    /// region. `got` accumulates the streamed reply until it can be read as a
    /// verdict; the child's ink stays on the page throughout.
    LearnMarking { rx: OracleRx, pulse: Instant, blot_on: bool, since: Instant, got: String },
    FadingReply { stage: u32, next: Instant, region: BBox },
    /// The guide panel. `panel: None` = dismissed, waiting for pen-up so the
    /// dismissing touch doesn't leave a mark on the page.
    /// A remembered page rising through the paper: date, the writer's own
    /// past ink, Tom's old reply — all in faded ink. `saved` is today's page.
    Conjuring { plan: ConjurePlan, next: Instant, saved: Vec<u8> },
    /// The conjured memory rests on the page. Pen contact (or time) dissolves
    /// it and today's page returns. `saved: None` = dismissed, waiting pen-up.
    MemoryShown { saved: Option<Vec<u8>>, until: Instant, region: BBox },
    Drawer { panel: Option<ui::Drawer>, return_to: Box<State> },
    #[allow(dead_code)]
    ExpandedConversation { panel: Option<ui::Drawer>, return_to: Box<State> },
    /// The SYSTEM page, full-screen. `saved` is the whole canvas underneath,
    /// pasted back on close.
    System { page: Box<system::Page>, saved: Vec<u8>, return_to: Box<State> },
    /// One agent session read full-page (the turn page). `saved` is the whole
    /// canvas underneath. Touch acts only on named targets: ← AGENTS returns
    /// to the board, × (or the leftward swipe) closes to the canvas, the
    /// vertical swipe flips pages, and the rest of the page ignores fingers —
    /// the pen alone commands. `boxr` is the hit map drawing returned;
    /// `armed` is the destructive-confirmation state (first tick arms, second
    /// sends); `status` is the last nudge's outcome; `page` is which page is
    /// open — 0 the newest, the swipe pages backward.
    SessionPage {
        session: Box<bridge::Session>,
        remaining: usize,
        stale: bool,
        armed: bool,
        status: Option<String>,
        controls: ui::PageControls,
        page: usize,
        saved: Vec<u8>,
        return_to: Box<State>,
        /// Strokes that hit no control: the reviewer's own words, each tagged
        /// with the page it was written on. A tick sends the visible page's
        /// words (docs/plans/2026-08-31-ink-continuation-design.md); strokes
        /// on other pages wait, hidden, until their page is turned back to.
        note: Vec<NoteStroke>,
        scribe: Scribe,
    },
    /// One vault note read full-page. The turn page's manners, a reader's
    /// direction: page 0 is the beginning and the swipe pages forward.
    /// ← VAULT returns to the listing, × (or the leftward swipe) closes to
    /// the canvas, the pen annotates — and the first mark raises the note
    /// box, whose tick sends the markup to Vellum as a proposed revision.
    /// `annot` is where that flow stands, `status` the last send's outcome,
    /// `boxr` the hit map the pen's marks are read against.
    NotePage {
        note: vault::Note,
        page: usize,
        annot: vault::Annot,
        status: Option<String>,
        boxr: Option<ui::DecisionBox>,
        saved: Vec<u8>,
        return_to: Box<State>,
    },
    /// The day's brief read full-page: one page, no navigation. ← BRIEF
    /// returns to the drawer, × (or the leftward swipe) closes to the canvas,
    /// and the pen acts as a finger — annotation is the brief's Tier 2 and
    /// is not built (docs/daily-brief.md). The page draws from
    /// `brief::held()` each time, so a poll landing while it is open shows
    /// on the next open rather than tearing the page.
    BriefPage {
        saved: Vec<u8>,
        return_to: Box<State>,
    },
    /// The chess trainer over the page; the trainer itself lives outside the
    /// state so a puzzle survives closing and reopening.
    Chess {
        saved: Vec<u8>,
        return_to: Box<State>,
    },
}

/// The handwritten-nudge flow on the turn page: ink present flips a tick's
/// meaning to "send my words" — the pad reads the note, offers the
/// transcription back, and only a second tick commits it.
enum Scribe {
    Idle,
    /// The oracle is reading the note. `acc` collects the streamed reply;
    /// only the complete text is ever offered — a partial instruction must
    /// never be sent. `postscript` keeps the diary protocol's ⁂-transcription
    /// if one arrives: with memory on, both backends carry that protocol in
    /// their system prompt (Pi bakes it at spawn, so it cannot be suppressed
    /// per turn), and a model may follow it instead of the transcribe
    /// instruction — putting the real transcription after ⁂.
    Reading { rx: OracleRx, acc: String, postscript: Option<String>, since: Instant },
    /// The transcription, offered back. It expires quietly: a stale SEND
    /// must not be tickable days later.
    Confirm { text: String, since: Instant },
}

impl Scribe {
    fn face(&self) -> ui::BoxFace<'_> {
        match self {
            Scribe::Idle => ui::BoxFace::Idle,
            Scribe::Reading { .. } => ui::BoxFace::Reading,
            Scribe::Confirm { text, .. } => ui::BoxFace::Confirm(text),
        }
    }
}

/// One note stroke — the pen's (x, y, radius) points — tagged with the turn
/// page it was written on.
type NoteStroke = (usize, Vec<(i32, i32, i32)>);

/// How long an offered transcription stays tickable.
const CONFIRM_PATIENCE: Duration = Duration::from_secs(60);
/// The note's snapshot, rendered strokes-only so the oracle never reads the
/// page's printed text as part of the reviewer's words.
const NOTE_PNG: &str = "/tmp/g-pad-note.png";

/// What a pen stroke on the turn page meant, once anchored to the hit map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PageMark {
    Tick,
    Strike,
}

#[derive(Clone, Copy)]
enum CommitMode {
    Capture,
    Ask,
}

/// A memory being rewritten onto the page: pre-positioned strokes with their
/// original radii, drawn in faded ink.
struct ConjurePlan {
    strokes: Vec<Vec<(i32, i32, i32)>>,
    stroke_i: usize,
    point_i: usize,
    region: BBox,
}

struct WritePlan {
    strokes: Vec<Vec<(i32, i32)>>,
    stroke_i: usize,
    point_i: usize,
    region: BBox,
    /// Where the next streamed chunk's first line starts.
    next_y: i32,
    /// Lines that did not fit below `next_y`; shown on the next page.
    leftover: String,
    /// Lines actually laid out on this page, for going back.
    shown: String,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        // Diagnostic: run one oracle turn and print the streamed chunks.
        // Lets you verify your endpoint + key + model before ever launching
        // the diary. No display needed.
        Some("--oracle-test") => {
            let png = args.get(2).map(String::as_str).unwrap_or(PNG_PATH);
            std::process::exit(oracle_test(png));
        }
        // Diagnostic: run the Path B raw->PNG conversion alone (consuming the
        // raw, like startup does) so a fresh capture can be checked without
        // launching the diary. No display needed.
        Some("--ask-test") => {
            let raw = args.get(2).map(String::as_str).unwrap_or("/tmp/xochitl-screen.raw");
            std::process::exit(match ask::prepare(raw, "/tmp/riddle-ask.png") {
                Some(()) => {
                    println!("ok: /tmp/riddle-ask.png");
                    0
                }
                None => 1,
            });
        }
        // Diagnostic: print the newest stock-notes page render Track B would
        // ask about (RIDDLE_XOCHITL_DIR / RIDDLE_ASK_MAX_AGE honored), then
        // exit. Verifies the finder against the real store.
        Some("--xochitl-page") => {
            std::process::exit(match ask::newest_xochitl_page() {
                Some(p) => {
                    println!("{p}");
                    0
                }
                None => {
                    eprintln!("no fresh xochitl page found");
                    1
                }
            });
        }
        // Diagnostic: render sample Learn worksheets to PNGs so the sheets can
        // be reviewed (and shown to a parent) without a tablet in hand.
        Some("--learn-sheets") => {
            let dir = args.get(2).map(String::as_str).unwrap_or("/tmp/learn-sheets");
            std::process::exit(learn_sheets(dir));
        }
        // Diagnostic: render the Anthink cards (boot, power-off, restart) in
        // the OS's own image format. The bundle carries them and the installer copies two
        // over /usr/share/remarkable. No display needed.
        Some("--render-cards") => {
            let dir = args.get(2).map(String::as_str).unwrap_or("/tmp/g-pad-cards");
            let Ok(ui_font) = FontRef::try_from_slice(ui::UI_FONT_TTF) else {
                eprintln!("g-pad: bundled UI font unreadable");
                std::process::exit(1);
            };
            let Ok(hand) = FontRef::try_from_slice(FONT_TTF) else {
                eprintln!("g-pad: bundled hand font unreadable");
                std::process::exit(1);
            };
            std::process::exit(match splash::render_to(dir, &hand, &ui_font) {
                Ok(paths) => {
                    for p in paths {
                        println!("{p}");
                    }
                    0
                }
                Err(e) => {
                    eprintln!("g-pad: render cards: {e}");
                    1
                }
            });
        }
        // Diagnostic: render the tool menu and a live selection to PNGs, so
        // the writing tools can be reviewed without a tablet in hand.
        Some("--render-tools") => {
            let dir = args.get(2).map(String::as_str).unwrap_or("/tmp/g-pad-tools");
            std::process::exit(render_tools(dir));
        }
        Some("--render-chess") => {
            let dir = args.get(2).map(String::as_str).unwrap_or("/tmp/g-pad-chess");
            std::process::exit(render_chess(dir));
        }
        // Diagnostic: one full tutor round trip with a simulated child answer
        // — draws a number bond, writes ANSWER into the blank in the reply
        // hand, sends the answer region, prints the verdict. Verifies the
        // whole Learn pipeline short of a pen. Needs oracle credentials.
        Some("--learn-test") => {
            let answer = args.get(2).map(String::as_str);
            std::process::exit(learn_test(answer));
        }
        // Diagnostic: the SYSTEM page's Wi-Fi worker, once through, printed.
        // Verifies the nmcli path on the tablet over ssh. No display needed.
        Some("--wifi-test") => {
            std::process::exit(system::wifi::diagnostic());
        }
        Some("--version" | "-V") => {
            println!("riddle {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        Some("--help" | "-h") => {
            print!("{USAGE}");
            return;
        }
        Some(flag) if flag.starts_with('-') => {
            eprintln!("g-pad: unknown flag {flag}\n");
            eprint!("{USAGE}");
            std::process::exit(2);
        }
        _ => {}
    }
    if let Err(e) = run() {
        eprintln!("g-pad: fatal: {e}");
        std::process::exit(1);
    }
}

fn oracle_test(png: &str) -> i32 {
    // Replay the pad's overrides so the check matches the running config.
    let _ = overrides::Overrides::load();
    let store = memory::MemoryStore::open();
    let o = match oracle::Oracle::spawn(store.is_some()) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("oracle spawn failed: {e}");
            return 1;
        }
    };
    let ctx = build_ctx(&store);
    let (tx, rx) = mpsc::channel();
    let t0 = Instant::now();
    o.ask(png, &ctx, tx);
    let mut got = String::new();
    loop {
        match rx.recv() {
            Ok(Ok(Event::Ink(chunk))) => {
                if got.is_empty() {
                    eprintln!("first chunk +{}ms", t0.elapsed().as_millis());
                }
                print!("{chunk} ");
                use std::io::Write as _;
                let _ = std::io::stdout().flush();
                got.push_str(&chunk);
            }
            Ok(Ok(Event::Show(id))) => {
                println!("[would conjure memory {id} — {}]", memory::spoken_date(id));
                got.push_str("(show)");
            }
            Ok(Ok(Event::Transcript(t))) => eprintln!("\n[transcript] {t}"),
            Ok(Err(e)) => {
                eprintln!("\noracle error: {e}");
                return 1;
            }
            Err(_) => break, // disconnected = reply complete
        }
    }
    println!("\n--- reply complete ({}ms, {} chars) ---", t0.elapsed().as_millis(), got.len());
    if got.trim().is_empty() { 1 } else { 0 }
}

/// Render four sample sheets per level into `dir`: the Learn-mode preview.
fn learn_sheets(dir: &str) -> i32 {
    if let Err(e) = std::fs::create_dir_all(dir) {
        eprintln!("g-pad: cannot create {dir}: {e}");
        return 1;
    }
    let Ok(ui_font) = FontRef::try_from_slice(ui::UI_FONT_TTF) else {
        eprintln!("g-pad: bundled UI font unreadable");
        return 1;
    };
    let mut buf = vec![0xFFu8; SCREEN_W * SCREEN_H * 4];
    let ptr = buf.as_mut_ptr();
    let mut surf = Surface::new(ptr, buf.len(), SCREEN_W, SCREEN_H, SCREEN_W * 4, surface::PixFmt::Rgb32);
    for level in 1..=learn::problems::MAX_LEVEL {
        let mut session = learn::Session::start_at(level, 41 + level as u32);
        for page in 0..8 {
            session.draw(&mut surf, &ui_font);
            let path = format!("{dir}/learn-L{level}-{page}.png");
            if let Err(e) = dump_page(&surf, &path) {
                eprintln!("g-pad: write {path}: {e}");
                return 1;
            }
            println!("{path}");
            session.next();
        }
    }
    // The old-schoolbook pages at each rung: a Ray's story sum, and McGuffey
    // copywork (print at 2 and 3, cursive from 4).
    for level in 2..=learn::problems::MAX_LEVEL {
        let mut rng = learn::problems::Rng::new(7 + level as u32);
        let story = learn::problems::Topic::Skill(learn::problems::Activity::Story);
        let copy_rot = if level >= 4 { 0 } else { 1 };
        let pages = [
            ("story", learn::problems::generate_set(level, story, 0, &mut rng, &[])),
            ("copy", learn::problems::generate_set(level, learn::problems::Topic::Writing, copy_rot, &mut rng, &[])),
        ];
        for (name, set) in pages {
            let header = learn::sheet::Header { player: "LEARN", level, streak: 0, score: 0 };
            learn::sheet::draw(&mut surf, &ui_font, &set, &header);
            let path = format!("{dir}/learn-{name}-L{level}.png");
            if let Err(e) = dump_page(&surf, &path) {
                eprintln!("g-pad: write {path}: {e}");
                return 1;
            }
            println!("{path}");
        }
    }
    // The menu: the picker every page's MENU box deals — and the skills
    // page its MATH SKILLS entry opens.
    let skills_box = learn::menu_index(learn::Pick::Skills).expect("MATH SKILLS is on the menu");
    let mut session = learn::Session::start_at(2, 99);
    session.open_menu();
    session.draw(&mut surf, &ui_font);
    let path = format!("{dir}/learn-menu.png");
    if let Err(e) = dump_page(&surf, &path) {
        eprintln!("g-pad: write {path}: {e}");
        return 1;
    }
    println!("{path}");
    // The leaderboard, with a race of stars and trophies to show.
    let mut roster = learn::players::Roster::in_memory();
    for (p, (stars, level, race)) in roster.players.iter_mut().zip([(63, 3, Some(71_000)), (88, 5, Some(58_000)), (12, 1, None)]) {
        p.stars = stars;
        p.best_level = level;
        p.best_race_ms = race;
    }
    let _ = learn::sheet::draw_trophies(&mut surf, &ui_font, &roster);
    let path = format!("{dir}/learn-trophies.png");
    if let Err(e) = dump_page(&surf, &path) {
        eprintln!("g-pad: write {path}: {e}");
        return 1;
    }
    println!("{path}");
    session.choose_menu(skills_box);
    for page in 0..learn::problems::SKILL_PAGES.len() {
        session.draw(&mut surf, &ui_font);
        let path = format!("{dir}/learn-skills-{}.png", page + 1);
        if let Err(e) = dump_page(&surf, &path) {
            eprintln!("g-pad: write {path}: {e}");
            return 1;
        }
        println!("{path}");
        session.choose_menu(learn::problems::skills_on_page(page).len());
    }
    // One page per math skill at level 3, latched the way the skills page
    // latches it, so every figure can be checked on its own.
    for (i, act) in learn::problems::math_skills().into_iter().enumerate() {
        let mut session = learn::Session::start_at(3, 7 + i as u32);
        session.open_menu();
        session.choose_menu(skills_box);
        for m in learn::skill_marks(act) {
            session.choose_menu(m);
        }
        session.draw(&mut surf, &ui_font);
        let path = format!("{dir}/learn-skill-{i:02}.png");
        if let Err(e) = dump_page(&surf, &path) {
            eprintln!("g-pad: write {path}: {e}");
            return 1;
        }
        println!("{path}");
    }
    // Each strategy printed, then faded as a child who has earned it sees
    // it, at a level that deals it.
    {
        use learn::problems::{Activity, Topic, STRATEGIES};
        for (name, act, level) in [
            ("take-ten", Activity::TakeFromTen, 3u8),
            ("doubles", Activity::Doubles, 2),
            ("near-doubles", Activity::Doubles, 3),
            ("nine", Activity::AddNine, 4),
            ("parts-5", Activity::TimesParts, 5),
            ("parts-6", Activity::TimesParts, 6),
            ("as-many-5", Activity::TimesAsMany, 5),
            ("as-many-6", Activity::TimesAsMany, 6),
            ("fraction-name", Activity::NameFraction, 4),
            ("fraction-of-5", Activity::FractionOf, 5),
            ("fraction-of-6", Activity::FractionOf, 6),
            ("count-smart-2", Activity::CountSmart, 2),
            ("count-smart-3", Activity::CountSmart, 3),
            ("count-smart-4", Activity::CountSmart, 4),
        ] {
            for (form, earned) in [("printed", &[][..]), ("faded", STRATEGIES)] {
                let mut rng = learn::problems::Rng::new(5 + level as u32);
                for rot in 0..3 {
                    let set = learn::problems::generate_set(level, Topic::Skill(act), rot, &mut rng, earned);
                    let header = learn::sheet::Header { player: "LEARN", level, streak: 0, score: 0 };
                    learn::sheet::draw(&mut surf, &ui_font, &set, &header);
                    let path = format!("{dir}/learn-{name}-{form}-{rot}.png");
                    if let Err(e) = dump_page(&surf, &path) {
                        eprintln!("g-pad: write {path}: {e}");
                        return 1;
                    }
                    println!("{path}");
                }
            }
        }
    }
    // Bond chains at each size, as dealt and after a first correct answer.
    for level in [2u8, 3, 4] {
        for seed in [11u32, 12, 13] {
            let mut session = learn::Session::start_at(level, seed);
            session.open_menu();
            session.choose_menu(skills_box);
            for m in learn::skill_marks(learn::problems::Activity::BondChain) {
                session.choose_menu(m);
            }
            for step in 0..2 {
                if step == 1 {
                    session.advance_chain();
                }
                session.draw(&mut surf, &ui_font);
                let path = format!("{dir}/learn-chain-L{level}-{seed}-s{step}.png");
                if let Err(e) = dump_page(&surf, &path) {
                    eprintln!("g-pad: write {path}: {e}");
                    return 1;
                }
                println!("{path}");
            }
        }
    }
    // The play pages: each game's opening sheet, plus a story mid-beat.
    let mut session = learn::Session::start_at(1, 99);
    let pages: [(&str, learn::Page); 4] = [
        ("critter", learn::Page::Play(learn::games::Game::critter())),
        ("guess", learn::Page::Play(learn::games::Game::Guess)),
        ("story-start", learn::Page::Play(learn::games::Game::story())),
        (
            "story-beat",
            learn::Page::Play(learn::games::Game::Story {
                log: vec![(String::new(), "A brave sock puppet set out at dawn.".into())],
                choices: vec!["EAT IT".into(), "RUN AWAY".into(), "ASK NICELY".into()],
                pending: None,
            }),
        ),
    ];
    for (name, page) in pages {
        session.page = page;
        session.draw(&mut surf, &ui_font);
        let path = format!("{dir}/play-{name}.png");
        if let Err(e) = dump_page(&surf, &path) {
            eprintln!("g-pad: write {path}: {e}");
            return 1;
        }
        println!("{path}");
    }
    // Two critters mid-game, so the pad's turns can be judged: a child-ish
    // wobbly circle with the pad's drawn turn attached — once from a parsed
    // model reply, once from the no-strokes decoration fallback.
    for (name, reply) in [
        ("critter-demo", "A tiny hat! So fancy.\nD 30,20 33,12 36,20\nD 28,20 38,20"),
        ("critter-demo-deco", "What a magnificent potato!"),
    ] {
        session.page = learn::Page::Play(learn::games::Game::Critter { round: 1 });
        session.draw(&mut surf, &ui_font);
        let (cx, cy, r0) = (SCREEN_W as i32 / 3, SCREEN_H as i32 * 2 / 5, 220.0f32);
        let mut prev: Option<(i32, i32)> = None;
        let mut blob = BBox::empty();
        let mut ink: Vec<(i32, i32, i32)> = Vec::new();
        for i in 0..=72 {
            let a = i as f32 * std::f32::consts::TAU / 72.0;
            let r = r0 + (a * 5.0).sin() * 26.0; // a wobbly hand-drawn circle
            let (x, y) = (cx + (r * a.cos()) as i32, cy + (r * a.sin()) as i32);
            if let Some((px, py)) = prev {
                surf.brush_line(px, py, x, y, 4, BLACK);
            }
            blob.add(x, y, 4);
            ink.push((x, y, 4));
            prev = Some((x, y));
        }
        let turn = learn::games::parse_draw_turn(reply);
        let strokes = if turn.strokes.is_empty() {
            learn::games::deco_strokes(&session.hits.answer, &blob)
        } else {
            turn.strokes
        };
        learn::games::play_strokes(
            &mut surf, &session.hits.answer, &session.hits.answer,
            &[ink], &strokes,
        );
        let path = format!("{dir}/play-{name}.png");
        if let Err(e) = dump_page(&surf, &path) {
            eprintln!("g-pad: write {path}: {e}");
            return 1;
        }
        println!("{path}");
    }
    // The three verdict stamps a child actually sees, on a real sheet — with
    // two answers already scored, so the header's star shows too.
    let mut session = learn::Session::start_at(2, 7);
    session.record(learn::Verdict::Yes);
    session.record(learn::Verdict::Yes);
    let samples: [(&str, &str, &str, bool, u32); 3] = [
        ("yes", "GREAT JOB!", "", true, 25),
        ("almost", "SO CLOSE!", "Your 3 is facing the wrong way.", false, 0),
        ("no", "TRY AGAIN!", "Count the dots one by one.", false, 0),
    ];
    for (name, cheer, hint, starred, award) in samples {
        session.draw(&mut surf, &ui_font);
        let answer = session.hits.answer;
        if starred {
            learn::sheet::draw_check(&mut surf, &answer);
        } else {
            learn::sheet::draw_look_again(&mut surf, &answer);
        }
        learn::sheet::draw_feedback(&mut surf, &ui_font, cheer, hint, starred, award);
        let path = format!("{dir}/learn-verdict-{name}.png");
        if let Err(e) = dump_page(&surf, &path) {
            eprintln!("g-pad: write {path}: {e}");
            return 1;
        }
        println!("{path}");
        session.next();
    }
    // Each race at levels 1, 3 and 5, as dealt, then a finish line.
    for (kind, tag) in [(learn::RaceKind::Speed, "race"), (learn::RaceKind::Hunt, "hunt")] {
        let race_box = learn::menu_index(learn::Pick::Race(kind)).expect("both races are on the menu");
        for level in [1u8, 3, 5] {
            let mut session = learn::Session::start_at(level, 50 + level as u32);
            session.open_menu();
            session.choose_menu(race_box);
            session.draw(&mut surf, &ui_font);
            let path = format!("{dir}/learn-{tag}-L{level}.png");
            if let Err(e) = dump_page(&surf, &path) {
                eprintln!("g-pad: write {path}: {e}");
                return 1;
            }
            println!("{path}");
            if level == 3 {
                let done = Instant::now() + Duration::from_secs(48);
                while let Some(right) = match &session.page {
                    learn::Page::Race(r) => r.question().and_then(|q| q.choice_answer()),
                    _ => None,
                } {
                    session.race_answer(right, done);
                }
                session.draw(&mut surf, &ui_font);
                let path = format!("{dir}/learn-{tag}-finish.png");
                if let Err(e) = dump_page(&surf, &path) {
                    eprintln!("g-pad: write {path}: {e}");
                    return 1;
                }
                println!("{path}");
            }
        }
    }
    // A tick-box question, answered right and then wrong, through the same
    // reply parsing and marks the main loop uses.
    for (name, right) in [("yes", true), ("no", false)] {
        let mut session = learn::Session::start_at(2, 31);
        session.open_menu();
        session.choose_menu(skills_box);
        for m in learn::skill_marks(learn::problems::Activity::NameShape) {
            session.choose_menu(m);
        }
        session.draw(&mut surf, &ui_font);
        let correct = session.as_practice().and_then(|p| p.choice_answer()).unwrap_or(0);
        let pick = if right { correct } else { (correct + 1) % 3 };
        let reply = session.answer_choice(pick).unwrap_or_default();
        let (verdict, fb) = learn::verdict::parse(&reply);
        session.record(verdict);
        let chosen = session.hits.choices[pick];
        if right {
            learn::sheet::draw_check_under(&mut surf, &chosen);
        } else {
            learn::sheet::draw_look_again(&mut surf, &chosen);
        }
        learn::sheet::draw_feedback(&mut surf, &ui_font, &fb.cheer, &fb.hint, right, session.last_award());
        let path = format!("{dir}/learn-choice-{name}.png");
        if let Err(e) = dump_page(&surf, &path) {
            eprintln!("g-pad: write {path}: {e}");
            return 1;
        }
        println!("{path}");
    }
    0
}

/// One tutor round trip against a simulated child: draw a bond sheet, write
/// `answer` (default: the correct one) into the blank in the reply hand, send
/// the answer region with the tutor instruction, print verdict + feedback.
fn learn_test(answer: Option<&str>) -> i32 {
    // Replay the pad's overrides so the check matches the running config.
    let _ = overrides::Overrides::load();
    let Ok(ui_font) = FontRef::try_from_slice(ui::UI_FONT_TTF) else {
        eprintln!("g-pad: bundled UI font unreadable");
        return 1;
    };
    let Ok(hand) = FontRef::try_from_slice(FONT_TTF) else {
        eprintln!("g-pad: bundled hand font unreadable");
        return 1;
    };
    let mut buf = vec![0xFFu8; SCREEN_W * SCREEN_H * 4];
    let ptr = buf.as_mut_ptr();
    let mut surf = Surface::new(ptr, buf.len(), SCREEN_W, SCREEN_H, SCREEN_W * 4, surface::PixFmt::Rgb32);
    let mut session = learn::Session::start_at(2, 7);
    session.draw(&mut surf, &ui_font);
    let problem = session.as_practice().expect("start_at deals a practice page").clone();
    let expected = problem.expected();
    let written = answer.unwrap_or(&expected);
    println!("exercise: {}", problem.brief());
    println!("child writes: {written}");

    // "Handwrite" the answer into the blank, tracked as real user ink so the
    // round trip exercises the live ink-only crop path.
    let b = session.hits.answer;
    let mut sim_ink = ink::Ink::new();
    let mut raster = script::rasterize_line(&hand, written, 110.0);
    script::thin(&mut raster);
    let (cx, cy) = ((b.x0 + b.x1) / 2 - raster.width as i32 / 2, (b.y0 + b.y1) / 2 - raster.height as i32 / 2);
    for stroke in script::trace(&raster) {
        for &(sx, sy) in stroke.iter() {
            sim_ink.pen_point(&mut surf, cx + sx, cy + sy, 3);
        }
        sim_ink.pen_up();
    }

    let png = "/tmp/g-pad-learn-test.png";
    if let Err(e) = sim_ink.ink_png(&b, 80, png) {
        eprintln!("g-pad: region png failed: {e}");
        return 1;
    }
    let o = match oracle::Oracle::spawn(false) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("oracle spawn failed: {e}");
            return 1;
        }
    };
    let ctx = oracle::TurnContext { instruction: Some(session.instruction()), ..Default::default() };
    let (tx, rx) = mpsc::channel();
    // Same model choice as the live tutor: never the pad's capture sink.
    let learn_model = learn_model_from_env();
    o.ask_with_model(png, &ctx, tx, learn_model.as_deref());
    let mut got = String::new();
    loop {
        match rx.recv() {
            Ok(Ok(Event::Ink(chunk))) => {
                if !got.is_empty() {
                    got.push(' ');
                }
                got.push_str(&chunk);
            }
            Ok(Ok(_)) => {}
            Ok(Err(e)) => {
                eprintln!("oracle error: {e}");
                return 1;
            }
            Err(_) => break,
        }
    }
    let (verdict, fb) = learn::verdict::parse(got.trim());
    println!("verdict: {verdict:?}");
    println!("cheer: {}", fb.cheer);
    println!("hint: {}", fb.hint);
    i32::from(verdict == learn::Verdict::Unknown)
}

/// Render the chess page for every kind, grown-up and kids, into `dir`: as
/// dealt, with the right piece picked up, and with the hint showing.
fn render_chess(dir: &str) -> i32 {
    if let Err(e) = std::fs::create_dir_all(dir) {
        eprintln!("g-pad: cannot create {dir}: {e}");
        return 1;
    }
    let (Ok(ui_font), Ok(pieces)) = (FontRef::try_from_slice(ui::UI_FONT_TTF),
        FontRef::try_from_slice(chess::draw::CHESS_FONT_TTF)) else {
        eprintln!("g-pad: bundled fonts unreadable");
        return 1;
    };
    let mut buf = vec![0xFFu8; SCREEN_W * SCREEN_H * 4];
    let ptr = buf.as_mut_ptr();
    let mut surf = Surface::new(ptr, buf.len(), SCREEN_W, SCREEN_H, SCREEN_W * 4, surface::PixFmt::Rgb32);
    for (i, kind) in chess::Category::ALL.into_iter().chain(chess::Category::KIDS).enumerate() {
        let made = if kind.is_kids() {
            chess::Trainer::kids(kind, 7 + i as u32)
        } else {
            chess::Trainer::new(kind, 1800, 7 + i as u32)
        };
        let Some(mut t) = made else {
            eprintln!("g-pad: no {kind:?} puzzles");
            return 1;
        };
        let name = format!("{}{}", if kind.is_kids() { "kids-" } else { "" }, kind.label().to_lowercase());
        chess::draw::draw(&mut surf, &ui_font, &pieces, &t);
        if let Err(e) = dump_page(&surf, &format!("{dir}/chess-{name}.png")) {
            eprintln!("g-pad: write: {e}");
            return 1;
        }
        if let Some(m) = t.expected() {
            t.tap(m.from);
            chess::draw::draw(&mut surf, &ui_font, &pieces, &t);
            let _ = dump_page(&surf, &format!("{dir}/chess-{name}-picked.png"));
            t.tap(m.from);
            t.show_hint();
            chess::draw::draw(&mut surf, &ui_font, &pieces, &t);
            let _ = dump_page(&surf, &format!("{dir}/chess-{name}-hint.png"));
        }
        println!("{dir}/chess-{name}.png");
    }
    0
}

/// Render the writing tools into `dir`: a page with one line per pen, the
/// tool menu over it (as set, and as kids mode shows it), a selection, and
/// the same selection dragged.
fn render_tools(dir: &str) -> i32 {
    if let Err(e) = std::fs::create_dir_all(dir) {
        eprintln!("g-pad: cannot create {dir}: {e}");
        return 1;
    }
    let Ok(ui_font) = FontRef::try_from_slice(ui::UI_FONT_TTF) else {
        eprintln!("g-pad: bundled UI font unreadable");
        return 1;
    };
    let mut buf = vec![0xFFu8; SCREEN_W * SCREEN_H * 4];
    let ptr = buf.as_mut_ptr();
    let mut surf = Surface::new(ptr, buf.len(), SCREEN_W, SCREEN_H, SCREEN_W * 4, surface::PixFmt::Rgb32);
    ui::draw_corner(&mut surf);
    let mut ink = ink::Ink::new();
    // A printed word under every line, so the highlighter shows what it
    // leaves alone.
    for (i, kind) in tools::PenKind::ALL.into_iter().enumerate() {
        let y = 1000 + i as i32 * 150;
        ui::full_text(&mut surf, &ui_font, kind.label(), 40.0, 560, y as usize - 22, BLACK);
        for (j, size) in tools::Size::ALL.into_iter().enumerate() {
            let brush = tools::Brush { kind, size };
            let x0 = 540 + j as i32 * 280;
            for step in 0..=60 {
                let t = step as f32 / 60.0;
                let x = x0 + (t * 240.0) as i32;
                let wy = y + ((t * std::f32::consts::TAU).sin() * 30.0) as i32;
                let pressure = (pen::MAX_PRESSURE as f32 * (0.2 + 0.8 * t)) as i32;
                ink.pen_point_with(&mut surf, x, wy, brush.radius(pressure), brush);
            }
            ink.pen_up();
        }
    }
    let shots: [(&str, tools::Kit, bool); 2] = [
        ("tools-menu", tools::Kit {
            tip: tools::Tip::Pen,
            brush: tools::Brush { kind: tools::PenKind::Marker, size: tools::Size::Bold },
        }, false),
        ("tools-menu-kids", tools::Kit::default(), true),
    ];
    for (name, kit, kids) in shots {
        let menu = ui::ToolMenu::open(&mut surf, &ui_font, kit, kids);
        let path = format!("{dir}/{name}.png");
        if let Err(e) = dump_page(&surf, &path) {
            eprintln!("g-pad: write {path}: {e}");
            return 1;
        }
        println!("{path}");
        menu.close(&mut surf);
    }
    // Lasso the fineliner line, then drag it up the page.
    let mut selector = select::Selector::default();
    let lasso = [(520, 930), (1380, 930), (1380, 1070), (520, 1070), (520, 930)];
    for w in lasso.windows(2) {
        let ((ax, ay), (bx, by)) = (w[0], w[1]);
        for k in 0..=20 {
            selector.pen(&mut surf, &mut ink, ax + (bx - ax) * k / 20, ay + (by - ay) * k / 20);
        }
    }
    selector.pen_up(&mut surf, &mut ink, &ui_font);
    let path = format!("{dir}/tools-select.png");
    if let Err(e) = dump_page(&surf, &path) {
        eprintln!("g-pad: write {path}: {e}");
        return 1;
    }
    println!("{path}");
    for step in 0..=30 {
        selector.pen(&mut surf, &mut ink, 900, 1000 - step * 20);
    }
    selector.pen_up(&mut surf, &mut ink, &ui_font);
    let path = format!("{dir}/tools-moved.png");
    if let Err(e) = dump_page(&surf, &path) {
        eprintln!("g-pad: write {path}: {e}");
        return 1;
    }
    println!("{path}");
    0
}

/// Write the whole page as an 8-bit grayscale PNG (full resolution).
pub(crate) fn dump_page(surf: &Surface, path: &str) -> std::io::Result<()> {
    let mut gray = vec![0u8; surf.w * surf.h];
    for y in 0..surf.h {
        for x in 0..surf.w {
            gray[y * surf.w + x] = surf.luma(x as i32, y as i32);
        }
    }
    let file = std::fs::File::create(path)?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), surf.w as u32, surf.h as u32);
    enc.set_color(png::ColorType::Grayscale);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    let mut writer = enc.write_header().map_err(std::io::Error::other)?;
    writer.write_image_data(&gray).map_err(std::io::Error::other)
}

/// What the diary sends alongside the page: its memory of recent turns and
/// the catalog the oracle picks conjured pages from. Empty when memory is off.
fn build_ctx(store: &Option<memory::MemoryStore>) -> oracle::TurnContext {
    let turns: usize = std::env::var("RIDDLE_MEMORY_TURNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(6);
    oracle::context_snapshot(store, turns).context
}

fn run() -> std::io::Result<()> {
    // In-app overrides beat oracle.env from here on; everything below reads
    // env. The SYSTEM page writes them.
    let mut overrides = overrides::Overrides::load();

    // The reply hand: RIDDLE_FONT_FILE (any TTF/OTF next to the binary or an
    // absolute path), else the embedded Liberation Sans. Loaded once and
    // leaked — one font per process lifetime.
    let font_bytes: &'static [u8] = match std::env::var("RIDDLE_FONT_FILE") {
        Ok(p) => match std::fs::read(&p) {
            Ok(b) => {
                eprintln!("g-pad: reply font {p}");
                Box::leak(b.into_boxed_slice())
            }
            Err(e) => {
                eprintln!("g-pad: font {p} unreadable ({e}); using Liberation Sans");
                FONT_TTF
            }
        },
        Err(_) => FONT_TTF,
    };
    let font = FontRef::try_from_slice(font_bytes).map_err(std::io::Error::other)?;
    let ui_font = FontRef::try_from_slice(ui::UI_FONT_TTF).map_err(std::io::Error::other)?;

    // Agent sessions arrive by poll, when a hub is configured. Dormant
    // without RIDDLE_BRIDGE_URL.
    bridge::spawn_poll();
    // The vault listing likewise, when Vellum is configured. Dormant
    // without RIDDLE_VELLUM_BASE.
    vault::spawn_poll();
    // And the daily brief, when a feed is configured. Dormant without
    // RIDDLE_BRIEF_URL.
    brief::spawn_poll();

    let (disp, mut surf) = display::Display::open()?;
    // Anything that isn't the qtfb window owns the panel, raw input devices,
    // and power button: Quill on either tablet, or the legacy rm2fb fallback.
    let takeover = !matches!(disp, display::Display::Qtfb(_));
    eprintln!(
        "g-pad: display {} ({}x{} stride {})",
        if takeover { "quill/takeover" } else { "qtfb" },
        surf.w,
        surf.h,
        surf.stride
    );

    let mut pen_dev = match pen::PenDevice::open() {
        Ok(p) => Some(p),
        Err(e) => {
            eprintln!("g-pad: raw pen unavailable ({e}), falling back to qtfb pen events");
            None
        }
    };
    // Takeover mode: touch is ours too; 5-finger tap = quit.
    let mut touch_dev = if takeover { touch::TouchDevice::open().ok() } else { None };
    // How long touch stays rejected after the marker was last near the glass.
    // Proximity is reported while the marker hovers, but a writing hand rests
    // on the sheet through the gaps — as the pen lifts between words, and for
    // a beat after it leaves proximity entirely. Suppressing only on the
    // frames that carried a proximity sample let every one of those gaps
    // through. Tunable from oracle.env because the right value is a property
    // of a hand, not of the code: too short lets the palm back in, too long
    // eats the deliberate finger swipe that follows a written page.
    let mut palm_holdoff = env_ms("RIDDLE_PALM_MS", 500);
    let mut pen_near_until: Option<Instant> = None;
    // Takeover mode: the power button is ours too (sleep page + suspend).
    let mut power_dev = if takeover {
        power::PowerButton::open().map_err(|e| eprintln!("g-pad: no power button ({e})")).ok()
    } else {
        None
    };
    // Ignore power presses briefly after a wake: the waking press itself (and
    // key bounce) arrives on our grabbed fd and must not re-suspend.
    let mut power_grace = Instant::now();

    let sigterm = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&sigterm))?;
    signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&sigterm))?;

    // The Anthink card is the first frame: it holds the panel through the
    // escape window and the rest of init, then the page replaces it.
    splash::draw(&mut surf, &font, &ui_font, splash::Card::Boot);
    disp.full_refresh(surf.w, surf.h);
    if let Some(ref mut pd) = power_dev {
        if power::escape_window(pd, Duration::from_secs(3)) {
            eprintln!("g-pad: power press in the escape window — stock UI this boot");
            disp.terminate();
            return Ok(());
        }
    } else if takeover {
        eprintln!("g-pad: no power button, so no escape window this boot");
    }
    splash::erase_hatch(&mut surf);
    let (hx, hy, hw, hh) = splash::HATCH;
    disp.update(hx as i32, hy as i32, hw as i32, hh as i32, false);

    // Blank page, with the corner button that opens the controls.
    surf.fill_rect(0, 0, SCREEN_W, SCREEN_H, WHITE);
    ui::draw_corner(&mut surf);
    disp.update_all(surf.w, surf.h);

    // The diary's memory (None = RIDDLE_MEMORY=off or the dir is unusable).
    let mut store = memory::MemoryStore::open();
    let mut prefs = preferences::Preferences::load();
    // The turn page's canned nudges, read once: edits to the preferences
    // file take effect on the next start.
    let vocab = preferences::bubbles();
    if let Some(ref s) = store {
        eprintln!("g-pad: memory holds {} pages", s.entries.len());
    }

    // Learn mode: the kids' tutor page. The pad remembers which page it was
    // left on (RIDDLE_PAGE=learn dedicates a boot). See docs/learn-mode.md.
    let mut learn_session: Option<learn::Session> = match prefs.page {
        preferences::Page::Learn => Some(learn::Session::start()),
        preferences::Page::Pad => None,
    };
    if let Some(ref mut session) = learn_session {
        session.draw(&mut surf, &ui_font);
        disp.update_all(surf.w, surf.h);
        eprintln!("g-pad: learn mode open (level {})", session.level());
    }

    // Warm the oracle now: pi loads Node + extensions + codex auth ONCE here,
    // while you're still picking up the pen, so replies pay only model latency.
    let mut oracle = match oracle::Oracle::spawn(store.is_some()) {
        Ok(o) => {
            eprintln!("g-pad: oracle ready");
            Some(o)
        }
        Err(e) => {
            eprintln!("g-pad: oracle spawn failed: {e}");
            None
        }
    };

    let mut user_ink = ink::Ink::new();
    let mut state = State::Listening { last_pen: None };
    let mut pen_down = false;
    // The turn being remembered: strokes captured at commit, transcript and
    // reply accumulated as they stream, stored when the turn completes.
    let mut turn_id: u64 = 0;
    let mut turn_strokes: memory::Strokes = Vec::new();
    let mut turn_reply = String::new();
    let mut turn_transcript: Option<String> = None;
    let mut turn_failed = false;
    let mut reply_pages: Vec<String> = Vec::new();
    let mut reply_page: usize = 0;
    // Raw stylus contact, tracked in every state (the guide dismisses on it).
    // `stylus_on` is the level; `stylus_tapped` latches any contact seen this
    // loop iteration, so a tap that starts AND ends within one drain still
    // registers.
    let mut stylus_on = false;
    let mut stylus_tapped = false;
    let mut ink_dirty = BBox::empty();
    let mut last_flush = Instant::now();
    // Takeover swaps are cheap and synchronous; qtfb needs coalescing — but
    // the interval is the dominant tunable ink latency, so let users trade
    // CPU for feel (RIDDLE_FLUSH_MS).
    let flush_every =
        if takeover { Duration::from_millis(8) } else { env_ms("RIDDLE_FLUSH_MS", 12) };
    // Optional compatibility behavior: how long the pen rests before commit.
    // The saved preference wins over RIDDLE_IDLE_MS and defaults to disabled.
    let mut idle_commit = Duration::from_millis(prefs.idle_send_ms);
    // Reply pen width: thicker ink reads darker on fast e-ink waveforms.
    let reply_w: i32 = std::env::var("RIDDLE_REPLY_WIDTH")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4);
    // Deliberate send: latched when the user draws the send rule.
    let mut send_mode: Option<CommitMode> = None;
    // Learn mode: latched when a stroke lands in a decision box.
    let mut learn_tick: Option<LearnTick> = None;
    let mut learn_next_dwell = learn_dwell_from_env();
    let mut learn_advance_pending = false;
    let mut learn_auto_at: Option<Instant> = None;
    // While the praise is on show, a deliberate pen tap deals the next page at
    // once — no waiting out the dwell (and no dwell needed at all). It stays
    // armed until the page turns; writing cancels only the timed auto-deal,
    // and a tap must land clear of the child's own ink, so a dot in a word
    // never tears the page away but a clear tap always turns it.
    let mut learn_tap_advance = false;
    // The page rectangle the last play-page image covered, captured at send
    // time: the model's drawing turn comes back in 0–100 of this frame, and
    // the child may keep inking while the reply streams, so it cannot be
    // recomputed later.
    let mut learn_sent_frame = BBox::empty();
    let mut learn_model = learn_model_from_env();
    // The SYSTEM page's presets, for its ORACLE pickers.
    let presets = presets::load();
    let mut drawer_selection: Option<usize> = None;
    let mut drawer_scroll = 0i32;
    let mut controls_saved: Option<Vec<u8>> = None;
    let mut controls_until: Option<Instant> = None;
    let mut sleep_requested = false;
    // The last pen, touch, or button input; AUTO-SLEEP counts from here.
    let mut last_input = Instant::now();
    // The corner battery: polled once a minute, repainted only when its look
    // changes, and a warning chip once per level while discharging.
    let mut battery_at = Instant::now();
    let mut battery_dirty = false;
    let mut battery_warned: u8 = 101;
    let mut queued_gestures: Vec<touch::Gesture> = Vec::new();
    let mut fallback_touch: Option<((i32, i32), (i32, i32))> = None;
    let mut control_pen_latched = false;
    // The canvas's page stack, and the flip banner that names where you are.
    let mut notebook = notebook::Notebook::new();
    let mut banner_saved: Option<Vec<u8>> = None;
    let mut banner_until: Option<Instant> = None;
    // What the pen tip does and with which pen: set from the tool menu under
    // the corner button; the strip's tip cell and the SYSTEM page flip pen
    // and eraser. The marker's hardware eraser end always erases regardless.
    let mut kit = tools::Kit::default();
    // The tool menu while it is down, and when it goes up by itself.
    let mut tool_menu: Option<ui::ToolMenu> = None;
    // The chess trainer, kept across visits, and when the opponent answers.
    let chess_font = FontRef::try_from_slice(chess::draw::CHESS_FONT_TTF).map_err(std::io::Error::other)?;
    let mut chess_trainer: Option<chess::Trainer> = None;
    let mut chess_reply_at: Option<Instant> = None;
    // Kids chess deals the next lesson by itself after a solve, the way a
    // Learn page does after a YES.
    let mut chess_next_at: Option<Instant> = None;
    let mut tool_menu_until: Option<Instant> = None;
    // A pen press that began while the menu was down: none of it is ink.
    let mut menu_press = false;
    // The select tip's lasso and selection.
    let mut selector = select::Selector::default();

    // Reply draw speed: points drawn per animation frame. Higher = the answer
    // appears faster (fewer seconds of watching it scrawl). Was 26; the e-ink
    // coalesces the per-frame dirty rect into one update, so larger batches are
    // nearly free. RIDDLE_REPLY_POINTS overrides.
    let reply_points: usize = std::env::var("RIDDLE_REPLY_POINTS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(120);

    // Startup ask — two sources for "what did you write in the stock notes app":
    //   Track A (RIDDLE_ASK_RAW): a live-screen framebuffer dump the launch
    //     script captured (parked — capture doesn't work on this OS build).
    //   Track B (RIDDLE_ASK_XOCHITL): the newest rendered xochitl page PNG —
    //     you write in stock notes at native latency, close the page, open The
    //     Diary. This is already a PNG, so it feeds the oracle directly.
    // Either way the answer writes itself onto the blank page while you watch,
    // and the exchange flows into the diary's memory like any other turn — the
    // oracle's transcription postscript covers the words; only the pen strokes
    // are absent (they were penned in xochitl, not here).
    let ask_png: Option<String> = std::env::var("RIDDLE_ASK_RAW")
        .ok()
        .and_then(|raw| ask::prepare(&raw, PNG_PATH).map(|_| PNG_PATH.to_string()))
        .or_else(|| {
            // A failed/absent capture falls through to Track B, never blocks it.
            std::env::var("RIDDLE_ASK_XOCHITL")
                .map(|v| v != "0" && v != "off")
                .unwrap_or(false)
                .then(ask::newest_xochitl_page)
                .flatten()
        });
    if let (Some(png), true) = (ask_png, learn_session.is_none()) {
        if let Some(ref o) = oracle {
            turn_id = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            turn_strokes = Vec::new();
            turn_reply.clear();
            turn_transcript = None;
            turn_failed = false;
            let ctx = build_ctx(&store);
            let (tx, rx) = mpsc::channel();
            o.ask(&png, &ctx, tx);
            eprintln!("g-pad: asking about the captured page");
            state = State::Thinking {
                rx,
                pulse: Instant::now(),
                blot_on: false,
                since: Instant::now(),
                wrote: BBox::empty(),
            };
        }
    }

    eprintln!("g-pad: the pad is open");

    'pad: loop {
        if sigterm.load(Ordering::Relaxed) {
            break;
        }
        let mut gestures = std::mem::take(&mut queued_gestures);
        // Palm rejection happens here, at the door, not where the pen is read:
        // touch is drained at the top of the loop and the pen further down, so
        // suppressing from inside the pen loop always arrived an iteration
        // late — by which time the palm's tap had already been acted on. While
        // an overlay is up, touch is the primary input and the marker may hover
        // over it, so those states keep their touch.
        let pen_near = pen_near_until.is_some_and(|t| Instant::now() < t)
            && !matches!(state,
                State::System { .. } | State::Drawer { .. }
                | State::ExpandedConversation { .. });
        if let Some(t) = touch_dev.as_mut() {
            if pen_near { t.suppress(); } else { gestures.extend(t.drain()); }
        }
        if !gestures.is_empty() {
            last_input = Instant::now();
        }
        if gestures.contains(&touch::Gesture::Quit) {
            eprintln!("g-pad: 5-finger quit");
            break;
        }

        // The SYSTEM page's Wi-Fi worker reports here; an armed REBOOT or
        // POWER OFF row lapses here. Either repaints only the section that
        // shows it — events landing under another section update the model
        // and the next draw shows them. The channel belongs to the page, so
        // closing it drops the receiver and a late report goes nowhere.
        if let State::System { page, .. } = &mut state {
            let mut changed = page.poll_phone();
            while let Ok(ev) = page.wifi_rx.try_recv() {
                changed = true;
                match ev {
                    system::wifi::Event::Status(s) => page.wifi.status = s,
                    system::wifi::Event::Saved(v) => { page.wifi.saved = v; page.wifi.offset = 0; page.wifi.busy = None; }
                    system::wifi::Event::Seen(v) => { page.wifi.seen = v; page.wifi.offset = 0; page.wifi.busy = None; }
                    system::wifi::Event::Failed(e) => { page.wifi.error = Some(e); page.wifi.busy = None; }
                }
            }
            if page.arm.disarm_if_lapsed(Instant::now()) {
                changed = true;
            }
            if changed && matches!(page.section, system::Section::Wifi | system::Section::Power) {
                system::draw::draw(&mut surf, &ui_font, page, &system_view(&presets, &overrides, kit.tip), prefs);
                disp.update(0, 0, SCREEN_W as i32, SCREEN_H as i32, false);
            }
        }

        // Touch belongs to overlays while they are visible. Edge gestures are
        // consumed here and never reach page navigation or page ink.
        for gesture in gestures {
            // A finger takes a selection down before anything else: every
            // overlay and page turn below paints over the page, and the
            // selection's marks must not be saved under one.
            if selector.active() {
                let d = selector.drop(&mut surf);
                ink_dirty.add(d.x0, d.y0, 0);
                ink_dirty.add(d.x1, d.y1, 0);
                idle_from_now(&mut state);
            }
            // An open tool menu answers taps inside it. Anything else closes
            // it: a tap outside is spent closing, and any other gesture goes
            // on to do what it does.
            if let Some(menu) = tool_menu.as_ref() {
                let pick = match gesture {
                    touch::Gesture::Tap(x, y) => menu.pick(x, y),
                    _ => None,
                };
                // A pen or a size keeps the menu open for the other choice,
                // and choosing either means writing.
                let restyle = match pick {
                    Some(ui::MenuPick::Kind(kind)) => Some(tools::Brush { kind, ..kit.brush }),
                    Some(ui::MenuPick::Size(size)) => Some(tools::Brush { size, ..kit.brush }),
                    _ => None,
                };
                if let Some(brush) = restyle {
                    kit = tools::Kit { tip: tools::Tip::Pen, brush };
                    eprintln!("g-pad: pen is now {brush:?}");
                    menu.draw(&mut surf, &ui_font, kit);
                    let (x, y, w, h) = menu.region().rect();
                    disp.update(x, y, w, h, false);
                    tool_menu_until = Some(Instant::now() + TOOL_MENU_FOR);
                } else {
                    if let Some(menu) = tool_menu.take() {
                        let (x, y, w, h) = menu.close(&mut surf).rect();
                        disp.update(x, y, w, h, false);
                    }
                    tool_menu_until = None;
                    idle_from_now(&mut state);
                    match pick {
                        Some(ui::MenuPick::Tip(t)) => {
                            kit.tip = t;
                            eprintln!("g-pad: pen tip is now the {t:?}");
                        }
                        Some(ui::MenuPick::More) => queued_gestures.push(touch::Gesture::OpenControls),
                        Some(ui::MenuPick::Chess) => {
                            if chess_trainer.as_ref().is_none_or(|t| t.is_kids()) {
                                chess_trainer = chess::Trainer::new(chess::Category::Tactic, prefs.chess_target, now_seed());
                            }
                            if let Some(t) = chess_trainer.as_ref() {
                                open_chess(&mut state, &mut surf, &disp, &ui_font, &chess_font, t);
                            }
                        }
                        _ => {}
                    }
                }
                if matches!(gesture, touch::Gesture::Tap(..)) {
                    continue;
                }
            }
            // A tap on the corner button drops the tool menu on a page with
            // no controls open. Once the strip is up the corner is its close
            // cell and the tap reaches control_action below like any other.
            if let touch::Gesture::Tap(x, y) = gesture {
                if ui::corner_hit(x, y)
                    && controls_saved.is_none()
                    && tool_menu.is_none()
                    && matches!(state, State::Listening { .. } | State::Lingering { .. })
                {
                    let menu = ui::ToolMenu::open(&mut surf, &ui_font, kit, learn_session.is_some());
                    let (x, y, w, h) = menu.region().rect();
                    disp.update(x, y, w, h, false);
                    tool_menu = Some(menu);
                    tool_menu_until = Some(Instant::now() + TOOL_MENU_FOR);
                    continue;
                }
            }
            match gesture {
                touch::Gesture::OpenControls => {
                    if matches!(state, State::Listening { .. } | State::Lingering { .. }) {
                        // The banner lives inside the strip's saved region;
                        // interleaved save/restore patches would corrupt both.
                        if let Some(saved) = banner_saved.take() {
                            ui::restore_page_banner(&mut surf, &saved);
                            banner_until = None;
                        }
                        if prefs.mode == preferences::Mode::Guided {
                            if controls_saved.is_none() {
                                controls_saved = Some(ui::draw_controls(&mut surf, &ui_font,
                                    matches!(state, State::Lingering { .. }), learn_session.is_some(), kit.tip));
                                disp.update(0, 0, SCREEN_W as i32, 82, false);
                            }
                            controls_until = Some(Instant::now() + Duration::from_secs(12));
                        } else {
                            open_system(&mut state, &mut surf, &disp, &ui_font, prefs,
                                &system_view(&presets, &overrides, kit.tip), &mut learn_auto_at);
                        }
                    }
                }
                // The drawer opens over the canvas AND over an open turn
                // page — reading one session must not wall off the rest of
                // the board. Whatever was open rides in `return_to`.
                touch::Gesture::OpenDrawer if matches!(state,
                    State::Listening { .. } | State::Lingering { .. } | State::SessionPage { .. }
                    | State::NotePage { .. } | State::BriefPage { .. }) => {
                    if let Some(saved) = controls_saved.take() { ui::restore_controls(&mut surf, &saved); }
                    // A page's own drawer opens on its own tab.
                    let kind = if matches!(state, State::BriefPage { .. }) {
                        ui::DrawerKind::Brief
                    } else {
                        ui::DrawerKind::Sessions
                    };
                    open_drawer(&mut state, &mut surf, &disp, &ui_font, &store, drawer_selection, kind);
                }
                touch::Gesture::CloseDrawer => {
                    close_overlay(&mut state, &mut surf, &disp, &mut drawer_selection, &mut drawer_scroll);
                }
                touch::Gesture::Page(delta) if matches!(state, State::Lingering { .. }) => {
                    let _ = step_reply_page(delta, &font, reply_w, &mut reply_pages, &mut reply_page,
                        &mut state, &mut surf, &disp);
                }
                // The turn page flips on the swipe alone (not the two-finger
                // scroll, which fires once per frame and would tear through
                // every page in one drag).
                touch::Gesture::Page(delta) if matches!(state, State::SessionPage { .. }) => {
                    session_page_flip(delta, &mut state, &mut surf, &disp, &ui_font, &vocab);
                }
                touch::Gesture::Page(delta) if matches!(state, State::NotePage { .. }) => {
                    note_page_flip(delta, &mut state, &mut surf, &disp, &ui_font);
                }
                // Flipping the writing canvas: forward through the notebook
                // (a fresh sheet past an inked last page), back to earlier
                // sheets. Overlays come down first so they are not parked
                // into the page snapshot.
                touch::Gesture::Page(delta)
                    if matches!(state, State::Listening { .. }) && !pen_down && learn_session.is_none() => {
                    let mut came_down = false;
                    if let Some(saved) = controls_saved.take() {
                        ui::restore_controls(&mut surf, &saved);
                        controls_until = None;
                        came_down = true;
                    }
                    if let Some(saved) = banner_saved.take() {
                        ui::restore_page_banner(&mut surf, &saved);
                        banner_until = None;
                        came_down = true;
                    }
                    let flipped = if delta < 0 {
                        notebook.prev(&mut surf, &mut user_ink)
                    } else {
                        notebook.next(&mut surf, &mut user_ink)
                    };
                    if flipped {
                        send_mode = None;
                        state = State::Listening { last_pen: None };
                        ui::draw_corner(&mut surf);
                        let (current, total) = notebook.position();
                        eprintln!("g-pad: page {current} of {total}");
                        banner_saved = Some(ui::draw_page_banner(&mut surf, &ui_font, current, total));
                        banner_until = Some(Instant::now() + Duration::from_millis(1500));
                        disp.full_refresh(surf.w, surf.h);
                    } else if came_down {
                        // The flip was refused (a cover, or a full notebook)
                        // but overlays already left the surface; show that.
                        disp.update_all(surf.w, surf.h);
                    }
                }
                touch::Gesture::Scroll(delta) | touch::Gesture::Page(delta) => {
                    let panel = match &mut state {
                        State::Drawer { panel: Some(p), .. } | State::ExpandedConversation { panel: Some(p), .. } => Some(p),
                        _ => None,
                    };
                    if let Some(panel) = panel {
                        panel.scroll_by(delta);
                        drawer_scroll = panel.scroll;
                        let snapshot = oracle::context_snapshot(&store, memory_turns());
                        ui::draw_drawer(&mut surf, &ui_font, &store, &snapshot, panel);
                        disp.update(0, 0, ui::PANEL_W as i32, SCREEN_H as i32, false);
                    }
                }
                touch::Gesture::Tap(x, y) => {
                    if matches!(state, State::Lingering { .. }) {
                        if step_reply_page(1, &font, reply_w, &mut reply_pages, &mut reply_page,
                            &mut state, &mut surf, &disp)
                        {
                            continue;
                        }
                    }
                    if controls_saved.is_some() {
                        let action = ui::control_action(x, y, matches!(state, State::Lingering { .. }));
                        if let Some(saved) = controls_saved.take() { ui::restore_controls(&mut surf, &saved); }
                        disp.update(0, 0, SCREEN_W as i32, 82, false);
                        apply_control(action, &mut state, &mut surf, &disp, &ui_font, &store,
                            &mut user_ink, &mut notebook, &mut send_mode, &mut sleep_requested,
                            &mut prefs, drawer_selection, drawer_scroll, &mut learn_session, &presets, &overrides,
                            &mut learn_auto_at, &mut kit.tip);
                        // A control action closes the praise moment: a NEW
                        // PAGE from the strip must not be followed by a stale
                        // auto-deal or tap-deal on the fresh page.
                        learn_advance_pending = false;
                        learn_auto_at = None;
                        learn_tap_advance = false;
                    } else if matches!(state, State::System { .. }) {
                        let after = system_tap(x, y, &mut state, &mut surf, &disp, &ui_font, &font, &mut prefs,
                            &mut idle_commit, &mut overrides, &presets, &mut oracle, &store, &mut kit.tip,
                            &mut palm_holdoff, &mut learn_next_dwell, &mut learn_model,
                            &mut sleep_requested, &mut learn_session, &mut user_ink,
                            &mut drawer_selection, &mut drawer_scroll, &mut learn_advance_pending,
                            &mut learn_auto_at, &mut learn_tap_advance);
                        match after {
                            After::Stay => {}
                            After::Closed => continue,
                            // A bare break here only leaves the gesture
                            // loop — the pad shrugs and keeps running.
                            After::Leave => break 'pad,
                        }
                    } else if matches!(state, State::SessionPage { .. }) {
                        // Specific targets, not a whole-page trigger — the
                        // first tap-anywhere-closes build read as breakage
                        // on hardware: an idle touch threw the page away.
                        // ← AGENTS returns to the board, × closes to the
                        // canvas, and the rest of the page is inert.
                        match ui::session_page_action(x, y) {
                            ui::Action::Sessions => {
                                open_drawer(&mut state, &mut surf, &disp, &ui_font, &store, drawer_selection,
                                    ui::DrawerKind::Sessions);
                            }
                            ui::Action::Close => {
                                close_overlay(&mut state, &mut surf, &disp, &mut drawer_selection, &mut drawer_scroll);
                            }
                            _ => {}
                        }
                    } else if matches!(state, State::NotePage { .. }) {
                        // The note page's targets mirror the turn page's:
                        // ← VAULT back to the listing, × to the canvas, the
                        // rest of the page inert to fingers.
                        match ui::note_page_action(x, y) {
                            ui::Action::Vault => {
                                open_drawer(&mut state, &mut surf, &disp, &ui_font, &store, drawer_selection,
                                    ui::DrawerKind::Vault);
                            }
                            ui::Action::Close => {
                                close_overlay(&mut state, &mut surf, &disp, &mut drawer_selection, &mut drawer_scroll);
                            }
                            _ => {}
                        }
                    } else if matches!(state, State::BriefPage { .. }) {
                        // The brief page's targets: ← BRIEF back to the
                        // drawer, × to the canvas, the rest of the page inert.
                        match ui::brief_page_action(x, y) {
                            ui::Action::Brief => {
                                open_drawer(&mut state, &mut surf, &disp, &ui_font, &store, drawer_selection,
                                    ui::DrawerKind::Brief);
                            }
                            ui::Action::Close => {
                                close_overlay(&mut state, &mut surf, &disp, &mut drawer_selection, &mut drawer_scroll);
                            }
                            _ => {}
                        }
                    } else if matches!(state, State::Chess { .. }) {
                        if let Some(t) = chess_trainer.as_mut() {
                            use chess::draw::Hit;
                            let before = t.target;
                            let hit = chess::draw::hit(x, y, t.flipped, t.is_kids());
                            if !matches!(hit, Some(Hit::Square(_)) | None) {
                                chess_next_at = None;
                            }
                            match hit {
                                Some(Hit::Square(sq)) if chess_reply_at.is_none() => {
                                    let tap = t.tap(sq);
                                    if tap == chess::Tap::Right {
                                        chess_reply_at = Some(Instant::now() + Duration::from_millis(700));
                                    }
                                    if tap == chess::Tap::Solved && t.is_kids() {
                                        chess_next_at = learn_next_dwell.map(|d| Instant::now() + d);
                                    }
                                    if tap != chess::Tap::None {
                                        chess::draw::draw_board(&mut surf, &ui_font, &chess_font, t);
                                        let (bx, by, bw, bh) = chess::draw::board_region().rect();
                                        disp.update(bx, by, bw, bh, false);
                                    }
                                }
                                Some(Hit::Hint) => {
                                    t.show_hint();
                                    chess::draw::draw_board(&mut surf, &ui_font, &chess_font, t);
                                    let (bx, by, bw, bh) = chess::draw::board_region().rect();
                                    disp.update(bx, by, bw, bh, false);
                                }
                                Some(Hit::Kind(c)) => {
                                    chess_reply_at = None;
                                    t.next(c);
                                    chess::draw::draw(&mut surf, &ui_font, &chess_font, t);
                                    disp.full_refresh(surf.w, surf.h);
                                }
                                Some(Hit::Next) => {
                                    chess_reply_at = None;
                                    let c = t.category;
                                    t.next(c);
                                    chess::draw::draw(&mut surf, &ui_font, &chess_font, t);
                                    disp.full_refresh(surf.w, surf.h);
                                }
                                Some(Hit::Exit) => {
                                    chess_reply_at = None;
                                    eprintln!("g-pad: chess closes");
                                    close_overlay(&mut state, &mut surf, &disp, &mut drawer_selection, &mut drawer_scroll);
                                    // Kids chess came from the Learn menu, and
                                    // its MENU button goes back there.
                                    if let (true, Some(session)) = (t.is_kids(), learn_session.as_mut()) {
                                        session.open_menu();
                                        user_ink.clear();
                                        session.draw(&mut surf, &ui_font);
                                    }
                                    disp.full_refresh(surf.w, surf.h);
                                }
                                _ => {}
                            }
                            if t.target != before && !t.is_kids() {
                                prefs.chess_target = t.target;
                                let _ = prefs.save();
                            }
                        }
                    } else if matches!(state, State::Listening { .. } | State::Lingering { .. }) {
                        // A bare finger on the open page grows no chrome: a
                        // resting hand used to summon a pen palette here, and
                        // it read as a prompt that would not go away. The
                        // corner button and the edges are the only finger
                        // targets on a page.
                    } else {
                        let action = match &mut state {
                            State::Drawer { panel: Some(p), .. } | State::ExpandedConversation { panel: Some(p), .. } => p.tap(x, y, &store),
                            _ => ui::Action::None,
                        };
                        handle_drawer_action(action, &mut state, &mut surf, &disp, &ui_font, &font, &store,
                            &mut drawer_selection, &mut drawer_scroll, &vocab);
                    }
                }
                _ => {}
            }
        }

        if tool_menu_until.is_some_and(|t| Instant::now() >= t) {
            if let Some(menu) = tool_menu.take() {
                let (x, y, w, h) = menu.close(&mut surf).rect();
                disp.update(x, y, w, h, false);
                idle_from_now(&mut state);
            }
            tool_menu_until = None;
        }
        if controls_until.is_some_and(|t| Instant::now() >= t) {
            if let Some(saved) = controls_saved.take() {
                ui::restore_controls(&mut surf, &saved);
                disp.update(0, 0, SCREEN_W as i32, 82, false);
            }
            controls_until = None;
        }
        if banner_until.is_some_and(|t| Instant::now() >= t) {
            if let Some(saved) = banner_saved.take() {
                ui::restore_page_banner(&mut surf, &saved);
                let (bx, by) = ui::banner_origin();
                disp.update(bx as i32, by as i32, ui::BANNER_W as i32, ui::BANNER_H as i32, false);
            }
            banner_until = None;
        }

        // ---- chess: the opponent answers a right move ----
        if chess_reply_at.is_some_and(|t| Instant::now() >= t) {
            chess_reply_at = None;
            if let (State::Chess { .. }, Some(t)) = (&state, chess_trainer.as_mut()) {
                t.reply();
                chess::draw::draw_board(&mut surf, &ui_font, &chess_font, t);
                let (bx, by, bw, bh) = chess::draw::board_region().rect();
                disp.update(bx, by, bw, bh, false);
            }
        }

        // ---- kids chess: the next lesson after a solve ----
        if chess_next_at.is_some_and(|t| Instant::now() >= t) {
            chess_next_at = None;
            if let (State::Chess { .. }, Some(t)) = (&state, chess_trainer.as_mut()) {
                let c = t.category;
                t.next(c);
                chess::draw::draw(&mut surf, &ui_font, &chess_font, t);
                disp.full_refresh(surf.w, surf.h);
            }
        }

        // ---- battery: corner icon and low warnings ----
        if Instant::now() >= battery_at {
            battery_at = Instant::now() + Duration::from_secs(60);
            if let Some((pct, charging)) = power::battery() {
                battery_dirty |= ui::set_battery(pct, charging);
                let quiet = matches!(state, State::Listening { .. })
                    && controls_saved.is_none() && banner_saved.is_none() && tool_menu.is_none();
                if charging {
                    battery_warned = 101;
                } else if let Some(level) = power::battery_warning(pct, battery_warned).filter(|_| quiet) {
                    eprintln!("g-pad: battery {pct}%, warning at {level}%");
                    battery_warned = level;
                    banner_saved = Some(ui::draw_text_banner(&mut surf, &ui_font, &format!("BATTERY {pct}%")));
                    banner_until = Some(Instant::now() + Duration::from_secs(6));
                    let (bx, by) = ui::banner_origin();
                    disp.update(bx as i32, by as i32, ui::BANNER_W as i32, ui::BANNER_H as i32, false);
                }
            }
        }
        if battery_dirty && matches!(state, State::Listening { .. }) && controls_saved.is_none()
            && tool_menu.is_none() {
            battery_dirty = false;
            ui::draw_battery(&mut surf);
            let (x, y, w, h) = ui::BATTERY_RECT;
            disp.update(x as i32, y as i32, w as i32, h as i32, false);
        }

        // ---- power button: sleep page, suspend, restore on wake ----
        if let Some(ref mut p) = power_dev {
            let pressed = p.drain_pressed();
            if pressed {
                last_input = Instant::now();
            }
            let idle = prefs.sleep_after_min > 0
                && last_input.elapsed() >= Duration::from_secs(60 * u64::from(prefs.sleep_after_min));
            if (pressed || sleep_requested || idle) && Instant::now() >= power_grace {
                sleep_requested = false;
                if idle && !pressed {
                    eprintln!("g-pad: sleeping (idle {} min)", prefs.sleep_after_min);
                } else {
                    eprintln!("g-pad: sleeping (power button)");
                }
                if let State::System { page, .. } = &mut state {
                    if page.phone.take().is_some() {
                        system::draw::draw(&mut surf, &ui_font, page, &system_view(&presets, &overrides, kit.tip), prefs);
                    }
                }
                let saved = gesture::show_sleep(&mut surf, &font, &ui_font);
                disp.full_refresh(surf.w, surf.h);
                // Let the flashing refresh finish before the panel loses power.
                std::thread::sleep(Duration::from_millis(800));
                p.sleep_until_wake(|| sigterm.load(Ordering::Relaxed));
                if sigterm.load(Ordering::Relaxed) {
                    break 'pad;
                }
                eprintln!("g-pad: waking");
                gesture::restore_sleep(&mut surf, &saved);
                disp.full_refresh(surf.w, surf.h);
                power::wifi_heal();
                // Discard input that queued while asleep — stale pen events
                // would otherwise replay as phantom ink on the restored page.
                if let Some(ref mut pd) = pen_dev {
                    let _ = pd.drain();
                }
                if let Some(ref mut td) = touch_dev {
                    let _ = td.drain_check_quit();
                }
                p.drain_pressed();
                power_grace = Instant::now() + Duration::from_secs(3);
                last_input = Instant::now();
                battery_at = Instant::now();
                // The radio was healed above; a WI-FI section left open
                // through the sleep shows the connection as it is now.
                if let State::System { page, .. } = &mut state {
                    if page.section == system::Section::Wifi && page.wifi.begin("READING") {
                        system::wifi::spawn(system::wifi::Cmd::Refresh, page.wifi_tx.clone());
                        system::draw::draw(&mut surf, &ui_font, page, &system_view(&presets, &overrides, kit.tip), prefs);
                        disp.update(0, 0, SCREEN_W as i32, SCREEN_H as i32, false);
                    }
                }
            }
        }

        // ---- raw pen (preferred path) ----
        if let Some(ref mut pdev) = pen_dev {
            for s in pdev.drain() {
                last_input = Instant::now();
                // While the marker is in proximity, its user's palm may
                // touch the capacitive sensor.  Never let that contact
                // participate in touch gestures (especially five-finger
                // quit); the pen is the authoritative input device here.
                // The turn page is a pen surface like the canvas: while the
                // pen is near, the palm must not tap the page closed.
                if s.proximity {
                    pen_near_until = Some(Instant::now() + palm_holdoff);
                }
                if s.proximity && !matches!(state,
                    State::System { .. } | State::Drawer { .. }
                    | State::ExpandedConversation { .. })
                {
                    if let Some(ref mut td) = touch_dev {
                        td.suppress();
                    }
                }
                let writing = s.touching && s.pressure > 40;
                stylus_on = writing;
                stylus_tapped |= writing;
                if !writing {
                    control_pen_latched = false;
                    menu_press = false;
                    if selector.pressing() {
                        let d = selector.pen_up(&mut surf, &mut user_ink, &ui_font);
                        ink_dirty.add(d.x0, d.y0, 0);
                        ink_dirty.add(d.x1, d.y1, 0);
                        idle_from_now(&mut state);
                    }
                    if pen_down {
                        pen_down = false;
                        user_ink.pen_up();
                        if let State::Listening { ref mut last_pen } = state {
                            *last_pen = Some(Instant::now());
                            if let Some(ref session) = learn_session {
                                // Anchored marks, never shape recognition: a
                                // stroke landing in a decision box is a command.
                                if let Some(tick) = learn_mark(&mut user_ink, session, &ui_font, &mut surf, &disp) {
                                    learn_tick = Some(tick);
                                } else if learn_tap_advance
                                    && user_ink.last_stroke_is_tap()
                                    && user_ink.last_stroke_clear_of_rest(100)
                                {
                                    // The praise is on show and the child
                                    // tapped clear of their own ink: deal the
                                    // next page now — the tap is a NEW in
                                    // spirit. A dot near the writing is just
                                    // ink (an 'i' keeps its dot); writing
                                    // cancels only the timed auto-deal, so a
                                    // clear tap afterwards still turns the
                                    // page.
                                    let _ = user_ink.pop_stroke();
                                    learn_tick = Some(LearnTick::New);
                                }
                            } else if let Some(mode) = absorb_send_rule(&mut user_ink, &mut surf, &disp) {
                                send_mode = Some(mode);
                            }
                        } else if matches!(state, State::SessionPage { .. }) {
                            session_page_mark(&mut state, &mut user_ink, &mut surf, &disp, &ui_font,
                                &oracle, &vocab);
                        } else if matches!(state, State::NotePage { .. }) {
                            note_page_mark(&mut state, &mut user_ink, &mut surf, &disp, &ui_font);
                        }
                    }
                    continue;
                }
                // A press that starts while the tool menu is down is a tap
                // on it, or else it closes it; either way none of it is ink.
                if menu_press {
                    continue;
                }
                if let Some(menu) = tool_menu.as_ref() {
                    menu_press = true;
                    if menu.contains(s.x, s.y) {
                        queued_gestures.push(touch::Gesture::Tap(s.x, s.y));
                    } else if let Some(menu) = tool_menu.take() {
                        let (x, y, w, h) = menu.close(&mut surf).rect();
                        disp.update(x, y, w, h, false);
                        tool_menu_until = None;
                        idle_from_now(&mut state);
                    }
                    continue;
                }
                if controls_saved.is_some() && s.y < 82 {
                    if !control_pen_latched {
                        queued_gestures.push(touch::Gesture::Tap(s.x, s.y));
                        control_pen_latched = true;
                    }
                    continue;
                }
                if matches!(state, State::System { .. } | State::Drawer { .. } | State::ExpandedConversation { .. }
                    | State::BriefPage { .. } | State::Chess { .. }) {
                    if !control_pen_latched {
                        queued_gestures.push(touch::Gesture::Tap(s.x, s.y));
                        control_pen_latched = true;
                    }
                    continue;
                }
                match state {
                    // The select tip lassos and moves; learn sheets have no
                    // use for it, so there it writes like the pen.
                    State::Listening { ref mut last_pen }
                        if selector.pressing()
                            || (kit.tip == tools::Tip::Select && s.tool == pen::Tool::Pen
                                && learn_session.is_none()) =>
                    {
                        let d = selector.pen(&mut surf, &mut user_ink, s.x, s.y);
                        if !d.is_empty() {
                            ink_dirty.add(d.x0, d.y0, 0);
                            ink_dirty.add(d.x1, d.y1, 0);
                        }
                        *last_pen = Some(Instant::now());
                    }
                    State::Listening { ref mut last_pen } => {
                        // Ink must not land under a selection's marks: the
                        // eraser end, or a tip changed from the SYSTEM page,
                        // takes the selection down first.
                        if selector.active() {
                            let d = selector.drop(&mut surf);
                            ink_dirty.add(d.x0, d.y0, 0);
                            ink_dirty.add(d.x1, d.y1, 0);
                        }
                        pen_down = true;
                        // The hardware eraser end always erases; the tip does
                        // whatever the tool menu last chose.
                        let d = match (s.tool, kit.tip) {
                            (pen::Tool::Eraser, _) | (_, tools::Tip::Eraser) => {
                                user_ink.erase_point(&mut surf, s.x, s.y, 22)
                            }
                            _ => {
                                let r = kit.brush.radius(s.pressure);
                                user_ink.pen_point_with(&mut surf, s.x, s.y, r, kit.brush)
                            }
                        };
                        if !d.is_empty() {
                            ink_dirty.add(d.x0, d.y0, 0);
                            ink_dirty.add(d.x1, d.y1, 0);
                        }
                        *last_pen = Some(Instant::now());
                    }
                    State::Lingering { region, ref more } => {
                        if more.is_empty() && reply_page + 1 >= reply_pages.len() {
                            state = State::FadingReply { stage: 0, next: Instant::now(), region };
                        } else if !control_pen_latched {
                            queued_gestures.push(touch::Gesture::Page(1));
                            control_pen_latched = true;
                        }
                    }
                    // The turn page: the pen marks. Ink lands like anywhere
                    // else; pen-up reads it against the hit map and the
                    // redraw absorbs it. On a note page there is no hit map —
                    // the pen annotates, and the ink simply stays.
                    State::SessionPage { .. } | State::NotePage { .. } => {
                        pen_down = true;
                        if s.tool == pen::Tool::Pen {
                            let r = 2 + s.pressure * 3 / pen::MAX_PRESSURE;
                            let d = user_ink.pen_point(&mut surf, s.x, s.y, r);
                            if !d.is_empty() {
                                ink_dirty.add(d.x0, d.y0, 0);
                                ink_dirty.add(d.x1, d.y1, 0);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        // ---- window-system events (qtfb close detection + pen fallback) ----
        let events = match disp.pump() {
            Ok(v) => v,
            Err(_) => break, // qtfb window closed
        };
        if !events.is_empty() {
            last_input = Instant::now();
        }
        for ev in events {
            if pen_dev.is_some() && matches!(ev.input_type,
                qtfb::INPUT_PEN_PRESS | qtfb::INPUT_PEN_UPDATE | qtfb::INPUT_PEN_RELEASE) {
                continue;
            }
            match ev.input_type {
                qtfb::INPUT_PEN_PRESS | qtfb::INPUT_PEN_UPDATE => {
                    stylus_on = true;
                    stylus_tapped = true;
                    if menu_press {
                        continue;
                    }
                    if let Some(menu) = tool_menu.as_ref() {
                        menu_press = true;
                        if menu.contains(ev.x, ev.y) {
                            queued_gestures.push(touch::Gesture::Tap(ev.x, ev.y));
                        } else if let Some(menu) = tool_menu.take() {
                            let (x, y, w, h) = menu.close(&mut surf).rect();
                            disp.update(x, y, w, h, false);
                            tool_menu_until = None;
                            idle_from_now(&mut state);
                        }
                        continue;
                    }
                    if controls_saved.is_some() && ev.y < 82 {
                        if !control_pen_latched {
                            queued_gestures.push(touch::Gesture::Tap(ev.x, ev.y));
                            control_pen_latched = true;
                        }
                        continue;
                    }
                    let selecting = selector.pressing()
                        || (kit.tip == tools::Tip::Select && learn_session.is_none());
                    if let (State::Listening { ref mut last_pen }, true) = (&mut state, selecting) {
                        let d = selector.pen(&mut surf, &mut user_ink, ev.x, ev.y);
                        if !d.is_empty() {
                            ink_dirty.add(d.x0, d.y0, 0);
                            ink_dirty.add(d.x1, d.y1, 0);
                        }
                        *last_pen = Some(Instant::now());
                    } else if let State::Listening { ref mut last_pen } = state {
                        // As on the raw path: ink never lands under a
                        // selection's marks.
                        if selector.active() {
                            let d = selector.drop(&mut surf);
                            ink_dirty.add(d.x0, d.y0, 0);
                            ink_dirty.add(d.x1, d.y1, 0);
                        }
                        pen_down = true;
                        let d = if kit.tip == tools::Tip::Eraser {
                            user_ink.erase_point(&mut surf, ev.x, ev.y, 22)
                        } else {
                            let pressure = ev.d.clamp(0, 100) * pen::MAX_PRESSURE / 100;
                            user_ink.pen_point_with(&mut surf, ev.x, ev.y, kit.brush.radius(pressure), kit.brush)
                        };
                        if !d.is_empty() {
                            ink_dirty.add(d.x0, d.y0, 0);
                            ink_dirty.add(d.x1, d.y1, 0);
                        }
                        *last_pen = Some(Instant::now());
                    } else if let State::Lingering { region, more } = &state {
                        if more.is_empty() && reply_page + 1 >= reply_pages.len() {
                            let region = *region;
                            state = State::FadingReply { stage: 0, next: Instant::now(), region };
                        } else if !control_pen_latched {
                            queued_gestures.push(touch::Gesture::Page(1));
                            control_pen_latched = true;
                        }
                    } else if matches!(state, State::System { .. } | State::Drawer { .. }
                        | State::ExpandedConversation { .. } | State::SessionPage { .. }
                        | State::NotePage { .. } | State::BriefPage { .. } | State::Chess { .. }) {
                        if !control_pen_latched {
                            queued_gestures.push(touch::Gesture::Tap(ev.x, ev.y));
                            control_pen_latched = true;
                        }
                    }
                }
                qtfb::INPUT_PEN_RELEASE => {
                    stylus_on = false;
                    control_pen_latched = false;
                    menu_press = false;
                    if selector.pressing() {
                        let d = selector.pen_up(&mut surf, &mut user_ink, &ui_font);
                        ink_dirty.add(d.x0, d.y0, 0);
                        ink_dirty.add(d.x1, d.y1, 0);
                        idle_from_now(&mut state);
                    }
                    if pen_down {
                        pen_down = false;
                        user_ink.pen_up();
                        if let State::Listening { ref mut last_pen } = state {
                            *last_pen = Some(Instant::now());
                            if let Some(ref session) = learn_session {
                                // Anchored marks, never shape recognition: a
                                // stroke landing in a decision box is a command.
                                if let Some(tick) = learn_mark(&mut user_ink, session, &ui_font, &mut surf, &disp) {
                                    learn_tick = Some(tick);
                                } else if learn_tap_advance
                                    && user_ink.last_stroke_is_tap()
                                    && user_ink.last_stroke_clear_of_rest(100)
                                {
                                    // The praise is on show and the child
                                    // tapped clear of their own ink: deal the
                                    // next page now — the tap is a NEW in
                                    // spirit. A dot near the writing is just
                                    // ink (an 'i' keeps its dot); writing
                                    // cancels only the timed auto-deal, so a
                                    // clear tap afterwards still turns the
                                    // page.
                                    let _ = user_ink.pop_stroke();
                                    learn_tick = Some(LearnTick::New);
                                }
                            } else if let Some(mode) = absorb_send_rule(&mut user_ink, &mut surf, &disp) {
                                send_mode = Some(mode);
                            }
                        }
                    }
                }
                qtfb::INPUT_TOUCH_PRESS => fallback_touch = Some(((ev.x, ev.y), (ev.x, ev.y))),
                qtfb::INPUT_TOUCH_UPDATE => {
                    if let Some((_, ref mut last)) = fallback_touch { *last = (ev.x, ev.y); }
                }
                qtfb::INPUT_TOUCH_RELEASE => {
                    if let Some((start, last)) = fallback_touch.take() {
                        // None where the travel means nothing; queue only real
                        // gestures rather than a reflex page flip.
                        queued_gestures.extend(touch::gesture_from_points(start, last));
                    }
                }
                _ => {}
            }
        }

        // ---- coalesced ink flush ----
        if !ink_dirty.is_empty() && last_flush.elapsed() >= flush_every {
            let (x, y, w, h) = ink_dirty.rect();
            disp.update(x, y, w, h, true);
            ink_dirty = BBox::empty();
            last_flush = Instant::now();
        }

        // ---- learn mode: an absorbed decision-box mark acts here ----
        if let Some(tick) = learn_tick.take() {
            // The child acted first: a pending auto-dealt page yields.
            learn_auto_at = None;
            learn_advance_pending = false;
            learn_tap_advance = false;
            if matches!(state, State::Listening { .. }) {
                if let Some(ref mut session) = learn_session {
                    // Marks the page answers locally: NEW deals, MENU opens
                    // the picker, and a picker choice deals what it names.
                    // A wrong race tick: the box to underline after the
                    // redraw. The race's clock is the penalty.
                    let mut race_miss: Option<BBox> = None;
                    let deal_locally = match tick {
                        LearnTick::New => {
                            session.next();
                            true
                        }
                        LearnTick::Menu => {
                            session.open_menu();
                            true
                        }
                        LearnTick::Choice(i) if session.is_menu() => session.choose_menu(i),
                        // A race tick is marked here and deals at once: the
                        // next question, the same one after a miss, or the
                        // finish line.
                        LearnTick::Choice(i) if session.is_race() => {
                            let chosen = session.hits.choices.get(i).copied();
                            match session.race_answer(i, Instant::now()) {
                                Some(learn::RaceStep::Wrong) => {
                                    race_miss = chosen;
                                    true
                                }
                                Some(_) => true,
                                None => false,
                            }
                        }
                        _ => false,
                    };
                    if deal_locally && session.page == learn::Page::Chess {
                        // The board opens over the menu; the kids' trainer
                        // keeps its kind across visits and starts at the
                        // kind the child's level suits.
                        if !chess_trainer.as_ref().is_some_and(|t| t.is_kids()) {
                            let kind = chess::Category::for_level(session.level());
                            chess_trainer = chess::Trainer::kids(kind, now_seed());
                        }
                        user_ink.clear();
                        session.draw(&mut surf, &ui_font);
                        if let Some(t) = chess_trainer.as_ref() {
                            open_chess(&mut state, &mut surf, &disp, &ui_font, &chess_font, t);
                        } else {
                            disp.full_refresh(surf.w, surf.h);
                        }
                    } else if deal_locally {
                        user_ink.clear();
                        session.draw(&mut surf, &ui_font);
                        if let Some(b) = race_miss {
                            learn::sheet::draw_look_again(&mut surf, &b);
                            let _ = learn::sheet::draw_feedback(&mut surf, &ui_font, "TRY AGAIN!", "", false, 0);
                        }
                        disp.full_refresh(surf.w, surf.h);
                    } else if let Some((i, reply)) = match tick {
                        LearnTick::Choice(i) => session.answer_choice(i).map(|r| (i, r)),
                        _ => None,
                    } {
                        // A tick box is marked here, at once. The verdict
                        // still travels the tutor's channel, so the check,
                        // the cheer, the score, the ladder, and the next
                        // page all behave exactly as they do for ink.
                        clear_feedback(&mut surf, &disp);
                        if let Some(&b) = session.hits.choices.get(i) {
                            session.hits.answer = b;
                        }
                        let (tx, rx) = mpsc::channel();
                        let _ = tx.send(Ok(Event::Ink(reply)));
                        drop(tx);
                        state = State::LearnMarking {
                            rx,
                            pulse: Instant::now(),
                            blot_on: false,
                            since: Instant::now(),
                            got: String::new(),
                        };
                    } else {
                    // A story choice tick must name a box that exists on this
                    // page; registering it also latches the label for the ask.
                    let tick_valid = match tick {
                        LearnTick::Choice(i) => session.choose(i).is_some(),
                        _ => true,
                    };
                    if !tick_valid {
                        // A stale mark (no such box): nothing to do.
                    } else {
                    match tick {
                        LearnTick::New | LearnTick::Menu => unreachable!("dealt locally above"),
                        // A choice tick is a DONE with the chosen box latched.
                        LearnTick::Done | LearnTick::Choice(_) => {
                            clear_feedback(&mut surf, &disp);
                            // Every box wants ink before the page commits —
                            // the child answers all the questions even though
                            // only the last is marked (the multi-question
                            // MVP). Play pages keep their single canvas.
                            let missing_ink = if !session.needs_ink() {
                                false
                            } else if session.hits.blanks.len() > 1 {
                                session.hits.blanks.iter().any(|b| !user_ink.has_ink_in(b))
                            } else {
                                !user_ink.has_ink_in(&session.hits.answer)
                            };
                            if missing_ink {
                                // An empty blank needs no oracle to mark.
                                turn_failed = true;
                                let nudge = match session.page {
                                    learn::Page::Play(_) => "Draw something first, then mark DONE.",
                                    _ if session.hits.blanks.len() > 1 => "Answer every box, then mark DONE.",
                                    _ => "Write your answer first, then mark DONE.",
                                };
                                let plan = plan_reply(&font, nudge, Some(learn::sheet::feedback_y()));
                                state = State::Replying { plan, next: Instant::now(), rx: None };
                            } else if let Some(ref o) = oracle {
                                // Practice sends the child's pen work alone
                                // on white: a digit written too big or over
                                // the printed box must reach the tutor whole
                                // and untangled — cropped or furniture-merged
                                // glyphs read as NO every time. Play pages
                                // keep the page crop: their drawings live on
                                // the canvas the game printed.
                                let sent = if matches!(session.page, learn::Page::Practice(_)) {
                                    // Only the graded (last) blank travels. A
                                    // crowded sheet keeps the catchment tight
                                    // so a neighbor row's digit stays home.
                                    let margin = if session.hits.blanks.len() > 1 { 30 } else { 80 };
                                    user_ink.ink_png(&session.hits.answer, margin, PNG_PATH)
                                } else {
                                    let crop = user_ink.crop_for(&session.hits.answer, 80);
                                    ink::region_png(&surf, crop, PNG_PATH)
                                        .map(|frame| learn_sent_frame = frame)
                                };
                                if let Err(e) = sent {
                                    eprintln!("g-pad: rasterize answer failed: {e}");
                                }
                                let ctx = oracle::TurnContext {
                                    instruction: Some(session.instruction()),
                                    // Story beats stay coherent across turns.
                                    history: session.story_history(),
                                    ..Default::default()
                                };
                                let (tx, rx) = mpsc::channel();
                                o.ask_with_model(PNG_PATH, &ctx, tx, learn_model.as_deref());
                                if std::env::var_os("RIDDLE_KEEP_PAGE").is_none() {
                                    let _ = std::fs::remove_file(PNG_PATH);
                                }
                                state = State::LearnMarking {
                                    rx,
                                    pulse: Instant::now(),
                                    blot_on: false,
                                    since: Instant::now(),
                                    got: String::new(),
                                };
                            } else {
                                turn_failed = true;
                                let plan = plan_reply(&font, &oracle_excuse("no oracle"),
                                    Some(learn::sheet::feedback_y()));
                                state = State::Replying { plan, next: Instant::now(), rx: None };
                            }
                        }
                    }
                    }
                    }
                }
            }
        }

        // ---- learn mode: a correct answer deals the next page by itself ----
        if let Some(at) = learn_auto_at {
            if pen_down {
                // The child went back to the page: let them.
                learn_auto_at = None;
            } else if at <= Instant::now() && matches!(state, State::Listening { .. }) && tool_menu.is_none() {
                learn_auto_at = None;
                learn_tap_advance = false;
                if let Some(ref mut session) = learn_session {
                    session.next();
                    user_ink.clear();
                    session.draw(&mut surf, &ui_font);
                    disp.full_refresh(surf.w, surf.h);
                }
            }
        }

        // ---- state machine ----
        state = match state {
            State::Listening { last_pen } => match last_pen {
                Some(t)
                    if learn_session.is_none()
                        && !pen_down
                        // The page is rasterized as it shows: the menu and
                        // a selection's marks must be off it first.
                        && tool_menu.is_none()
                        && !selector.active()
                        && (send_mode.is_some()
                            || (!idle_commit.is_zero() && t.elapsed() >= idle_commit))
                        && !user_ink.is_empty() =>
                {
                    let commit_mode = send_mode.take().unwrap_or(CommitMode::Capture);
                    // Overlays must not outlive the page they were opened
                    // over: the drink and the reply repaint beneath them, and
                    // their saved patches would restore stale pixels.
                    if let Some(saved) = banner_saved.take() {
                        ui::restore_page_banner(&mut surf, &saved);
                        let (bx, by) = ui::banner_origin();
                        disp.update(bx as i32, by as i32, ui::BANNER_W as i32, ui::BANNER_H as i32, false);
                        banner_until = None;
                    }
                    if region_all_white(&surf, user_ink.bbox) {
                        // Everything was erased before commit: nothing to commit.
                        user_ink.clear();
                        State::Listening { last_pen: None }
                    } else if oracle.is_none() {
                        // No spirit at all: don't eat ink that nothing will
                        // answer — leave the writing and put the reason below.
                        let y = prepare_reply_anchor(user_ink.bbox, &mut surf, &disp);
                        let plan = plan_reply(&font, &oracle_excuse("no oracle"), Some(y));
                        State::Replying { plan, next: Instant::now(), rx: None }
                    } else {
                        if let Err(e) = user_ink.to_png(&surf, PNG_PATH) {
                            eprintln!("g-pad: rasterize failed: {e}");
                        }
                        // Remember this page: strokes now (they're cleared
                        // after the drink), transcript/reply as they stream.
                        turn_id = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_secs())
                            .unwrap_or(0);
                        turn_strokes = user_ink.stroke_list().to_vec();
                        turn_reply.clear();
                        turn_transcript = None;
                        turn_failed = false;
                        reply_pages.clear();
                        reply_page = 0;
                        // Ask NOW: the model streams while the diary drinks the
                        // ink, hiding most of the reply latency in the animation.
                        let (tx, rx) = mpsc::channel();
                        if let Some(ref o) = oracle {
                            let ask_model = match commit_mode {
                                CommitMode::Ask => std::env::var("RIDDLE_OPENAI_ASK_MODEL").ok(),
                                CommitMode::Capture => None,
                            };
                            o.ask_with_model(PNG_PATH, &build_ctx(&store), tx, ask_model.as_deref());
                        }
                        // Both backends read the page before ask() returns; the
                        // writer's words don't need to sit on disk afterwards.
                        if std::env::var_os("RIDDLE_KEEP_PAGE").is_none() {
                            let _ = std::fs::remove_file(PNG_PATH);
                        }
                        let region = user_ink.bbox;
                        State::Drinking { stage: 0, next: Instant::now(), region, rx }
                    }
                }
                _ => State::Listening { last_pen },
            },

            State::Drinking { stage, next, region, rx } => {
                const STAGES: u32 = 14;
                if Instant::now() >= next {
                    ink::dissolve_pass(&mut surf, region, stage, STAGES);
                    let (x, y, w, h) = region.rect();
                    disp.update(x, y, w, h, true);
                    if stage + 1 >= STAGES {
                        user_ink.clear();
                        State::Thinking { rx, pulse: Instant::now(), blot_on: false, since: Instant::now(), wrote: region }
                    } else {
                        State::Drinking { stage: stage + 1, next: Instant::now() + Duration::from_millis(70), region, rx }
                    }
                } else {
                    State::Drinking { stage, next, region, rx }
                }
            }

            State::Thinking { rx, pulse, blot_on, since, wrote } => match rx.try_recv() {
                Ok(result) => {
                    surf.fill_rect((THINK_X - 14) as usize, (THINK_Y - 14) as usize, 28, 28, WHITE);
                    disp.update(THINK_X - 14, THINK_Y - 14, 28, 28, true);
                    // First streamed event: start writing now; keep the
                    // receiver so the rest of the reply can append itself.
                    match result {
                        Ok(Event::Show(id)) => {
                            // An incantation: the rest of this turn is the
                            // conjured memory, not a reply. (rx drops here.)
                            match conjure(&font, &store, id, &mut surf, &disp) {
                                Some(st) => st,
                                None => {
                                    eprintln!("g-pad: memory {id} is missing");
                                    let y = prepare_reply_anchor(wrote, &mut surf, &disp);
                                    let plan = plan_reply(&font, &oracle_excuse("lost page"), Some(y));
                                    turn_failed = true;
                                    State::Replying { plan, next: Instant::now(), rx: None }
                                }
                            }
                        }
                        Ok(Event::Ink(text)) => {
                            turn_reply.push_str(&text);
                            let y = prepare_reply_anchor(wrote, &mut surf, &disp);
                            let plan = plan_reply(&font, &text, Some(y));
                            State::Replying { plan, next: Instant::now(), rx: Some(rx) }
                        }
                        Ok(Event::Transcript(t)) => {
                            // Transcript with no prose (model skipped the
                            // reply): remember the words, keep waiting.
                            turn_transcript = Some(t);
                            State::Thinking { rx, pulse, blot_on, since, wrote }
                        }
                        Err(e) => {
                            eprintln!("g-pad: oracle failed: {e}");
                            turn_failed = true;
                            let y = prepare_reply_anchor(wrote, &mut surf, &disp);
                            let plan = plan_reply(&font, &oracle_excuse(&e), Some(y));
                            State::Replying { plan, next: Instant::now(), rx: None }
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    if since.elapsed() >= ORACLE_PATIENCE {
                        // The oracle never answered (stalled stream, dead pi):
                        // stop pulsing and say so instead of thinking forever.
                        eprintln!("g-pad: oracle timed out after {}s", ORACLE_PATIENCE.as_secs());
                        surf.fill_rect((THINK_X - 14) as usize, (THINK_Y - 14) as usize, 28, 28, WHITE);
                        disp.update(THINK_X - 14, THINK_Y - 14, 28, 28, true);
                        let y = prepare_reply_anchor(wrote, &mut surf, &disp);
                        let plan = plan_reply(&font, &oracle_excuse("timed out"), Some(y));
                        State::Replying { plan, next: Instant::now(), rx: None }
                    } else if pulse.elapsed() >= Duration::from_millis(600) {
                        let (cx, cy) = (THINK_X, THINK_Y);
                        if blot_on {
                            surf.fill_rect(cx as usize - 14, cy as usize - 14, 28, 28, WHITE);
                        } else {
                            surf.stamp(cx, cy, 9, BLACK);
                        }
                        disp.update(cx - 14, cy - 14, 28, 28, true);
                        State::Thinking { rx, pulse: Instant::now(), blot_on: !blot_on, since, wrote }
                    } else {
                        State::Thinking { rx, pulse, blot_on, since, wrote }
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => State::Listening { last_pen: None },
            },

            State::Replying { mut plan, next, mut rx } => {
                // More of the reply may still be streaming in: append each
                // new chunk below what is already planned, mid-animation.
                if let Some(ref r) = rx {
                    let drop_rx = match r.try_recv() {
                        Ok(Ok(Event::Ink(more))) => {
                            turn_reply.push_str(" ");
                            turn_reply.push_str(&more);
                            if !plan.leftover.is_empty() {
                                plan.leftover.push(' ');
                                plan.leftover.push_str(&more);
                            } else {
                                append_reply(&font, &mut plan, &more);
                            }
                            false
                        }
                        Ok(Ok(Event::Transcript(t))) => {
                            turn_transcript = Some(t);
                            false // the disconnect is still coming
                        }
                        Ok(Ok(Event::Show(_))) => {
                            eprintln!("g-pad: conjuring directive mid-reply ignored");
                            false
                        }
                        Ok(Err(e)) => {
                            eprintln!("g-pad: oracle failed mid-reply: {e}");
                            turn_failed = true;
                            true
                        }
                        Err(mpsc::TryRecvError::Disconnected) => true,
                        Err(mpsc::TryRecvError::Empty) => false,
                    };
                    if drop_rx {
                        rx = None;
                    }
                }
                if Instant::now() >= next {
                    let mut dirty = BBox::empty();
                    let mut budget = reply_points;
                    while budget > 0 && plan.stroke_i < plan.strokes.len() {
                        let stroke = &plan.strokes[plan.stroke_i];
                        if plan.point_i >= stroke.len() {
                            plan.stroke_i += 1;
                            plan.point_i = 0;
                            continue;
                        }
                        let (x, y) = stroke[plan.point_i];
                        if plan.point_i > 0 {
                            let (px, py) = stroke[plan.point_i - 1];
                            surf.brush_line(px, py, x, y, reply_w, BLACK);
                        } else {
                            surf.stamp(x, y, reply_w, BLACK);
                        }
                        dirty.add(x, y, reply_w + 2);
                        plan.point_i += 1;
                        budget -= 1;
                    }
                    if !dirty.is_empty() {
                        let (x, y, w, h) = dirty.rect();
                        disp.update(x, y, w, h, true);
                    }
                    if plan.stroke_i >= plan.strokes.len() && rx.is_none() {
                        // The turn is complete: the diary remembers it.
                        if !turn_failed && !turn_reply.is_empty() {
                            if let Some(ref mut s) = store {
                                s.append(
                                    turn_id,
                                    turn_transcript.as_deref().unwrap_or(""),
                                    turn_reply.trim(),
                                    &turn_strokes,
                                );
                            }
                        }
                        turn_strokes = Vec::new();
                        if !plan.shown.is_empty() {
                            reply_pages.push(plan.shown.clone());
                            reply_page = reply_pages.len() - 1;
                        }
                        let region = plan.region;
                        let more = plan.leftover;
                        State::Lingering { region, more }
                    } else {
                        State::Replying { plan, next: Instant::now() + Duration::from_millis(14), rx }
                    }
                } else {
                    State::Replying { plan, next, rx }
                }
            }

            State::Lingering { region, more } => {
                if learn_session.is_some() {
                    // Learn feedback stays painted; the page listens again at
                    // once so the child can keep writing or retry. A YES
                    // verdict starts the dwell that deals the next page.
                    if learn_advance_pending {
                        learn_advance_pending = false;
                        learn_tap_advance = true;
                        learn_auto_at = learn_next_dwell.map(|d| Instant::now() + d);
                    }
                    State::Listening { last_pen: None }
                } else {
                    State::Lingering { region, more }
                }
            }

            State::LearnMarking { rx, pulse, blot_on, since, mut got } => {
                // The thinking blot pulses above the DONE box the child marked.
                // A tick-box page has no DONE box: the blot sits over the
                // ticked box instead.
                let (bx, by) = learn_session
                    .as_ref()
                    .map(|s| if s.hits.done.is_empty() { s.hits.answer } else { s.hits.done })
                    .filter(|b| !b.is_empty())
                    .map(|b| ((b.x0 + b.x1) / 2, (b.y0 - 40).max(20)))
                    .unwrap_or((THINK_X, THINK_Y));
                let clear_blot = |surf: &mut Surface, disp: &display::Display| {
                    surf.fill_rect((bx - 14).max(0) as usize, (by - 14).max(0) as usize, 28, 28, WHITE);
                    disp.update(bx - 14, by - 14, 28, 28, true);
                };
                match rx.try_recv() {
                    Ok(Ok(Event::Ink(text))) => {
                        if !got.is_empty() {
                            got.push(' ');
                        }
                        got.push_str(&text);
                        State::LearnMarking { rx, pulse, blot_on, since, got }
                    }
                    // Conjuring and transcription have no meaning on a worksheet.
                    Ok(Ok(_)) => State::LearnMarking { rx, pulse, blot_on, since, got },
                    Ok(Err(e)) => {
                        eprintln!("g-pad: tutor failed: {e}");
                        clear_blot(&mut surf, &disp);
                        turn_failed = true;
                        let plan = plan_reply(&font, &oracle_excuse(&e), Some(learn::sheet::feedback_y()));
                        State::Replying { plan, next: Instant::now(), rx: None }
                    }
                    Err(mpsc::TryRecvError::Empty) => {
                        if since.elapsed() >= ORACLE_PATIENCE {
                            eprintln!("g-pad: tutor timed out after {}s", ORACLE_PATIENCE.as_secs());
                            clear_blot(&mut surf, &disp);
                            turn_failed = true;
                            let plan = plan_reply(&font, &oracle_excuse("timed out"), Some(learn::sheet::feedback_y()));
                            State::Replying { plan, next: Instant::now(), rx: None }
                        } else if pulse.elapsed() >= Duration::from_millis(600) {
                            if blot_on {
                                surf.fill_rect((bx - 14).max(0) as usize, (by - 14).max(0) as usize, 28, 28, WHITE);
                            } else {
                                surf.stamp(bx, by, 9, BLACK);
                            }
                            disp.update(bx - 14, by - 14, 28, 28, true);
                            State::LearnMarking { rx, pulse: Instant::now(), blot_on: !blot_on, since, got }
                        } else {
                            State::LearnMarking { rx, pulse, blot_on, since, got }
                        }
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        clear_blot(&mut surf, &disp);
                        let mut text = String::new();
                        let mut text_y = learn::sheet::feedback_y();
                        // Practice verdicts are stamped in print, not written
                        // in the reply hand — no animation to sit through.
                        let mut stamped = false;
                        if let Some(ref mut session) = learn_session {
                            match learn_flavor(session) {
                                LearnFlavor::Practice => {
                                    let (verdict, fb) = learn::verdict::parse(got.trim());
                                    session.record(verdict);
                                    let answer = session.hits.answer;
                                    let mut mark_dirty = BBox::empty();
                                    match verdict {
                                        learn::Verdict::Yes => {
                                            // The winning answer stays on show, but
                                            // the tracked ink is dropped so a second
                                            // DONE cannot resubmit it (or a mixture).
                                            user_ink.clear();
                                            if session.advance_chain() {
                                                // A bond chain prints the answer
                                                // and rings its next blank; the
                                                // page stays until the last one.
                                                session.draw(&mut surf, &ui_font);
                                                disp.full_refresh(surf.w, surf.h);
                                            } else {
                                                mark_dirty = if session.is_choice_page() {
                                                    learn::sheet::draw_check_under(&mut surf, &answer)
                                                } else {
                                                    learn::sheet::draw_check(&mut surf, &answer)
                                                };
                                                // Once the praise is written, the next
                                                // page deals itself — no second tap.
                                                learn_advance_pending = true;
                                            }
                                        }
                                        learn::Verdict::Almost | learn::Verdict::No => {
                                            // A clean retry: repaint the sheet so the
                                            // next attempt is written into an empty
                                            // blank, never on top of the last one —
                                            // the tutor must only ever be shown one
                                            // answer at a time.
                                            user_ink.clear();
                                            session.draw(&mut surf, &ui_font);
                                            learn::sheet::draw_look_again(&mut surf, &answer);
                                            disp.full_refresh(surf.w, surf.h);
                                        }
                                        // An unreadable verdict moves nothing: the ink
                                        // stays, and DONE can simply be marked again.
                                        learn::Verdict::Unknown => {}
                                    }
                                    if !mark_dirty.is_empty() {
                                        let (x, y, w, h) = mark_dirty.rect();
                                        disp.update(x, y, w, h, true);
                                    }
                                    // The child's channel is the marks and the
                                    // big cheer; the hint line is the grown-up's.
                                    let hint = if verdict == learn::Verdict::Unknown && fb.hint.trim().is_empty() {
                                        oracle_excuse("empty reply")
                                    } else {
                                        fb.hint.clone()
                                    };
                                    // A YES also shows what it scored; every
                                    // other verdict keeps the strip as it was.
                                    let award = if verdict == learn::Verdict::Yes {
                                        session.last_award()
                                    } else {
                                        0
                                    };
                                    // A trophy or a new level outshouts the
                                    // tutor's cheer, once.
                                    let celebration = session.take_celebration();
                                    let cheer = match celebration {
                                        Some(c) if verdict == learn::Verdict::Yes => c.to_string(),
                                        _ => fb.cheer.clone(),
                                    };
                                    let region = learn::sheet::draw_feedback(
                                        &mut surf, &ui_font, &cheer, &hint,
                                        verdict == learn::Verdict::Yes, award,
                                    );
                                    let (x, y, w, h) = region.rect();
                                    disp.update(x, y, w, h, true);
                                    stamped = true;
                                }
                                LearnFlavor::Critter => {
                                    // The pad's turn: a few pen strokes that
                                    // grow the child's picture. The model
                                    // authors them; the pad guarantees they
                                    // attach (and decorates by itself when a
                                    // reply carries no strokes at all).
                                    let turn = learn::games::parse_draw_turn(got.trim());
                                    let strokes = if turn.strokes.is_empty() {
                                        learn::games::deco_strokes(
                                            &learn_sent_frame, &user_ink.bbox,
                                        )
                                    } else {
                                        turn.strokes
                                    };
                                    let dirty = learn::games::play_strokes(
                                        &mut surf, &learn_sent_frame,
                                        &session.hits.answer,
                                        user_ink.stroke_list(), &strokes,
                                    );
                                    if !dirty.is_empty() {
                                        let (x, y, w, h) = dirty.rect();
                                        disp.update(x, y, w, h, true);
                                    }
                                    session.critter_turn();
                                    text = if turn.caption.trim().is_empty() {
                                        "My turn! Now you add more.".to_string()
                                    } else {
                                        turn.caption
                                    };
                                }
                                LearnFlavor::Guess => {
                                    text = if got.trim().is_empty() {
                                        "Hmm. Draw one more clue!".to_string()
                                    } else {
                                        got.trim().to_string()
                                    };
                                }
                                LearnFlavor::Story => {
                                    // A fresh scene: log the beat, offer the next
                                    // three doors, clear the stage for doodling.
                                    let (beat, choices) = learn::games::parse_story(got.trim());
                                    session.story_advance(beat.clone(), choices);
                                    user_ink.clear();
                                    session.draw(&mut surf, &ui_font);
                                    disp.full_refresh(surf.w, surf.h);
                                    text_y = learn::games::story_text_y();
                                    text = if beat.trim().is_empty() {
                                        "And then... hmm. Mark a box!".to_string()
                                    } else {
                                        beat
                                    };
                                }
                            }
                        }
                        // A Learn turn never enters the diary's memory.
                        turn_failed = true;
                        if stamped {
                            // Feedback is already on the page; listen again at
                            // once, and a YES starts the deal-next dwell.
                            if learn_advance_pending {
                                learn_advance_pending = false;
                                learn_tap_advance = true;
                                learn_auto_at = learn_next_dwell.map(|d| Instant::now() + d);
                            }
                            State::Listening { last_pen: None }
                        } else {
                            let plan = plan_reply(&font, &text, Some(text_y));
                            State::Replying { plan, next: Instant::now(), rx: None }
                        }
                    }
                }
            }


            State::Conjuring { mut plan, next, saved } => {
                if stylus_tapped {
                    // The writer interrupts: today's page returns at once.
                    surf.paste_rect(0, 0, SCREEN_W, SCREEN_H, &saved);
                    disp.full_refresh(surf.w, surf.h);
                    State::MemoryShown { saved: None, until: Instant::now(), region: plan.region }
                } else if Instant::now() >= next {
                    // The memory pours back faster than Tom writes: it is
                    // remembered, not composed.
                    let mut dirty = BBox::empty();
                    let mut budget = 48;
                    while budget > 0 && plan.stroke_i < plan.strokes.len() {
                        let stroke = &plan.strokes[plan.stroke_i];
                        if plan.point_i >= stroke.len() {
                            plan.stroke_i += 1;
                            plan.point_i = 0;
                            continue;
                        }
                        let (x, y, r) = stroke[plan.point_i];
                        if plan.point_i > 0 {
                            let (px, py, pr) = stroke[plan.point_i - 1];
                            surf.brush_line(px, py, x, y, r.min(pr + 1), FADED);
                        } else {
                            surf.stamp(x, y, r, FADED);
                        }
                        dirty.add(x, y, r + 2);
                        plan.point_i += 1;
                        budget -= 1;
                    }
                    if !dirty.is_empty() {
                        let (x, y, w, h) = dirty.rect();
                        disp.update(x, y, w, h, true);
                    }
                    if plan.stroke_i >= plan.strokes.len() {
                        let region = plan.region;
                        State::MemoryShown {
                            saved: Some(saved),
                            until: Instant::now() + Duration::from_secs(120),
                            region,
                        }
                    } else {
                        State::Conjuring { plan, next: Instant::now() + Duration::from_millis(10), saved }
                    }
                } else {
                    State::Conjuring { plan, next, saved }
                }
            }

            State::MemoryShown { saved, until, region } => match saved {
                Some(s) => {
                    if stylus_tapped || Instant::now() >= until {
                        // The paper swallows its memory; today's page returns.
                        surf.paste_rect(0, 0, SCREEN_W, SCREEN_H, &s);
                        disp.full_refresh(surf.w, surf.h);
                        eprintln!("g-pad: memory dismissed");
                        State::MemoryShown { saved: None, until, region }
                    } else {
                        State::MemoryShown { saved: Some(s), until, region }
                    }
                }
                // Dismissed: swallow the closing touch, listen again on pen-up.
                None if stylus_on => State::MemoryShown { saved: None, until, region },
                None => State::Listening { last_pen: None },
            },

            State::Drawer { panel, return_to } => match panel {
                Some(p) => State::Drawer { panel: Some(p), return_to },
                None if stylus_on => State::Drawer { panel: None, return_to },
                None => *return_to,
            },
            State::ExpandedConversation { panel, return_to } => match panel {
                Some(p) => State::ExpandedConversation { panel: Some(p), return_to },
                None if stylus_on => State::ExpandedConversation { panel: None, return_to },
                None => *return_to,
            },
            s @ State::System { .. } => s,
            // The turn page rests until the reader closes it — except the
            // scribe: a transcription under way is collected here, offered
            // when whole, and expired when it goes stale.
            State::SessionPage { session, remaining, stale, armed, mut status, mut controls,
                page, saved, return_to, note, scribe } => {
                let (scribe, status_change, redraw) = scribe_tick(scribe, ORACLE_PATIENCE);
                if let Some(s) = status_change {
                    status = s;
                }
                if redraw {
                    redraw_session_page(&mut surf, &disp, &ui_font, &session, remaining, stale,
                        armed, status.as_deref(), page, &vocab, &scribe, &note, &mut controls);
                }
                State::SessionPage { session, remaining, stale, armed, status, controls,
                    page, saved, return_to, note, scribe }
            }
            s @ State::NotePage { .. } => s,
            s @ State::BriefPage { .. } => s,
            s @ State::Chess { .. } => s,

            State::FadingReply { stage, next, region } => {
                const STAGES: u32 = 10;
                if Instant::now() >= next {
                    ink::dissolve_pass(&mut surf, region, stage, STAGES);
                    let (x, y, w, h) = region.rect();
                    disp.update(x, y, w, h, true);
                    if stage + 1 >= STAGES {
                        disp.full_refresh(surf.w, surf.h);
                        State::Listening { last_pen: None }
                    } else {
                        State::FadingReply { stage: stage + 1, next: Instant::now() + Duration::from_millis(80), region }
                    }
                } else {
                    State::FadingReply { stage, next, region }
                }
            }
        };

        stylus_tapped = false;
        std::thread::sleep(Duration::from_millis(2));
    }

    eprintln!("g-pad: the pad closes");
    disp.terminate();
    Ok(())
}

fn memory_turns() -> usize {
    std::env::var("RIDDLE_MEMORY_TURNS").ok().and_then(|v| v.parse().ok()).unwrap_or(6)
}

const TOP_WRITING_LINE: i32 = 144;
const GRID_LINE: i32 = 216;
/// Room a below-writing reply needs before we give up and use the top line.
const BELOW_WRITING_MIN_ROOM: i32 = 900;
/// Gap between the drunk ink and a below-writing reply.
const BELOW_WRITING_GAP: i32 = 48;

/// Replies always start at the top writing line so a normal-length answer
/// fits. The drink already took the writer's ink; erase that ghost locally
/// (no full-page flash) so Tom is not writing through it.
fn prepare_reply_anchor(wrote: BBox, surf: &mut Surface, disp: &display::Display) -> i32 {
    if !wrote.is_empty() {
        let (x, y, w, h) = wrote.rect();
        surf.fill_rect(x as usize, y as usize, w as usize, h as usize, WHITE);
        disp.update(x, y, w, h, true);
    }
    reply_anchor(wrote)
}

fn reply_anchor(_wrote: BBox) -> i32 {
    TOP_WRITING_LINE
}

/// Parked: first grid line below the writer's ink, or the top writing line if
/// a useful reply cannot fit. For a future mode where the entry and Tom's
/// reply share the page instead of the reply taking the whole sheet.
#[allow(dead_code)]
fn reply_below_writing(wrote: BBox) -> (i32, bool) {
    if wrote.is_empty() { return (TOP_WRITING_LINE, false); }
    let below = wrote.y1 + BELOW_WRITING_GAP;
    let anchored = ((below + GRID_LINE - 1) / GRID_LINE) * GRID_LINE;
    if anchored > SCREEN_H as i32 - BELOW_WRITING_MIN_ROOM {
        (TOP_WRITING_LINE, true)
    } else {
        (anchored.max(TOP_WRITING_LINE), false)
    }
}

/// Flip between the pad and the kids' tutor and land on the chosen page,
/// clean: the ink goes, the sheet is wiped, and a fresh tutor session is
/// dealt when the tutor is what was chosen. The caller settles its own
/// state and any Learn timers it holds.
fn toggle_learn(prefs: &mut preferences::Preferences, surf: &mut Surface, disp: &display::Display,
    ui_font: &FontRef, user_ink: &mut ink::Ink, learn_session: &mut Option<learn::Session>) {
    prefs.page = match prefs.page {
        preferences::Page::Learn => preferences::Page::Pad,
        preferences::Page::Pad => preferences::Page::Learn,
    };
    let _ = prefs.save();
    user_ink.clear();
    surf.fill_rect(0, 0, SCREEN_W, SCREEN_H, WHITE);
    ui::draw_corner(surf);
    *learn_session = match prefs.page {
        preferences::Page::Learn => {
            let mut s = learn::Session::start();
            s.draw(surf, ui_font);
            Some(s)
        }
        preferences::Page::Pad => None,
    };
    disp.full_refresh(surf.w, surf.h);
}

/// Open the drawer over whatever is on screen — the canvas, an open turn
/// page, a note page, or the SYSTEM page. What was open rides in
/// `return_to`, so closing the drawer puts it back. The swipe lands on the
/// AGENTS board; ← VAULT from a note page lands on the vault listing; the
/// other tabs stay one tap away. CORPUS opens here from the SYSTEM page.
fn open_drawer(state: &mut State, surf: &mut Surface, disp: &display::Display,
    ui_font: &FontRef, store: &Option<memory::MemoryStore>, selection: Option<usize>,
    kind: ui::DrawerKind) {
    let old = std::mem::replace(state, State::Listening { last_pen: None });
    let panel = ui::Drawer::open(surf, kind, selection, 0, None);
    let snapshot = oracle::context_snapshot(store, memory_turns());
    ui::draw_drawer(surf, ui_font, store, &snapshot, &panel);
    disp.update(0, 0, ui::PANEL_W as i32, SCREEN_H as i32, false);
    *state = State::Drawer { panel: Some(panel), return_to: Box::new(old) };
}

/// Open the SYSTEM page over whatever is on the canvas; the canvas comes
/// back on close. A Learn auto-deal pending under it is cancelled, as the
/// control strip does: the page must not be torn away by a timer.
fn open_system(state: &mut State, surf: &mut Surface, disp: &display::Display, ui_font: &FontRef,
    prefs: preferences::Preferences, view: &system::draw::View, learn_auto_at: &mut Option<Instant>) {
    *learn_auto_at = None;
    let old = std::mem::replace(state, State::Listening { last_pen: None });
    let saved = surf.copy_rect(0, 0, SCREEN_W, SCREEN_H);
    let mut page = Box::new(system::Page::default());
    system::draw::draw(surf, ui_font, &mut page, view, prefs);
    disp.update(0, 0, SCREEN_W as i32, SCREEN_H as i32, false);
    *state = State::System { page, saved, return_to: Box::new(old) };
}

/// What the SYSTEM page shows, gathered fresh from the environment, the
/// presets and the device for one draw.
fn system_view(presets: &[presets::Preset], overrides: &overrides::Overrides, tool: tools::Tip) -> system::draw::View {
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    system::draw::View {
        presets: presets.to_vec(),
        active_preset: presets::active(presets, std::env::var("RIDDLE_OPENAI_BASE").ok().as_deref()),
        base: env("RIDDLE_OPENAI_BASE"),
        model: env("RIDDLE_OPENAI_MODEL"),
        ask_model: env("RIDDLE_OPENAI_ASK_MODEL"),
        reasoning: env("RIDDLE_OPENAI_REASONING"),
        max_tokens: env_u32("RIDDLE_OPENAI_MAX_TOKENS", 2000),
        key_set: std::env::var("RIDDLE_OPENAI_KEY").is_ok_and(|k| !k.is_empty()),
        overrides_count: overrides.len(),
        palm_ms: env_u64("RIDDLE_PALM_MS", 500),
        tool,
        tutor_model: env("RIDDLE_LEARN_MODEL"),
        dwell_ms: env_u64("RIDDLE_LEARN_NEXT_MS", 5000),
        facts: system::device::gather(),
    }
}

/// Step a model name through the active preset's `models` list, clamping at
/// the ends; a name not in the list starts from the first entry. A CUSTOM
/// base has no list, so the value is left alone and the notice says so.
fn step_in_preset(key: &str, dir: i8, presets: &[presets::Preset], overrides: &mut overrides::Overrides)
    -> Result<(), &'static str> {
    let base = std::env::var("RIDDLE_OPENAI_BASE").ok();
    let Some(preset) = presets::active(presets, base.as_deref()).and_then(|i| presets.get(i)) else {
        return Err("CUSTOM BASE: NO MODEL LIST");
    };
    let Some(first) = preset.models.first() else { return Err("PRESET HAS NO MODEL LIST") };
    let current = std::env::var(key).unwrap_or_default();
    let next = match preset.models.iter().position(|m| *m == current) {
        Some(i) => {
            let j = if dir > 0 { (i + 1).min(preset.models.len() - 1) } else { i.saturating_sub(1) };
            &preset.models[j]
        }
        None => first,
    };
    overrides.set(key, next);
    Ok(())
}

/// What the pad loop does after a tap on the SYSTEM page.
enum After {
    Stay,
    Closed,
    Leave,
}

/// One tap on the SYSTEM page: read the hit map, act, redraw the page.
/// ORACLE changes re-spawn the oracle; INPUT and LEARN changes re-read the
/// values the loop captured at boot. See docs/plans/2026-09-15-system-page-design.md.
#[allow(clippy::too_many_arguments)]
fn system_tap(x: i32, y: i32, state: &mut State, surf: &mut Surface, disp: &display::Display,
    ui_font: &FontRef, hand: &FontRef, prefs: &mut preferences::Preferences, idle_commit: &mut Duration,
    overrides: &mut overrides::Overrides, presets: &[presets::Preset],
    oracle: &mut Option<oracle::Oracle>, store: &Option<memory::MemoryStore>, tip: &mut tools::Tip,
    palm_holdoff: &mut Duration, learn_next_dwell: &mut Option<Duration>, learn_model: &mut Option<String>,
    sleep_requested: &mut bool,
    learn_session: &mut Option<learn::Session>, user_ink: &mut ink::Ink,
    drawer_selection: &mut Option<usize>, drawer_scroll: &mut i32,
    learn_advance_pending: &mut bool, learn_auto_at: &mut Option<Instant>, learn_tap_advance: &mut bool) -> After {
    use system::wifi::Cmd;
    use system::{step, Act, Outcome, Section, DWELL_MS, IDLE_MS, MAX_TOKENS, PALM_MS, REASONING, SLEEP_MIN};

    let State::System { page, .. } = state else { return After::Stay };
    let act = page.hits.at(x, y);
    let now = Instant::now();
    // Any tap that is not on a destructive row disarms — blank space too.
    let disarmed = page.arm.armed().is_some() && !act.is_some_and(Act::is_destructive);
    if disarmed {
        page.arm.clear();
    }
    let Some(act) = act else {
        if disarmed {
            system::draw::draw(surf, ui_font, page, &system_view(presets, overrides, *tip), *prefs);
            disp.update(0, 0, SCREEN_W as i32, SCREEN_H as i32, false);
        }
        return After::Stay;
    };
    let mut reopen_oracle = false;
    let mut reread = false;
    page.notice = None;
    match act {
        Act::Tab(s) => {
            page.section = s;
            page.phone = None;
            page.join = None;
            if s == Section::Wifi && page.wifi.begin("READING") {
                system::wifi::spawn(Cmd::Refresh, page.wifi_tx.clone());
            }
        }
        Act::Close => {
            close_overlay(state, surf, disp, drawer_selection, drawer_scroll);
            return After::Closed;
        }
        Act::SetMode(mode) => { prefs.mode = mode; let _ = prefs.save(); }
        Act::ToggleIdle => {
            prefs.idle_send_ms = if prefs.idle_send_ms == 0 { 2800 } else { 0 };
            *idle_commit = Duration::from_millis(prefs.idle_send_ms); let _ = prefs.save();
        }
        Act::StepIdle(d) => {
            prefs.idle_send_ms = step(&IDLE_MS, prefs.idle_send_ms, d);
            *idle_commit = Duration::from_millis(prefs.idle_send_ms); let _ = prefs.save();
        }
        Act::StepPalm(d) => {
            let next = step(&PALM_MS, env_u64("RIDDLE_PALM_MS", 500), d);
            overrides.set("RIDDLE_PALM_MS", &next.to_string());
            reread = true;
        }
        Act::Preset(i) => {
            if let Some(p) = presets.get(i) {
                overrides.set("RIDDLE_OPENAI_BASE", &p.base);
                overrides.set("RIDDLE_OPENAI_MODEL", &p.model);
                overrides.set("RIDDLE_OPENAI_REASONING", &p.reasoning);
                reopen_oracle = true;
            }
        }
        Act::StepModel(d) => match step_in_preset("RIDDLE_OPENAI_MODEL", d, presets, overrides) {
            Ok(()) => reopen_oracle = true,
            Err(why) => page.notice = Some(why.into()),
        },
        Act::StepAskModel(d) => {
            if let Err(why) = step_in_preset("RIDDLE_OPENAI_ASK_MODEL", d, presets, overrides) {
                page.notice = Some(why.into());
            }
        }
        Act::StepReasoning(d) => {
            let current = std::env::var("RIDDLE_OPENAI_REASONING").unwrap_or_default();
            overrides.set("RIDDLE_OPENAI_REASONING", step(&REASONING, current.as_str(), d));
            reopen_oracle = true;
        }
        Act::StepMaxTokens(d) => {
            let next = step(&MAX_TOKENS, env_u32("RIDDLE_OPENAI_MAX_TOKENS", 2000), d);
            overrides.set("RIDDLE_OPENAI_MAX_TOKENS", &next.to_string());
            reopen_oracle = true;
        }
        Act::ResetOverrides => {
            if overrides.is_empty() {
                page.notice = Some("NO OVERRIDES".into());
            } else {
                overrides.reset();
                reopen_oracle = true;
                reread = true;
            }
        }
        Act::Corpus => {
            // The drawer opens over the page and puts it back on close, so
            // the reader lands where they were: on DEVICE.
            open_drawer(state, surf, disp, ui_font, store, None, ui::DrawerKind::Corpus);
            return After::Closed;
        }
        Act::ToggleTool => *tip = tip.flipped(),
        Act::ToggleLearn => {
            // Land directly on the chosen page, clean.
            close_overlay(state, surf, disp, drawer_selection, drawer_scroll);
            *learn_advance_pending = false;
            *learn_auto_at = None;
            *learn_tap_advance = false;
            toggle_learn(prefs, surf, disp, ui_font, user_ink, learn_session);
            *state = State::Listening { last_pen: None };
            return After::Closed;
        }
        Act::StepTutorModel(d) => match step_in_preset("RIDDLE_LEARN_MODEL", d, presets, overrides) {
            Ok(()) => reread = true,
            Err(why) => page.notice = Some(why.into()),
        },
        Act::StepDwell(d) => {
            let next = step(&DWELL_MS, env_u64("RIDDLE_LEARN_NEXT_MS", 5000), d);
            overrides.set("RIDDLE_LEARN_NEXT_MS", &next.to_string());
            reread = true;
        }
        Act::WifiSelect(id) => {
            if let Some(cmd) = page.wifi.select(id) {
                if page.wifi.begin("JOINING") {
                    system::wifi::spawn(cmd, page.wifi_tx.clone());
                }
            }
        }
        Act::WifiPhone => {
            if page.wifi.busy.is_none() {
                page.phone = Some(system::phone::Setup::start());
            }
        }
        Act::WifiCancelPhone => {
            page.phone = None;
            if page.wifi.begin("READING") {
                system::wifi::spawn(Cmd::Refresh, page.wifi_tx.clone());
            }
        }
        Act::WifiRescan => {
            if page.wifi.begin("SCANNING") {
                system::wifi::spawn(Cmd::Scan, page.wifi_tx.clone());
            }
        }
        Act::WifiMore => {
            if let Some(next) = page.wifi.next_offset {
                page.wifi.offset = next;
            }
        }
        Act::WifiNew(i) => match page.wifi.new_network(i) {
            Some((ssid, true)) => page.join = Some(system::Join::new(ssid)),
            Some((ssid, false)) => {
                if page.wifi.begin("JOINING") {
                    system::wifi::spawn(Cmd::Join { ssid, password: None }, page.wifi_tx.clone());
                }
            }
            None => {}
        },
        Act::Key(key) => {
            let outcome = page.join.as_mut().map(|j| j.keyboard.press(key));
            match outcome {
                Some(system::keyboard::Outcome::Cancel) => page.join = None,
                Some(system::keyboard::Outcome::Go) => {
                    if let Some(join) = page.join.take() {
                        if page.wifi.begin("JOINING") {
                            let cmd = Cmd::Join { ssid: join.ssid, password: Some(join.keyboard.text) };
                            system::wifi::spawn(cmd, page.wifi_tx.clone());
                        }
                    }
                }
                _ => {}
            }
        }
        Act::Sleep => {
            *sleep_requested = true;
            close_overlay(state, surf, disp, drawer_selection, drawer_scroll);
            return After::Closed;
        }
        Act::StepAutoSleep(d) => {
            prefs.sleep_after_min = step(&SLEEP_MIN, prefs.sleep_after_min, d);
            let _ = prefs.save();
        }
        Act::Leave => {
            eprintln!("g-pad: leave from system");
            return After::Leave;
        }
        Act::Reboot | Act::PowerOff => match page.arm.tap(act, now) {
            Outcome::Armed(_) => {}
            Outcome::Confirmed(confirmed) => {
                let (verb, card) = if confirmed == Act::Reboot {
                    ("reboot", splash::Card::Restart)
                } else {
                    ("poweroff", splash::Card::PowerOff)
                };
                eprintln!("g-pad: {verb} from system");
                // The card goes up first; the OS draws its twin once we have
                // let go of the panel. `systemctl` returns as soon as the job
                // is queued, so leave right away: staying in the loop would
                // let a stray tap redraw the page over the card before the
                // unit is stopped.
                splash::draw(surf, hand, ui_font, card);
                disp.full_refresh(SCREEN_W, SCREEN_H);
                match std::process::Command::new("systemctl").arg(verb).status() {
                    Ok(s) if s.success() => return After::Leave,
                    Ok(s) => page.notice = Some(format!("{verb} failed: {s}").to_uppercase()),
                    Err(e) => page.notice = Some(format!("{verb} failed: {e}").to_uppercase()),
                }
            }
        },
    }
    if reopen_oracle {
        match oracle::Oracle::spawn(store.is_some()) {
            Ok(o) => {
                *oracle = Some(o);
                page.notice = Some("ORACLE READY".into());
            }
            Err(e) => page.notice = Some(format!("ORACLE UNCHANGED: {e}").to_uppercase()),
        }
    }
    if reread {
        *palm_holdoff = env_ms("RIDDLE_PALM_MS", 500);
        *learn_next_dwell = learn_dwell_from_env();
        *learn_model = learn_model_from_env();
    }
    system::draw::draw(surf, ui_font, page, &system_view(presets, overrides, *tip), *prefs);
    disp.update(0, 0, SCREEN_W as i32, SCREEN_H as i32, false);
    After::Stay
}

/// Put the chess board over the page; the page underneath comes back when it
/// closes.
fn open_chess(state: &mut State, surf: &mut Surface, disp: &display::Display, ui_font: &FontRef,
    chess_font: &FontRef, t: &chess::Trainer) {
    eprintln!("g-pad: chess opens ({} near {})", t.category.label(), t.target);
    let saved = surf.copy_rect(0, 0, SCREEN_W, SCREEN_H);
    let old = std::mem::replace(state, State::Listening { last_pen: None });
    *state = State::Chess { saved, return_to: Box::new(old) };
    chess::draw::draw(surf, ui_font, chess_font, t);
    disp.full_refresh(surf.w, surf.h);
}

fn now_seed() -> u32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as u32)
        .unwrap_or(1)
}

fn close_overlay(state: &mut State, surf: &mut Surface, disp: &display::Display,
    selection: &mut Option<usize>, scroll: &mut i32) {
    let old = std::mem::replace(state, State::Listening { last_pen: None });
    match old {
        State::Drawer { panel: Some(p), return_to } | State::ExpandedConversation { panel: Some(p), return_to } => {
            *selection = p.selection; *scroll = p.scroll;
            let region = p.close(surf); let (x, y, w, h) = region.rect(); disp.update(x, y, w, h, false);
            *state = *return_to;
        }
        State::System { saved, return_to, .. } | State::SessionPage { saved, return_to, .. }
        | State::NotePage { saved, return_to, .. } | State::BriefPage { saved, return_to }
        | State::Chess { saved, return_to } => {
            surf.paste_rect(0, 0, SCREEN_W, SCREEN_H, &saved);
            disp.update(0, 0, SCREEN_W as i32, SCREEN_H as i32, false); *state = *return_to;
        }
        other => *state = other,
    }
}

/// Read the stroke just finished on the turn page against the hit map, act,
/// and redraw — the redraw absorbs the ink, so a command leaves no mark.
///
/// Approval is tiered by consequence, and until the hub reports tiers every
/// pending action counts as destructive: the first tick arms the box, the
/// second sends. Reject is always cheaper — a strike takes effect at once.
/// See docs/anthink-interaction.md.
#[allow(clippy::too_many_arguments)]
fn session_page_mark(state: &mut State, ink: &mut ink::Ink, surf: &mut Surface,
    disp: &display::Display, ui_font: &FontRef, oracle: &Option<oracle::Oracle>,
    vocab: &[(String, String)]) {
    let Some(stroke) = ink.stroke_list().last().cloned() else { return };
    let _ = ink.pop_stroke();
    let State::SessionPage { session, remaining, stale, armed, status, controls, page,
        note, scribe, .. } = state else {
        return;
    };
    let mut sb = BBox::empty();
    for &(x, y, r) in &stroke {
        sb.add(x, y, r);
    }
    let mark = controls.boxr.as_ref().and_then(|b| classify_mark(&stroke, &sb, b));
    let bubble = bubble_hit(&sb, &controls.bubbles);
    let has_note = note.iter().any(|(p, _)| p == page);
    match mark_act(mark, bubble.is_some(), scribe, *armed, has_note,
        controls.boxr.map(|b| b.decision)) {
        MarkAct::Note => {
            note.push((*page, stroke));
            return;
        }
        MarkAct::Ignore => return,
        MarkAct::Bubble => {
            let b = bubble.expect("Bubble acts only on a hit");
            *status = Some(match bridge::post_nudge(&session.id, "text", Some(&b.phrase)) {
                Ok(()) => format!("SENT · {}", b.tag),
                Err(e) => e.to_uppercase(),
            });
            *armed = false;
        }
        MarkAct::BubbleBlocked => {
            *status = Some("NOTE ON PAGE · TICK SENDS IT · STRIKE CLEARS IT".to_string());
        }
        MarkAct::SendNote => {
            let Scribe::Confirm { text, .. } = scribe else { unreachable!() };
            let sent = bridge::post_nudge(&session.id, "text", Some(text));
            *status = Some(match sent {
                Ok(()) => "SENT".to_string(),
                Err(e) => e.to_uppercase(),
            });
            note.retain(|(p, _)| p != page);
            *scribe = Scribe::Idle;
            *armed = false;
        }
        // The offered transcription, declined: back to the pen. The ink
        // stays so one bad word can be fixed and the note re-ticked.
        MarkAct::DropOffer => {
            *scribe = Scribe::Idle;
            *status = None;
        }
        MarkAct::Transcribe => {
            *scribe = match begin_transcription(note, *page, oracle) {
                Ok(rx) => {
                    *status = None;
                    Scribe::Reading { rx, acc: String::new(), postscript: None, since: Instant::now() }
                }
                Err(e) => {
                    eprintln!("g-pad: note snapshot failed: {e}");
                    *status = Some("INK NOT READ · TRY AGAIN OR USE A BUBBLE".to_string());
                    Scribe::Idle
                }
            };
            *armed = false;
        }
        MarkAct::ClearNote => {
            note.retain(|(p, _)| p != page);
            *status = Some("NOTE CLEARED".to_string());
        }
        MarkAct::Reject => {
            *status = Some(match bridge::post_nudge(&session.id, "strike", None) {
                Ok(()) => "REJECTED · SENT".to_string(),
                Err(e) => e.to_uppercase(),
            });
            *armed = false;
        }
        MarkAct::SendCanned => {
            let sent = match controls.boxr.map(|b| b.decision) {
                Some(ui::Decision::Continue) => bridge::post_nudge(&session.id, "text", Some("continue")),
                _ => bridge::post_nudge(&session.id, "tick", None),
            };
            *status = Some(match sent {
                Ok(()) => "SENT".to_string(),
                Err(e) => e.to_uppercase(),
            });
            *armed = false;
        }
        MarkAct::Arm => {
            *armed = true;
            *status = None;
        }
    }
    redraw_session_page(surf, disp, ui_font, session, *remaining, *stale, *armed,
        status.as_deref(), *page, vocab, scribe, note, controls);
}

/// What a mark on the turn page does. Every input is where the ink landed
/// or what the page already holds; nothing here touches the world, so the
/// whole decision table is testable without a screen or a network.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MarkAct {
    /// The stroke is the reviewer's words: keep it, ink and data both.
    Note,
    /// Send the bubble's canned phrase.
    Bubble,
    /// A bubble was marked while this page holds a note; the two must not
    /// race, so the bubble stays quiet and the box says why.
    BubbleBlocked,
    /// Confirm tick: the offered transcription goes to the session.
    SendNote,
    /// Confirm strike: decline the offer, keep the ink for correction.
    DropOffer,
    /// Idle tick with ink on the page: read the note.
    Transcribe,
    /// Idle strike with ink on the page: absorb the note.
    ClearNote,
    /// Idle strike on a pending action, page clean: reject it.
    Reject,
    /// Idle armed tick, page clean: approve, or nudge forward.
    SendCanned,
    Arm,
    Ignore,
}

/// The design's one rule, as a table: ink on the page changes what a mark
/// means — a tick sends the words, a strike clears them. Command marks act
/// on the session only while the visible page is clean of note ink.
fn mark_act(mark: Option<PageMark>, bubble: bool, scribe: &Scribe, armed: bool,
    has_note: bool, decision: Option<ui::Decision>) -> MarkAct {
    if mark.is_none() && bubble {
        return match scribe {
            // While reading or offering, chrome is inert — a mark on it is
            // neither a command nor the reviewer's words.
            Scribe::Reading { .. } | Scribe::Confirm { .. } => MarkAct::Ignore,
            Scribe::Idle if has_note => MarkAct::BubbleBlocked,
            Scribe::Idle => MarkAct::Bubble,
        };
    }
    let Some(mark) = mark else {
        // Off every control: the reviewer's words. Deliberately kept even
        // while reading or offering — write the fix first, then strike the
        // offer and re-tick: the next snapshot carries the amended note.
        return MarkAct::Note;
    };
    match (mark, scribe) {
        (_, Scribe::Reading { .. }) => MarkAct::Ignore,
        (PageMark::Tick, Scribe::Confirm { .. }) => MarkAct::SendNote,
        (PageMark::Strike, Scribe::Confirm { .. }) => MarkAct::DropOffer,
        (PageMark::Tick, Scribe::Idle) if has_note => MarkAct::Transcribe,
        (PageMark::Strike, Scribe::Idle) if has_note => MarkAct::ClearNote,
        (PageMark::Tick, Scribe::Idle) if armed => MarkAct::SendCanned,
        (PageMark::Tick, Scribe::Idle) => MarkAct::Arm,
        (PageMark::Strike, Scribe::Idle) if decision == Some(ui::Decision::Approve) => MarkAct::Reject,
        (PageMark::Strike, Scribe::Idle) => MarkAct::Ignore,
    }
}

/// Redraw the whole turn page and repaint the note over it: the redraw
/// absorbs command ink, but the reviewer's words must survive it.
#[allow(clippy::too_many_arguments)]
fn redraw_session_page(surf: &mut Surface, disp: &display::Display, ui_font: &FontRef,
    session: &bridge::Session, remaining: usize, stale: bool, armed: bool,
    status: Option<&str>, page: usize, vocab: &[(String, String)], scribe: &Scribe,
    note: &[NoteStroke], controls: &mut ui::PageControls) {
    *controls = ui::draw_session_page(surf, ui_font, session, remaining, stale, armed,
        status, page, vocab, scribe.face());
    repaint_note(surf, note, page);
    disp.update(0, 0, SCREEN_W as i32, SCREEN_H as i32, false);
}

/// Re-ink the visible page's note strokes exactly as the pen laid them down.
/// Other pages' strokes stay hidden until their page is turned back to.
fn repaint_note(surf: &mut Surface, note: &[NoteStroke], page: usize) {
    let mut tmp = ink::Ink::new();
    for (_, stroke) in note.iter().filter(|(p, _)| *p == page) {
        for &(x, y, r) in stroke {
            tmp.pen_point(surf, x, y, r);
        }
        tmp.pen_up();
    }
}

/// Snapshot the visible page's note — strokes alone on a white page, so the
/// oracle never reads printed text as the reviewer's words — and ask for a
/// transcription.
fn begin_transcription(note: &[NoteStroke], page: usize,
    oracle: &Option<oracle::Oracle>) -> Result<OracleRx, String> {
    let Some(o) = oracle else {
        return Err("no oracle configured".to_string());
    };
    let mut buf = vec![0xFFu8; SCREEN_W * SCREEN_H * 4];
    let ptr = buf.as_mut_ptr();
    let mut scratch = Surface::new(ptr, buf.len(), SCREEN_W, SCREEN_H, SCREEN_W * 4, surface::PixFmt::Rgb32);
    let mut tmp = ink::Ink::new();
    for (_, stroke) in note.iter().filter(|(p, _)| *p == page) {
        for &(x, y, r) in stroke {
            tmp.pen_point(&mut scratch, x, y, r);
        }
        tmp.pen_up();
    }
    ink::region_png(&scratch, tmp.bbox, NOTE_PNG).map_err(|e| e.to_string())?;
    let (tx, rx) = mpsc::channel();
    o.ask(NOTE_PNG, &oracle::transcribe_context(), tx);
    if std::env::var_os("RIDDLE_KEEP_PAGE").is_none() {
        let _ = std::fs::remove_file(NOTE_PNG);
    }
    Ok(rx)
}

/// A deliberate mark whose center lands inside a bubble picks that bubble.
fn bubble_hit<'a>(sb: &BBox, bubbles: &'a [ui::Bubble]) -> Option<&'a ui::Bubble> {
    let (cx, cy) = ((sb.x0 + sb.x1) / 2, (sb.y0 + sb.y1) / 2);
    bubbles.iter().find(|b| {
        cx >= b.x as i32 && cx < (b.x + b.w) as i32 && cy >= b.y as i32 && cy < (b.y + b.h) as i32
    })
}

/// Advance the scribe between frames: collect the oracle's reply, offer the
/// finished transcription, expire a stale offer. Returns the new scribe, a
/// status to show (None = leave the status alone), and whether to redraw.
fn scribe_tick(scribe: Scribe, patience: Duration) -> (Scribe, Option<Option<String>>, bool) {
    const FAILED: &str = "INK NOT READ · TRY AGAIN OR USE A BUBBLE";
    match scribe {
        Scribe::Reading { rx, mut acc, mut postscript, since } => loop {
            match rx.try_recv() {
                Ok(Ok(Event::Ink(s))) => {
                    if !acc.is_empty() {
                        acc.push(' ');
                    }
                    acc.push_str(s.trim());
                }
                // The diary protocol's ⁂-postscript: kept as the fallback —
                // a model obeying that protocol over the transcribe
                // instruction puts the writer's words here, not in prose.
                Ok(Ok(Event::Transcript(t))) => postscript = Some(t),
                Ok(Ok(Event::Show(_))) => {}
                Ok(Err(e)) => {
                    eprintln!("g-pad: transcription failed: {e}");
                    return (Scribe::Idle, Some(Some(FAILED.to_string())), true);
                }
                Err(mpsc::TryRecvError::Empty) => {
                    if since.elapsed() > patience {
                        eprintln!("g-pad: transcription timed out");
                        return (Scribe::Idle, Some(Some(FAILED.to_string())), true);
                    }
                    return (Scribe::Reading { rx, acc, postscript, since }, None, false);
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    let mut text = acc.trim().to_string();
                    if text.is_empty() {
                        text = postscript.map(|p| p.trim().to_string()).unwrap_or_default();
                    }
                    return if text.is_empty() {
                        (Scribe::Idle, Some(Some(FAILED.to_string())), true)
                    } else {
                        (Scribe::Confirm { text, since: Instant::now() }, Some(None), true)
                    };
                }
            }
        },
        Scribe::Confirm { since, .. } if since.elapsed() > patience.min(CONFIRM_PATIENCE) => {
            (Scribe::Idle, Some(None), true)
        }
        other => (other, None, false),
    }
}

/// Flip the turn page: a downward swipe pages back to earlier turns, an
/// upward swipe returns toward the newest. The whole page redraws (the box
/// and its hit map ride along), and a flip past either end simply holds.
fn session_page_flip(delta: i32, state: &mut State, surf: &mut Surface,
    disp: &display::Display, ui_font: &FontRef, vocab: &[(String, String)]) {
    let State::SessionPage { session, remaining, stale, armed, status, controls, page,
        note, scribe, .. } = state else {
        return;
    };
    let pages = ui::session_page_count(ui_font, session);
    let want = if delta < 0 {
        (*page + 1).min(pages.saturating_sub(1))
    } else {
        page.saturating_sub(1)
    };
    if want == *page {
        return;
    }
    *page = want;
    redraw_session_page(surf, disp, ui_font, session, *remaining, *stale, *armed,
        status.as_deref(), *page, vocab, scribe, note, controls);
}

/// Anchored reading: where the mark landed, plus one cheap global property.
/// A wide flat stroke through the box is the strike; any other deliberate
/// mark whose center is inside the box is the tick.
/// Read the stroke just finished on the note page. Ink that hits no box is
/// markup: its pixels stay on the page (the stroke is popped from the data,
/// so the canvas never inherits it) and the first such mark raises the note
/// box — painted over the page foot, never a redraw, which would absorb the
/// very ink being offered. A tick sends the marked-up page to Vellum, which
/// drafts a revision and holds it as a proposal; a second tick applies it
/// to the vault, a strike discards it. The calls are synchronous like
/// `fetch_note` — the writer just asked, and the box says what the pause is.
fn note_page_mark(state: &mut State, ink: &mut ink::Ink, surf: &mut Surface,
    disp: &display::Display, ui_font: &FontRef) {
    let Some(stroke) = ink.stroke_list().last().cloned() else { return };
    let _ = ink.pop_stroke();
    let State::NotePage { note, page, annot, status, boxr, .. } = state else { return };
    let mut sb = BBox::empty();
    for &(x, y, r) in &stroke {
        sb.add(x, y, r);
    }
    match boxr.as_ref().and_then(|b| classify_mark(&stroke, &sb, b)) {
        None => {
            // Markup. The first mark raises the box; later marks just stay.
            if matches!(annot, vault::Annot::Clean) {
                *annot = vault::Annot::Marked;
                *status = None;
                let (l1, l2) = ui::note_box_lines(annot, None).unwrap_or_default();
                let b = ui::draw_note_box(surf, ui_font, &l1, l2.as_deref());
                disp.update(b.x as i32, b.y as i32 - 20, b.w as i32, b.h as i32 + 20, false);
                *boxr = Some(b);
            }
            return;
        }
        Some(PageMark::Strike) => match annot.clone() {
            // Clearing unsent marks is cheap: the redraw absorbs them.
            vault::Annot::Marked => {
                *annot = vault::Annot::Clean;
                *status = None;
            }
            vault::Annot::Proposed { id, .. } => match vault::decide(&id, "discard") {
                Ok(_) => {
                    *annot = vault::Annot::Clean;
                    *status = Some("DISCARDED".to_string());
                }
                Err(e) => *status = Some(e.to_uppercase()),
            },
            vault::Annot::Clean => {}
        },
        Some(PageMark::Tick) => match annot.clone() {
            vault::Annot::Marked => {
                // Name the pause before the model reads: this is the one
                // long call on the pad, and a silent freeze reads as a hang.
                let b = ui::draw_note_box(surf, ui_font,
                    "SENDING · VELLUM IS READING YOUR MARKS…", None);
                disp.update(b.x as i32, b.y as i32 - 20, b.w as i32, b.h as i32 + 20, false);
                // The page above the box — print and ink together — is what
                // Vellum reads. The box itself stays out of the picture.
                let crop = BBox { x0: 0, y0: 0, x1: SCREEN_W as i32 - 1, y1: b.y as i32 - 24 };
                let sent = ink::region_png(surf, crop, ANNOTATE_PNG)
                    .map_err(|e| format!("no page image: {e}"))
                    .and_then(|_| vault::propose(&note.path, ANNOTATE_PNG));
                match sent {
                    Ok((id, summary)) => {
                        *annot = vault::Annot::Proposed { id, summary };
                        *status = None;
                    }
                    Err(e) => *status = Some(e.to_uppercase()),
                }
            }
            vault::Annot::Proposed { id, .. } => match vault::decide(&id, "apply") {
                Ok(applied) => {
                    // The vault holds the revision now — show what it holds,
                    // and never a page past the end of the fresh text.
                    if let Ok(fresh) = vault::fetch_note(&note.path) {
                        *note = fresh;
                    }
                    *annot = vault::Annot::Clean;
                    *status = Some(if applied {
                        "APPLIED · THE VAULT HOLDS THE REVISION".to_string()
                    } else {
                        "NOTHING TO APPLY".to_string()
                    });
                    *page = (*page).min(vault::note_page_count(ui_font, note).saturating_sub(1));
                }
                Err(e) => *status = Some(e.to_uppercase()),
            },
            vault::Annot::Clean => {}
        },
    }
    *boxr = ui::draw_note_page(surf, ui_font, note, *page, annot, status.as_deref());
    disp.update(0, 0, SCREEN_W as i32, SCREEN_H as i32, false);
}

/// Flip the note page. A note reads front to back, so the swipe that moves
/// "down through the document" (up-swipe, positive delta) turns to the next
/// page — the same fingers as the turn page, pointed the way a book goes.
fn note_page_flip(delta: i32, state: &mut State, surf: &mut Surface,
    disp: &display::Display, ui_font: &FontRef) {
    let State::NotePage { note, page, annot, status, boxr, .. } = state else { return };
    let pages = vault::note_page_count(ui_font, note);
    let want = if delta > 0 {
        (*page + 1).min(pages.saturating_sub(1))
    } else {
        page.saturating_sub(1)
    };
    if want == *page {
        return;
    }
    *page = want;
    // Unsent marks belong to the page they were made on, and the redraw has
    // absorbed them — a held proposal, though, lives in the vault and its
    // box rides along to whatever page the reader turns to.
    if matches!(annot, vault::Annot::Marked) {
        *annot = vault::Annot::Clean;
        *status = None;
    }
    *boxr = ui::draw_note_page(surf, ui_font, note, *page, annot, status.as_deref());
    disp.update(0, 0, SCREEN_W as i32, SCREEN_H as i32, false);
}

fn classify_mark(stroke: &[(i32, i32, i32)], sb: &BBox, b: &ui::DecisionBox) -> Option<PageMark> {
    let (bx0, by0) = (b.x as i32, b.y as i32);
    let (bx1, by1) = (bx0 + b.w as i32, by0 + b.h as i32);
    if sb.x0 >= bx1 || sb.x1 <= bx0 || sb.y0 >= by1 || sb.y1 <= by0 {
        return None;
    }
    if gesture::looks_like_send_rule(stroke, (b.w / 4) as i32) {
        return Some(PageMark::Strike);
    }
    let (cx, cy) = ((sb.x0 + sb.x1) / 2, (sb.y0 + sb.y1) / 2);
    (cx >= bx0 && cx < bx1 && cy >= by0 && cy < by1).then_some(PageMark::Tick)
}

#[allow(clippy::too_many_arguments)]
fn apply_control(action: ui::Action, state: &mut State, surf: &mut Surface, disp: &display::Display,
    ui_font: &FontRef, store: &Option<memory::MemoryStore>, user_ink: &mut ink::Ink,
    notebook: &mut notebook::Notebook, send_mode: &mut Option<CommitMode>, sleep_requested: &mut bool,
    prefs: &mut preferences::Preferences, selection: Option<usize>, scroll: i32,
    learn: &mut Option<learn::Session>, presets: &[presets::Preset], overrides: &overrides::Overrides,
    learn_auto_at: &mut Option<Instant>, tip: &mut tools::Tip) {
    // Learn mode repurposes the strip: committing is the DONE box, so SEND and
    // DISMISS do nothing; ERASE re-deals the same sheet clean; NEW PAGE deals
    // a fresh problem. Everything else behaves as on the pad.
    if let Some(session) = learn.as_mut() {
        match action {
            ui::Action::Send | ui::Action::Dismiss => return,
            ui::Action::Erase | ui::Action::NewPage => {
                if action == ui::Action::NewPage {
                    session.next();
                }
                user_ink.clear();
                session.draw(surf, ui_font);
                disp.full_refresh(surf.w, surf.h);
                *state = State::Listening { last_pen: None };
                return;
            }
            _ => {}
        }
    }
    match action {
        ui::Action::Send => *send_mode = Some(CommitMode::Capture),
        ui::Action::Erase => {
            surf.fill_rect(0, 0, SCREEN_W, SCREEN_H, WHITE);
            ui::draw_corner(surf);
            disp.full_refresh(surf.w, surf.h);
            user_ink.clear(); *state = State::Listening { last_pen: None };
        }
        ui::Action::NewPage => {
            // An inked sheet is parked in the notebook (flip back with a
            // swipe to return to it); anything else is simply wiped, which
            // is what NEW PAGE always did.
            if !notebook.new_page(surf, user_ink) {
                surf.fill_rect(0, 0, SCREEN_W, SCREEN_H, WHITE);
                user_ink.clear();
            }
            ui::draw_corner(surf);
            disp.full_refresh(surf.w, surf.h);
            *state = State::Listening { last_pen: None };
        }
        ui::Action::Dismiss => {
            if let State::Lingering { region, .. } = state {
                let region = *region;
                *state = State::FadingReply { stage: 0, next: Instant::now(), region };
            }
        }
        ui::Action::Kids => {
            if matches!(state, State::Listening { .. } | State::Lingering { .. }) {
                toggle_learn(prefs, surf, disp, ui_font, user_ink, learn);
                *state = State::Listening { last_pen: None };
            }
        }
        ui::Action::Tool => {
            *tip = tip.flipped();
            eprintln!("g-pad: pen tip is now the {tip:?}");
        }
        ui::Action::History | ui::Action::Sessions => {
            if matches!(state, State::Listening { .. } | State::Lingering { .. }) {
                let old = std::mem::replace(state, State::Listening { last_pen: None });
                let kind = match action {
                    ui::Action::History => ui::DrawerKind::History,
                    _ => ui::DrawerKind::Sessions,
                };
                let thread = if kind == ui::DrawerKind::History {
                    store.as_ref().and_then(|s| s.conversations().len().checked_sub(1))
                } else { None };
                let panel = ui::Drawer::open(surf, kind, selection, scroll, thread);
                let snapshot = oracle::context_snapshot(store, memory_turns());
                ui::draw_drawer(surf, ui_font, store, &snapshot, &panel);
                disp.update(0, 0, ui::PANEL_W as i32, SCREEN_H as i32, false);
                *state = State::Drawer { panel: Some(panel), return_to: Box::new(old) };
            }
        }
        ui::Action::Settings => {
            if matches!(state, State::Listening { .. } | State::Lingering { .. }) {
                open_system(state, surf, disp, ui_font, *prefs, &system_view(presets, overrides, *tip), learn_auto_at);
            }
        }
        ui::Action::Sleep => *sleep_requested = true,
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_drawer_action(action: ui::Action, state: &mut State, surf: &mut Surface,
    disp: &display::Display, ui_font: &FontRef, reply_font: &FontRef, store: &Option<memory::MemoryStore>,
    selection: &mut Option<usize>, scroll: &mut i32, vocab: &[(String, String)]) {
    if action == ui::Action::Close {
        close_overlay(state, surf, disp, selection, scroll); return;
    }
    if let ui::Action::Replay(id) = action {
        close_overlay(state, surf, disp, selection, scroll);
        if let Some(next) = conjure(reply_font, store, id, surf, disp) { *state = next; }
        return;
    }
    if let ui::Action::OpenSession(i) = action {
        // Snapshot the session before the drawer closes; a poll can land at
        // any moment and the page should show what the row showed.
        let held = crate::bridge::held();
        let list = crate::bridge::readable(&held);
        let Some(session) = list.get(i).map(|s| (*s).clone()) else { return };
        let remaining = list.len().saturating_sub(1);
        close_overlay(state, surf, disp, selection, scroll);
        // A session picked from a page's own drawer REPLACES that page
        // rather than stacking on it: the new page inherits the canvas
        // saved underneath, so × always closes to the canvas in one step
        // and hopping between sessions cannot pile up saved screens.
        let (saved, old) = match std::mem::replace(state, State::Listening { last_pen: None }) {
            State::SessionPage { saved, return_to, .. }
            | State::NotePage { saved, return_to, .. }
            | State::BriefPage { saved, return_to } => (saved, *return_to),
            other => (surf.copy_rect(0, 0, SCREEN_W, SCREEN_H), other),
        };
        let controls = ui::draw_session_page(surf, ui_font, &session, remaining, held.stale,
            false, None, 0, vocab, ui::BoxFace::Idle);
        disp.update(0, 0, SCREEN_W as i32, SCREEN_H as i32, false);
        *state = State::SessionPage {
            session: Box::new(session), remaining, stale: held.stale, armed: false,
            status: None, controls, page: 0, saved, return_to: Box::new(old),
            note: Vec::new(), scribe: Scribe::Idle,
        };
        return;
    }
    if let ui::Action::OpenNote(i) = action {
        let held = vault::held();
        let Some(meta) = held.notes.get(i) else { return };
        // Synchronous, like `post_nudge`: the writer just ticked this row and
        // the pause IS the page loading. A failed fetch still turns the page
        // — an error the reader can see beats a drawer that shrugged.
        let note = match vault::fetch_note(&meta.path) {
            Ok(n) => n,
            Err(e) => vault::Note {
                path: meta.path.clone(),
                title: meta.title.clone(),
                text: format!("The vault could not be reached.\n\n{e}"),
            },
        };
        close_overlay(state, surf, disp, selection, scroll);
        // A note picked from a page's own drawer REPLACES that page, exactly
        // like hopping between sessions: saved screens must not pile up.
        let (saved, old) = match std::mem::replace(state, State::Listening { last_pen: None }) {
            State::SessionPage { saved, return_to, .. }
            | State::NotePage { saved, return_to, .. }
            | State::BriefPage { saved, return_to } => (saved, *return_to),
            other => (surf.copy_rect(0, 0, SCREEN_W, SCREEN_H), other),
        };
        let boxr = ui::draw_note_page(surf, ui_font, &note, 0, &vault::Annot::Clean, None);
        disp.update(0, 0, SCREEN_W as i32, SCREEN_H as i32, false);
        *state = State::NotePage {
            note, page: 0, annot: vault::Annot::Clean, status: None, boxr,
            saved, return_to: Box::new(old),
        };
        return;
    }
    if action == ui::Action::OpenBrief {
        // The brief is what the poll last held — drawn from `held()` so the
        // page and the row that opened it agree. Nothing to fetch: a brief
        // that could not be reached is already marked stale on the page.
        let brief = brief::held();
        close_overlay(state, surf, disp, selection, scroll);
        // Like a note or a session picked from a page's own drawer, the
        // brief REPLACES an open page rather than stacking on it.
        let (saved, old) = match std::mem::replace(state, State::Listening { last_pen: None }) {
            State::SessionPage { saved, return_to, .. }
            | State::NotePage { saved, return_to, .. }
            | State::BriefPage { saved, return_to } => (saved, *return_to),
            other => (surf.copy_rect(0, 0, SCREEN_W, SCREEN_H), other),
        };
        ui::draw_brief_page(surf, ui_font, &brief);
        disp.update(0, 0, SCREEN_W as i32, SCREEN_H as i32, false);
        *state = State::BriefPage { saved, return_to: Box::new(old) };
        return;
    }
    let mut redraw = false;
    if let State::Drawer { panel: Some(p), .. } | State::ExpandedConversation { panel: Some(p), .. } = state {
        match action {
            ui::Action::History => {
                if p.kind == ui::DrawerKind::History && p.thread.is_some() {
                    p.thread = None; p.scroll = 0; p.selection = None;
                } else {
                    p.kind = ui::DrawerKind::History;
                    p.thread = store.as_ref().and_then(|s| s.conversations().len().checked_sub(1));
                    p.scroll = 0;
                }
                redraw = true;
            }
            ui::Action::Threads => { p.thread = None; p.scroll = 0; p.selection = None; redraw = true; }
            ui::Action::OpenThread(i) => { p.thread = Some(i); p.scroll = 0; p.selection = None; redraw = true; }
            ui::Action::Sessions => { p.kind = ui::DrawerKind::Sessions; p.scroll = 0; redraw = true; }
            ui::Action::Vault => { p.kind = ui::DrawerKind::Vault; p.scroll = 0; redraw = true; }
            ui::Action::Brief => { p.kind = ui::DrawerKind::Brief; p.scroll = 0; redraw = true; }
            // Walking the vault is synchronous like opening a note: the tick
            // asked for that shelf, and the pause is the shelf loading. A
            // failed walk leaves the reader where they stood, marked stale.
            ui::Action::OpenDir(i) => {
                if let Some(dir) = vault::held().dirs.get(i) {
                    let _ = vault::browse(&dir.path);
                    p.scroll = 0;
                }
                redraw = true;
            }
            ui::Action::VaultUp => {
                let _ = vault::browse(&vault::parent(&vault::held().prefix));
                p.scroll = 0;
                redraw = true;
            }
            ui::Action::None => redraw = true,
            _ => {}
        }
        *selection = p.selection; *scroll = p.scroll;
        if redraw {
            let snapshot = oracle::context_snapshot(store, memory_turns());
            ui::draw_drawer(surf, ui_font, store, &snapshot, p);
            disp.update(0, 0, ui::PANEL_W as i32, SCREEN_H as i32, false);
        }
    }
}

/// What kind of page a Learn reply resolves against — a copyable snapshot so
/// resolution can branch without holding a borrow of the session's page.
#[derive(Clone, Copy)]
enum LearnFlavor {
    Practice,
    Critter,
    Guess,
    Story,
}

fn learn_flavor(session: &learn::Session) -> LearnFlavor {
    match &session.page {
        learn::Page::Practice(_) => LearnFlavor::Practice,
        learn::Page::Play(learn::games::Game::Critter { .. }) => LearnFlavor::Critter,
        learn::Page::Play(learn::games::Game::Guess) => LearnFlavor::Guess,
        learn::Page::Play(learn::games::Game::Story { .. }) => LearnFlavor::Story,
        // Unreachable in marking: the picker pages and the board have no DONE box.
        learn::Page::Menu | learn::Page::Skills(_) | learn::Page::Chess | learn::Page::Trophies
            | learn::Page::Race(_) => LearnFlavor::Practice,
    }
}

/// Which decision box a Learn-mode mark landed in.
#[derive(Clone, Copy)]
enum LearnTick {
    Done,
    New,
    /// The MENU footer box: open the topic-and-game picker.
    Menu,
    /// A choice box — a story path, or a picker entry — by index.
    Choice(usize),
}

/// An anchored Learn-mode mark: if the just-finished stroke's centroid landed
/// in a decision box, absorb the stroke (pop it, white the ink out, restore
/// the box under it) and report which box. Ink anywhere else is the child's
/// answer and stays on the page. Form never matters — a check, a scribble,
/// and an "x" all mean the same deliberate thing: "that box".
fn learn_mark(ink: &mut ink::Ink, session: &learn::Session, ui_font: &FontRef,
    surf: &mut Surface, disp: &display::Display) -> Option<LearnTick> {
    let (cx, cy) = ink.last_stroke_centroid()?;
    let tick = match session.hits.hit(cx, cy) {
        Some(learn::Target::Done) => LearnTick::Done,
        Some(learn::Target::New) => LearnTick::New,
        Some(learn::Target::Menu) => LearnTick::Menu,
        Some(learn::Target::Choice(i)) => LearnTick::Choice(i),
        _ => return None,
    };
    // On a tick-box question the tick is the child's answer: it stays on
    // the page, beside the check (or under the look-again line).
    if matches!(tick, LearnTick::Choice(_)) && session.is_choice_page() {
        return Some(tick);
    }
    if let Some(gone) = ink.pop_stroke() {
        let (x, y, w, h) = gone.rect();
        surf.fill_rect(x.max(0) as usize, y.max(0) as usize, w as usize, h as usize, WHITE);
        if session.is_menu() {
            // A picker page's furniture is its choice grid; the chosen page
            // repaints in full right after, so only the grid needs restoring.
            let _ = session.redraw_picker(surf, ui_font);
        } else {
            learn::sheet::refresh_boxes(surf, ui_font);
            // A story page also has choice boxes under the mark; repaint them.
            if let learn::Page::Play(learn::games::Game::Story { choices, .. }) = &session.page {
                let _ = learn::games::draw_choices(surf, ui_font, choices);
            }
        }
        disp.update(x, y, w, h, true);
    }
    Some(tick)
}

/// White out the tutor's previous feedback line so replies never stack.
fn clear_feedback(surf: &mut Surface, disp: &display::Display) {
    let region = learn::sheet::feedback_region();
    let (x, y, w, h) = region.rect();
    surf.fill_rect(x.max(0) as usize, y.max(0) as usize, w as usize, h as usize, WHITE);
    disp.update(x, y, w, h, true);
}

/// If the most recent stroke is the "send rule" (a long flat line ruled under
/// the words, like signing off a diary entry), absorb it — erase it from the
/// page and drop it from the ink — and report that the user asked to send.
/// The rule must span ~60% of the width of what's written (short note, short
/// rule), with an absolute floor so a stray dash under one word doesn't send.
fn absorb_send_rule(ink: &mut ink::Ink, surf: &mut Surface, disp: &display::Display) -> Option<CommitMode> {
    let strokes = ink.stroke_list();
    if strokes.len() < 2 {
        return None;
    }
    let mut text = BBox::empty();
    for s in &strokes[..strokes.len() - 1] {
        for &(x, y, r) in s {
            text.add(x, y, r);
        }
    }
    let text_w = (text.x1 - text.x0).max(0);
    let min_w = (text_w * 3 / 5).max(SCREEN_W as i32 * 3 / 20);
    let mode = strokes.last().and_then(|stroke| {
        if gesture::looks_like_ask_arrow(stroke, min_w) {
            Some(CommitMode::Ask)
        } else if gesture::looks_like_send_rule(stroke, min_w) {
            Some(CommitMode::Capture)
        } else {
            None
        }
    });
    if mode.is_none() {
        return None;
    }
    if let Some(gone) = ink.pop_stroke() {
        let (x, y, w, h) = gone.rect();
        surf.fill_rect(x.max(0) as usize, y.max(0) as usize, w as usize, h as usize, WHITE);
        disp.update(x, y, w, h, true);
        eprintln!("g-pad: {} gesture drawn", if matches!(mode, Some(CommitMode::Ask)) { "ask" } else { "capture" });
        return mode;
    }
    None
}

/// Restart the idle-send clock on a page that has one running. Closing the
/// tool menu or dropping a selection is activity, not a pause, and must not
/// be the moment the page sends.
fn idle_from_now(state: &mut State) {
    if let State::Listening { last_pen: Some(t) } = state {
        *t = Instant::now();
    }
}

/// True if the region no longer holds any dark pixels (fully erased).
fn region_all_white(surf: &Surface, region: BBox) -> bool {
    if region.is_empty() {
        return true;
    }
    for y in region.y0..=region.y1 {
        for x in region.x0..=region.x1 {
            if surf.luma(x, y) < 200 {
                return false;
            }
        }
    }
    true
}

/// What the pad writes when the oracle cannot answer: short, specific enough
/// to act on. The raw error still goes to stderr.
fn oracle_excuse(e: &str) -> String {
    if e.contains("no oracle") {
        "The pad is quiet: it found no oracle. \
         Put an API key in oracle.env, then open me again."
            .into()
    } else if e.contains("Access refused the pad") {
        "Cloudflare Access refused the pad. Check RIDDLE_CF_ACCESS_ID and \
         RIDDLE_CF_ACCESS_SECRET in oracle.env."
            .into()
    } else if e.starts_with("http 401") || e.starts_with("http 403") {
        "The oracle refused the pad's key. Check RIDDLE_OPENAI_KEY in oracle.env.".into()
    } else if e.starts_with("http ") {
        let code = e.split(':').next().unwrap_or("an error");
        format!("The oracle rejected the request ({code}). Check the model and endpoint in oracle.env.")
    } else if e.contains("request failed") || e.contains("timed out") {
        "Cannot reach the oracle. Check SYSTEM > WI-FI or tap SET UP BY PHONE there.".into()
    } else if e.contains("empty reply") {
        "The pad read your words but said nothing. Write again.".into()
    } else {
        "The ink blurred before it could answer. Write again.".into()
    }
}

/// Summon a remembered page: snapshot today's page, clear the paper, and plan
/// the memory's rewriting — the date in a small hand, the writer's own strokes
/// exactly as they were penned, Tom's old reply beneath — all in faded ink.
fn conjure(
    font: &FontRef,
    store: &Option<memory::MemoryStore>,
    id: u64,
    surf: &mut Surface,
    disp: &display::Display,
) -> Option<State> {
    let s = store.as_ref()?;
    let entry = s.get(id)?.clone();
    let strokes = s.strokes(id).unwrap_or_default();
    eprintln!("g-pad: conjuring memory {id} ({})", memory::spoken_date(id));

    let saved = surf.copy_rect(0, 0, SCREEN_W, SCREEN_H);
    surf.fill_rect(0, 0, SCREEN_W, SCREEN_H, WHITE);
    disp.update_all(surf.w, surf.h);

    let mut all: Vec<Vec<(i32, i32, i32)>> = Vec::new();
    let mut region = BBox::empty();

    // The date, small and centered near the top, like a diary heading.
    let date = memory::spoken_date(entry.id);
    let mut raster = script::rasterize_line(font, &date, 54.0);
    script::thin(&mut raster);
    let x0 = (SCREEN_W as i32 - raster.width as i32) / 2;
    let mut ink_bottom = 64;
    for stroke in script::trace(&raster) {
        let mapped: Vec<(i32, i32, i32)> =
            stroke.iter().map(|&(sx, sy)| (x0 + sx, 64 + sy, 1)).collect();
        for &(x, y, r) in &mapped {
            region.add(x, y, r + 2);
            ink_bottom = ink_bottom.max(y);
        }
        all.push(mapped);
    }

    // The writer's own hand, exactly as it was penned.
    for stroke in &strokes {
        for &(x, y, r) in stroke {
            region.add(x, y, r + 2);
            ink_bottom = ink_bottom.max(y);
        }
        all.push(stroke.clone());
    }

    // Tom's old reply, below.
    if !entry.reply.is_empty() {
        let y = (ink_bottom + 130).min(SCREEN_H as i32 - 400);
        let reply = plan_reply(font, &entry.reply, Some(y));
        for stroke in reply.strokes {
            let mapped: Vec<(i32, i32, i32)> = stroke.iter().map(|&(x, y)| (x, y, 2)).collect();
            for &(x, y, r) in &mapped {
                region.add(x, y, r + 2);
            }
            all.push(mapped);
        }
    }

    Some(State::Conjuring {
        plan: ConjurePlan { strokes: all, stroke_i: 0, point_i: 0, region },
        next: Instant::now(),
        saved,
    })
}

/// Lay out reply text and produce screen-space strokes. `y_start` continues a
/// streamed reply below its previous chunk; None places the first chunk.
fn plan_reply(font: &FontRef, text: &str, y_start: Option<i32>) -> WritePlan {
    let max_w = (SCREEN_W as i32 - 2 * MARGIN_X) as f32;
    let lines = script::wrap(font, text, REPLY_PX, max_w);
    let line_h = (REPLY_PX * 1.25) as i32;
    let mut y = y_start.unwrap_or(TOP_WRITING_LINE);
    let mut strokes = Vec::new();
    let mut region = BBox::empty();
    let mut seed = 0x1234u32;
    let mut jitter = move || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        ((seed >> 16) % 7) as i32 - 3
    };

    let y_limit = SCREEN_H as i32 - line_h;
    let mut leftover = String::new();
    let mut shown_lines: Vec<String> = Vec::new();
    for (idx, line_text) in lines.iter().enumerate() {
        if y > y_limit {
            leftover = lines[idx..].join(" ");
            break;
        }
        shown_lines.push(line_text.clone());
        let mut raster = script::rasterize_line(font, line_text, REPLY_PX);
        script::thin(&mut raster);
        let line_strokes = script::trace(&raster);
        let x0 = MARGIN_X;
        let wobble = jitter();
        for s in line_strokes {
            let mapped: Vec<(i32, i32)> = s.iter().map(|&(sx, sy)| (x0 + sx, y + sy + wobble)).collect();
            for &(x, yy) in &mapped {
                region.add(x, yy, 5);
            }
            strokes.push(mapped);
        }
        y += line_h;
    }

    WritePlan { strokes, stroke_i: 0, point_i: 0, region, next_y: y, leftover,
        shown: shown_lines.join(" ") }
}

/// Splice a streamed continuation chunk into a running write animation.
fn append_reply(font: &FontRef, plan: &mut WritePlan, more: &str) {
    let cont = plan_reply(font, more, Some(plan.next_y));
    if !cont.leftover.is_empty() {
        if !plan.leftover.is_empty() { plan.leftover.push(' '); }
        plan.leftover.push_str(&cont.leftover);
    }
    if !cont.shown.is_empty() {
        if !plan.shown.is_empty() { plan.shown.push(' '); }
        plan.shown.push_str(&cont.shown);
    }
    if cont.strokes.is_empty() {
        return;
    }
    plan.region.add(cont.region.x0, cont.region.y0, 0);
    plan.region.add(cont.region.x1, cont.region.y1, 0);
    plan.strokes.extend(cont.strokes);
    plan.next_y = cont.next_y;
}

fn continue_reply(font: &FontRef, leftover: String, state: &mut State, surf: &mut Surface, disp: &display::Display) {
    surf.fill_rect(0, 0, SCREEN_W, SCREEN_H, WHITE);
    ui::draw_corner(surf);
    disp.full_refresh(surf.w, surf.h);
    let plan = plan_reply(font, leftover.trim(), Some(TOP_WRITING_LINE));
    *state = State::Replying { plan, next: Instant::now(), rx: None };
}

fn paint_reply_page(font: &FontRef, text: &str, reply_w: i32, surf: &mut Surface, disp: &display::Display) -> BBox {
    surf.fill_rect(0, 0, SCREEN_W, SCREEN_H, WHITE);
    ui::draw_corner(surf);
    disp.full_refresh(surf.w, surf.h);
    let plan = plan_reply(font, text, Some(TOP_WRITING_LINE));
    for stroke in &plan.strokes {
        for (i, &(x, y)) in stroke.iter().enumerate() {
            if i == 0 {
                surf.stamp(x, y, reply_w, BLACK);
            } else {
                let (px, py) = stroke[i - 1];
                surf.brush_line(px, py, x, y, reply_w, BLACK);
            }
        }
    }
    if !plan.region.is_empty() {
        let (x, y, w, h) = plan.region.rect();
        disp.update(x, y, w, h, true);
    }
    plan.region
}

fn step_reply_page(dir: i32, font: &FontRef, reply_w: i32, pages: &mut Vec<String>, index: &mut usize,
    state: &mut State, surf: &mut Surface, disp: &display::Display) -> bool
{
    let more = match state {
        State::Lingering { more, .. } => more.clone(),
        _ => return false,
    };
    if dir > 0 {
        if *index + 1 < pages.len() {
            *index += 1;
            let region = paint_reply_page(font, &pages[*index], reply_w, surf, disp);
            *state = State::Lingering { region, more };
            return true;
        }
        if !more.is_empty() {
            continue_reply(font, more, state, surf, disp);
            return true;
        }
        return false;
    }
    if dir < 0 && *index > 0 {
        *index -= 1;
        let region = paint_reply_page(font, &pages[*index], reply_w, surf, disp);
        *state = State::Lingering { region, more };
        return true;
    }
    false
}

#[cfg(test)]
mod ux_tests {
    use super::*;

    fn decision_box() -> ui::DecisionBox {
        ui::DecisionBox { x: 44, y: 1600, w: 1316, h: 96, decision: ui::Decision::Approve }
    }

    fn stroke_between(x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<(i32, i32, i32)> {
        (0..=20)
            .map(|i| (x0 + (x1 - x0) * i / 20, y0 + (y1 - y0) * i / 20, 2))
            .collect()
    }

    fn bbox_of(stroke: &[(i32, i32, i32)]) -> BBox {
        let mut b = BBox::empty();
        for &(x, y, r) in stroke {
            b.add(x, y, r);
        }
        b
    }

    #[test]
    fn a_check_in_the_box_is_a_tick_and_a_flat_stroke_is_a_strike() {
        let b = decision_box();
        let tick = stroke_between(600, 1630, 660, 1680);
        assert_eq!(classify_mark(&tick, &bbox_of(&tick), &b), Some(PageMark::Tick));
        let strike = stroke_between(200, 1650, 1100, 1655);
        assert_eq!(classify_mark(&strike, &bbox_of(&strike), &b), Some(PageMark::Strike));
    }

    #[test]
    fn ink_outside_the_box_is_a_note_never_a_command() {
        // The anchoring rule: the same "v" means different things in
        // different places. Outside the box it commands nothing.
        let b = decision_box();
        let margin = stroke_between(600, 400, 660, 450);
        assert_eq!(classify_mark(&margin, &bbox_of(&margin), &b), None);
        let flat_above = stroke_between(200, 900, 1100, 905);
        assert_eq!(classify_mark(&flat_above, &bbox_of(&flat_above), &b), None);
    }

    #[test]
    fn a_mark_straddling_the_box_edge_counts_only_if_centered_inside() {
        let b = decision_box();
        // Center above the top edge: overlaps, but not aimed at the box.
        let straddle = stroke_between(600, 1500, 620, 1620);
        assert_eq!(classify_mark(&straddle, &bbox_of(&straddle), &b), None);
        // Center inside: aimed.
        let aimed = stroke_between(600, 1590, 620, 1690);
        assert_eq!(classify_mark(&aimed, &bbox_of(&aimed), &b), Some(PageMark::Tick));
    }

    fn bubble(x: usize, tag: &str) -> ui::Bubble {
        ui::Bubble { x, y: 1500, w: 220, h: 64, tag: tag.into(), phrase: format!("{tag} phrase") }
    }

    #[test]
    fn a_mark_centered_in_a_bubble_picks_it_and_a_miss_picks_none() {
        let bubbles = vec![bubble(44, "CONTINUE"), bubble(300, "SHIP IT")];
        let inside = bbox_of(&stroke_between(320, 1520, 360, 1550));
        assert_eq!(bubble_hit(&inside, &bubbles).map(|b| b.tag.as_str()), Some("SHIP IT"));
        let above = bbox_of(&stroke_between(320, 1300, 360, 1350));
        assert!(bubble_hit(&above, &bubbles).is_none());
        assert!(bubble_hit(&inside, &[]).is_none());
    }

    #[test]
    fn the_scribe_offers_the_whole_reply_and_only_the_whole_reply() {
        // The fake oracle: a hand-fed channel, exactly what ask() would use.
        let (tx, rx) = mpsc::channel();
        let scribe = Scribe::Reading { rx, acc: String::new(), postscript: None, since: Instant::now() };
        tx.send(Ok(Event::Ink("run the tests".into()))).unwrap();
        let (scribe, status, redraw) = scribe_tick(scribe, ORACLE_PATIENCE);
        // Chunks arrived but the stream is open: still reading, no offer.
        assert!(matches!(scribe, Scribe::Reading { .. }));
        assert!(status.is_none() && !redraw);
        tx.send(Ok(Event::Ink("again, please.".into()))).unwrap();
        // The diary protocol's postscript is not the reviewer's words.
        tx.send(Ok(Event::Transcript("run the tests".into()))).unwrap();
        drop(tx);
        let (scribe, status, redraw) = scribe_tick(scribe, ORACLE_PATIENCE);
        match scribe {
            Scribe::Confirm { text, .. } => assert_eq!(text, "run the tests again, please."),
            _ => panic!("a closed stream with text must offer the transcription"),
        }
        assert_eq!(status, Some(None));
        assert!(redraw);
    }

    #[test]
    fn a_failed_or_empty_transcription_returns_to_idle_with_the_ink_kept() {
        let (tx, rx) = mpsc::channel();
        tx.send(Err("http 500: oracle down".to_string())).unwrap();
        let (scribe, status, redraw) =
            scribe_tick(Scribe::Reading { rx, acc: String::new(), postscript: None, since: Instant::now() }, ORACLE_PATIENCE);
        assert!(matches!(scribe, Scribe::Idle));
        assert_eq!(status, Some(Some("INK NOT READ · TRY AGAIN OR USE A BUBBLE".to_string())));
        assert!(redraw);
        // A stream that closes without a word reads as failure, never as
        // an empty instruction to send.
        let (tx, rx) = mpsc::channel::<Result<Event, String>>();
        drop(tx);
        let (scribe, status, _) =
            scribe_tick(Scribe::Reading { rx, acc: String::new(), postscript: None, since: Instant::now() }, ORACLE_PATIENCE);
        assert!(matches!(scribe, Scribe::Idle));
        assert_eq!(status, Some(Some("INK NOT READ · TRY AGAIN OR USE A BUBBLE".to_string())));
    }

    #[test]
    fn the_postscript_is_the_fallback_never_the_preference() {
        // With memory on, the diary protocol makes the model end with a
        // ⁂-transcription. When the prose reply is empty, those are the
        // writer's words; when prose exists, the instruction-following
        // reply wins.
        let (tx, rx) = mpsc::channel();
        tx.send(Ok(Event::Transcript("ship the fix".into()))).unwrap();
        drop(tx);
        let (scribe, _, _) = scribe_tick(
            Scribe::Reading { rx, acc: String::new(), postscript: None, since: Instant::now() },
            ORACLE_PATIENCE);
        match scribe {
            Scribe::Confirm { text, .. } => assert_eq!(text, "ship the fix"),
            _ => panic!("an empty prose reply must fall back to the postscript"),
        }
        let (tx, rx) = mpsc::channel();
        tx.send(Ok(Event::Ink("ship the fix now".into()))).unwrap();
        tx.send(Ok(Event::Transcript("shp the fx".into()))).unwrap();
        drop(tx);
        let (scribe, _, _) = scribe_tick(
            Scribe::Reading { rx, acc: String::new(), postscript: None, since: Instant::now() },
            ORACLE_PATIENCE);
        match scribe {
            Scribe::Confirm { text, .. } => assert_eq!(text, "ship the fix now"),
            _ => panic!("prose must win over the postscript"),
        }
    }

    #[test]
    fn ink_on_the_page_flips_what_a_mark_means() {
        use ui::Decision::{Approve, Continue};
        // The one rule: with note ink, tick sends the words, strike clears
        // them — for a waiting session exactly as for a done one.
        for d in [Some(Approve), Some(Continue)] {
            assert_eq!(mark_act(Some(PageMark::Tick), false, &Scribe::Idle, false, true, d),
                MarkAct::Transcribe);
            assert_eq!(mark_act(Some(PageMark::Strike), false, &Scribe::Idle, false, true, d),
                MarkAct::ClearNote);
        }
        // A clean page keeps the old meanings.
        assert_eq!(mark_act(Some(PageMark::Tick), false, &Scribe::Idle, false, false, Some(Approve)),
            MarkAct::Arm);
        assert_eq!(mark_act(Some(PageMark::Tick), false, &Scribe::Idle, true, false, Some(Approve)),
            MarkAct::SendCanned);
        assert_eq!(mark_act(Some(PageMark::Strike), false, &Scribe::Idle, false, false, Some(Approve)),
            MarkAct::Reject);
        assert_eq!(mark_act(Some(PageMark::Strike), false, &Scribe::Idle, false, false, Some(Continue)),
            MarkAct::Ignore);
    }

    #[test]
    fn bubbles_are_blocked_by_a_note_and_inert_while_reading_or_offering() {
        let (_tx, rx) = mpsc::channel();
        let reading = Scribe::Reading { rx, acc: String::new(), postscript: None, since: Instant::now() };
        let confirm = Scribe::Confirm { text: "words".into(), since: Instant::now() };
        assert_eq!(mark_act(None, true, &Scribe::Idle, false, false, None), MarkAct::Bubble);
        assert_eq!(mark_act(None, true, &Scribe::Idle, false, true, None), MarkAct::BubbleBlocked);
        assert_eq!(mark_act(None, true, &reading, false, true, None), MarkAct::Ignore);
        assert_eq!(mark_act(None, true, &confirm, false, true, None), MarkAct::Ignore);
        // Box marks while reading are ignored; while offering they decide.
        assert_eq!(mark_act(Some(PageMark::Tick), false, &reading, false, true, None), MarkAct::Ignore);
        assert_eq!(mark_act(Some(PageMark::Tick), false, &confirm, false, true, None), MarkAct::SendNote);
        assert_eq!(mark_act(Some(PageMark::Strike), false, &confirm, false, true, None), MarkAct::DropOffer);
        // Off every control, ink is always the reviewer's words — even while
        // an offer is up: write the fix, strike the offer, tick again.
        assert_eq!(mark_act(None, false, &confirm, false, true, None), MarkAct::Note);
        assert_eq!(mark_act(None, false, &reading, false, false, None), MarkAct::Note);
        assert_eq!(mark_act(None, false, &Scribe::Idle, false, false, None), MarkAct::Note);
    }

    #[test]
    fn a_silent_oracle_times_out_and_a_stale_offer_expires() {
        let (tx, rx) = mpsc::channel::<Result<Event, String>>();
        std::thread::sleep(Duration::from_millis(2));
        let (scribe, status, _) =
            scribe_tick(Scribe::Reading { rx, acc: String::new(), postscript: None, since: Instant::now() - Duration::from_millis(1) },
                Duration::ZERO);
        assert!(matches!(scribe, Scribe::Idle), "silence past patience gives the page back");
        assert!(status.is_some());
        drop(tx);
        let (scribe, status, redraw) =
            scribe_tick(Scribe::Confirm { text: "old words".into(), since: Instant::now() - Duration::from_millis(1) },
                Duration::ZERO);
        assert!(matches!(scribe, Scribe::Idle), "a stale SEND must not stay tickable");
        assert_eq!(status, Some(None));
        assert!(redraw);
        // A fresh offer holds.
        let (scribe, _, _) =
            scribe_tick(Scribe::Confirm { text: "new words".into(), since: Instant::now() }, ORACLE_PATIENCE);
        assert!(matches!(scribe, Scribe::Confirm { .. }));
    }

    #[test]
    fn reply_starts_at_the_top_writing_line() {
        let mut wrote = BBox::empty(); wrote.add(100, 500, 0); wrote.add(300, 700, 0);
        assert_eq!(reply_anchor(wrote), TOP_WRITING_LINE);

        let mut low = BBox::empty(); low.add(100, SCREEN_H as i32 - 200, 0);
        assert_eq!(reply_anchor(low), TOP_WRITING_LINE);
        assert_eq!(reply_anchor(BBox::empty()), TOP_WRITING_LINE);
    }

    #[test]
    fn parked_below_writing_offset_keeps_entry_and_reply_on_the_page() {
        let mut wrote = BBox::empty(); wrote.add(100, 500, 0); wrote.add(300, 700, 0);
        let (y, refresh) = reply_below_writing(wrote);
        assert_eq!(y % GRID_LINE, 0);
        assert!(y > 700);
        assert!(!refresh);

        let mut low = BBox::empty(); low.add(100, SCREEN_H as i32 - 200, 0);
        assert_eq!(reply_below_writing(low), (TOP_WRITING_LINE, true));
        assert_eq!(reply_below_writing(BBox::empty()), (TOP_WRITING_LINE, false));
    }

    #[test]
    fn long_reply_keeps_unfitted_lines_for_the_next_page() {
        let font = FontRef::try_from_slice(FONT_TTF).unwrap();
        let text = "word ".repeat(400);
        let plan = plan_reply(&font, &text, Some(TOP_WRITING_LINE));
        assert!(!plan.leftover.is_empty(), "a long reply must leave leftover text");
        assert!(!plan.shown.is_empty());
        assert!(plan.next_y <= SCREEN_H as i32);
        let again = plan_reply(&font, &plan.leftover, Some(TOP_WRITING_LINE));
        assert!(!again.strokes.is_empty(), "leftover must be writable on a fresh page");
    }

    #[test]
    fn the_build_hash_is_short_and_never_empty() {
        assert!(!crate::BUILD.is_empty());
        assert!(crate::BUILD.len() <= 12, "{}", crate::BUILD);
    }
}
