//! Companion format to `PARAM` and `PARAMDEF` that provides friendly names for enumerated value types. Extension: .tdf

use std::fmt::Display;
use crate::{binders::{Binder, BinderEntry}, errors::BinaryReaderError};

use super::paramdef::DefType;

pub struct Paramtdf {
    pub name: String,
    pub deftype: DefType,

    pub entries: Vec<Entry>
}

impl Default for Paramtdf {
    fn default() -> Self {
        Self {
            name: "UNSPECIFIED".to_string(),
            deftype: DefType::S32,
            entries: Vec::new()
        }
    }
}

impl Paramtdf {
    pub fn parse(text: &str) -> Result<Self, BinaryReaderError> {
        let lines: Vec<&str> = text
            .lines()
            .filter(|line| !line.is_empty())
            .collect();

        if lines.len() < 2 {
            return Err("TDF must contain at least a name and type".into());
        }

        let name = lines[0].trim_matches('"').to_string();

        let deftype = lines[1]
            .trim_matches('"')
            .parse::<DefType>()?;

        let mut entries = Vec::with_capacity(lines.len().saturating_sub(2));

        for line in &lines[2..] {
            let elements: Vec<&str> = line.split(',').collect();

            if elements.len() < 2 {
                return Err(format!("Invalid entry: {line}").into());
            }

            let entry_name = elements[0]
                .trim_matches('"')
                .to_string();

            let entry_name = if entry_name.is_empty() { None } else { Some(entry_name) };
            let value_str = elements[1].trim_matches('"');

            let value = match deftype {
                DefType::S8 => Value::S8( value_str.parse()? ),
                DefType::S16 => Value::S16( value_str.parse()? ),
                DefType::S32 => Value::S32( value_str.parse()? ),
                DefType::U8 => Value::U8( value_str.parse()? ),
                DefType::U16 => Value::U16( value_str.parse()? ),
                DefType::U32 => Value::U32( value_str.parse()? ),
                dt => return Err(format!("Invalid deftype for TDF: {dt}").into())
            };

            entries.push(Entry { name: entry_name, value });
        }

        Ok(Self {
            name,
            deftype,
            entries,
        })
    }

    pub fn write(&self) -> String {
        let mut output = String::new();

        output.push_str(&format!("\"{}\"\n", self.name));
        output.push_str(&format!("\"{}\"\n", self.deftype));

        for entry in &self.entries {
            if let Some(name) = &entry.name {
                output.push_str(&format!("\"{}\"", name));
            }

            output.push_str(&format!(",\"{}\"\n", entry.value));
        }

        output
    }
}

impl Display for Paramtdf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?} {}", self.deftype, self.name)
    }
}

impl Binder for Paramtdf {
    type Entry = Entry;
    fn entries(&self) -> &Vec<Self::Entry> { &self.entries }
    fn entries_mut(&mut self) -> &mut Vec<Self::Entry> { &mut self.entries }
}


#[derive(Debug, Clone)]
pub enum Value {
    S8(i8),
    U8(u8),
    S16(i16),
    U16(u16),
    S32(i32),
    U32(u32),
}

impl Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::S8(v) => write!(f, "{v}"),
            Self::U8(v) => write!(f, "{v}"),
            Self::S16(v) => write!(f, "{v}"),
            Self::U16(v) => write!(f, "{v}"),
            Self::S32(v) => write!(f, "{v}"),
            Self::U32(v) => write!(f, "{v}"),
        }
    }
}


pub struct Entry {
    pub name: Option<String>,
    pub value: Value
}

impl Display for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.value)
    }
}

impl BinderEntry for Entry {
    type Identifier = Option<String>;
    fn identity(&self) -> &Self::Identifier { &self.name }
}

