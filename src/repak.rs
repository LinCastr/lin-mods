//! The .pak files of Capcom's RE Engine: reads what a mod has in one, and makes one of loose files, so that the game
//! takes them without REFramework. They don't have names, only a number made of each one.

use anyhow::{Context, Result};
use std::fs::{self, File};
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use twox_hash::{XxHash32, XxHash64};

const MAGIC: &[u8; 4] = b"KPKA";
const HEAD: u64 = 16;
const ENTRY: usize = 48;

/// Murmur3 of 32 bits, over the name in UTF-16.
fn murmur(name: &str) -> u32 {
    let b: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mix = |k: u32| k.wrapping_mul(0xcc9e_2d51).rotate_left(15).wrapping_mul(0x1b87_3593);
    let (whole, rest) = b.as_chunks::<4>();
    let mut h = whole.iter().fold(u32::MAX, |h, c| (h ^ mix(u32::from_le_bytes(*c))).rotate_left(13).wrapping_mul(5).wrapping_add(0xe654_6b64));
    if let [a, b] = rest {
        h ^= mix(u16::from_le_bytes([*a, *b]) as u32);
    }
    h ^= b.len() as u32;
    h = (h ^ (h >> 16)).wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 13)).wrapping_mul(0xc2b2_ae35);
    h ^ (h >> 16)
}

/// The number of a file, "natives/stm/…".
pub fn number(name: &str) -> u64 {
    (murmur(&name.to_uppercase()) as u64) << 32 | murmur(&name.to_lowercase()) as u64
}

/// The numbers of the files inside. The game's own archives have the list encrypted, and those of mods don't.
#[cfg(test)]
pub fn numbers(p: &Path) -> Result<Vec<u64>> {
    use anyhow::bail;
    use std::io::Read;
    let mut f = File::open(p)?;
    let len = f.metadata()?.len();
    let mut head = [0; HEAD as usize];
    f.read_exact(&mut head)?;
    if &head[..4] != MAGIC {
        bail!("not a .pak of the RE Engine");
    }
    let count = u32::from_le_bytes(head[8..12].try_into()?) as u64;
    let (entry, at) = match head[4] {
        2 => (24, 16),
        4 => (ENTRY as u64, 0),
        v => bail!("version {v} of the .pak format isn't supported"),
    };
    if head[6] != 0 || head[7] != 0 {
        bail!("its list is encrypted");
    }
    if count * entry > len {
        bail!("the .pak ends too early");
    }
    let mut list = vec![0; (count * entry) as usize];
    f.read_exact(&mut list)?;
    // The lower half is always of the name in lower case.
    Ok(list.chunks_exact(entry as usize).map(|e| u64::from_le_bytes(e[at..at + 8].try_into().unwrap_or_default())).collect())
}

/// Makes a .pak of these files: their names in the game, and where they are.
pub fn write(to: &Path, files: &[(String, PathBuf)]) -> Result<()> {
    const SEED: u32 = u32::MAX;
    let mut out = BufWriter::new(File::create(to)?);
    let mut at = HEAD + (files.len() * ENTRY) as u64;
    out.seek(SeekFrom::Start(at))?;
    let mut list = Vec::new();
    for (name, from) in files {
        let data = fs::read(from).with_context(|| from.display().to_string())?;
        let sum = XxHash64::oneshot(SEED as u64, &data);
        let sum = sum << 32 | XxHash32::oneshot(SEED, &sum.to_le_bytes()) as u64;
        let size = data.len() as u64;
        // Neither compressed nor encrypted.
        list.push([number(name), at, size, size, 0, sum]);
        out.write_all(&data)?;
        at += size;
    }
    list.sort();
    out.seek(SeekFrom::Start(0))?;
    out.write_all(MAGIC)?;
    for n in [4, files.len() as u32, 0] {
        out.write_all(&n.to_le_bytes())?;
    }
    for n in list.iter().flatten() {
        out.write_all(&n.to_le_bytes())?;
    }
    Ok(out.into_inner().map_err(|e| e.into_error())?.sync_all()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_what_it_reads() {
        // Known sums of Murmur3 with the seed the games use, and of a text with an odd number of letters.
        assert_eq!(murmur(""), 0x81f1_6f39);
        assert_eq!(murmur("abc"), 0xf842_7df8);
        assert_eq!(number("natives/STM/a.tex.10"), number("Natives/stm/A.TEX.10"));
        let dir = crate::install::TempDir::new().unwrap();
        let (a, b, pak) = (dir.0.join("a"), dir.0.join("b"), dir.0.join("x.pak"));
        fs::write(&a, "first").unwrap();
        fs::write(&b, "").unwrap();
        write(&pak, &[("natives/stm/a.tex".into(), a), ("natives/stm/b.tex".into(), b)]).unwrap();
        let mut both = vec![number("natives/stm/a.tex"), number("natives/stm/b.tex")];
        both.sort();
        assert_eq!(numbers(&pak).unwrap(), both);
        let all = fs::read(&pak).unwrap();
        assert!(all.len() == 16 + 96 + 5 && all.ends_with(b"first"));
        fs::write(&pak, &all[..60]).unwrap();
        assert!(numbers(&pak).is_err());
        let mut locked = all;
        locked[6] = 8;
        fs::write(&pak, locked).unwrap();
        assert!(numbers(&pak).is_err());
    }
}
