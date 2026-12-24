// Made from the recordings of 2026-12-24 (main save, Chapter 4, against Chapter 1).
/// Places a Chapter 4 save has out (state 3) and a Chapter 1 save has not: the
/// later fences and the gangs' places.
pub const OUT_PLACES: [u32; 34] = [
    0xf6c7_bf3c, // Donnie's Trailer
    0xafb4_7cad, // Brian's Lockup
    0x0043_448f, // compoundkingfishersseedymotel | kingfishers | compound
    0x0199_cf00, // compoundsan4sanimportgarage | san4san | compound
    0x06f0_93e8, // frontfinalchapterbikerbar | finalchapter | front
    0x2163_727e, // compoundguardiabrothersstagingpoint | guardiabrothers | comp
    0x2817_3bc2, // compoundcriminalvehiclechopshop | criminal | compound
    0x2e7a_0f25, // compoundkingfishersfishingshacks | kingfishers | compound
    0x3953_cce8, // compoundkoltworkvangarage | koltandassociates | compound
    0x4058_221e, // compoundcriminaldrugkingpin | criminal | compound
    0x43cb_ea22, // compoundfinalchaptermethfacility | finalchapter | compound
    0x4a01_380e, // compoundkoltstashhouse | koltandassociates | compound
    0x4f02_75f5, // compoundpttyillegalgoodsstore | ptty | compound
    0x56e1_500e, // compoundkoltandassociatesdocks | koltandassociates | compoun
    0x5fe3_c3ea, // compoundcriminalweaponsexport | criminal | compound
    0x70e9_7b95, // compoundlapolillanegrasafehouse | lapolillanegra | compound
    0x7bdf_2ca6, // compoundfinalchapterclubhouse | finalchapter | compound
    0x8e30_4ce4, // compoundm7junkyard | m7 | compound
    0x9571_600d, // compoundfinalchaptercarwash | finalchapter | compound
    0xaac2_bafb, // frontcriminalgasstationmeth | criminal | front
    0xab25_ee93, // compoundkoltbowlingalley | koltandassociates | compound
    0xae65_67c4, // compoundguardiabrothersdistributioncenter | guardiabrothers 
    0xc41c_3def, // compoundcriminalcartheftring | criminal | compound
    0xca5c_31e9, // frontcriminalexoticanimals | criminal | front
    0xcbc1_4f15, // compoundpttyabandonedcommunitycenter | ptty | compound
    0xd07a_0139, // compoundkoltabandonedhotel | koltandassociates | compound
    0xdfbb_a237, // compoundlapolillanegrafishwarehouse | lapolillanegra | compo
    0xf7ca_b3c1, // compoundguardiabrothersboatyard | guardiabrothers | compound
    0xa7af_ca9d, // con_hunt
    0x8038_d457, // Tyrone
    0xc267_bc7c, // Yasmani
    0x505c_423a, // Moses
    0x2534_58f6, // Randy
    0xf220_2f3c, // Dunk's Trailer
];
/// Orders a Chapter 4 save gets and a Chapter 1 save does not, or not so: (who
/// gives it, the place, the order). Left out: "after" and "old", which stand
/// for what the story burns down or rebuilds, and every order whose place or
/// meaning is not known: one of those furnished Jason's house for later (a crib).
pub const LATER_ORDERS: [(u32, u32, u32); 18] = [
    (0x6eba_e436, 0x6327_70f6, 0x5b12_990f), // ENABLED
    (0x6eba_e436, 0xd89f_a3c9, 0x5b12_990f), // ENABLED
    (0x6eba_e436, 0x10f9_70c7, 0x5b12_990f), // ENABLED
    (0x6eba_e436, 0xf68c_e14b, 0x5b12_990f), // ENABLED
    (0x6eba_e436, 0xe2fb_751d, 0x5b12_990f), // ENABLED
    (0x6eba_e436, 0x2a88_dd74, 0x5b12_990f), // ENABLED
    (0x6eba_e436, 0xe112_4bcb, 0x5b12_990f), // ENABLED
    (0x6eba_e436, 0x410d_7b16, 0x5b12_990f), // ENABLED
    (0x72f9_fd0c, 0x84ac_8c2c, 0x5b12_990f), // ENABLED
    (0x72f9_fd0c, 0xf25e_05c0, 0x5b12_990f), // ENABLED
    (0x72f9_fd0c, 0x51e8_ddec, 0x1975_9604), // unlocked
    (0x72f9_fd0c, 0xccd5_bab8, 0x5b12_990f), // ENABLED
    (0x72f9_fd0c, 0x6d3a_7b7b, 0x5b12_990f), // ENABLED
    (0x72f9_fd0c, 0x2ea5_fea0, 0x9c78_3318), // OPEN
    (0x72f9_fd0c, 0x0018_f87f, 0x5b12_990f), // ENABLED
    (0x72f9_fd0c, 0xe04c_61a5, 0x5b12_990f), // ENABLED
    (0x72f9_fd0c, 0x32bf_6d8b, 0x5b12_990f), // ENABLED
    (0x72f9_fd0c, 0xdea0_5e4d, 0x5b12_990f), // ENABLED
];
/// Orders only a Chapter 1 save gets, taken back. Not 0xeda7dc11 and 0x47307df6
/// ("active"): without them a part of Jason's house was gone.
pub const EARLY_ORDERS: [(u32, u32, u32); 2] = [
    (0x72f9_fd0c, 0x38cf_0a34, 0x994e_dfe1), // doubloons: DISABLED
    (0x72f9_fd0c, 0x3c1c_995e, 0x994e_dfe1), // meteorites: DISABLED
];

/// How a Chapter 4 save has the place (0x8038d457 is Tyrone, 0xc267bc7c Yasmani).
pub fn state(place: u32) -> u64 {
    match place {
        0x8038_d457 => 8,
        0xc267_bc7c => 7,
        _ => 3,
    }
}
