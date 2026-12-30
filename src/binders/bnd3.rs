//! General purpose container used before Dark Souls 2 (2014)

use super::{BinderFlags, EntryFlags};
use crate::binary::{IO, BinaryReader, BinaryWriter, misc::VariableUInt};
use crate::binders::{Binder, BinderEntry};
use crate::errors::{BinaryReaderError, BinaryWriterError};

#[derive(Debug, Clone)]
pub struct BND3Header {
    pub signature: [u8; 8], // version/timestamp as ascii

    pub flags: BinderFlags, // u8
    pub bit_big_endian: bool,
    pub big_endian: bool,

    pub entry_count: i32,
    pub entry_headers_end: i32,

    pub unk2: u32, // 0, or 0x80000000 in some DeS files
}

impl IO for BND3Header {
    fn from_reader(reader: &mut BinaryReader) -> Result<Self, BinaryReaderError> {
        reader.assert_bytes(b"BND3")?;

        let signature = reader.read_bytes(8)?
            .try_into()
            .unwrap();

        let raw_flags = reader.read_u8()?;
        let big_endian = reader.read_boolean()?;
        let bit_big_endian = reader.read_boolean()?;
        reader.assert(b'\0')?;

        let flags = BinderFlags::from_byte(raw_flags, bit_big_endian);
        reader.big_endian = big_endian || flags.contains(BinderFlags::IS_BIG_ENDIAN);

        let entry_count = reader.read_i32()?;
        let entry_headers_end = reader.read_i32()?;

        let unk2 = reader.read_u32()?;
        if unk2 != 0 && unk2 != 0x8000_0000 {
            return Err(BinaryReaderError::invalid_data("Unexpected BND3 value at 0x18."));
        }
        reader.assert_bytes(b"\0\0\0\0")?;

        Ok(Self {
            signature,
            flags,
            bit_big_endian,
            big_endian,
            entry_count,
            entry_headers_end,
            unk2,
        })
    }

    fn to_writer(&mut self, writer: &mut BinaryWriter) -> Result<(), BinaryWriterError> {
        writer.big_endian = self.big_endian || self.flags.contains(BinderFlags::IS_BIG_ENDIAN);

        writer.write_bytes(b"BND3")?;
        writer.write_bytes(&self.signature)?;

        writer.write_u8(self.flags.to_byte(self.bit_big_endian))?;
        writer.write_boolean(self.big_endian)?;
        writer.write_boolean(self.bit_big_endian)?;
        writer.pad(1)?;

        writer.write_i32(self.entry_count)?;
        writer.reserve::<u32>("HeadersEnd".to_string())?;

        writer.write_u32(self.unk2)?;
        writer.pad(4)?;

        Ok(())
    }
}


#[derive(Debug, Clone)]
pub struct BND3EntryHeader {
    pub flags: EntryFlags,

    pub compressed_size: u32,
    pub uncompressed_size: Option<u32>,

    pub data_offset: VariableUInt, // u64 when LONG_OFFSETS else u32

    pub entry_id: Option<i32>, // optional; -1 when not given.
    pub name_offset: Option<u32>, // offset to shift-jis encoded entry name
}

impl BND3EntryHeader {
    pub fn from_reader(reader: &mut BinaryReader, bndflags: BinderFlags, bit_big_endian: bool) -> Result<Self, BinaryReaderError> {
        let flags = EntryFlags::from_byte(reader.read_u8()?, bit_big_endian);

        reader.assert_bytes(b"\0\0\0")?;

        let compressed_size = reader.read_u32()?;

        let data_offset = if bndflags.has_long_offsets() {
            VariableUInt::ULong(reader.read_u64()?)
        } else {
            VariableUInt::UInt(reader.read_u32()?)
        };

        let entry_id = if bndflags.has_ids() {
            Some(reader.read_i32()?)
        } else {
            None
        };

        let name_offset = if bndflags.has_names() {
            Some(reader.read_u32()?)
        } else {
            None
        };

        let uncompressed_size = if bndflags.has_compression() {
            Some(reader.read_u32()?)
        } else {
            None
        };

        Ok(Self {
            flags,
            compressed_size,
            data_offset,
            entry_id,
            name_offset,
            uncompressed_size,
        })
    }

    ///Sizes and offsets are reserved here and filled in by `BND3Entry::write_data`.
    pub fn to_writer(&self, writer: &mut BinaryWriter, format: BinderFlags, bit_big_endian: bool, index: usize) -> Result<(), BinaryWriterError> {
        writer.write_u8(self.flags.to_byte(bit_big_endian))?;
        writer.pad(3)?;

        writer.reserve::<u32>(format!("FileCompressedSize{}", index))?;

        if format.has_long_offsets() {
            writer.reserve::<u64>(format!("FileDataOffset{}", index))?;
        } else {
            writer.reserve::<u32>(format!("FileDataOffset{}", index))?;
        }

        if format.has_ids() {
            writer.write_i32(self.entry_id.ok_or(format!("BND3 entry {} requires an ID.", index))?)?;
        }

        if format.has_names() {
            writer.reserve::<u32>(format!("FileNameOffset{}", index))?;
        }

        if format.has_compression() {
            writer.reserve::<u32>(format!("FileUncompressedSize{}", index))?;
        }

        Ok(())
    }
}


