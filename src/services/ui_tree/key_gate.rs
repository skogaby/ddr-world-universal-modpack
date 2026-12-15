//! The gate of a component-level key (touch design R46, research A §5.3):
//! `send_key_event` hands an event straight to one Component's input slot,
//! bypassing the View's routing and the dispatcher's own gates, so the
//! caller mirrors them first. Pure and `crate::`-free
//! (`scripts/validate_touch_controls.sh`).

/// Why a component key is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyReject {
    /// The routine, the tree or the dispatcher gate offsets are unavailable.
    Unavailable,
    /// The target or its window no longer validates.
    Stale,
    /// The target or its window is not effectively enabled and on screen.
    Hidden,
    /// The target is not inside the window it was meant for.
    Outside,
    /// No `InputEventDispatcher` under the tree's root.
    NoDispatcher,
    /// The dispatcher is off (the stage is not idle).
    DispatcherOff,
    /// The side is not enabled on the dispatcher, or out of range.
    SideOff,
}

impl KeyReject {
    /// Short name for traces.
    pub fn name(self) -> &'static str {
        match self {
            KeyReject::Unavailable => "unavailable",
            KeyReject::Stale => "stale",
            KeyReject::Hidden => "hidden",
            KeyReject::Outside => "outside its window",
            KeyReject::NoDispatcher => "no dispatcher",
            KeyReject::DispatcherOff => "dispatcher off",
            KeyReject::SideOff => "side off",
        }
    }
}

/// What the reader saw for one key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyFacts {
    pub valid: bool,
    pub target_visible: bool,
    pub within_visible: bool,
    pub inside: bool,
    /// `(enabled, player_enabled)` of the root's dispatcher, if found.
    pub dispatcher: Option<(bool, [bool; 2])>,
    pub side: usize,
}

/// Every gate, in the order the game's own route applies them.
pub fn key_gate(f: KeyFacts) -> Result<(), KeyReject> {
    if !f.valid {
        return Err(KeyReject::Stale);
    }
    if !f.target_visible || !f.within_visible {
        return Err(KeyReject::Hidden);
    }
    if !f.inside {
        return Err(KeyReject::Outside);
    }
    let Some((enabled, players)) = f.dispatcher else {
        return Err(KeyReject::NoDispatcher);
    };
    if !enabled {
        return Err(KeyReject::DispatcherOff);
    }
    match players.get(f.side) {
        Some(true) => Ok(()),
        _ => Err(KeyReject::SideOff),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok() -> KeyFacts {
        KeyFacts {
            valid: true,
            target_visible: true,
            within_visible: true,
            inside: true,
            dispatcher: Some((true, [true, false])),
            side: 0,
        }
    }

    #[test]
    fn passes_when_everything_holds() {
        assert_eq!(key_gate(ok()), Ok(()));
    }

    #[test]
    fn each_gate_refuses() {
        let cases: [(KeyFacts, KeyReject); 7] = [
            (
                KeyFacts {
                    valid: false,
                    ..ok()
                },
                KeyReject::Stale,
            ),
            (
                KeyFacts {
                    target_visible: false,
                    ..ok()
                },
                KeyReject::Hidden,
            ),
            (
                KeyFacts {
                    within_visible: false,
                    ..ok()
                },
                KeyReject::Hidden,
            ),
            (
                KeyFacts {
                    inside: false,
                    ..ok()
                },
                KeyReject::Outside,
            ),
            (
                KeyFacts {
                    dispatcher: None,
                    ..ok()
                },
                KeyReject::NoDispatcher,
            ),
            (
                KeyFacts {
                    dispatcher: Some((false, [true, true])),
                    ..ok()
                },
                KeyReject::DispatcherOff,
            ),
            (KeyFacts { side: 1, ..ok() }, KeyReject::SideOff),
        ];
        for (f, want) in cases {
            assert_eq!(key_gate(f), Err(want), "{f:?}");
        }
        assert_eq!(
            key_gate(KeyFacts { side: 2, ..ok() }),
            Err(KeyReject::SideOff)
        );
    }
}
