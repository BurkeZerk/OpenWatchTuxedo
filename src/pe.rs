//! Conservative reader for Wine's x86-64 user32, not a general PE loader.
//! All addresses in the image are RVAs. Convert through the containing
//! section, even when a particular linker happens to use raw offset == RVA.
use std::ops::Range;

type Result<T> = std::result::Result<T, &'static str>;
const INVALID: &str = "Malformed or unsupported x86-64 Wine user32.dll";
const EXPORT: &str = "Unsafe or ambiguous user32 export layout";
const UNKNOWN: &str = "Unrecognized GetPointerInfo implementation";
const FORWARD: &[u8] = b"padmouse.MouseInfo\0";
const API: &[u8] = b"GetPointerInfo";
const MARKER: usize = 64; // Wine's marker immediately after IMAGE_DOS_HEADER

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Support {
    Native,
    MouseShim,
}

fn check(ok: bool) -> Result<()> {
    ok.then_some(()).ok_or(INVALID)
}
fn bytes(b: &[u8], at: usize, n: usize) -> Result<&[u8]> {
    b.get(at..at.checked_add(n).ok_or(INVALID)?).ok_or(INVALID)
}
fn word(b: &[u8], at: usize) -> Result<usize> {
    Ok(u16::from_le_bytes(bytes(b, at, 2)?.try_into().unwrap()) as usize)
}
fn dword(b: &[u8], at: usize) -> Result<usize> {
    Ok(u32::from_le_bytes(bytes(b, at, 4)?.try_into().unwrap()) as usize)
}
fn string(b: &[u8], at: usize) -> Result<&[u8]> {
    let tail = b.get(at..).ok_or(INVALID)?;
    let end = tail.iter().take(512).position(|&v| v == 0).ok_or(INVALID)?;
    check(end > 0 && tail[..end].iter().all(u8::is_ascii_graphic))?;
    Ok(&tail[..end])
}
fn overlap(a: &Range<usize>, b: &Range<usize>) -> bool {
    a.start < b.end && b.start < a.end
}

struct Section {
    header: usize,
    va: usize,
    size: usize,
    raw: Range<usize>,
    flags: usize,
}
impl Section {
    fn mapped(&self) -> Range<usize> {
        self.va..self.va + self.size.max(self.raw.len())
    }
    fn offset(&self, rva: usize, n: usize) -> Result<usize> {
        let delta = rva.checked_sub(self.va).ok_or(INVALID)?;
        check(delta + n <= self.size.min(self.raw.len()))?;
        Ok(self.raw.start + delta)
    }
    fn code(&self) -> bool {
        self.flags & 0xe0000020 == 0x60000020
    }
}

