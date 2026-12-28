//! Reads what a Windows program or .dll says about itself: its version, what it loads and what it offers.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

pub struct Pe {
    f: File,
    pub x64: bool,
    /// When it was built, in seconds since 1970. Some builders write something else there.
    pub built: u32,
    /// Where the tables start (exports, imports, resources), and their size.
    tables: Vec<(u64, u64)>,
    /// Address, size and place in the file of each section.
    sections: Vec<(u64, u64, u64)>,
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
}

pub fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

fn read(f: &mut File, at: u64, n: usize) -> Option<Vec<u8>> {
    f.seek(SeekFrom::Start(at)).ok()?;
    let mut b = Vec::new();
    f.take(n as u64).read_to_end(&mut b).ok()?;
    Some(b)
}

impl Pe {
    /// `None`: it isn't one.
    pub fn open(p: &Path) -> Option<Pe> {
        let mut f = File::open(p).ok()?;
        let start = read(&mut f, 0, 64)?;
        let pe = u32_at(&start, 60).filter(|_| start.starts_with(b"MZ"))? as u64;
        let head = read(&mut f, pe, 24 + 136)?;
        let (x64, tables) = match (head.starts_with(b"PE\0\0"), u16_at(&head, 24)?) {
            (true, 0x20b) => (u16_at(&head, 4)? == 0x8664, 24 + 112),
            (true, 0x10b) => (false, 24 + 96),
            _ => return None,
        };
        let tables = (0..3).map(|i| Some((u32_at(&head, tables + i * 8)? as u64, u32_at(&head, tables + i * 8 + 4)? as u64))).collect::<Option<_>>()?;
        let sections = read(&mut f, pe + 24 + u16_at(&head, 20)? as u64, u16_at(&head, 6)? as usize * 40)?;
        let sections = sections.as_chunks::<40>().0.iter().map(|s| Some((u32_at(s, 12)? as u64, u32_at(s, 16)?.max(u32_at(s, 8)?) as u64, u32_at(s, 20)? as u64))).collect::<Option<_>>()?;
        Some(Pe { x64, built: u32_at(&head, 8)?, tables, sections, f })
    }

    /// Bytes by their address when it is loaded.
    pub fn read(&mut self, address: u64, n: usize) -> Option<Vec<u8>> {
        let (start, _, at) = *self.sections.iter().find(|(start, size, _)| (*start..start + size).contains(&address))?;
        read(&mut self.f, address - start + at, n)
    }

    fn name(&mut self, address: u32) -> Option<String> {
        let b = self.read(address as u64, 256)?;
        Some(String::from_utf8_lossy(b.split(|c| *c == 0).next()?).to_string())
    }

    /// The DLLs that it loads as it starts, in lower case.
    pub fn imports(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        for i in 0..512 {
            let Some(d) = self.read(self.tables[1].0 + i * 20, 20) else { break };
            let Some(name) = u32_at(&d, 12).filter(|n| *n != 0).and_then(|n| self.name(n)) else { break };
            out.push(name.to_lowercase());
        }
        out
    }

    /// What it offers by this name: the address.
    pub fn export(&mut self, name: &str) -> Option<u64> {
        let d = self.read(self.tables[0].0, 40).filter(|_| self.tables[0].0 != 0)?;
        let [places, names, numbers] = [28, 32, 36].map(|i| u32_at(&d, i));
        let n = u32_at(&d, 24)?.min(4096) as usize;
        let all = self.read(names? as u64, n * 4)?;
        let i = (0..n).find(|i| u32_at(&all, i * 4).and_then(|a| self.name(a)).is_some_and(|f| f == name))?;
        let number = u16_at(&self.read(numbers? as u64 + i as u64 * 2, 2)?, 0)? as u64;
        Some(u32_at(&self.read(places? as u64 + number * 4, 4)?, 0)? as u64)
    }

