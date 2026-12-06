//! KH3 Party: every member of a world's party stands in the field at once.
//!
//! In Kingdom Hearts II only two members fight beside Sora, and a world's
//! guest (Mulan, Beast, Auron, Jack, Aladdin, Sparrow, Simba, Tron, Riku)
//! takes Donald's or Goofy's place. With this mod the guest joins as a third
//! member beside both, as the party fights in Kingdom Hearts III, and leaves
//! again when Sora goes to a world whose party does not hold it.
//!
//! All of the mod's rules live here. The game only gives the general party
//! calls of host API 1.4 (`party::manage`, `members`, `row`, `place`,
//! `join`, `remove`, `out`, `call`, and the `PartyCommand`,
//! `PartyAutoChange`, `PartyJoined` and `PartyRemoved` events):
//!
//! - Who stands in the field: every member type the world's row holds (or,
//!   in a room with no row, the room's own party objects), each by the
//!   place's own object for that type. A member no type wants leaves the
//!   field; a type no member fills gets a newcomer, who takes the place of
//!   one that left (it leaves the party) or joins as a member of its own.
//! - The Party command benches a member: it fades out and the member benched
//!   before (if any) comes back. Choosing the benched member calls it back.
//! - Auto Change trades a fallen member for the benched one.
//!
//! The mod writes what it does to `kh3-party-log.jsonl` in its cache folder.
//!
//! Terms (docs/modding/MOD-TERMS.md in the rewrite): this mod's source is
//! published under an open-source license (Apache-2.0) and it is free.

use kh2mod::prelude::*;
use party::Member;

/// The mod's log in its cache folder.
const LOG: &str = "kh3-party-log.jsonl";
/// The log starts over past this size.
const LOG_MAX: u64 = 1 << 20;
/// A join or removal whose event never came is given up after this many
/// field ticks (10 seconds).
const PENDING_TICKS: u32 = 600;

struct Kh3Party {
    /// The member on the bench (out of the field by the Party command).
    benched: Option<u8>,
    /// A join or removal asked for and not answered yet, with the ticks
    /// waited.
    pending: Option<(Pending, u32)>,
    /// Place objects whose join failed in this area: not tried again here.
    failed: Vec<u16>,
    /// The wanted member types last logged, so the log says when they change.
    last_wanted: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pending {
    Join(u16),
    Remove(u8),
}

impl Mod for Kh3Party {
    fn init() -> Result<Self, String> {
        // Holds until changed: the game leaves the field's party to us.
        party::manage(true);
        log::info("KH3 Party: every member of a world's party joins the field.");
        note("start", "");
        Ok(Kh3Party {
            benched: None,
            pending: None,
            failed: Vec::new(),
            last_wanted: Vec::new(),
        })
    }

    fn tick(&mut self) {
        party::manage(true);
        for e in events::all() {
            self.event(e);
        }
        if !Field::now().running() {
            return;
        }
        let Some(members) = party::members() else {
            return;
        };
        self.step(&members);
    }

    fn stop(&mut self) {
        party::manage(false);
    }
}

impl Kh3Party {
    fn event(&mut self, e: Event) {
        match e {
            Event::AreaChanged { world, area } => {
                self.failed.clear();
                note("area", &format!("\"world\":{world},\"area\":{area}"));
            }
            Event::PartyJoined { character, index } => {
                if let Some((Pending::Join(object), _)) = self.pending {
                    if index.is_none() {
                        self.failed.push(object);
                    }
                    self.pending = None;
                }
                note(
                    "joined",
                    &format!("\"character\":{character},\"index\":{}", opt(index)),
                );
            }
            Event::PartyRemoved { character, index } => {
                if matches!(self.pending, Some((Pending::Remove(c), _)) if c == character) {
                    self.pending = None;
                }
                note(
                    "removed",
                    &format!("\"character\":{character},\"index\":{}", opt(index)),
                );
            }
            Event::PartyCommand { character } => self.command(character),
            Event::PartyAutoChange { character } => self.auto_change(character),
            _ => {}
        }
    }

