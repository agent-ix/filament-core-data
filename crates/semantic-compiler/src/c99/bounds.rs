//! The capacities of the generated C types, and where each comes from.

use super::json::{identifier_pointer, list, text};
use crate::rust_serde::patterns::Instruction;
use agent_ix_semantic_ir::json::Json;
use ix_trace_rs::implements;
use std::collections::{BTreeMap, BTreeSet};

/// The largest capacity a table states.
const LARGEST: u64 = 1 << 30;
const KEYS: [&str; 7] = [
    "stringBytes",
    "bytes",
    "items",
    "mapEntries",
    "depth",
    "nodes",
    "rawJsonBytes",
];
const STRUCT_LIMIT: &str = "maxStructBytes";

/// One capacity with its source.
#[derive(Clone, Copy)]
pub(super) struct Capacity {
    pub(super) count: u64,
    /// The model itself admits nothing beyond the capacity.
    pub(super) exact: bool,
    pub(super) source: &'static str,
}

/// A refusal of the request's bounds, at the node it is about.
pub(super) struct Finding {
    pub(super) code: &'static str,
    pub(super) pointer: String,
    pub(super) message: String,
}

/// The bounds of the request and the members found without one.
pub(super) struct Bounds {
    defaults: BTreeMap<String, u64>,
    overrides: BTreeMap<(String, String), u64>,
    pointers: BTreeMap<String, String>,
    reported: BTreeSet<(String, &'static str)>,
    pub(super) findings: Vec<Finding>,
}

fn invalid(message: String) -> Finding {
    Finding {
        code: "agent-ix.c99.INVALID_BOUNDS",
        pointer: String::new(),
        message,
    }
}

fn count(key: &str, value: &Json) -> Result<u64, Finding> {
    value
        .as_i64()
        .and_then(|value| u64::try_from(value).ok())
        .filter(|value| (1..=LARGEST).contains(value))
        .ok_or_else(|| {
            invalid(format!(
                "c99Bounds: {key} is not an integer from 1 to {LARGEST}"
            ))
        })
}

fn pointers(ir: &Json) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for (index, node) in list(ir, "types").iter().enumerate() {
        let at = format!("/ir/types/{index}");
        for key in ["fields", "variants"] {
            for (member, node) in list(node, key).iter().enumerate() {
                found.insert(
                    text(node, "identity").to_owned(),
                    format!("{at}/{key}/{member}"),
                );
            }
        }
        found.insert(text(node, "identity").to_owned(), at);
    }
    found
}

impl Bounds {
    /// Reads `backend.options.c99Bounds`.
    #[implements("FR-196-AC-3")]
    pub(super) fn read(ir: &Json, options: Option<&Json>) -> Result<Self, Finding> {
        let mut bounds = Self {
            defaults: BTreeMap::new(),
            overrides: BTreeMap::new(),
            pointers: pointers(ir),
            reported: BTreeSet::new(),
            findings: Vec::new(),
        };
        let Some(options) = options else {
            return Ok(bounds);
        };
        let members = options
            .as_object()
            .ok_or_else(|| invalid("c99Bounds is not an object".to_owned()))?;
        for (key, value) in members {
            if key == "overrides" {
                let entries = value
                    .as_object()
                    .ok_or_else(|| invalid("c99Bounds: overrides is not an object".to_owned()))?;
                for (identity, entry) in entries {
                    bounds.read_override(identity, entry)?;
                }
            } else if KEYS.contains(&key.as_str()) || key == STRUCT_LIMIT {
                bounds.defaults.insert(key.clone(), count(key, value)?);
            } else {
                return Err(invalid(format!("c99Bounds has no key {key}")));
            }
        }
        Ok(bounds)
    }

    fn read_override(&mut self, identity: &str, entry: &Json) -> Result<(), Finding> {
        if !self.pointers.contains_key(identity) {
            return Err(invalid(format!(
                "c99Bounds: the override {identity} names no type, field or variant of the document"
            )));
        }
        let members = entry.as_object().ok_or_else(|| {
            invalid(format!(
                "c99Bounds: the override {identity} is not an object"
            ))
        })?;
        for (key, value) in members {
            if key == "depth" || !KEYS.contains(&key.as_str()) {
                return Err(invalid(format!(
                    "c99Bounds: the override {identity} has no key {key}"
                )));
            }
            self.overrides
                .insert((identity.to_owned(), key.clone()), count(key, value)?);
        }
        Ok(())
    }

