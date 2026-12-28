//! Bounded lookup of Tequila Native's original GameInput import. Native 0.8.1
//! deliberately excludes gameinput.dll from the Windows-facing import table;
//! its .pcdata Kept (HUSTLER2) record preserves the original import directory.
//! See recompdev/tequila v0.8.1 native/crates/tequila-pc/src/system/program.rs
//! (Kept, make, read) and mods.rs (gameinput_rva, prepare_gameinput).
//! All offsets from those structures are format offsets, not title RVAs.

const BUILD: [u8; 32] = [
    0xb9, 0x9f, 0x87, 0x6b, 0x74, 0xd4, 0xa7, 0x7f, 0x03, 0xaf, 0x5f, 0x87, 0x82, 0x23, 0xb2, 0x7b,
    0xd6, 0x47, 0xb5, 0xc3, 0x5a, 0x79, 0xd5, 0xde, 0xcd, 0x9f, 0x71, 0x65, 0x04, 0x23, 0x9e, 0x93,
]; // Tequila v0.8.1 title build 1.0.2.1, from native/crates/tequila-pc/src/title.rs.
const GAMEINPUT_ORDINAL_ONE: u64 = 0x8000_0000_0000_0001;
const READABLE: u32 = 0x4000_0000;
const EXECUTABLE: u32 = 0x2000_0000;

fn bytes<const N: usize>(get: &impl Fn(u32, &mut [u8]) -> bool, at: u32) -> Option<[u8; N]> {
    let mut out = [0; N];
    get(at, &mut out).then_some(out)
}
fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?))
}
fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

#[derive(Clone, Copy)]
struct Section {
    name: [u8; 8],
    rva: u32,
    end: u32,
    flags: u32,
}
impl Section {
    fn contains(&self, at: u32, len: u32) -> bool {
        self.flags & READABLE != 0 && at >= self.rva && at.checked_add(len).is_some_and(|end| end <= self.end)
    }
}