struct Image<'a> {
    b: &'a [u8],
    dirs: usize,
    sections: Vec<Section>,
}
impl<'a> Image<'a> {
    fn parse(b: &'a [u8]) -> Result<Self> {
        check(b.starts_with(b"MZ") && bytes(b, MARKER, 17)? == b"Wine builtin DLL\0")?;
        let nt = dword(b, 60)?;
        check(nt >= MARKER + 17 && bytes(b, nt, 6)? == b"PE\0\0\x64\x86")?;
        let count = word(b, nt + 6)?;
        let opt = nt + 24;
        check(
            (1..=96).contains(&count)
                && word(b, nt + 20)? == 240
                && word(b, nt + 22)? & 0x2002 == 0x2002,
        )?;
        check(word(b, opt)? == 0x20b && dword(b, opt + 108)? == 16)?;
        let (align, file_align) = (dword(b, opt + 32)?, dword(b, opt + 36)?);
        let (image, headers) = (dword(b, opt + 56)?, dword(b, opt + 60)?);
        let first = opt + 240;
        check(
            align.is_power_of_two()
                && file_align.is_power_of_two()
                && align >= 4096
                && (512..=65536).contains(&file_align)
                && align >= file_align
                && headers >= first + 40 * count
                && headers <= b.len()
                && headers % file_align == 0
                && image % align == 0,
        )?;
        let mut sections: Vec<Section> = Vec::new();
        for h in (first..first + 40 * count).step_by(40) {
            let raw = dword(b, h + 20)?;
            let length = dword(b, h + 16)?;
            let s = Section {
                header: h,
                va: dword(b, h + 12)?,
                size: dword(b, h + 8)?,
                raw: raw..raw + length,
                flags: dword(b, h + 36)?,
            };
            check(s.size > 0 && s.va >= headers && s.va % align == 0 && s.mapped().end <= image)?;
            check(
                length == 0
                    || (raw >= headers
                        && raw % file_align == 0
                        && length % file_align == 0
                        && s.raw.end <= b.len()),
            )?;
            for old in &sections {
                check(!overlap(&s.mapped(), &old.mapped()) && !overlap(&s.raw, &old.raw))?;
            }
            sections.push(s);
        }
        // If a COFF symbol table is present, neither its records nor its
        // length-prefixed string table may alias the section padding.
        let sym = dword(b, nt + 12)?;
        let symbols = dword(b, nt + 16)?;
        if sym != 0 {
            check(sym >= headers && sections.iter().all(|s| s.raw.end <= sym))?;
            let strings = sym + symbols * 18;
            let length = dword(b, strings)?;
            check(length >= 4 && strings + length <= b.len())?;
        } else {
            check(symbols == 0)?;
        }
        let pe = Self {
            b,
            dirs: opt + 112,
            sections,
        };
        for i in 0..16 {
            let (va, n) = pe.directory(i)?;
            if va == 0 && n == 0 {
                continue;
            }
            // No certificate table (file offset, not RVA) or signed-image edits.
            check(i != 4 && n > 0)?;
            pe.read(va, n)?;
        }
        Ok(pe)
    }
    fn directory(&self, i: usize) -> Result<(usize, usize)> {
        let p = self.dirs + 8 * i;
        Ok((dword(self.b, p)?, dword(self.b, p + 4)?))
    }
    fn section(&self, rva: usize) -> Result<&Section> {
        self.sections
            .iter()
            .find(|s| s.mapped().contains(&rva))
            .ok_or(INVALID)
    }
    fn read(&self, rva: usize, n: usize) -> Result<&'a [u8]> {
        bytes(self.b, self.section(rva)?.offset(rva, n)?, n)
    }
    fn code(&self, rva: usize) -> Result<()> {
        check(self.section(rva)?.code())?;
        self.read(rva, 1)?;
        Ok(())
    }

    // Validate the complete name/ordinal/function mapping, including aliases.
    // Restrict edits to a dedicated, read-only export section.
    fn exports(&self) -> Result<Export> {
        let (base, len) = self.directory(0)?;
        let sec = self.section(base)?;
        check(
            bytes(self.b, sec.header, 8)? == b".edata\0\0"
                && sec.flags == 0x40000040
                && sec.va == base
                && sec.size == len
                && len >= 40,
        )?;
        for i in 1..16 {
            let (va, n) = self.directory(i)?;
            check(n == 0 || !overlap(&sec.mapped(), &(va..va + n)))?;
        }
        let e = self.read(base, len)?;
        let rel = |p| dword(e, p)?.checked_sub(base).ok_or(EXPORT);
        let nf = dword(e, 20)?;
        let nn = dword(e, 24)?;
        check((1..=65536).contains(&nf) && (1..=nf).contains(&nn) && dword(e, 16)? + nf <= 65536)?;
        let (eat, names, ords) = (rel(28)?, rel(32)?, rel(36)?);
        let strings = ords + nn * 2;
        check(
            eat >= 40
                && eat % 4 == 0
                && eat + nf * 4 <= names
                && names % 4 == 0
                && names + nn * 4 <= ords
                && ords % 2 == 0
                && strings < len,
        )?;
        let name_at = |p| {
            let offset = rel(p)?;
            check(offset >= strings)?;
            string(e, offset)
        };
        check(name_at(12)?.eq_ignore_ascii_case(b"user32.dll"))?;
        let mut seen = vec![false; nf];
        let mut prev: &[u8] = b"";
        let mut index = None;
        for i in 0..nn {
            let name = name_at(names + i * 4)?;
            let ord = word(e, ords + i * 2)?;
            check(name > prev && ord < nf && !seen[ord])?;
            check(dword(e, eat + ord * 4)? != 0)?;
            seen[ord] = true;
            prev = name;
            if name == API {
                index = Some(ord)
            }
        }
        let slot = eat + 4 * index.ok_or(EXPORT)?;
        let entry = dword(e, slot)?;
        self.code(entry)?;
        for p in (eat..eat + 4 * nf).step_by(4) {
            let target = dword(e, p)?;
            if target == 0 {
                continue;
            }
            check(target != entry || p == slot)?;
            if (base..base + len).contains(&target) {
                check(name_at(p)?.contains(&b'.'))?;
            } else {
                self.code(target)?;
            }
        }
        Ok(Export {
            entry,
            slot: sec.raw.start + slot,
            size_field: sec.header + 8,
            end: sec.raw.start + len,
            end_rva: base + len,
            size: len,
            remaining: sec.raw.len() - len,
        })
    }
    // Windows x64 exception metadata bounds the entire function. A matching
    // prologue or a single error path in a larger function is insufficient.
    fn function(&self, entry: usize) -> Result<&'a [u8]> {
        let (rva, size) = self.directory(3)?;
        check(size % 12 == 0)?;
        let table = self.read(rva, size)?;
        let mut found = None;
        let mut last = 0;
        for record in table.chunks_exact(12) {
            let begin = dword(record, 0)?;
            let end = dword(record, 4)?;
            check(begin >= last && end > begin)?;
            last = end;
            if begin == entry {
                found = Some(self.read(begin, end - begin)?)
            }
        }
        found.ok_or(UNKNOWN)
    }

    fn pointer_import(&self, slot: usize) -> Result<()> {
        let (iat, n) = self.directory(12)?;
        check(slot >= iat && slot + 8 <= iat + n)?;
        let (rva, size) = self.directory(1)?;
        let mut found = false;
        for desc in self.read(rva, size)?.chunks_exact(20) {
            if desc == [0; 20] {
                return check(found);
            }
            let first = dword(desc, 16)?;
            if slot < first || (slot - first) % 8 != 0 {
                continue;
            }
            let names = dword(desc, 0)?;
            let index = slot - first;
            let entries = self.read(names, index + 8)?;
            if entries.chunks_exact(8).any(|t| t == [0; 8]) {
                continue;
            }
            check(
                !found
                    && self
                        .read(dword(desc, 12)?, 11)?
                        .eq_ignore_ascii_case(b"win32u.dll\0"),
            )?;
            let name = dword(entries, index)?;
            check(dword(entries, index + 4)? == 0 && self.read(slot, 8)? == &entries[index..])?;
            let api = b"NtUserGetPointerInfoList\0";
            check(self.read(name + 2, api.len())? == api)?;
            found = true;
        }
        Err(INVALID)
    }
}

