//! Bounds-checked reading, and writing, of MagicaVoxel integers, strings and dicts.

use crate::{Result, VoxError};
use std::collections::HashMap;
use voxel_core::IVec3;

/// A cursor over one chunk. Every read is checked, so a damaged file yields an
/// error instead of a panic or an oversized allocation.
pub struct Cursor<'a> {
    data: &'a [u8],
    chunk: &'static str,
}

impl<'a> Cursor<'a> {
    pub fn new(data: &'a [u8], chunk: &'static str) -> Self {
        Self { data, chunk }
    }

    fn error(&self) -> VoxError {
        VoxError::BadChunk(self.chunk)
    }

    pub fn take(&mut self, len: usize) -> Result<&'a [u8]> {
        if len > self.data.len() {
            return Err(self.error());
        }
        let (head, tail) = self.data.split_at(len);
        self.data = tail;
        Ok(head)
    }

    pub fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        let bytes = self.take(N)?;
        bytes.try_into().map_err(|_| self.error())
    }

    pub fn u32(&mut self) -> Result<u32> {
        self.array().map(u32::from_le_bytes)
    }

    pub fn i32(&mut self) -> Result<i32> {
        self.array().map(i32::from_le_bytes)
    }

    /// A length prefix for items of at least four bytes each.
    pub fn count(&mut self) -> Result<usize> {
        let n = usize::try_from(self.i32()?).map_err(|_| self.error())?;
        if n > self.data.len() / 4 {
            return Err(self.error());
        }
        Ok(n)
    }

    pub fn list<T>(&mut self, mut item: impl FnMut(&mut Self) -> Result<T>) -> Result<Vec<T>> {
        let n = self.count()?;
        (0..n).map(|_| item(self)).collect()
    }

    fn string(&mut self) -> Result<String> {
        let len = usize::try_from(self.i32()?).map_err(|_| self.error())?;
        Ok(String::from_utf8_lossy(self.take(len)?).into_owned())
    }

    pub fn dict(&mut self) -> Result<Dict> {
        let pairs = self.list(|c| Ok((c.string()?, c.string()?)))?;
        Ok(Dict(pairs.into_iter().collect()))
    }
}

pub struct Dict(HashMap<String, String>);

impl Dict {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }

    pub fn get_i32(&self, key: &str) -> Option<i32> {
        self.get(key)?.parse().ok()
    }

    pub fn get_ivec3(&self, key: &str) -> Option<IVec3> {
        let parts: Option<Vec<i32>> = self
            .get(key)?
            .split_whitespace()
            .map(|p| p.parse().ok())
            .collect();
        match parts?[..] {
            [x, y, z] => Some(IVec3::new(x, y, z)),
            _ => None,
        }
    }
}

pub fn write_i32(out: &mut Vec<u8>, value: i32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn write_string(out: &mut Vec<u8>, s: &str) {
    write_i32(out, s.len() as i32);
    out.extend_from_slice(s.as_bytes());
}

pub fn write_dict(out: &mut Vec<u8>, pairs: &[(&str, &str)]) {
    write_i32(out, pairs.len() as i32);
    for (k, v) in pairs {
        write_string(out, k);
        write_string(out, v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_written_dict_reads_back() {
        let mut bytes = Vec::new();
        write_dict(
            &mut bytes,
            &[("_t", "1 -2 3"), ("_r", "4"), ("_bad", "1 2")],
        );

        let dict = Cursor::new(&bytes, "DICT").dict().unwrap();

        assert_eq!(dict.get_ivec3("_t"), Some(IVec3::new(1, -2, 3)));
        assert_eq!(dict.get_i32("_r"), Some(4));
        assert_eq!(dict.get_ivec3("_bad"), None);
        assert_eq!(dict.get("_none"), None);
    }
}
