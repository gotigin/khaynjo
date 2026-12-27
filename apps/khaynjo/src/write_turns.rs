//! Writers to one shop's books take turns, first come first served.
//!
//! SQLite lets one writer in at a time; the others wait in its busy handler,
//! which polls with growing sleeps (up to 100 ms apart) and lets in whoever
//! happens to look at the right moment. Under a burst — ten tablets sending
//! KOTs as one table's order lands, on a disk that is slow to flush — a
//! writer that keeps arriving a moment late can lose every look for the
//! whole busy wait and be told "database is locked", even though all the
//! writes together take a fraction of that time. The device keeps the write
//! and sends it again, so nothing is lost or doubled, but the kitchen gets
//! the order late, and the counter's own taps can fail the same way.
//!
//! So every unit of work on the books ([`crate::store::Tx`]) first takes a
//! turn here, in arrival order, across every connection in this app. The
//! next in line starts the moment the one before commits, and nobody waits
//! for longer than the writes queued ahead of them. SQLite's own lock and
//! busy wait still stand behind this (other programs, single statements
//! outside a unit of work).

use crate::locks::Mutex;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Condvar, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// Past this the writer stops queueing here and goes on to SQLite's own
/// busy wait, so a stuck turn (a bug holding a unit of work open) slows
/// writes down instead of freezing them.
pub const MAX_TURN_WAIT: Duration = Duration::from_secs(10);

#[derive(Default)]
struct Line {
    held: bool,
    next: u64,
    waiting: VecDeque<u64>,
}

#[derive(Default)]
struct Turns {
    line: Mutex<Line>,
    moved: Condvar,
}

fn books() -> &'static Mutex<HashMap<String, Arc<Turns>>> {
    static BOOKS: OnceLock<Mutex<HashMap<String, Arc<Turns>>>> = OnceLock::new();
    BOOKS.get_or_init(Default::default)
}

thread_local! {
    /// Books this thread already has the turn for: a second connection
    /// opened on the same thread goes straight on (waiting for itself would
    /// never end), and meets SQLite's lock as before.
    static HELD: std::cell::RefCell<HashSet<String>> = Default::default();
}

/// This thread's turn at the books at `path`; the next writer goes when it
/// is dropped. `None` when there is nothing to queue for (an in-memory
/// database, this thread already holds the turn) or the wait ran out.
pub struct Turn {
    turns: Arc<Turns>,
    path: String,
}

impl Drop for Turn {
    fn drop(&mut self) {
        HELD.with(|h| h.borrow_mut().remove(&self.path));
        let mut line = self.turns.line.lock().unwrap();
        line.held = false;
        drop(line);
        self.turns.moved.notify_all();
    }
}

/// Wait for this writer's turn at the books at `path` (at most `max`).
pub fn take(path: &str, max: Duration) -> Option<Turn> {
    if path.is_empty() || HELD.with(|h| h.borrow().contains(path)) {
        return None;
    }
    let turns = Arc::clone(books().lock().unwrap().entry(path.to_string()).or_default());
    let deadline = Instant::now() + max;
    let mut line = turns.line.lock().unwrap();
    let ticket = line.next;
    line.next += 1;
    line.waiting.push_back(ticket);
    loop {
        if !line.held && line.waiting.front() == Some(&ticket) {
            line.waiting.pop_front();
            line.held = true;
            break;
        }
        let now = Instant::now();
        if now >= deadline {
            line.waiting.retain(|t| *t != ticket);
            drop(line);
            // Whoever was behind this ticket may be first now.
            turns.moved.notify_all();
            return None;
        }
        line = turns
            .moved
            .wait_timeout(line, deadline - now)
            .unwrap_or_else(PoisonError::into_inner)
            .0;
    }
    drop(line);
    HELD.with(|h| h.borrow_mut().insert(path.to_string()));
    Some(Turn {
        turns,
        path: path.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn in_line(path: &str) -> usize {
        books()
            .lock()
            .unwrap()
            .get(path)
            .map_or(0, |b| b.line.lock().unwrap().waiting.len())
    }

    #[test]
    fn writers_go_in_the_order_they_came() {
        let path = format!("turns-order-{}", std::process::id());
        let first = take(&path, MAX_TURN_WAIT).unwrap();
        let order = Arc::new(Mutex::new(Vec::new()));
        let mut handles = Vec::new();
        for n in 0..5 {
            let (p, order) = (path.clone(), Arc::clone(&order));
            handles.push(std::thread::spawn(move || {
                let _turn = take(&p, MAX_TURN_WAIT).unwrap();
                order.lock().unwrap().push(n);
            }));
            // The next one comes only once this one stands in the line.
            while in_line(&path) < n + 1 {
                std::thread::yield_now();
            }
        }
        drop(first);
        for h in handles {
            h.join().unwrap();
        }
        assert_eq!(*order.lock().unwrap(), [0, 1, 2, 3, 4]);
    }

    #[test]
    fn the_same_thread_never_waits_for_itself() {
        let path = format!("turns-self-{}", std::process::id());
        let held = take(&path, MAX_TURN_WAIT).unwrap();
        let t = Instant::now();
        assert!(take(&path, MAX_TURN_WAIT).is_none());
        assert!(t.elapsed() < Duration::from_millis(100));
        drop(held);
        assert!(
            take(&path, MAX_TURN_WAIT).is_some(),
            "free again once let go"
        );
    }

    #[test]
    fn a_turn_held_too_long_is_waited_out_not_forever() {
        let path = format!("turns-stuck-{}", std::process::id());
        let (tx, rx) = std::sync::mpsc::channel();
        let p = path.clone();
        let stuck = std::thread::spawn(move || {
            let _turn = take(&p, MAX_TURN_WAIT).unwrap();
            rx.recv().unwrap();
        });
        while !books()
            .lock()
            .unwrap()
            .get(&path)
            .is_some_and(|b| b.line.lock().unwrap().held)
        {
            std::thread::yield_now();
        }
        let t = Instant::now();
        assert!(take(&path, Duration::from_millis(200)).is_none());
        assert!(t.elapsed() >= Duration::from_millis(200));
        // The one that gave up left the line: the next one is not stuck behind it.
        tx.send(()).unwrap();
        stuck.join().unwrap();
        assert!(take(&path, Duration::from_millis(200)).is_some());
    }
}
