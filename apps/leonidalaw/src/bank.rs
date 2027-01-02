//! VC Network's own bank, which this mod has none of.

pub(crate) fn balance() -> i64 {
    0
}

pub(crate) fn charge(_amount: i64, _what: &str) -> bool {
    false
}

pub(crate) fn put(_amount: i64, _what: &str) {}