/// The exact original GameInput.dll ordinal 1 IAT slot for the supported
/// Tequila native image, or None (including malformed/unknown build metadata).
/// Only reads bounded sections; never follows a resolved function pointer.
pub(super) fn gameinput_slot_rva(get: impl Fn(u32, &mut [u8]) -> bool) -> Option<u32> {
    let dos = bytes::<64>(&get, 0)?;
    if &dos[..2] != b"MZ" { return None }
    let pe = u32_at(&dos, 0x3c)?;
    // Tequila's own reader requires the complete header in the first page.
    if pe < 64 || pe > 0x1000 - 24 { return None }
    let header = bytes::<24>(&get, pe)?;
    if &header[..4] != b"PE\0\0" || u16_at(&header, 4)? != 0x8664 { return None }
    let count = usize::from(u16_at(&header, 6)?);
    let opt_size = u32::from(u16_at(&header, 20)?);
    let opt = pe.checked_add(24)?;
    let table = opt.checked_add(opt_size)?;
    if !(3..=96).contains(&count) || opt_size < 128 || table.checked_add(u32::try_from(count).ok()?.checked_mul(40)?)? > 0x1000 { return None }
    let optional = bytes::<128>(&get, opt)?;
    if u16_at(&optional, 0)? != 0x20b || u32_at(&optional, 108)? < 2 { return None }
    let shown_imports = u32_at(&optional, 120)?;
    let mut sections = Vec::with_capacity(count);
    for i in 0..count {
        let at = table.checked_add(u32::try_from(i).ok()?.checked_mul(40)?)?;
        let row = bytes::<40>(&get, at)?;
        let rva = u32_at(&row, 12)?;
        let len = u32_at(&row, 8)?.max(u32_at(&row, 16)?);
        sections.push(Section { name: row[..8].try_into().ok()?, rva, end: rva.checked_add(len)?, flags: u32_at(&row, 36)? });
    }
    let data = sections[count-2];
    let code = sections[count-1];
    if &data.name != b".pcdata\0" || &code.name != b".pctext\0"
        || !data.contains(data.rva, 72) || !data.contains(shown_imports, 20)
        || code.flags & (READABLE | EXECUTABLE) != (READABLE | EXECUTABLE) || code.rva < data.end || code.rva >= code.end { return None }
    let kept = bytes::<72>(&get, data.rva)?;
    if &kept[..8] != b"HUSTLER2" || kept[8..40] != BUILD { return None }
    let original_size = u32_at(&kept, 48)?;
    let original_imports = u32_at(&kept, 56)?;
    let original_count = usize::try_from(u32_at(&kept, 60)?).ok()?;
    if original_count != count-2 || original_size == 0 || data.rva < original_size || original_imports == 0 || original_imports == shown_imports { return None }
    let original = &sections[..original_count];
    if original.iter().any(|s| s.rva >= original_size || s.end > original_size) { return None }
    let original_read = |at: u32, out: &mut [u8]| {
        let Ok(len) = u32::try_from(out.len()) else { return false };
        original.iter().any(|s| s.contains(at, len)) && get(at, out)
    };
    let mut found = None;
    // Bounded descriptor and thunk traversal, with exact ordinal and a
    // separate original lookup table (the IAT itself already holds addresses).
    for i in 0..512u32 {
        let row = bytes::<20>(&original_read, original_imports.checked_add(i.checked_mul(20)?)?)?;
        if row == [0; 20] { return found }
        let ilt = u32_at(&row, 0)?;
        let name = u32_at(&row, 12)?;
        let iat = u32_at(&row, 16)?;
        if name == 0 || iat == 0 { return None }
        // Bounded NUL-terminated library name; never scan arbitrary memory.
        let mut dll = Vec::new();
        for n in 0..128u32 {
            let b = bytes::<1>(&original_read, name.checked_add(n)?)?[0];
            if b == 0 { break }
            dll.push(b);
        }
        if dll.len() == 128 { return None }
        if !dll.eq_ignore_ascii_case(b"gameinput.dll") { continue }
        if ilt == 0 || ilt == iat || ilt % 8 != 0 || iat % 8 != 0 { return None }
        let mut terminated = false;
        for j in 0..4096u32 {
            let offset = j.checked_mul(8)?;
            let symbol = u64::from_le_bytes(bytes::<8>(&original_read, ilt.checked_add(offset)?)?);
            if symbol == 0 { terminated = true; break }
            if symbol == GAMEINPUT_ORDINAL_ONE {
                let slot = iat.checked_add(offset)?;
                if slot % 8 != 0 || !original.iter().any(|s| s.contains(slot, 8)) || found.replace(slot).is_some() { return None }
            }
        }
        if !terminated { return None }
    }
    None // No descriptor terminator: refuse an ambiguous/malformed table.
}