struct Export {
    entry: usize,
    slot: usize,
    size_field: usize,
    end: usize,
    end_rva: usize,
    size: usize,
    remaining: usize,
}

// Full compiler shapes observed on the host. The gaps are exactly one
// RIP-relative displacement each, resolved and checked below. No image
// addresses, export ordinals or version strings participate in matching.
const STUB: &[&[u8]] = &[
    b"\x55\x48\x89\xe5\x48\x83\xec\x30\xf6\x05",
    b"\x01\x75\x1f\x65\x48\x8b\x04\x25\x30\x00\x00\x00\xc7\x40\x68\x57\x00\x00\x00\x31\xc0\x48\x83\xc4\x30\x5d\xc3\x0f\x1f\x80\x00\x00\x00\x00\x48\x89\x54\x24\x28\x4c\x8d\x0d",
    b"\x4c\x8d\x05",
    b"\x89\x4c\x24\x20\x48\x8d\x15",
    b"\x31\xc9\xe8",
    b"\xeb\xba",
];
const NATIVE: &[&[u8]] = &[
    b"\x48\x83\xec\x58\xc7\x44\x24\x4c\x01\x00\x00\x00\x41\x89\xca\x49\x89\xd3\xf6\x05",
    b"\x08\x75\x3d\x48\x8d\x44\x24\x4c\x4c\x89\x5c\x24\x38\x45\x31\xc9\x45\x31\xc0\x48\x89\x44\x24\x30\xba\x01\x00\x00\x00\x44\x89\xd1\x48\x89\x44\x24\x28\x48\xc7\x44\x24\x20\x60\x00\x00\x00\xff\x15",
    b"\x48\x83\xc4\x58\xc3\x0f\x1f\x80\x00\x00\x00\x00\x48\x89\x54\x24\x28\x4c\x8d\x0d",
    b"\x4c\x8d\x05",
    b"\x89\x4c\x24\x20\x48\x89\x54\x24\x68\x48\x8d\x15",
    b"\x89\x4c\x24\x60\xb9\x03\x00\x00\x00\xe8",
    b"\x4c\x8b\x5c\x24\x68\x44\x8b\x54\x24\x60\xeb\x86",
];
fn references(code: &[u8], entry: usize, shape: &[&[u8]]) -> Option<Vec<usize>> {
    let mut at = 0;
    let mut refs = Vec::new();
    for (i, &part) in shape.iter().enumerate() {
        if code.get(at..at + part.len())? != part {
            return None;
        }
        at += part.len();
        if i + 1 < shape.len() {
            let disp = i32::from_le_bytes(code.get(at..at + 4)?.try_into().ok()?);
            at += 4;
            // The first TEST instruction has a trailing immediate byte.
            refs.push((entry + at + usize::from(i == 0)).checked_add_signed(disp as isize)?);
        }
    }
    (at == code.len()).then_some(refs)
}