    /// One field tick: one change at a time, each after the last has ended.
    fn step(&mut self, members: &[Member]) {
        if let Some((what, waited)) = self.pending.as_mut() {
            *waited += 1;
            if *waited < PENDING_TICKS {
                return;
            }
            note("pending_lost", &format!("\"what\":\"{what:?}\""));
            self.pending = None;
        }
        if members.iter().any(|m| m.busy) {
            return;
        }
        let wanted = wanted_types();
        if wanted.is_empty() {
            return;
        }
        if wanted != self.last_wanted {
            note("wanted", &format!("\"types\":{wanted:?}"));
            self.last_wanted = wanted.clone();
        }
        let fits_any = |c: u8| wanted.iter().any(|&t| fits(c, t));
        // The benched member leaves the bench when no type wants it here.
        if let Some(b) = self.benched
            && !members.iter().any(|m| m.character == b && fits_any(b))
        {
            note("bench_cleared", &format!("\"character\":{b}"));
            self.benched = None;
        }
        let benched = self.benched;
        let held = |c: u8| fits_any(c) && Some(c) != benched;
        // Back in a world whose row holds it (or off the bench in a trade).
        if let Some(m) = members.iter().find(|m| m.out && held(m.character)) {
            act("back", m.character, party::out(m.character, false));
            return;
        }
        // Not this world's: it leaves the field (a Drive form, a summon or
        // an event holding it lets it go first).
        if let Some(m) = members
            .iter()
            .find(|m| !m.out && !m.held && !fits_any(m.character))
        {
            act("leave", m.character, party::out(m.character, true));
            return;
        }
        // A type no member fills (the benched one fills its own): the
        // place's own member for it comes.
        let filled = |t: u8| {
            members
                .iter()
                .any(|m| (!m.out || Some(m.character) == benched) && fits(m.character, t))
        };
        let Some((t, object)) = wanted
            .iter()
            .filter(|&&t| !filled(t))
            .find_map(|&t| party::place(t).map(|o| (t, o)))
            .filter(|(_, o)| !self.failed.contains(o))
        else {
            return;
        };
        // One that left the field gives its place (its record stays in the
        // save), else the newcomer joins as a member of its own.
        if let Some(m) = members
            .iter()
            .find(|m| m.out && Some(m.character) != benched && !held(m.character))
        {
            if act("make_room", m.character, party::remove(m.character)) {
                self.pending = Some((Pending::Remove(m.character), 0));
            }
            return;
        }
        if members.len() < party::MAX {
            let r = party::join(object);
            note(
                "join",
                &format!("\"type\":{t},\"object\":{object},\"ok\":{}", r.is_ok()),
            );
            match r {
                Ok(()) => self.pending = Some((Pending::Join(object), 0)),
                Err(_) => self.failed.push(object),
            }
        }
    }

    /// The Party list's choice: the benched member comes back; one in the
    /// field goes to the bench, the one benched before taking its place.
    fn command(&mut self, character: u8) {
        let Some(members) = party::members() else {
            return;
        };
        let Some(m) = members.iter().find(|m| m.character == character) else {
            return;
        };
        if self.pending.is_some() || members.iter().any(|m| m.busy) {
            note("command_refused", &format!("\"character\":{character}"));
            return;
        }
        if self.benched == Some(character) {
            let _ = party::call(character);
            act("call_back", character, party::out(character, false));
            self.benched = None;
            return;
        }
        if m.out || m.held || m.down {
            note("command_refused", &format!("\"character\":{character}"));
            return;
        }
        // Sora calls the one coming in; `step` brings it back once the
        // leaver has faded.
        if let Some(b) = self.benched {
            let _ = party::call(b);
        }
        if act("bench", character, party::out(character, true)) {
            self.benched = Some(character);
        }
    }

    /// A member holding Auto Change fell: it trades places with the benched
    /// member, if there is one.
    fn auto_change(&mut self, character: u8) {
        let Some(b) = self.benched else { return };
        let Some(members) = party::members() else {
            return;
        };
        let free = members
            .iter()
            .any(|m| m.character == character && !m.out && !m.held && !m.busy);
        if free
            && self.pending.is_none()
            && act("auto_change", character, party::out(character, true))
        {
            note("auto_change_in", &format!("\"character\":{b}"));
            self.benched = Some(character);
        }
    }
}

/// The member types this place wants in the field: the world's row (Sora's
/// slot left out), or with no row the types of the room's own party objects.
fn wanted_types() -> Vec<u8> {
    let Some((row, set)) = party::row() else {
        return Vec::new();
    };
    let types: Vec<u8> = if set {
        row[1..]
            .iter()
            .map(|&b| b & 0x7f)
            .filter(|&t| t != party::NO_MEMBER && t != 0)
            .collect()
    } else {
        party::place_friends()
            .into_iter()
            .filter_map(party::object_character)
            .map(party::kind_of)
            .collect()
    };
    let mut out = Vec::new();
    for t in types {
        if !out.contains(&t) && out.len() < party::MAX {
            out.push(t);
        }
    }
    out
}

/// The character is the place's member of type `t`: the place's own object
/// for the type when it has one (the world's guest), else by its kind.
fn fits(character: u8, t: u8) -> bool {
    match party::place(t).and_then(party::object_character) {
        Some(c) => c == character,
        None => party::kind_of(character) == t,
    }
}

/// Logs a party change asked for; true when the game took it.
fn act(what: &str, character: u8, r: Result<(), kh2mod::Error>) -> bool {
    let error = match &r {
        Ok(()) => String::new(),
        Err(e) => format!(",\"error\":\"{e}\""),
    };
    note(what, &format!("\"character\":{character}{error}"));
    r.is_ok()
}

fn opt(v: Option<u8>) -> String {
    v.map_or_else(|| "null".into(), |v| v.to_string())
}

/// One line of the mod's log (and the game's log at debug level).
fn note(what: &str, rest: &str) {
    let sep = if rest.is_empty() { "" } else { "," };
    let line = format!("{{\"event\":\"{what}\"{sep}{rest}}}\n");
    log::debug(line.trim_end());
    if cache::size(LOG).is_some_and(|n| n > LOG_MAX) {
        let _ = cache::delete(LOG);
    }
    let _ = cache::append(LOG, line.as_bytes());
}

export_mod!(Kh3Party);