    pub(super) fn overrides(&self, identity: &str) -> bool {
        self.overrides.keys().any(|(owner, _)| owner == identity)
    }

    pub(super) fn default(&self, key: &str) -> Option<u64> {
        self.defaults.get(key).copied()
    }

    pub(super) fn struct_limit(&self) -> Option<u64> {
        self.default(STRUCT_LIMIT)
    }

    pub(super) fn report(&mut self, code: &'static str, identity: &str, message: String) {
        self.findings.push(Finding {
            code,
            pointer: identifier_pointer(&self.pointers, identity),
            message,
        });
    }

    pub(super) fn unbounded(&mut self, identity: &str, key: &'static str) {
        if self.reported.insert((identity.to_owned(), key)) {
            self.report(
                "agent-ix.c99.UNBOUNDED_MEMBER",
                identity,
                format!("{identity} has no bound in the model; set {key} in c99Bounds"),
            );
        }
    }

    /// The capacity of a member: its override, else the model's bound, else the default.
    #[implements("FR-196-AC-1", "FR-196-AC-2")]
    pub(super) fn capacity(
        &mut self,
        identity: &str,
        key: &'static str,
        model: Option<u64>,
    ) -> Capacity {
        let model = model.filter(|model| *model <= LARGEST);
        let chosen = self
            .overrides
            .get(&(identity.to_owned(), key.to_owned()))
            .copied();
        if let Some(count) = chosen {
            if let Some(model) = model.filter(|model| count > *model) {
                self.report(
                    "agent-ix.c99.BOUND_ABOVE_MODEL",
                    identity,
                    format!("the override {key} of {identity} is {count}, above the model's bound {model}"),
                );
            }
            return Capacity {
                count,
                exact: model == Some(count),
                source: "set by an override of the request",
            };
        }
        if let Some(count) = model {
            return Capacity {
                count,
                exact: true,
                source: "from the model",
            };
        }
        let count = self.default(key).unwrap_or_else(|| {
            self.unbounded(identity, key);
            1
        });
        Capacity {
            count,
            exact: false,
            source: "a default of the request",
        }
    }
}

fn unit_bytes(unit: u16) -> u64 {
    match unit {
        0..=0x7f => 1,
        0x80..=0x7ff => 2,
        _ => 3,
    }
}

/// The most UTF-8 bytes of a text the program accepts, or `None` where a loop
/// or a missing anchor leaves it open.
pub(super) fn pattern_bytes(program: &[Instruction]) -> Option<u64> {
    // The states of a path: before the start anchor, between, after the end anchor.
    const DEAD: Option<u64> = None;
    let forward = program.iter().enumerate().all(|(at, step)| match step {
        Instruction::Split(left, right) => *left > at && *right > at,
        Instruction::Jump(to) => *to > at,
        _ => true,
    });
    if !forward {
        return None;
    }
    // For each state: whether some path is open, and the longest of the closed paths.
    let mut reach = vec![[(false, DEAD); 3]; program.len() + 1];
    for (at, step) in program.iter().enumerate().rev() {
        for state in 0..3 {
            let consume = |bytes: u64| match state {
                0 => (true, DEAD),
                1 => {
                    let (open, rest) = reach[at + 1][1];
                    (open, rest.map(|rest| rest.saturating_add(bytes)))
                }
                _ => (false, DEAD),
            };
            let next = match step {
                Instruction::Char(unit) => consume(unit_bytes(*unit)),
                Instruction::Any => consume(3),
                Instruction::Class { negated, ranges } => consume(if *negated {
                    3
                } else {
                    ranges
                        .iter()
                        .map(|(_, high)| unit_bytes(*high))
                        .max()
                        .unwrap_or(0)
                }),
                Instruction::Bol => reach[at + 1][state.max(1)],
                Instruction::Eol if state == 0 => (true, DEAD),
                Instruction::Eol => reach[at + 1][2],
                Instruction::Split(left, right) => {
                    let (left, right) = (reach[*left][state], reach[*right][state]);
                    (left.0 || right.0, left.1.max(right.1))
                }
                Instruction::Jump(to) => reach[*to][state],
                Instruction::Match => (state != 2, Some(0)),
            };
            reach[at][state] = next;
        }
    }
    reach.first().and_then(|states| match states[0] {
        (false, longest) => Some(longest.unwrap_or(0).max(1)),
        _ => None,
    })
}
