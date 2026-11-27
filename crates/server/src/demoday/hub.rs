//! Realtime hub: one broadcast room per DemoDay event. Messages carry an
//! audience; every socket task filters by its own role. The timer is never
//! broadcast per second: screens compute it from `serverNow`.

use domain::demoday::api::WsMsg;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aud {
    All,
    Admin,
    Jurors,
    Juror(i64),
    Team(i64),
}

/// Who is on the other end of a socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Public,
    Admin,
    Juror(i64),
    Team(i64),
}

impl Aud {
    pub fn reaches(self, r: Role) -> bool {
        match (self, r) {
            (Aud::All, _) => true,
            (Aud::Admin, Role::Admin) => true,
            (Aud::Jurors, Role::Juror(_)) => true,
            (Aud::Juror(a), Role::Juror(b)) => a == b,
            (Aud::Team(a), Role::Team(b)) => a == b,
            _ => false,
        }
    }
}

#[derive(Debug)]
pub struct Out {
    pub aud: Aud,
    pub text: String,
}

struct Room {
    tx: broadcast::Sender<Arc<Out>>,
    /// juror id -> open sockets
    online: HashMap<i64, usize>,
    /// (team, juror) -> filled criteria of an unsent draft
    progress: HashMap<(i64, i64), i64>,
    sockets: usize,
}

impl Room {
    fn new() -> Room {
        let (tx, _) = broadcast::channel(512);
        Room {
            tx,
            online: HashMap::new(),
            progress: HashMap::new(),
            sockets: 0,
        }
    }
}

#[derive(Clone, Default)]
pub struct Hub {
    rooms: Arc<Mutex<HashMap<i64, Room>>>,
}

impl Hub {
    pub fn new() -> Hub {
        Hub::default()
    }

    fn with<R>(&self, event: i64, f: impl FnOnce(&mut Room) -> R) -> R {
        let mut g = self.rooms.lock().unwrap_or_else(|e| e.into_inner());
        f(g.entry(event).or_insert_with(Room::new))
    }

    pub fn send(&self, event: i64, aud: Aud, msg: &WsMsg) {
        let text = serde_json::to_string(msg).unwrap_or_default();
        self.with(event, |r| {
            let _ = r.tx.send(Arc::new(Out { aud, text }));
        });
    }

    pub fn subscribe(&self, event: i64) -> broadcast::Receiver<Arc<Out>> {
        self.with(event, |r| {
            r.sockets += 1;
            r.tx.subscribe()
        })
    }

    pub fn leave(&self, event: i64) {
        self.with(event, |r| r.sockets = r.sockets.saturating_sub(1));
    }

    pub fn sockets(&self, event: i64) -> usize {
        self.with(event, |r| r.sockets)
    }

    /// Juror socket opened (+1) or closed (-1); returns the online juror ids.
    pub fn juror_presence(&self, event: i64, juror: i64, delta: i64) -> Vec<i64> {
        self.with(event, |r| {
            let n = r.online.entry(juror).or_insert(0);
            if delta > 0 {
                *n += 1;
            } else {
                *n = n.saturating_sub(1);
            }
            if *n == 0 {
                r.online.remove(&juror);
            }
            let mut v: Vec<i64> = r.online.keys().copied().collect();
            v.sort();
            v
        })
    }

    pub fn online(&self, event: i64) -> Vec<i64> {
        self.with(event, |r| {
            let mut v: Vec<i64> = r.online.keys().copied().collect();
            v.sort();
            v
        })
    }

    pub fn set_progress(&self, event: i64, team: i64, juror: i64, filled: i64) {
        self.with(event, |r| {
            if filled <= 0 {
                r.progress.remove(&(team, juror));
            } else {
                r.progress.insert((team, juror), filled);
            }
        });
    }

    pub fn progress(&self, event: i64) -> Vec<(i64, i64, i64)> {
        self.with(event, |r| {
            let mut v: Vec<(i64, i64, i64)> =
                r.progress.iter().map(|((t, j), f)| (*t, *j, *f)).collect();
            v.sort();
            v
        })
    }

    pub fn clear_progress(&self, event: i64) {
        self.with(event, |r| r.progress.clear());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audiences() {
        assert!(Aud::All.reaches(Role::Public));
        assert!(!Aud::Admin.reaches(Role::Public));
        assert!(!Aud::Admin.reaches(Role::Juror(1)));
        assert!(Aud::Jurors.reaches(Role::Juror(3)));
        assert!(Aud::Juror(3).reaches(Role::Juror(3)));
        assert!(!Aud::Juror(3).reaches(Role::Juror(4)));
        assert!(!Aud::Team(1).reaches(Role::Team(2)));
    }

    #[test]
    fn presence_and_progress() {
        let h = Hub::new();
        assert_eq!(h.juror_presence(1, 5, 1), vec![5]);
        assert_eq!(h.juror_presence(1, 5, 1), vec![5]);
        assert_eq!(h.juror_presence(1, 5, -1), vec![5]);
        assert!(h.juror_presence(1, 5, -1).is_empty());
        h.set_progress(1, 2, 5, 3);
        assert_eq!(h.progress(1), vec![(2, 5, 3)]);
        h.set_progress(1, 2, 5, 0);
        assert!(h.progress(1).is_empty());
        assert!(h.online(2).is_empty());
    }
}
