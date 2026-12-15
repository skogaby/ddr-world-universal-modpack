//! The mod-menu action rows touch-controls contributes for a buttonless
//! cabinet (sweep G-P0-1, G-P2-7): "Insert Coin", "Service Credit" and
//! "Open Test Menu" (operator-only: shown only while the operator key
//! `touch_controls.operator_actions` is set, never inside the test menu,
//! and not once the ark seam is known to be missing) and "End Session"
//! (song select, a session active, quick-logout ready and not yet fired).
//!
//! A money action is reachable only through the mod menu's GLOBAL SETTINGS
//! tab with the operator key on — never through a gesture.
//!
//! Pure (no `crate::` imports); mounted by `scripts/validate_touch_controls.sh`.

/// One utility row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UtilityRow {
    InsertCoin,
    ServiceCredit,
    OpenTestMenu,
    EndSession,
}

impl UtilityRow {
    /// Registration order.
    pub const ALL: [UtilityRow; 4] = [
        UtilityRow::InsertCoin,
        UtilityRow::ServiceCredit,
        UtilityRow::OpenTestMenu,
        UtilityRow::EndSession,
    ];

    pub fn key(self) -> &'static str {
        match self {
            UtilityRow::InsertCoin => "touch_insert_coin",
            UtilityRow::ServiceCredit => "touch_service_credit",
            UtilityRow::OpenTestMenu => "touch_open_test_menu",
            UtilityRow::EndSession => "touch_end_session",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            UtilityRow::InsertCoin => "Insert Coin",
            UtilityRow::ServiceCredit => "Service Credit",
            UtilityRow::OpenTestMenu => "Open Test Menu",
            UtilityRow::EndSession => "End Session",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            UtilityRow::InsertCoin => {
                "Operator: one coin, as the coin mech counts it. Press RIGHT or tap INSERT."
            }
            UtilityRow::ServiceCredit => {
                "Operator: one service credit (the SERVICE button). Press RIGHT or tap ADD."
            }
            UtilityRow::OpenTestMenu => {
                "Operator: closes this menu and opens the test menu (the TEST button)."
            }
            UtilityRow::EndSession => {
                "Ends the session now: total results, save and logout (Quick Logout)."
            }
        }
    }

    /// The value-column text (what the tap target reads).
    pub fn text(self) -> &'static str {
        match self {
            UtilityRow::InsertCoin => "INSERT",
            UtilityRow::ServiceCredit => "ADD",
            UtilityRow::OpenTestMenu => "OPEN",
            UtilityRow::EndSession => "END",
        }
    }

    /// Coin / service / TEST: gated on the operator key.
    pub fn is_operator(self) -> bool {
        !matches!(self, UtilityRow::EndSession)
    }
}

/// An operator row is shown while `operator_actions` is on, outside the
/// ark's test menu, unless its ark seam is known to be unavailable
/// (`seam == Some(false)`; `None` = not installed yet, shown).
pub fn operator_row_visible(
    row: UtilityRow,
    operator_actions: bool,
    test_menu_active: bool,
    seam: Option<bool>,
) -> bool {
    row.is_operator() && operator_actions && !test_menu_active && seam != Some(false)
}

/// "End Session" is shown while quick-logout is ready, on plain song
/// select, before it fired this session, with a side entered (`entered`
/// `None` = the session gate is degraded to the scene gate, as
/// quick-logout's own trigger does).
pub fn end_session_visible(
    quick_logout_ready: bool,
    on_song_select: bool,
    fired: bool,
    entered: Option<[bool; 2]>,
) -> bool {
    quick_logout_ready && on_song_select && !fired && entered.map_or(true, |[p1, p2]| p1 || p2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_have_distinct_keys_and_one_session_row() {
        let mut keys: Vec<&str> = UtilityRow::ALL.iter().map(|r| r.key()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), 4);
        let operator: Vec<UtilityRow> = UtilityRow::ALL
            .into_iter()
            .filter(|r| r.is_operator())
            .collect();
        assert_eq!(
            operator,
            vec![
                UtilityRow::InsertCoin,
                UtilityRow::ServiceCredit,
                UtilityRow::OpenTestMenu
            ]
        );
        for r in UtilityRow::ALL {
            assert!(!r.label().is_empty() && !r.hint().is_empty() && !r.text().is_empty());
        }
    }

    #[test]
    fn operator_rows_need_the_operator_key() {
        for r in [
            UtilityRow::InsertCoin,
            UtilityRow::ServiceCredit,
            UtilityRow::OpenTestMenu,
        ] {
            assert!(!operator_row_visible(r, false, false, None));
            assert!(!operator_row_visible(r, false, false, Some(true)));
            assert!(operator_row_visible(r, true, false, None));
            assert!(operator_row_visible(r, true, false, Some(true)));
        }
    }

    #[test]
    fn operator_rows_hide_in_the_test_menu_and_without_a_seam() {
        for r in [
            UtilityRow::InsertCoin,
            UtilityRow::ServiceCredit,
            UtilityRow::OpenTestMenu,
        ] {
            assert!(!operator_row_visible(r, true, true, Some(true)));
            assert!(!operator_row_visible(r, true, false, Some(false)));
        }
    }

    #[test]
    fn end_session_is_never_an_operator_row() {
        assert!(!operator_row_visible(
            UtilityRow::EndSession,
            true,
            false,
            Some(true)
        ));
    }

    #[test]
    fn end_session_needs_song_select_and_a_session() {
        let p1 = Some([true, false]);
        assert!(end_session_visible(true, true, false, p1));
        assert!(end_session_visible(true, true, false, Some([false, true])));
        assert!(
            !end_session_visible(false, true, false, p1),
            "quick-logout off"
        );
        assert!(
            !end_session_visible(true, false, false, p1),
            "not song select"
        );
        assert!(!end_session_visible(true, true, true, p1), "already fired");
        assert!(
            !end_session_visible(true, true, false, Some([false, false])),
            "no side entered"
        );
        // Degraded session gate: the scene gate alone.
        assert!(end_session_visible(true, true, false, None));
        assert!(!end_session_visible(true, false, false, None));
    }
}