#[cfg(test)]
mod tests {
    use super::*;
    fn put16(b: &mut [u8], at: usize, n: u16) { b[at..at+2].copy_from_slice(&n.to_le_bytes()); }
    fn put32(b: &mut [u8], at: usize, n: u32) { b[at..at+4].copy_from_slice(&n.to_le_bytes()); }
    fn put64(b: &mut [u8], at: usize, n: u64) { b[at..at+8].copy_from_slice(&n.to_le_bytes()); }
    fn synthetic() -> Vec<u8> {
        let mut b = vec![0; 0x5000];
        b[..2].copy_from_slice(b"MZ"); put32(&mut b, 0x3c, 0x80);
        b[0x80..0x84].copy_from_slice(b"PE\0\0"); put16(&mut b, 0x84, 0x8664); put16(&mut b, 0x86, 4); put16(&mut b, 0x94, 0xf0);
        let opt = 0x98; put16(&mut b, opt, 0x20b); put32(&mut b, opt+56, 0x3000); // classic-compatible shrunken SizeOfImage
        put32(&mut b, opt+108, 16); put32(&mut b, opt+120, 0x3100);
        let table = opt+0xf0;
        for (i,(name,rva,flags)) in [(b".rdata\0\0",0x1000,READABLE),(b".data\0\0\0",0x2000,READABLE),(b".pcdata\0",0x3000,READABLE),(b".pctext\0",0x4000,READABLE|EXECUTABLE)].into_iter().enumerate() {
            let row = table+i*40; b[row..row+8].copy_from_slice(name); put32(&mut b,row+8,0x1000); put32(&mut b,row+12,rva); put32(&mut b,row+16,0x1000); put32(&mut b,row+36,flags);
        }
        b[0x3000..0x3008].copy_from_slice(b"HUSTLER2"); b[0x3008..0x3028].copy_from_slice(&BUILD);
        put32(&mut b,0x3030,0x3000); put32(&mut b,0x3038,0x1100); put32(&mut b,0x303c,2);
        // Visible table intentionally has no GameInput. Original table has a
        // different library first, then GameInput ordinal one as second thunk.
        put32(&mut b,0x3100,0x3180); put32(&mut b,0x310c,0x3140); put32(&mut b,0x3110,0x31a0);
        b[0x3140..0x3153].copy_from_slice(b"tequila_native.dll\0");
        put32(&mut b,0x1100,0x1200); put32(&mut b,0x110c,0x1180); put32(&mut b,0x1110,0x2200);
        b[0x1180..0x118d].copy_from_slice(b"kernel32.dll\0");
        put32(&mut b,0x1114,0x1280); put32(&mut b,0x1120,0x11a0); put32(&mut b,0x1124,0x2280);
        b[0x11a0..0x11ae].copy_from_slice(b"GameInput.DLL\0"); put64(&mut b,0x1280,0x8000_0000_0000_0002); put64(&mut b,0x1288,GAMEINPUT_ORDINAL_ONE);
        put64(&mut b,0x2288,0x7fff_1234_5678); // already-bound IAT, not ordinal
        b
    }
    fn parse(b: &[u8]) -> Option<u32> { gameinput_slot_rva(|at,out| { let at=at as usize; let Some(src)=b.get(at..at.saturating_add(out.len())) else { return false }; out.copy_from_slice(src); true }) }
    #[test] fn hidden_original_import_found_even_when_size_of_image_is_shrunken() { assert_eq!(parse(&synthetic()), Some(0x2288)); }
    #[test] fn wrong_magic_and_build_are_rejected() { let mut b=synthetic(); b[0x3000]=0; assert_eq!(parse(&b),None); let mut b=synthetic(); b[0x3008]=0; assert_eq!(parse(&b),None); }
    #[test] fn unsupported_layout_is_rejected() { let mut b=synthetic(); put32(&mut b,0x303c,3); assert_eq!(parse(&b),None); let mut b=synthetic(); put32(&mut b,0x3038,0x3100); assert_eq!(parse(&b),None); }
    #[test] fn invalid_or_out_of_range_slot_is_rejected() { for iat in [0x2281,0x2ff8,0xffff_fff8,0x3000] { let mut b=synthetic(); put32(&mut b,0x1124,iat); assert_eq!(parse(&b),None); } }
    #[test] fn missing_ordinal_and_bad_name_or_lookup_are_rejected() { let mut b=synthetic(); put64(&mut b,0x1288,0x8000_0000_0000_0003); assert_eq!(parse(&b),None); let mut b=synthetic(); put32(&mut b,0x1120,0xffff_ffff); assert_eq!(parse(&b),None); let mut b=synthetic(); put32(&mut b,0x1114,0); assert_eq!(parse(&b),None); }
    #[test] fn duplicate_ordinal_is_rejected() { let mut b=synthetic(); put64(&mut b,0x1280,GAMEINPUT_ORDINAL_ONE); assert_eq!(parse(&b),None); }
    #[test] fn truncated_or_overflowed_headers_are_rejected() { let b=synthetic(); assert_eq!(parse(&b[..0x3020]),None); let mut b=synthetic(); put32(&mut b,0x3c,0xffff_fff8); assert_eq!(parse(&b),None); }
    #[test] fn malformed_descriptor_terminator_is_rejected() { let mut b=synthetic(); put32(&mut b,0x1134,0x1180); assert_eq!(parse(&b),None); }
}