fn analyze(b: &[u8]) -> Result<(Support, Export, usize)> {
    let pe = Image::parse(b)?;
    let x = pe.exports().map_err(|_| EXPORT)?;
    let code = pe.function(x.entry)?;
    let (support, refs, format) = if let Some(r) = references(code, x.entry, STUB) {
        // Both paths converge on SetLastError(87), FALSE, including tracing.
        check(
            x.remaining >= FORWARD.len() && bytes(b, x.end, FORWARD.len())?.iter().all(|&v| v == 0),
        )?;
        (Support::MouseShim, r, b"(%d %p): stub\n\0".as_slice())
    } else if let Some(r) = references(code, x.entry, NATIVE) {
        // Check the actual indirect call site, not just a matching import.
        pe.pointer_import(r[1])?;
        (Support::Native, r, b"id %d, info %p\n\0".as_slice())
    } else {
        return Err(UNKNOWN);
    };
    let n = refs.len();
    check(
        refs[0] == refs[n - 2]
            && pe.read(refs[0], 5)? == b"\xffwin\0"
            && pe.read(refs[n - 4], format.len())? == format
            && pe.read(refs[n - 3], API.len() + 1)? == b"GetPointerInfo\0",
    )?;
    pe.code(refs[n - 1])?;
    Ok((support, x, pe.dirs + 4))
}
pub fn inspect(b: &[u8]) -> Result<Support> {
    analyze(b).map(|a| a.0)
}
pub fn prepare(mut b: Vec<u8>) -> Result<Option<Vec<u8>>> {
    let (support, x, size_field) = analyze(&b)?;
    if support == Support::Native {
        return Ok(None);
    }
    // Only modify the private buffer. The section already has file-backed
    // zero padding, so neither the image extent nor any other RVA moves.
    b[MARKER..MARKER + 16].copy_from_slice(b"Wine mouse build");
    b[x.end..x.end + FORWARD.len()].copy_from_slice(FORWARD);
    let size = x.size + FORWARD.len();
    for (at, value) in [
        (size_field, size),
        (x.size_field, size),
        (x.slot, x.end_rva),
    ] {
        b[at..at + 4].copy_from_slice(&(value as u32).to_le_bytes());
    }
    Ok(Some(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    const OPT: usize = 0x98;
    const DIR: usize = OPT + 112;
    const SEC: usize = OPT + 240;
    const E: usize = 0x800;
    const SLOT: usize = E + 48;

    fn put(b: &mut [u8], at: usize, v: &[u8]) {
        b[at..at + v.len()].copy_from_slice(v)
    }
    fn set(b: &mut [u8], at: usize, v: usize) {
        put(b, at, &(v as u32).to_le_bytes())
    }

    // Synthetic sections deliberately have different raw offsets and RVAs.
    // GetPointerInfo is the first name but the third function with base 41.
    fn fixture(native: bool) -> Vec<u8> {
        let mut b = vec![0; 0xc00];
        put(&mut b, 0, b"MZ");
        put(&mut b, 64, b"Wine builtin DLL\0");
        set(&mut b, 60, 0x80);
        put(&mut b, 0x80, b"PE\0\0\x64\x86\x03\0");
        put(&mut b, 0x94, b"\xf0\0\x02\x20\x0b\x02");
        for (p, v) in [(32, 4096), (36, 512), (56, 0x4000), (60, 0x400), (108, 16)] {
            set(&mut b, OPT + p, v)
        }
        for (i, (name, raw, size, flags)) in [
            (b".text\0\0\0", 0x400, 0x200, 0x60000020),
            (b".rdata\0\0", 0x600, 0x200, 0x40000040),
            (b".edata\0\0", E, 0x100, 0x40000040),
        ]
        .into_iter()
        .enumerate()
        {
            let h = SEC + 40 * i;
            put(&mut b, h, name);
            for (p, v) in [
                (8, size),
                (12, 4096 * (i + 1)),
                (16, 512),
                (20, raw),
                (36, flags),
            ] {
                set(&mut b, h + p, v)
            }
        }
        for (p, v) in [(0, 0x3000), (4, 0x100), (24, 0x2000), (28, 12)] {
            set(&mut b, DIR + p, v)
        }
        for (p, v) in [
            (12, 0x3050),
            (16, 41),
            (20, 3),
            (24, 2),
            (28, 0x3028),
            (32, 0x3034),
            (36, 0x303c),
            (40, 0x11c0),
            (48, 0x1010),
            (52, 0x3060),
            (56, 0x3070),
            (60, 2),
        ] {
            set(&mut b, E + p, v)
        }
        put(&mut b, E + 80, b"user32.dll\0");
        put(&mut b, E + 96, b"GetPointerInfo\0");
        put(&mut b, E + 112, b"Other\0");
        put(&mut b, 0x620, b"\xffwin\0");
        put(&mut b, 0x640, b"GetPointerInfo\0");
        let (shape, refs) = if native {
            put(&mut b, 0x660, b"id %d, info %p\n\0");
            for (p, v) in [(8, 0x2080), (12, 40), (96, 0x20c0), (100, 16)] {
                set(&mut b, DIR + p, v)
            }
            for (p, v) in [
                (0x680, 0x20d0),
                (0x68c, 0x20b0),
                (0x690, 0x20c0),
                (0x6c0, 0x20e0),
                (0x6d0, 0x20e0),
            ] {
                set(&mut b, p, v)
            }
            put(&mut b, 0x6b0, b"win32u.dll\0");
            put(&mut b, 0x6e2, b"NtUserGetPointerInfoList\0");
            (NATIVE, vec![0x2020, 0x20c0, 0x2060, 0x2040, 0x2020, 0x11c0])
        } else {
            put(&mut b, 0x660, b"(%d %p): stub\n\0");
            (STUB, vec![0x2020, 0x2060, 0x2040, 0x2020, 0x11c0])
        };
        let mut cursor = 0x410;
        for (i, part) in shape.iter().enumerate() {
            put(&mut b, cursor, part);
            cursor += part.len();
            if let Some(rva) = refs.get(i) {
                let next = cursor + 0xc00 + 4 + usize::from(i == 0);
                set(&mut b, cursor, rva - next);
                cursor += 4;
            }
        }
        set(&mut b, 0x600, 0x1010);
        set(&mut b, 0x604, cursor + 0xc00);
        b
    }
    #[test]
    fn forward_by_name_preserves_all_other_bytes() {
        let mut expected = fixture(false);
        let actual = prepare(expected.clone()).unwrap().unwrap();
        put(&mut expected, 64, b"Wine mouse build");
        put(&mut expected, E + 256, FORWARD);
        set(&mut expected, SLOT, 0x3100);
        for at in [DIR + 4, SEC + 88] {
            set(&mut expected, at, 256 + FORWARD.len())
        }
        assert_eq!(expected, actual);
        assert!(prepare(actual).is_err());
    }
    #[test]
    fn native_requires_a_resolved_call_to_the_correct_import() {
        let mut b = fixture(true);
        assert_eq!(inspect(&b), Ok(Support::Native));
        assert_eq!(prepare(b.clone()), Ok(None));
        b[0x6e2] = b'X';
        assert!(prepare(b).is_err());
    }
    #[test]
    fn reject_truncated_headers_tables_and_sections() {
        let b = fixture(false);
        for len in 0..E + 512 {
            assert!(inspect(&b[..len]).is_err(), "length {len}")
        }
    }
    #[test]
    fn reject_unknown_aliased_forwarded_or_unsafe_images() {
        for (at, value) in [
            (0x84, 0x3014c),
            (60, u32::MAX as usize),
            (OPT, 0x10b),
            (SEC + 20, 0),
            (SEC + 40 + 12, 0x1000),
            (SEC + 40 + 20, 0x400),
            (SEC + 80 + 36, 0xe0000040),
            (E + 20, 0xffffffff),
            (E + 28, 0x3034),
            (E + 32, 0x3028),
            (E + 36, 0x30ff),
            (E + 52, 0x3028),
            (E + 56, 0x3060),
            (E + 60, 0x20002),
            (E + 60, 3),
            (E + 96, 0),
            (SLOT, 0),
            (SLOT, 0x3050),
            (SLOT, 0x3100),
            (SLOT, 0x2000),
            (E + 40, 0x1010),
            (0x410, 0),
            (0x41a, 0x7fffffff),
            (0x42a, 0),
            (0x604, 0x1100),
            (0x660, 0),
            (DIR + 4, 0x110),
            (E + 256, 1),
            (SEC + 88, 0x80),
        ] {
            let mut b = fixture(false);
            set(&mut b, at, value);
            assert!(prepare(b).is_err(), "accepted {at:x}={value:x}");
        }
        let mut b = fixture(false);
        for at in [DIR + 4, SEC + 88] {
            set(&mut b, at, 508)
        }
        assert!(prepare(b).is_err());
    }
}