#[derive(Debug, Clone)]
pub struct BND3Entry {
    pub header: BND3EntryHeader,
    pub name: Option<String>,
    pub data: Vec<u8>,
}

impl BND3Entry {
    pub fn from_reader(reader: &mut BinaryReader, flags: BinderFlags, bit_big_endian: bool) -> Result<Self, BinaryReaderError> {
        let header = BND3EntryHeader::from_reader(reader, flags, bit_big_endian)?;

        let name = match header.name_offset {
            Some(offset) => {
                Some(reader.get_shift_jis(offset as u64)?)
            }
            None => None,
        };

        let data = reader.get_bytes(header.data_offset.as_u64(), header.compressed_size as usize)?;

        Ok(Self { header, name, data })
    }

    fn write_data(&self, writer: &mut BinaryWriter, flags: BinderFlags, index: usize) -> Result<(), BinaryWriterError> {
        let too_large = || BinaryWriterError::invalid_data("BND3 value exceeds its field width.");

        if !self.data.is_empty() {
            writer.pad_align(0x10)?;
        }

        let data_offset = writer.position();
        let compressed_size = u32::try_from(self.data.len()).map_err(|_| too_large())?;

        writer.fill::<u32>(format!("FileCompressedSize{}", index), compressed_size)?;

        if flags.has_compression() {
            // A compressed entry keeps the size it was read with.
            let size = match self.header.uncompressed_size {
                Some(size) if self.header.flags.is_compressed() => size,
                _ => compressed_size,
            };
            writer.fill::<u32>(format!("FileUncompressedSize{}", index), size)?;
        }

        if flags.has_long_offsets() {
            writer.fill::<u64>(format!("FileDataOffset{}", index), data_offset)?;
        } else {
            let offset = u32::try_from(data_offset).map_err(|_| too_large())?;
            writer.fill::<u32>(format!("FileDataOffset{}", index), offset)?;
        }

        writer.write_bytes(&self.data)?;

        Ok(())
    }
}

impl BinderEntry for BND3Entry {
    type Identifier = Option<i32>;

    fn identity(&self) -> &Self::Identifier {
        &self.header.entry_id
    }
}


#[derive(Debug, Clone)]
pub struct BND3 {
    pub header: BND3Header,
    pub entries: Vec<BND3Entry>
}

impl IO for BND3 {
    fn from_reader(reader: &mut BinaryReader) -> Result<Self, BinaryReaderError> {
        let header = BND3Header::from_reader(reader)?;

        if header.entry_count < 0 {
            return Err(BinaryReaderError::invalid_data("Invalid BND3 entry count."));
        }

        let mut entries = Vec::with_capacity((header.entry_count as usize).min(0x10000));

        for _ in 0..header.entry_count {
            entries.push(BND3Entry::from_reader(reader, header.flags, header.bit_big_endian)?);
        }

        Ok(Self { header, entries })
    }

    fn to_writer(&mut self, writer: &mut BinaryWriter) -> Result<(), BinaryWriterError> {
        let flags = self.header.flags;

        self.header.entry_count = i32::try_from(self.entries.len())
            .map_err(|_| BinaryWriterError::invalid_data("Too many BND3 entries."))?;

        self.header.to_writer(writer)?;

        for (index, entry) in self.entries.iter().enumerate() {
            entry.header.to_writer(writer, flags, self.header.bit_big_endian, index)?;
        }

        if flags.has_names() {
            for (index, entry) in self.entries.iter().enumerate() {
                let name = entry.name.as_deref()
                    .ok_or(format!("BND3 entry {} requires a name.", index))?;
                writer.fill::<u32>(format!("FileNameOffset{}", index), writer.position() as u32)?;
                writer.write_shift_jis(name, true)?;
            }
        }

        let headers_end = if self.header.entry_headers_end > 0 {
            writer.position() as u32
        } else {
            0
        };
        writer.fill::<u32>("HeadersEnd", headers_end)?;

        for (index, entry) in self.entries.iter().enumerate() {
            entry.write_data(writer, flags, index)?;
        }

        Ok(())
    }
}

impl Binder for BND3 {
    type Entry = BND3Entry;

    fn entries(&self) -> &Vec<Self::Entry> { &self.entries }
    fn entries_mut(&mut self) -> &mut Vec<Self::Entry> { &mut self.entries }
}


#[cfg(test)]
mod tests {
    use std::path::Path;
    use super::*;

    #[test]
    fn bnd3() {
        let bnd = BND3::from_file(Path::new("tests/ds1/DbgFont_DX9.shaderbnd")).unwrap();
        println!("{:?}", bnd)
    }
}

