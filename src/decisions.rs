//! Replays decisions that a separately proved model of the protocol made.
//!
//! Each line of `decisions.txt` is `slot | command at now | answer | slot after`. A slot is its
//! last token, then `free` or holder, token and expiry. The lines cover each command around
//! every boundary. They are not recorded from this crate, so when one fails, decide which side
//! is right. Do not edit a line to match the code.

use std::time::Duration;

use crate::error::Error;
use crate::ids::{FencingToken, HolderId};
use crate::protocol::{Op, Slot, apply};

fn number(word: &str) -> u64 {
    word.parse().unwrap()
}

fn slot(text: &str) -> Slot {
    match text.split(' ').collect::<Vec<_>>()[..] {
        [last, "free"] => Slot {
            last_token: number(last),
            ..Slot::empty()
        },
        [last, holder, token, expires] => Slot {
            last_token: number(last),
            holder: Some(holder.to_string()),
            token: Some(number(token)),
            expires_at_ms: Some(number(expires)),
        },
        _ => panic!("not a slot: {text}"),
    }
}

fn answer(slot: &mut Slot, command: &str) -> String {
    let (command, now) = command.split_once(" at ").unwrap();
    let words: Vec<&str> = command.split(' ').collect();
    let holder = &HolderId::new(words[1]).unwrap();
    let token = |word| FencingToken::from_raw(number(word));
    let ttl = |word| Duration::from_millis(number(word));
    let now_ms = number(now);
    let op = match words[..] {
        ["acquire", _, t] => Op::Acquire {
            holder,
            ttl: ttl(t),
            now_ms,
        },
        ["renew", _, presented, t] => Op::Renew {
            holder,
            token: token(presented),
            ttl: ttl(t),
            now_ms,
        },
        ["release", _, presented] => Op::Release {
            holder,
            token: token(presented),
        },
        _ => panic!("not a command: {command}"),
    };
    match apply(slot, op) {
        Ok(Some(view)) => format!("granted {} {}", view.token, view.expires_at_ms),
        Ok(None) => "released".to_string(),
        Err(Error::Contended { holder, token }) => format!("contended {holder} {token}"),
        Err(Error::FenceLost { held, .. }) => format!("lost {held}"),
        // No token is left.
        Err(Error::Unavailable(_)) => "full".to_string(),
        Err(other) => panic!("{other}"),
    }
}

#[test]
fn the_protocol_decides_like_its_proved_model() {
    let lines: Vec<&str> = include_str!("decisions.txt").lines().collect();
    assert_eq!(lines.len(), 1070);
    for line in lines {
        let [before, command, expected, after] = line.split(" | ").collect::<Vec<_>>()[..] else {
            panic!("not a decision: {line}");
        };
        let mut found = slot(before);
        assert_eq!(answer(&mut found, command), expected, "{line}");
        assert_eq!(found, slot(after), "{line}");
    }
}
