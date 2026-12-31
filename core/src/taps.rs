//! Reads two numbers from the copy of the Bongo Cat statistics that Steam keeps on this computer.
//! Every other statistic is ignored.

use serde::Serialize;
use std::collections::HashMap;

pub const GAME: u32 = 3419430;
const TOTAL: &str = "BongoTap";
const SPENT: &str = "BongoMinus";

/// The game shows `total - spent` as the taps left to open chests.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Taps {
    pub total: u32,
    pub spent: u32,
}

enum Value {
    Group(HashMap<String, Value>),
    Text(String),
    Number(i32),
    Other,
}

/// Steam's binary KeyValues: a type, a name that ends in zero, and the value.
struct Reader<'a>(&'a [u8]);

/// Real files have fewer than ten levels.
const MAX_DEPTH: u8 = 32;

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        Some(taken)
    }

    fn text(&mut self) -> Option<String> {
        let length = self.0.iter().position(|&byte| byte == 0)?;
        let text = String::from_utf8_lossy(self.take(length)?).into_owned();
        self.take(1)?;
        Some(text)
    }

    fn group(&mut self, depth: u8) -> Option<HashMap<String, Value>> {
        let mut group = HashMap::new();
        while !self.0.is_empty() {
            let kind = self.take(1)?[0];
            if kind == 8 {
                break;
            }
            let name = self.text()?;
            let value = match kind {
                0 if depth < MAX_DEPTH => Value::Group(self.group(depth + 1)?),
                1 => Value::Text(self.text()?),
                2 => Value::Number(i32::from_le_bytes(self.take(4)?.try_into().ok()?)),
                3 | 4 | 6 => self.take(4).map(|_| Value::Other)?,
                7 | 10 => self.take(8).map(|_| Value::Other)?,
                _ => return None,
            };
            group.insert(name, value);
        }
        Some(group)
    }
}

fn read(file: &[u8]) -> Option<HashMap<String, Value>> {
    // The whole file is inside one group.
    match Reader(file).group(0)?.into_values().next()? {
        Value::Group(group) => Some(group),
        _ => None,
    }
}

/// `schema` names each statistic of the game, and `stats` has the values of one Steam account by number.
/// `None` means that Steam or the game changed how they store them.
pub fn parse(schema: &[u8], stats: &[u8]) -> Option<Taps> {
    let schema = read(schema)?;
    let Value::Group(names) = schema.get("stats")? else { return None };
    let stats = read(stats)?;
    let find = |wanted: &str| {
        let is_wanted = |stat: &Value| matches!(stat, Value::Group(stat) if matches!(stat.get("name"), Some(Value::Text(name)) if name == wanted));
        let (id, _) = names.iter().find(|(_, stat)| is_wanted(stat))?;
        match stats.get(id) {
            // Steam leaves out what is still zero.
            None => Some(0),
            Some(Value::Group(stat)) => match stat.get("data")? {
                Value::Number(value) => u32::try_from(*value).ok(),
                _ => None,
            },
            _ => None,
        }
    };
    let taps = Taps { total: find(TOTAL)?, spent: find(SPENT)? };
    (taps.total > 0 && taps.spent <= taps.total).then_some(taps)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(name: &str, content: &[Vec<u8>]) -> Vec<u8> {
        [&[0], name.as_bytes(), &[0], &content.concat(), &[8]].concat()
    }
    fn text(name: &str, value: &str) -> Vec<u8> {
        [&[1], name.as_bytes(), &[0], value.as_bytes(), &[0]].concat()
    }
    fn number(name: &str, value: i32) -> Vec<u8> {
        [&[2], name.as_bytes(), &[0], &value.to_le_bytes()[..]].concat()
    }
    fn schema(names: &[(&str, &str)]) -> Vec<u8> {
        let stats: Vec<_> = names
            .iter()
            .map(|(id, name)| group(id, &[text("type", "1"), text("name", name), group("display", &[text("name", "Shown name")])]))
            .collect();
        let file = group("3419430", &[text("gamename", "Bongo Cat"), group("stats", &stats)]);
        [file, vec![8]].concat()
    }
    fn stats(values: &[(&str, i32)]) -> Vec<u8> {
        let values: Vec<_> = values.iter().map(|(id, value)| group(id, &[number("data", *value)])).collect();
        [group("cache", &[number("crc", 7), values.concat()]), vec![8]].concat()
    }
    const NAMES: [(&str, &str); 3] = [("1", "BongoBeat"), ("2", "BongoTap"), ("7", "BongoMinus")];

    #[test]
    fn reads_total_and_spent_taps() {
        let found = parse(&schema(&NAMES), &stats(&[("1", 5), ("2", 20_910_105), ("7", 20_799_603)]));
        assert_eq!(found, Some(Taps { total: 20_910_105, spent: 20_799_603 }));
        assert_eq!(parse(&schema(&NAMES), &stats(&[("2", 900)])), Some(Taps { total: 900, spent: 0 }));
    }

    #[test]
    fn unknown_or_damaged_files_give_nothing() {
        let (names, values) = (schema(&NAMES), stats(&[("2", 900), ("7", 100)]));
        assert_eq!(parse(&schema(&NAMES[..2]), &values), None, "the game no longer has the statistic");
        assert_eq!(parse(&names, &stats(&[])), None);
        assert_eq!(parse(&names, &stats(&[("2", 100), ("7", 900)])), None);
        assert_eq!(parse(&names, &stats(&[("2", -1)])), None);
        for length in 0..names.len() - 2 {
            let _ = parse(&names[..length], &values);
        }
        assert_eq!(parse(&names, &values[..20]), None);
        assert_eq!(parse(&names, &group("a", &[]).repeat(2)), None);
        assert_eq!(parse(&names, &[0, b'a', 0].repeat(1000)), None, "too deep");
    }
}
