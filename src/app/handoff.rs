//! Moving tabs between PaperView windows, as browsers do.
//!
//! Every window listens for offers: on Linux on a Unix socket in
//! `$XDG_RUNTIME_DIR/paperview/`, on Windows on a loopback TCP port written
//! (with a per-window secret) to `%LOCALAPPDATA%\PaperView\windows\`.
//! A tab dropped outside its tab bar is offered to the other windows; the one
//! the pointer is over takes it and opens the document at the same page. When
//! nobody takes it, the tab gets a window of its own.
//!
//! The pointer test is the trick: on Wayland a window can't learn where the
//! others are, but when the drag ends the compositor sends the pointer to the
//! window underneath, so that window — and only that one — sees it hovering.
//! Windows can simply be asked which window is under the pointer
//! ([`pointer_over`]).

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui;

/// How long a window looks for the pointer before turning an offer down.
const LOOK_FOR: Duration = Duration::from_millis(350);
/// How long the offering window waits for answers.
const ANSWER_IN: Duration = Duration::from_millis(900);

/// A tab another window is offering us.
pub(super) struct Offer {
    pub path: PathBuf,
    pub page: usize,
    reply: Sender<bool>,
    since: Instant,
}

impl Offer {
    pub fn answer(self, take: bool) {
        let _ = self.reply.send(take);
    }

    pub fn expired(&self) -> bool {
        self.since.elapsed() > LOOK_FOR
    }
}

/// What became of a tab we offered.
pub(super) struct Outcome {
    pub path: PathBuf,
    pub page: usize,
    pub taken: bool,
}

pub(super) struct Handoff {
    /// Where this window listens (the socket, or the port file on Windows).
    endpoint: Option<PathBuf>,
    offers: Receiver<Offer>,
    outcomes_tx: Sender<Outcome>,
    outcomes: Receiver<Outcome>,
    ctx: egui::Context,
}

impl Handoff {
    pub fn start(ctx: &egui::Context) -> Handoff {
        let (offer_tx, offers) = mpsc::channel();
        let (outcomes_tx, outcomes) = mpsc::channel();
        let endpoint = listen(ctx.clone(), offer_tx);
        Handoff {
            endpoint,
            offers,
            outcomes_tx,
            outcomes,
            ctx: ctx.clone(),
        }
    }

    /// The next offer from another window, if one came in.
    pub fn next_offer(&self) -> Option<Offer> {
        self.offers.try_recv().ok()
    }

    /// The result of an offer we made, once it's known.
    pub fn next_outcome(&self) -> Option<Outcome> {
        self.outcomes.try_recv().ok()
    }

    /// Offers `path` to the other windows, in the background.
    pub fn offer(&self, path: &Path, page: usize) {
        let tx = self.outcomes_tx.clone();
        let ctx = self.ctx.clone();
        let path = path.to_path_buf();
        let own = self.endpoint.clone();
        // Windows only lets the foreground process hand the foreground on:
        // allow the window that takes the tab to come to the front.
        #[cfg(windows)]
        win::allow_foreground();
        std::thread::spawn(move || {
            let taken = ask_peers(own.as_deref(), &path, page);
            let _ = tx.send(Outcome { path, page, taken });
            ctx.request_repaint();
        });
    }
}

impl Drop for Handoff {
    fn drop(&mut self) {
        if let Some(s) = &self.endpoint {
            let _ = std::fs::remove_file(s);
        }
    }
}

/// Whether the pointer is over this window right now, by asking the system.
/// `None` where the system can't be asked (Wayland): the caller falls back to
/// egui's own hover state.
pub(super) fn pointer_over(hwnd: isize) -> Option<bool> {
    #[cfg(windows)]
    return (hwnd != 0).then(|| win::pointer_over(hwnd));
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        None
    }
}

fn parse_offer(line: &str) -> Option<(usize, PathBuf)> {
    let rest = line.strip_prefix("OFFER ")?;
    let (page, path) = rest.split_once(' ')?;
    Some((page.parse().ok()?, PathBuf::from(path)))
}

