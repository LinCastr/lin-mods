//! The binary lists of Larian (.lsf), after LSLib (github.com/Norbyte/lslib, MIT): only what it takes to find the mods in
//! a save of Baldur's Gate 3.

use anyhow::{Context, Result, bail};
use std::io::Read;

/// Bigger than the list of any save: a broken file must not fill the memory.
const LIMIT: usize = 256 << 20;

/// A mod of the list of a save.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Entry {
    /// In lowercase. With a number in the place of the text there are two ways to write it: both are here.
    pub uuids: Vec<String>,
    pub name: String,
}

struct Bytes<'a>(&'a [u8], usize);

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.1.checked_add(n).filter(|e| *e <= self.0.len()).context("the list ends too early")?;
        let b = &self.0[self.1..end];
        self.1 = end;
        Ok(b)
    }
    fn u16(&mut self) -> Result<usize> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into()?) as usize)
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into()?))
    }
    /// A place in a list, where -1 is none.
    fn index(&mut self) -> Result<Option<usize>> {
        Ok(usize::try_from(self.u32()? as i32).ok())
    }
    fn at_end(&self) -> bool {
        self.1 >= self.0.len()
    }
}

/// A part of the file. `frame`: the ones after the names are compressed in pieces.
fn part(b: &mut Bytes, (size, packed): (usize, usize), method: u8, frame: bool) -> Result<Vec<u8>> {
    if size > LIMIT {
        bail!("the list is too big");
    }
    if packed == 0 || method == 0 {
        return Ok(b.take(size)?.to_vec());
    }
    let data = b.take(packed)?;
    let mut out = Vec::new();
    let read: Box<dyn Read> = match method {
        1 => Box::new(flate2::read::ZlibDecoder::new(data)),
        2 if !frame => return Ok(lz4_flex::block::decompress(data, size)?),
        2 => Box::new(lz4_flex::frame::FrameDecoder::new(data)),
        3 => Box::new(ruzstd::decoding::StreamingDecoder::new(data).map_err(|e| anyhow::anyhow!("{e}"))?),
        n => bail!("unknown compression {n}"),
    };
    read.take(size as u64).read_to_end(&mut out)?;
    Ok(out)
}

struct Node {
    name: u32,
    parent: Option<usize>,
    first: Option<usize>,
}

struct Attribute {
    name: u32,
    kind: u32,
    node: Option<usize>,
    next: Option<usize>,
    at: usize,
    len: usize,
}

/// The mods in a list, in order: the `ModuleShortDesc` under `Mods`, as in modsettings.lsx.
pub fn mods(file: &[u8]) -> Result<Vec<Entry>> {
    let mut b = Bytes(file, 0);
    if b.take(4)? != b"LSOF" {
        bail!("not a list of the game");
    }
    let version = b.u32()?;
    if !(2..=7).contains(&version) {
        bail!("version {version} of the list isn't supported");
    }
    b.take(if version >= 5 { 8 } else { 4 })?;
    let mut size = || Ok::<_, anyhow::Error>((b.u32()? as usize, b.u32()? as usize));
    let strings = size()?;
    if version >= 6 {
        // The keys, which aren't needed here.
        size()?;
    }
    let (nodes, attributes, values) = (size()?, size()?, size()?);
    let method = b.take(4)?[0] & 15;
    let long = b.u32()? == 1 && version >= 3;

    let data = part(&mut b, strings, method, false)?;
    let mut r = Bytes(&data, 0);
    let mut names: Vec<Vec<&[u8]>> = Vec::new();
    for _ in 0..r.u32()? {
        let mut chain = Vec::new();
        for _ in 0..r.u16()? {
            let n = r.u16()?;
            chain.push(r.take(n)?);
        }
        names.push(chain);
    }
    let name = |n: u32| names.get((n >> 16) as usize).and_then(|c| c.get((n & 0xffff) as usize)).copied().unwrap_or_default();

    let data = part(&mut b, nodes, method, true)?;
    let mut r = Bytes(&data, 0);
    let mut nodes: Vec<Node> = Vec::new();
    while !r.at_end() {
        let name = r.u32()?;
        let (a, c) = (r.index()?, r.index()?);
        // The long ones have the parent first, and the next brother before the attributes.
        nodes.push(if long { Node { name, parent: a, first: r.index()? } } else { Node { name, parent: c, first: a } });
    }

    let data = part(&mut b, attributes, method, true)?;
    let mut r = Bytes(&data, 0);
    let mut attributes: Vec<Attribute> = Vec::new();
    let mut at = 0;
    while !r.at_end() {
        let (name, kind, other) = (r.u32()?, r.u32()?, r.index()?);
        let len = (kind >> 6) as usize;
        let here = if long { r.u32()? as usize } else { at };
        at += len;
        attributes.push(Attribute { name, kind: kind & 63, node: other.filter(|_| !long), next: other.filter(|_| long), at: here, len });
    }
    let values = part(&mut b, values, method, true)?;

    let mut out = Vec::new();
    for (i, n) in nodes.iter().enumerate() {
        let parent = n.parent.filter(|p| *p < i).map(|p| name(nodes[p].name));
        if name(n.name) != b"ModuleShortDesc" || parent != Some(b"Mods") {
            continue;
        }
        let mut mine: Vec<&Attribute> = Vec::new();
        if long {
            let mut next = n.first;
            // A broken file could go around in a circle.
            while let Some(a) = next.and_then(|a| attributes.get(a)).filter(|_| mine.len() < 64) {
                mine.push(a);
                next = a.next;
            }
        } else {
            mine.extend(attributes.iter().filter(|a| a.node == Some(i)));
        }
        let mut e = Entry::default();
        for a in mine {
            let v = a.at.checked_add(a.len).and_then(|end| values.get(a.at..end)).context("the list ends too early")?;
            let text = || String::from_utf8_lossy(v).trim_end_matches('\0').to_string();
            match (name(a.name), a.kind) {
                (b"UUID", 31) if v.len() == 16 => e.uuids = both(v),
                (b"UUID", _) => e.uuids = vec![text().to_lowercase()],
                (b"Name", _) => e.name = text(),
                _ => {}
            }
        }
        if !e.uuids.is_empty() {
            out.push(e);
        }
    }
    Ok(out)
}

