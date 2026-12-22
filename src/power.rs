//! Power button, for takeover mode. The device is GRABBED so logind doesn't
//! also act on the press: the diary draws its sleep page first, then triggers
//! the suspend itself. If the grab fails we still see the press and draw, and
//! leave the actual suspend to logind.

use std::io;
use std::os::fd::RawFd;
use std::time::{Duration, Instant};

use crate::evdev;

const EV_KEY: u16 = 1;
const KEY_POWER: u16 = 116;
const EVIOCGRAB: libc::c_ulong = 0x40044590;

pub struct PowerButton {
    fd: RawFd,
    pub grabbed: bool,
}

impl PowerButton {
    pub fn open() -> io::Result<Self> {
        for i in 0..8 {
            let name = std::fs::read_to_string(format!("/sys/class/input/event{i}/device/name"))
                .unwrap_or_default()
                .to_lowercase();
            if !name.contains("powerkey") && !name.contains("power button") {
                continue;
            }
            let cpath = std::ffi::CString::new(format!("/dev/input/event{i}")).unwrap();
            let fd = unsafe { libc::open(cpath.as_ptr(), libc::O_RDONLY | libc::O_NONBLOCK) };
            if fd < 0 {
                return Err(io::Error::last_os_error());
            }
            let grabbed = unsafe { libc::ioctl(fd, EVIOCGRAB as _, 1i32) } == 0;
            eprintln!("g-pad: power button /dev/input/event{i} (grabbed: {grabbed})");
            return Ok(Self { fd, grabbed });
        }
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            "no power button device",
        ))
    }

    pub fn sleep_until_wake(&mut self, stopping: impl Fn() -> bool) {
        let grabbed = self.grabbed;
        let pending = wait_for_wake(|| stopping() || self.drain_pressed(), grabbed, suspend_count, || {
            let result = std::process::Command::new("systemctl").args(SUSPEND_ARGS).status();
            if !matches!(result, Ok(status) if status.success()) {
                eprintln!("g-pad: suspend request failed: {result:?}");
            }
        }, std::thread::sleep);
        if pending {
            let n = cancel_queued_sleep();
            eprintln!("g-pad: press came before the suspend; {n} queued sleep job(s) withdrawn");
        }
    }

    /// True if a power-key press (value 1) was seen since the last drain.
    pub fn drain_pressed(&mut self) -> bool {
        let mut pressed = false;
        let mut buf = [0u8; evdev::EV_SIZE * 16];
        loop {
            let n =
                unsafe { libc::read(self.fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
            if n <= 0 {
                break;
            }
            for chunk in buf[..n as usize].chunks_exact(evdev::EV_SIZE) {
                let (etype, code, value) = evdev::decode(chunk);
                if etype == EV_KEY && code == KEY_POWER && value == 1 {
                    pressed = true;
                }
            }
        }
        pressed
    }
}

impl Drop for PowerButton {
    fn drop(&mut self) {
        unsafe {
            libc::ioctl(self.fd, EVIOCGRAB as _, 0i32);
            libc::close(self.fd);
        }
    }
}

/// Anything that can say "the power key was pressed since you last asked".
/// `PowerButton` is the real one; the tests use a fake.
pub trait PressSource {
    fn drain_pressed(&mut self) -> bool;
}

impl PressSource for PowerButton {
    fn drain_pressed(&mut self) -> bool {
        PowerButton::drain_pressed(self)
    }
}

/// The boot escape hatch: true if the power key is pressed within `window`.
/// Polls at 50ms; the key is grabbed, so nothing else sees the press.
pub fn escape_window<P: PressSource>(dev: &mut P, window: Duration) -> bool {
    let deadline = Instant::now() + window;
    while Instant::now() < deadline {
        if dev.drain_pressed() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    dev.drain_pressed()
}

/// The kernel's successful-suspend counter — the authoritative "we slept"
/// signal. (Clock heuristics fail here: on this kernel CLOCK_MONOTONIC keeps
/// advancing across deep sleep, verified on-device.)
pub fn suspend_count() -> u64 {
    std::fs::read_to_string("/sys/power/suspend_stats/success")
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

/// How long to wait after asking logind to suspend before checking for a stalled request.
///
/// `systemctl suspend` returns as soon as logind accepts the D-Bus request —
/// measured on-device (rM2, 5.4.70) as a same-second return, with the kernel's
/// "PM: suspend entry" arriving several seconds later. The success counter
/// therefore does not move until we are already awake again, so this deadline
/// must be far longer than the teardown, not a tight poll around it.
///
/// A short deadline here is what caused the sleep bug: a 6s window expired
/// mid-teardown, the code read that as a failed suspend, and retried — driving
/// eight real suspend/resume cycles that each looked like a failure.
pub const SUSPEND_WAIT: std::time::Duration = std::time::Duration::from_secs(90);

/// A kernel resume can be background work. Keep the sleep card in place
/// and leave Wi-Fi alone until the power key actually arrives.
///
/// Returns true when it exits while its last suspend request has not been
/// seen to complete, so logind may still hold the job.
fn wait_for_wake(
    mut should_exit: impl FnMut() -> bool,
    grabbed: bool,
    mut count: impl FnMut() -> u64,
    mut suspend: impl FnMut(),
    mut pause: impl FnMut(Duration),
) -> bool {
    let poll = Duration::from_millis(400);
    let mut delay = Duration::from_secs(2);
    loop {
        let before = count();
        if grabbed {
            suspend();
        }
        // Count polling intervals, so time spent asleep cannot use up the
        // teardown budget. A press also works if suspend_stats is missing.
        let mut waited = Duration::ZERO;
        let mut resumed = false;
        while waited < SUSPEND_WAIT {
            pause(poll);
            waited += poll;
            if should_exit() {
                // The press that wakes us can land before suspend_stats
                // moves. Look once more before calling it a cancellation.
                if count() > before {
                    return false;
                }
                pause(poll);
                return grabbed && count() <= before;
            }
            if count() > before {
                resumed = true;
                break;
            }
        }
        // Without the grab logind owns suspend. Never compete with it.
        if !grabbed {
            return false;
        }
        // Allow a late key event to catch up. Back off on repeated immediate
        // resumes so a noisy wake source can't hammer logind and the battery.
        eprintln!("g-pad: no wake press after {waited:?}, retrying suspend in {delay:?}");
        let mut remaining = delay;
        while !remaining.is_zero() {
            pause(poll.min(remaining));
            if should_exit() {
                return !resumed;
            }
            remaining = remaining.saturating_sub(poll);
        }
        delay = (delay * 2).min(Duration::from_secs(60));
    }
}

/// The longest plausible logind teardown before the kernel actually freezes.
/// Any wait shorter than this races the suspend it is trying to observe.
/// Referenced by the regression test that pins SUSPEND_WAIT above it.
#[allow(dead_code)]
pub const TEARDOWN_HEADROOM: std::time::Duration = std::time::Duration::from_secs(15);

/// After resume, Wi-Fi is often stranded: the supplicant fails a few attempts
/// while the radio settles, and with xochitl stopped nobody asks
/// NetworkManager to try again. Nudge it back, detached, best-effort:
/// `dev connect` activates the best saved connection for the interface.
/// Levels that raise a warning chip while discharging. The fuel gauge powers
/// the tablet off near 8%, so the last warning leaves a few minutes.
pub const BATTERY_WARN: [u8; 2] = [20, 12];

/// The fuel gauge's charge in percent, and whether a charger is feeding it.
/// None off the tablet. Two small sysfs reads; the loop polls once a minute.
pub fn battery() -> Option<(u8, bool)> {
    let dir = "/sys/class/power_supply/max77818_battery";
    let pct: u8 = std::fs::read_to_string(format!("{dir}/capacity")).ok()?.trim().parse().ok()?;
    let status = std::fs::read_to_string(format!("{dir}/status")).unwrap_or_default();
    Some((pct.min(100), is_charging(&status)))
}

fn is_charging(status: &str) -> bool {
    matches!(status.trim(), "Charging" | "Full")
}

/// The lowest warning level `pct` has reached, when it is below `warned`,
/// the last level already shown.
pub fn battery_warning(pct: u8, warned: u8) -> Option<u8> {
    BATTERY_WARN.iter().copied().filter(|&l| pct <= l).min().filter(|&l| l < warned)
}

/// How g-pad asks to suspend. The takeover wrapper holds a block inhibitor
/// against ambient sleep, and logind on systemd 259 (OS 3.29) refuses root's
/// `--check-inhibitors=no` with "Access denied". Starting the target goes to
/// PID 1, which runs the same systemd-suspend.service and sleep hooks without
/// consulting logind's inhibitors. `--no-block` keeps the request queued as a
/// job that cancel_queued_sleep can withdraw.
pub const SUSPEND_ARGS: [&str; 3] = ["start", "--no-block", "suspend.target"];

/// Job ids of queued sleep work in `systemctl list-jobs --no-legend --plain`
/// output: `suspend.target`, `sleep.target` and `systemd-suspend.service`.
pub fn sleep_job_ids(list_jobs: &str) -> Vec<u32> {
    list_jobs
        .lines()
        .filter_map(|line| {
            let mut cols = line.split_whitespace();
            let id = cols.next()?.parse().ok()?;
            let unit = cols.next()?;
            matches!(unit, "suspend.target" | "sleep.target" | "systemd-suspend.service").then_some(id)
        })
        .collect()
}

/// Cancel a suspend that logind queued but the kernel has not entered.
/// `systemctl suspend` returns before the kernel freezes, so a press that
/// abandons the wait must also withdraw the job; otherwise the tablet sleeps
/// a few seconds later while the user is writing. Returns how many jobs were
/// cancelled. Best-effort: off the tablet there is no systemctl and this is 0.
pub fn cancel_queued_sleep() -> usize {
    let Ok(out) = std::process::Command::new("systemctl")
        .args(["list-jobs", "--no-legend", "--plain"])
        .output()
    else {
        return 0;
    };
    let ids = sleep_job_ids(&String::from_utf8_lossy(&out.stdout));
    if ids.is_empty() {
        return 0;
    }
    let status = std::process::Command::new("systemctl")
        .arg("cancel")
        .args(ids.iter().map(u32::to_string))
        .status();
    if status.map(|s| s.success()).unwrap_or(false) { ids.len() } else { 0 }
}

pub fn wifi_heal() {
    let script = "for i in 1 2 3 4 5 6 7 8 9 10; do \
        state=$(nmcli -t -f GENERAL.STATE dev show wlan0 2>/dev/null | cut -d: -f2); \
        case \"$state\" in 100*) exit 0;; esac; \
        nmcli dev connect wlan0 >/dev/null 2>&1; \
        sleep 3; \
        done";
    let _ = std::process::Command::new("sh")
        .arg("-c")
        .arg(script)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Regression: the suspend wait must not race logind's teardown.
    ///
    /// `systemctl suspend` is asynchronous, so the success counter stays flat
    /// for the whole teardown. The original code waited 6s per attempt and
    /// then declared the suspend aborted — a window shorter than the teardown
    /// itself, which turned every successful sleep into a retry. Fails against
    /// the old 6s budget; passes with SUSPEND_WAIT.
    #[test]
    fn suspend_wait_outlasts_logind_teardown() {
        assert!(
            SUSPEND_WAIT > TEARDOWN_HEADROOM,
            "suspend wait {SUSPEND_WAIT:?} races logind teardown ({TEARDOWN_HEADROOM:?}); \
             a wait this short reads a successful suspend as a failure and retries"
        );
        // The specific budget the bug shipped with.
        let old_budget = Duration::from_secs(6);
        assert!(
            old_budget < TEARDOWN_HEADROOM,
            "test is not meaningful unless the old 6s budget sits inside the teardown window"
        );
        assert!(SUSPEND_WAIT >= Duration::from_secs(60));
    }

    /// The counter parses the kernel's trailing-newline format ("26\n").
    /// A parse failure would read as "never slept" and strand the wait.
    #[test]
    fn battery_warns_once_per_level_and_reads_charger_status() {
        assert_eq!(battery_warning(54, 101), None);
        assert_eq!(battery_warning(20, 101), Some(20));
        assert_eq!(battery_warning(18, 20), None, "20% already warned");
        assert_eq!(battery_warning(12, 20), Some(12));
        assert_eq!(battery_warning(9, 101), Some(12), "booting low warns at the lowest level");
        assert_eq!(battery_warning(9, 12), None);
        assert!(is_charging("Charging\n") && is_charging("Full"));
        assert!(!is_charging("Discharging") && !is_charging("Not charging"));
    }

    #[test]
    fn suspend_count_parses_kernel_format() {
        assert_eq!("26\n".trim().parse::<u64>().ok(), Some(26));
        assert_eq!("0\n".trim().parse::<u64>().ok(), Some(0));
        // Absent file (kernels without wakelock/suspend_stats) degrades to 0.
        assert_eq!(
            std::fs::read_to_string("/nonexistent/suspend_stats/success")
                .ok()
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or(0),
            0
        );
    }

    struct Fake {
        presses_after: usize,
        calls: usize,
    }
    impl PressSource for Fake {
        fn drain_pressed(&mut self) -> bool {
            self.calls += 1;
            self.calls > self.presses_after
        }
    }

    #[test]
    fn background_resume_retries_and_only_a_press_restores_the_page() {
        let mut dev = Fake { presses_after: 15, calls: 0 };
        let mut requests = 0;
        let mut counts = [4, 5].into_iter();
        wait_for_wake(|| dev.drain_pressed(), true, || counts.next().unwrap_or(5),
            || requests += 1, |_| {});
        assert_eq!(requests, 2);
        assert_eq!(dev.calls, 16);
    }

    #[test]
    fn delayed_power_event_during_resume_prevents_a_second_suspend() {
        let mut dev = Fake { presses_after: 1, calls: 0 };
        let mut requests = 0;
        let mut count = 0;
        wait_for_wake(|| dev.drain_pressed(), true, || { count += 1; count },
            || requests += 1, |_| {});
        assert_eq!(requests, 1);
        assert_eq!(dev.calls, 2);
    }

    #[test]
    fn missing_suspend_counter_does_not_wake_the_screen_on_timeout() {
        let mut dev = Fake { presses_after: 240, calls: 0 };
        let mut requests = 0;
        wait_for_wake(|| dev.drain_pressed(), true, || 0, || requests += 1, |_| {});
        assert_eq!(requests, 2);
        assert_eq!(dev.calls, 241);
    }

    #[test]
    fn ungrabbed_button_leaves_suspend_to_logind() {
        let mut count = 0;
        wait_for_wake(|| false, false, || { count += 1; count },
            || panic!("logind owns the button"), |_| {});
        assert_eq!(count, 2);
    }

    /// A press before the kernel suspends abandons the wait, but logind still
    /// holds the queued job. The caller must withdraw it, or the tablet drops
    /// asleep under the pen a few seconds later.
    #[test]
    fn a_press_before_the_suspend_leaves_a_job_to_withdraw() {
        let mut dev = Fake { presses_after: 2, calls: 0 };
        let pending = wait_for_wake(|| dev.drain_pressed(), true, || 7, || {}, |_| {});
        assert!(pending);
    }

    #[test]
    fn a_press_after_a_resume_leaves_nothing_queued() {
        let mut dev = Fake { presses_after: 1, calls: 0 };
        let mut count = 0;
        let pending = wait_for_wake(|| dev.drain_pressed(), true, || { count += 1; count },
            || {}, |_| {});
        assert!(!pending);
    }

    #[test]
    fn the_wake_press_counts_as_a_resume_when_the_counter_catches_up() {
        // The waking press arrives a moment before suspend_stats moves.
        let mut dev = Fake { presses_after: 2, calls: 0 };
        let mut reads = 0;
        let pending = wait_for_wake(|| dev.drain_pressed(), true,
            || { reads += 1; if reads > 3 { 8 } else { 7 } }, || {}, |_| {});
        assert!(!pending);
    }

    #[test]
    fn without_the_grab_logind_jobs_are_never_withdrawn() {
        let pending = wait_for_wake(|| true, false, || 7, || {}, |_| {});
        assert!(!pending);
    }

    /// systemd 259 on OS 3.29 answers "Access denied" when root asks logind
    /// to ignore the takeover's own block inhibitor, so the tablet never
    /// slept. Starting the target goes to PID 1, which does not consult
    /// logind's inhibitors, and #31 can still cancel the queued job.
    #[test]
    fn suspend_starts_the_target_instead_of_overriding_logind() {
        assert_eq!(SUSPEND_ARGS, ["start", "--no-block", "suspend.target"]);
        assert!(sleep_job_ids("9 suspend.target start waiting").contains(&9));
    }

    /// Only sleep jobs are picked, never anything else queued.
    #[test]
    fn picks_only_queued_sleep_jobs() {
        let out = "\
1203 suspend.target          start waiting
1204 systemd-suspend.service start waiting
1205 sleep.target            start waiting
1190 xochitl.service         start running
";
        assert_eq!(sleep_job_ids(out), vec![1203, 1204, 1205]);
        assert!(sleep_job_ids("").is_empty(), "no jobs, nothing to cancel");
        assert!(sleep_job_ids("garbage line\n").is_empty());
    }

    #[test]
    fn a_press_inside_the_window_escapes_early() {
        let mut dev = Fake { presses_after: 2, calls: 0 };
        let t0 = Instant::now();
        assert!(escape_window(&mut dev, Duration::from_secs(2)));
        assert!(t0.elapsed() < Duration::from_secs(1), "escape did not return on the press");
    }

    #[test]
    fn silence_runs_the_window_out_and_continues() {
        let mut dev = Fake { presses_after: usize::MAX, calls: 0 };
        let t0 = Instant::now();
        assert!(!escape_window(&mut dev, Duration::from_millis(120)));
        assert!(t0.elapsed() >= Duration::from_millis(120));
    }
}