/// One incoming connection: `OFFER <page> <path>` in (after `secret`, where
/// the transport needs one), `YES` or `NO` out.
fn serve<S>(stream: &S, secret: Option<&str>, offers: &Sender<Offer>, ctx: &egui::Context)
where
    for<'a> &'a S: Read + Write,
{
    let mut line = String::new();
    if BufReader::new(stream).read_line(&mut line).is_err() {
        return;
    }
    let mut line = line.trim_end_matches(['\r', '\n']);
    if let Some(secret) = secret {
        match line.split_once(' ') {
            Some((s, rest)) if s == secret => line = rest,
            _ => return,
        }
    }
    let Some((page, path)) = parse_offer(line) else {
        return;
    };
    let (reply, answer) = mpsc::channel();
    let offer = Offer {
        path,
        page,
        reply,
        since: Instant::now(),
    };
    if offers.send(offer).is_err() {
        return;
    }
    ctx.request_repaint();
    let take = answer
        .recv_timeout(LOOK_FOR + Duration::from_millis(300))
        .unwrap_or(false);
    let mut stream = stream;
    let _ = stream.write_all(if take { b"YES\n" } else { b"NO\n" });
}

/// Sends one offer over a connected stream; true when the answer is `YES`.
fn ask<S>(stream: &S, msg: &str) -> bool
where
    for<'a> &'a S: Read + Write,
{
    let mut w = stream;
    w.write_all(msg.as_bytes()).is_ok() && {
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line).is_ok() && line.trim() == "YES"
    }
}

/// Waits for the peers' answers; true as soon as one says yes.
fn first_yes(rx: Receiver<bool>, asked: usize) -> bool {
    let deadline = Instant::now() + ANSWER_IN + Duration::from_millis(100);
    for _ in 0..asked {
        let left = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok(true) => return true,
            Ok(false) => {}
            Err(_) => break,
        }
    }
    false
}

// ── Linux and other Unixes: a socket per window ─────────────────────────────

#[cfg(unix)]
fn socket_dir() -> PathBuf {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("paperview")
}

#[cfg(unix)]
fn listen(ctx: egui::Context, offers: Sender<Offer>) -> Option<PathBuf> {
    use std::os::unix::net::UnixListener;
    let dir = socket_dir();
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join(format!("{}.sock", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path).ok()?;
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let offers = offers.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                serve(&stream, None, &offers, &ctx);
            });
        }
    });
    Some(path)
}

/// Asks every other window at once; true when one of them took the tab.
#[cfg(unix)]
fn ask_peers(own: Option<&Path>, path: &Path, page: usize) -> bool {
    use std::os::unix::net::UnixStream;
    let Ok(entries) = std::fs::read_dir(socket_dir()) else {
        return false;
    };
    let msg = format!("OFFER {page} {}\n", path.display());
    let (tx, rx) = mpsc::channel();
    let mut asked = 0;
    for entry in entries.flatten() {
        let sock = entry.path();
        if sock.extension().is_none_or(|e| e != "sock") || Some(sock.as_path()) == own {
            continue;
        }
        let Ok(stream) = UnixStream::connect(&sock) else {
            // A window that went away without tidying up.
            let _ = std::fs::remove_file(&sock);
            continue;
        };
        asked += 1;
        let tx = tx.clone();
        let msg = msg.clone();
        std::thread::spawn(move || {
            let _ = stream.set_read_timeout(Some(ANSWER_IN));
            let _ = tx.send(ask(&stream, &msg));
        });
    }
    drop(tx);
    first_yes(rx, asked)
}

// ── Windows: a loopback port per window, guarded by a secret ────────────────

/// `%LOCALAPPDATA%\PaperView\windows` — one `<pid>.port` file per window
/// holding `<port> <secret>`. The folder is the user's own, so only their
/// programs learn the secret; anything else knocking on the port is ignored.
#[cfg(windows)]
fn peers_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("PaperView")
        .join("windows")
}

#[cfg(windows)]
fn listen(ctx: egui::Context, offers: Sender<Offer>) -> Option<PathBuf> {
    use std::net::{Ipv4Addr, TcpListener};
    let dir = peers_dir();
    std::fs::create_dir_all(&dir).ok()?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).ok()?;
    let port = listener.local_addr().ok()?.port();
    let secret = win::secret();
    let path = dir.join(format!("{}.port", std::process::id()));
    std::fs::write(&path, format!("{port} {secret}\n")).ok()?;
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let offers = offers.clone();
            let ctx = ctx.clone();
            let secret = secret.clone();
            std::thread::spawn(move || {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                serve(&stream, Some(&secret), &offers, &ctx);
            });
        }
    });
    Some(path)
}

