//! The first crate of the workspace. Rename it, and give every public function a test.

pub mod constants;

/// The seed a run plays from: the one given, or the default. Log it with every run.
#[must_use]
pub fn seed(given: Option<u64>) -> u64 {
    given.unwrap_or(constants::DEFAULT_SEED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_given_seed_is_kept_and_none_is_the_default() {
        assert_eq!(seed(Some(7)), 7);
        assert_eq!(seed(None), constants::DEFAULT_SEED);
    }
}
