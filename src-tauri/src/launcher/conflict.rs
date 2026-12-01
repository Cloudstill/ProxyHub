//! What to do with an already running GUI application for one launch request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExistingProcessAction {
    Warn,
    Keep,
    Restart,
}

impl ExistingProcessAction {
    pub fn for_request(
        force_restart: bool,
        allow_existing: Option<bool>,
        configured_warning: bool,
    ) -> Result<Self, &'static str> {
        match (force_restart, allow_existing.unwrap_or(false)) {
            (true, true) => Err("启动选项冲突：不能同时保留并结束旧进程"),
            (true, false) => Ok(Self::Restart),
            (false, true) => Ok(Self::Keep),
            (false, false) if configured_warning => Ok(Self::Warn),
            (false, false) => Ok(Self::Keep),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ExistingProcessAction::{self, Keep, Restart, Warn};

    #[test]
    fn default_and_legacy_callers_follow_the_preference() {
        for allow in [None, Some(false)] {
            assert_eq!(ExistingProcessAction::for_request(false, allow, true), Ok(Warn));
            assert_eq!(ExistingProcessAction::for_request(false, allow, false), Ok(Keep));
        }
    }

    #[test]
    fn keep_and_restart_are_distinct_explicit_choices() {
        for warn in [true, false] {
            assert_eq!(ExistingProcessAction::for_request(false, Some(true), warn), Ok(Keep));
            assert_eq!(ExistingProcessAction::for_request(true, None, warn), Ok(Restart));
            assert!(ExistingProcessAction::for_request(true, Some(true), warn).is_err());
        }
    }
}