/// Asks every other window at once; true when one of them took the tab.
#[cfg(windows)]
fn ask_peers(own: Option<&Path>, path: &Path, page: usize) -> bool {
    use std::net::{Ipv4Addr, SocketAddr, TcpStream};
    let Ok(entries) = std::fs::read_dir(peers_dir()) else {
        return false;
    };
    let (tx, rx) = mpsc::channel();
    let mut asked = 0;
    for entry in entries.flatten() {
        let file = entry.path();
        if file.extension().is_none_or(|e| e != "port") || Some(file.as_path()) == own {
            continue;
        }
        let Some((port, secret)) = std::fs::read_to_string(&file).ok().and_then(|s| {
            let (port, secret) = s.trim().split_once(' ')?;
            Some((port.parse::<u16>().ok()?, secret.to_string()))
        }) else {
            continue;
        };
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let Ok(stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(300)) else {
            // A window that went away without tidying up.
            let _ = std::fs::remove_file(&file);
            continue;
        };
        asked += 1;
        let tx = tx.clone();
        let msg = format!("{secret} OFFER {page} {}\n", path.display());
        std::thread::spawn(move || {
            let _ = stream.set_read_timeout(Some(ANSWER_IN));
            let _ = tx.send(ask(&stream, &msg));
        });
    }
    drop(tx);
    first_yes(rx, asked)
}

#[cfg(windows)]
mod win {
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    const GA_ROOT: u32 = 2;
    const ASFW_ANY: u32 = u32::MAX;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetCursorPos(p: *mut Point) -> i32;
        fn WindowFromPoint(p: Point) -> isize;
        fn GetAncestor(hwnd: isize, flags: u32) -> isize;
        fn AllowSetForegroundWindow(process: u32) -> i32;
    }

    /// Whether the topmost window under the pointer is `hwnd` (z-order and
    /// all: a window hidden behind another doesn't count).
    pub fn pointer_over(hwnd: isize) -> bool {
        let mut p = Point { x: 0, y: 0 };
        // SAFETY: plain Win32 calls with a valid out-pointer.
        unsafe {
            if GetCursorPos(&mut p) == 0 {
                return false;
            }
            let under = WindowFromPoint(p);
            under != 0 && GetAncestor(under, GA_ROOT) == hwnd
        }
    }

    pub fn allow_foreground() {
        // SAFETY: no pointers involved; failure only means no focus change.
        unsafe {
            AllowSetForegroundWindow(ASFW_ANY);
        }
    }

    /// 128 random bits as hex, from the OS-seeded hasher keys.
    pub fn secret() -> String {
        use std::hash::{BuildHasher, Hasher};
        let half = || {
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_u128(std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos()));
            h.finish()
        };
        format!("{:016x}{:016x}", half(), half())
    }
}

#[cfg(not(any(unix, windows)))]
fn listen(_ctx: egui::Context, _offers: Sender<Offer>) -> Option<PathBuf> {
    None
}

#[cfg(not(any(unix, windows)))]
fn ask_peers(_own: Option<&Path>, _path: &Path, _page: usize) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers_parse_with_spaces_in_paths() {
        let (page, path) = parse_offer("OFFER 12 /media/x/Study/My notes.pdf").unwrap();
        assert_eq!(page, 12);
        assert_eq!(path, PathBuf::from("/media/x/Study/My notes.pdf"));
        assert!(parse_offer("OFFER x /a.pdf").is_none());
        assert!(parse_offer("HELLO").is_none());
    }

    /// The loopback transport end to end: a listening window takes an offer
    /// made with its secret, and ignores one made without it.
    #[cfg(windows)]
    #[test]
    fn windows_offers_reach_peers_and_need_the_secret() {
        use std::net::{Ipv4Addr, TcpStream};
        let dir = std::env::temp_dir().join(format!("pv-handoff-{}", std::process::id()));
        // Only this test reads LOCALAPPDATA in this test binary.
        std::env::set_var("LOCALAPPDATA", &dir);
        let (tx, offers) = mpsc::channel();
        let endpoint = listen(egui::Context::default(), tx).expect("listening");
        let taker = std::thread::spawn(move || {
            let offer = offers.recv_timeout(Duration::from_secs(3)).expect("an offer");
            let got = (offer.path.clone(), offer.page);
            offer.answer(true);
            got
        });
        let path = PathBuf::from(r"C:\Books\My notes.pdf");
        assert!(ask_peers(None, &path, 7), "the peer should take the tab");
        assert_eq!(taker.join().unwrap(), (path.clone(), 7));
        // Our own endpoint is never asked.
        assert!(!ask_peers(Some(&endpoint), &path, 7));

        // Without the secret: no offer, no answer.
        let (port, _) = std::fs::read_to_string(&endpoint)
            .unwrap()
            .trim()
            .split_once(' ')
            .map(|(p, s)| (p.parse::<u16>().unwrap(), s.to_string()))
            .unwrap();
        let s = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        assert!(!ask(&s, "wrong OFFER 1 C:\\x.pdf\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