    /// The version of the file, as Windows shows it.
    pub fn version(&mut self) -> Option<[u16; 4]> {
        let (at, size) = self.tables[2];
        let b = self.read(at, size.min(64 << 20) as usize).filter(|_| at != 0)?;
        // The fixed part starts with this number, whatever the language of the rest.
        let i = b.windows(8).position(|w| w == [0xbd, 0x04, 0xef, 0xfe, 0, 0, 1, 0])?;
        let (high, low) = (u32_at(&b, i + 8)?, u32_at(&b, i + 12)?);
        Some([(high >> 16) as u16, high as u16, (low >> 16) as u16, low as u16])
    }
}

/// A 64-bit .dll that offers these, each with its bytes, and has this version. For tests.
#[cfg(test)]
pub fn make(version: [u16; 4], built: u32, exports: &[(&str, &[u8])], imports: &[&str]) -> Vec<u8> {
    const BASE: u32 = 0x1000;
    let mut body: Vec<u8> = Vec::new();
    let put = |body: &mut Vec<u8>, b: &[u8]| {
        let at = BASE + body.len() as u32;
        body.extend(b);
        body.resize(body.len().next_multiple_of(4), 0);
        at
    };
    let list = |body: &mut Vec<u8>, l: &[u32]| put(body, &l.iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<_>>());
    let places: Vec<u32> = exports.iter().map(|(_, b)| put(&mut body, b)).collect();
    let names: Vec<u32> = exports.iter().map(|(n, _)| put(&mut body, format!("{n}\0").as_bytes())).collect();
    let numbers: Vec<u8> = (0..exports.len() as u16).flat_map(u16::to_le_bytes).collect();
    let n = exports.len() as u32;
    let tables = [list(&mut body, &places), list(&mut body, &names), put(&mut body, &numbers)];
    let out = list(&mut body, &[0, 0, 0, 0, 1, n, n, tables[0], tables[1], tables[2]]);
    let dlls: Vec<u32> = imports.iter().map(|n| put(&mut body, format!("{n}\0").as_bytes())).collect();
    let into = list(&mut body, &dlls.iter().flat_map(|d| [0, 0, 0, *d, 0]).chain([0; 5]).collect::<Vec<_>>());
    let v = version.map(u32::from);
    let info = list(&mut body, &[7, 0xfeef04bd, 0x10000, v[0] << 16 | v[1], v[2] << 16 | v[3]]);

    let mut all = b"MZ".to_vec();
    all.resize(60, 0);
    all.extend(64u32.to_le_bytes());
    all.extend(b"PE\0\0\x64\x86\x01\0");
    all.extend(built.to_le_bytes());
    all.extend([0; 8]);
    all.extend([240, 0, 0, 0, 0x0b, 2]);
    all.resize(64 + 24 + 112, 0);
    for t in [(out, 40), (into, 20 * (dlls.len() as u32 + 1)), (info, 20)] {
        all.extend([t.0, t.1].iter().flat_map(|n| n.to_le_bytes()));
    }
    all.resize(64 + 24 + 240, 0);
    all.extend(b".all\0\0\0\0");
    all.extend([body.len() as u32, BASE, body.len() as u32, 512].iter().flat_map(|n| n.to_le_bytes()));
    all.resize(512, 0);
    all.extend(body);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_a_dll_says() {
        let dir = crate::install::TempDir::new().unwrap();
        let p = dir.0.join("a.dll");
        std::fs::write(&p, make([1, 6, 1170, 0], 77, &[("First", b"one"), ("Second", b"two")], &["KERNEL32.dll", "dxgi.dll"])).unwrap();
        let mut pe = Pe::open(&p).unwrap();
        assert_eq!((pe.x64, pe.built, pe.version()), (true, 77, Some([1, 6, 1170, 0])));
        assert_eq!(pe.imports(), ["kernel32.dll", "dxgi.dll"]);
        let at = pe.export("Second").unwrap();
        assert_eq!(pe.read(at, 3).unwrap(), b"two");
        assert!(pe.export("Third").is_none());
        for bad in [&b"MZ"[..], b"", b"#!/bin/sh"] {
            std::fs::write(&p, bad).unwrap();
            assert!(Pe::open(&p).is_none());
        }
    }
}