/// The two ways to write an id: the second half as it is, or with each two bytes changed, as the game does in some files.
fn both(v: &[u8]) -> Vec<String> {
    let mut b = [0u8; 16];
    b.copy_from_slice(v);
    b[..4].reverse();
    b[4..6].reverse();
    b[6..8].reverse();
    let write = |b: &[u8; 16]| {
        let h: String = b.iter().map(|b| format!("{b:02x}")).collect();
        format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
    };
    let one = write(&b);
    b[8..].as_chunks_mut::<2>().0.iter_mut().for_each(|c| c.swap(0, 1));
    vec![one, write(&b)]
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A list as the game writes it: `method` 0 (as it is), 2 (LZ4) or 3 (zstd), with short or long rows.
    pub fn made(mods: &[(&str, &str)], version: u32, method: u8, long: bool) -> Vec<u8> {
        let names = ["Mods", "ModuleShortDesc", "UUID", "Name"];
        let mut strings = (names.len() as u32).to_le_bytes().to_vec();
        for n in names {
            strings.extend(1u16.to_le_bytes());
            strings.extend((n.len() as u16).to_le_bytes());
            strings.extend(n.as_bytes());
        }
        let put = |v: &mut Vec<u8>, all: &[i64]| all.iter().for_each(|n| v.extend((*n as u32).to_le_bytes()));
        let (mut nodes, mut attributes, mut values) = (Vec::new(), Vec::new(), Vec::new());
        put(&mut nodes, if long { &[0, -1, -1, -1] } else { &[0, -1, -1] });
        for (i, (uuid, name)) in mods.iter().enumerate() {
            let (node, first) = (i as i64 + 1, i as i64 * 2);
            if long {
                put(&mut nodes, &[1 << 16, 0, -1, first]);
            } else {
                put(&mut nodes, &[1 << 16, first, 0]);
            }
            for (k, text) in [(2i64, uuid), (3, name)] {
                let (at, len) = (values.len() as i64, text.len() as i64 + 1);
                values.extend(text.as_bytes());
                values.push(0);
                put(&mut attributes, &[k << 16, 22 | len << 6]);
                if long {
                    put(&mut attributes, &[if k == 2 { first + 1 } else { -1 }, at]);
                } else {
                    put(&mut attributes, &[node]);
                }
            }
        }
        let pack = |data: &[u8], frame: bool| match method {
            0 => Vec::new(),
            2 if !frame => lz4_flex::block::compress(data),
            2 => {
                let mut w = lz4_flex::frame::FrameEncoder::new(Vec::new());
                std::io::Write::write_all(&mut w, data).unwrap();
                w.finish().unwrap()
            }
            _ => zstd::bulk::compress(data, 3).unwrap(),
        };
        let parts = [(&strings, false), (&nodes, true), (&attributes, true), (&values, true)].map(|(d, f)| (d.len(), pack(d, f), d.clone()));
        let mut out = b"LSOF".to_vec();
        out.extend(version.to_le_bytes());
        out.extend(vec![0; if version >= 5 { 8 } else { 4 }]);
        for (i, (size, packed, _)) in parts.iter().enumerate() {
            put(&mut out, &[*size as i64, packed.len() as i64]);
            if i == 0 && version >= 6 {
                put(&mut out, &[0, 0]);
            }
        }
        out.extend([method, 0, 0, 0]);
        put(&mut out, &[long as i64]);
        for (_, packed, data) in parts {
            out.extend(if method == 0 { data } else { packed });
        }
        out
    }

    #[test]
    fn finds_the_mods_of_a_save() {
        let list = [("AAAA", "One"), ("bbbb", "Two & more")];
        let want: Vec<Entry> = list.iter().map(|(u, n)| Entry { uuids: vec![u.to_lowercase()], name: n.to_string() }).collect();
        for version in [3, 5, 6, 7] {
            for method in [0, 2, 3] {
                for long in [false, true] {
                    assert_eq!(mods(&made(&list, version, method, long)).unwrap(), want, "{version} {method} {long}");
                }
            }
        }
    }

    #[test]
    fn broken_lists_are_refused() {
        let whole = made(&[("a", "b")], 6, 0, true);
        for end in 0..whole.len() {
            assert!(mods(&whole[..end]).is_err(), "{end}");
        }
        for i in 0..whole.len() {
            let mut b = whole.clone();
            b[i] = 0xff;
            let _ = mods(&b);
        }
        assert!(mods(b"nothing of the kind, really").is_err());
    }

    #[test]
    fn an_id_in_numbers() {
        let v = [0x33, 0x22, 0x11, 0x00, 0x55, 0x44, 0x77, 0x66, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff];
        assert_eq!(both(&v), ["00112233-4455-6677-8899-aabbccddeeff", "00112233-4455-6677-9988-bbaaddccffee"]);
    }
}
