//! Packing and unpacking. Word and Excel files are zip files with small text files inside.

use super::Trouble;
use std::collections::HashMap;
use yazi::{CompressionLevel, Decoder, Format};

/// Nothing in a normal document is bigger than this. It stops files that were made to fill up the memory.
const MOST: u64 = 400 << 20;

/// Unpacks as much as it can. If the end is missing or damaged, everything before it still comes out.
pub fn unpack(packed: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut decoder = Decoder::boxed();
    let mut stream = decoder.stream_into_vec(&mut out);
    for part in packed.chunks(1 << 16) {
        if stream.write(part).is_err() || stream.decompressed_size() > MOST {
            break;
        }
    }
    drop(stream);
    out
}

/// Packs for a zip file, or with a few extra bytes around it for a PDF.
pub fn pack(bytes: &[u8], for_pdf: bool) -> Vec<u8> {
    let format = if for_pdf { Format::Zlib } else { Format::Raw };
    yazi::compress(bytes, format, CompressionLevel::Default).unwrap_or_default()
}

/// A zip file that is being read.
pub struct Zip<'a> {
    bytes: &'a [u8],
    files: HashMap<String, Packed>,
}

struct Packed {
    at: usize,
    size: usize,
    way: u16,
}

fn u16_at(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?) as usize)
}

fn u32_at(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn u64_at(bytes: &[u8], at: usize) -> Option<usize> {
    usize::try_from(u64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?)).ok()
}

/// Names inside are written in different ways, but mean the same.
fn tidy(name: &str) -> String {
    name.replace('\\', "/").trim_start_matches('/').to_lowercase()
}

impl<'a> Zip<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<Zip<'a>, Trouble> {
        if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
            // Office puts a file with a password inside a file of the old kind.
            let name: Vec<u8> = "EncryptedPackage".bytes().flat_map(|b| [b, 0]).collect();
            let locked = bytes.windows(name.len()).any(|part| part == name);
            return Err(if locked { Trouble::Locked } else { Trouble::Damaged });
        }
        Self::list(bytes).filter(|zip| !zip.files.is_empty()).ok_or(Trouble::Damaged)
    }

    /// The list of files is at the end.
    fn list(bytes: &'a [u8]) -> Option<Zip<'a>> {
        let last = bytes.len().checked_sub(22)?;
        let first = last.saturating_sub(u16::MAX as usize);
        let end = (first..=last).rev().find(|at| bytes[*at..].starts_with(b"PK\x05\x06"))?;
        let (mut count, mut at) = (u16_at(bytes, end + 10)?, u32_at(bytes, end + 16)?);
        if at == u32::MAX as usize || count == u16::MAX as usize {
            // A very large file has a second, longer list.
            let more = u64_at(bytes, end.checked_sub(20)? + 8)?;
            (count, at) = (u64_at(bytes, more + 32)?, u64_at(bytes, more + 48)?);
        }
        let mut files = HashMap::new();
        for _ in 0..count {
            if !bytes.get(at..)?.starts_with(b"PK\x01\x02") {
                break;
            }
            let way = u16_at(bytes, at + 10)? as u16;
            let (mut size, full) = (u32_at(bytes, at + 20)?, u32_at(bytes, at + 24)?);
            let (name, extra, note) =
                (u16_at(bytes, at + 28)?, u16_at(bytes, at + 30)?, u16_at(bytes, at + 32)?);
            let mut start = u32_at(bytes, at + 42)?;
            let mut more = bytes.get(at + 46 + name..at + 46 + name + extra)?;
            while more.len() >= 4 {
                let long = u16_at(more, 2)?.min(more.len() - 4);
                if u16_at(more, 0)? == 1 {
                    // The numbers that didn't fit. Only those are in here, always in this order.
                    let mut from = 4 + 8 * (full == u32::MAX as usize) as usize;
                    if size == u32::MAX as usize {
                        size = u64_at(more, from)?;
                        from += 8;
                    }
                    if start == u32::MAX as usize {
                        start = u64_at(more, from)?;
                    }
                }
                more = &more[4 + long..];
            }
            let name = String::from_utf8_lossy(bytes.get(at + 46..at + 46 + name)?).into_owned();
            files.insert(tidy(&name), Packed { at: start, size, way });
            at += 46 + name.len() + extra + note;
        }
        Some(Zip { bytes, files })
    }

    /// One of the files inside.
    pub fn read(&self, name: &str) -> Option<Vec<u8>> {
        let file = self.files.get(&tidy(name))?;
        let start = file.at + 30 + u16_at(self.bytes, file.at + 26)? + u16_at(self.bytes, file.at + 28)?;
        let packed = self.bytes.get(start..)?;
        let packed = &packed[..file.size.min(packed.len())];
        match file.way {
            0 => Some(packed.to_vec()),
            8 => Some(unpack(packed)),
            _ => None,
        }
    }
}

