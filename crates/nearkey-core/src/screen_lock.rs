//! Pure evaluation of macOS 27-safe lock-screen observations.

/// Extracted values from `CGSessionCopyCurrentDictionary()`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SessionSnapshot {
    pub user_id: Option<u32>,
    pub on_console: Option<bool>,
    pub login_done: Option<bool>,
    pub legacy_screen_is_locked: Option<bool>,
}

pub struct ScreenLockEvaluator;

impl ScreenLockEvaluator {
    /// Returns `Some(true)` if locked, `Some(false)` if unlocked, or `None` if
    /// unknown / contradictory / not the active user's console session.
    /// `None` must never authorize keystroke delivery.
    pub fn evaluate(
        session: Option<SessionSnapshot>,
        console_locked: Option<bool>,
        user_id: u32,
    ) -> Option<bool> {
        let session = session?;
        if session.user_id != Some(user_id)
            || session.on_console != Some(true)
            || session.login_done != Some(true)
        {
            return None;
        }

        if let (Some(legacy), Some(console)) = (session.legacy_screen_is_locked, console_locked) {
            if legacy != console {
                return None;
            }
        }
        console_locked.or(session.legacy_screen_is_locked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_session(legacy: Option<bool>) -> Option<SessionSnapshot> {
        Some(SessionSnapshot {
            user_id: Some(501),
            on_console: Some(true),
            login_done: Some(true),
            legacy_screen_is_locked: legacy,
        })
    }

    #[test]
    fn both_true_is_locked() {
        assert_eq!(
            ScreenLockEvaluator::evaluate(valid_session(Some(true)), Some(true), 501),
            Some(true)
        );
    }

    #[test]
    fn console_locked_only_is_locked() {
        assert_eq!(
            ScreenLockEvaluator::evaluate(valid_session(None), Some(true), 501),
            Some(true)
        );
    }

    #[test]
    fn conflicting_observations_return_none() {
        assert_eq!(
            ScreenLockEvaluator::evaluate(valid_session(Some(true)), Some(false), 501),
            None
        );
    }

    #[test]
    fn wrong_user_or_off_console_or_not_logged_in() {
        assert_eq!(
            ScreenLockEvaluator::evaluate(valid_session(Some(true)), Some(true), 502),
            None
        );
        assert_eq!(
            ScreenLockEvaluator::evaluate(
                Some(SessionSnapshot {
                    user_id: Some(501),
                    on_console: Some(false),
                    login_done: Some(true),
                    legacy_screen_is_locked: Some(true),
                }),
                Some(true),
                501
            ),
            None
        );
        assert_eq!(
            ScreenLockEvaluator::evaluate(
                Some(SessionSnapshot {
                    user_id: Some(501),
                    on_console: Some(true),
                    login_done: Some(false),
                    legacy_screen_is_locked: Some(true),
                }),
                Some(true),
                501
            ),
            None
        );
    }

    #[test]
    fn both_false_is_unlocked() {
        assert_eq!(
            ScreenLockEvaluator::evaluate(valid_session(Some(false)), Some(false), 501),
            Some(false)
        );
    }
}
