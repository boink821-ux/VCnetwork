//! The acid lab that Brian lets (the owner's wish, 2026-12-24), between
//! shopempire.rs, which keeps it, and his texts (shopgrouper.rs: he is the one
//! with the night runs too).

/// What came of it, for him to write about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Says {
    Rented,
    /// The bank is short.
    Broke,
    /// No business of his own yet.
    Stranger,
    /// He is in the lab, or it is in trouble.
    NotNow,
    GaveBack,
    Paid,
    Late,
    TookBack,
    Bought,
}

/// How the lab stands, as the phone last heard it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Lab {
    pub(crate) owned: bool,
    pub(crate) rented: bool,
    pub(crate) owed: i64,
    pub(crate) a_day: i64,
}

pub(crate) fn says(what: Says) {
    crate::shoprooms::grouper::lab_says(what);
}