/// A zip file that is being written.
#[derive(Default)]
pub struct Zipper {
    out: Vec<u8>,
    list: Vec<u8>,
    count: u16,
}

impl Zipper {
    pub fn add(&mut self, name: &str, bytes: &[u8]) {
        let packed = pack(bytes, false);
        let mut about = Vec::new();
        about.extend(20u16.to_le_bytes()); // needs a program that knows version 2.0
        about.extend((1u16 << 11).to_le_bytes()); // names are UTF-8
        about.extend(8u16.to_le_bytes());
        about.extend([0, 0, 0x21, 0]); // Jan 1, 1980: the file itself has the real date
        about.extend(sum(bytes).to_le_bytes());
        about.extend((packed.len() as u32).to_le_bytes());
        about.extend((bytes.len() as u32).to_le_bytes());
        about.extend((name.len() as u16).to_le_bytes());
        about.extend([0, 0]);

        self.list.extend(b"PK\x01\x02\x14\x00");
        self.list.extend(&about);
        self.list.extend([0; 10]);
        self.list.extend((self.out.len() as u32).to_le_bytes());
        self.list.extend(name.as_bytes());
        self.count += 1;

        self.out.extend(b"PK\x03\x04");
        self.out.extend(&about);
        self.out.extend(name.as_bytes());
        self.out.extend(packed);
    }

    pub fn finish(mut self) -> Vec<u8> {
        let at = self.out.len() as u32;
        self.out.extend(&self.list);
        self.out.extend(b"PK\x05\x06\0\0\0\0");
        self.out.extend(self.count.to_le_bytes());
        self.out.extend(self.count.to_le_bytes());
        self.out.extend((self.list.len() as u32).to_le_bytes());
        self.out.extend(at.to_le_bytes());
        self.out.extend([0, 0]);
        self.out
    }
}

/// The check number that zip files and PNG pictures use (CRC-32).
pub fn sum(bytes: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        *slot = (0..8).fold(i as u32, |n, _| if n & 1 == 1 { n >> 1 ^ 0xEDB8_8320 } else { n >> 1 });
    }
    !bytes.iter().fold(!0, |n, b| n >> 8 ^ table[(n as u8 ^ b) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        assert_eq!(sum(b"123456789"), 0xCBF4_3926);
        let long = "warahel dis nice ".repeat(9000);
        let mut zip = Zipper::default();
        zip.add("a.txt", b"");
        zip.add("Folder/B.xml", long.as_bytes());
        let bytes = zip.finish();
        assert!(bytes.len() < 2000);
        let zip = Zip::open(&bytes).unwrap();
        assert_eq!(zip.read("a.txt").unwrap(), b"");
        assert_eq!(zip.read("/folder\\b.xml").unwrap(), long.as_bytes());
        assert!(zip.read("c").is_none());
        // The last part is missing: what was there still comes out.
        let packed = pack(long.as_bytes(), false);
        let half = unpack(&packed[..packed.len() / 2]);
        assert!(!half.is_empty() && long.as_bytes().starts_with(&half));
    }

    #[test]
    fn not_a_zip() {
        for bytes in [&b""[..], b"PK", b"hello there, this is only text", &[0xD0, 0xCF, 0x11, 0xE0, 1, 2]] {
            assert!(matches!(Zip::open(bytes), Err(Trouble::Damaged)));
        }
    }
}
