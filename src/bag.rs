//! What one carries: a bag with places, so many of a thing in each, and numbers to have a thing at hand. Of the kit: it knows
//! names only. What the things are is said by whoever makes them (`world/carry.rs`), how it looks by the page (`ui/desktop/bag.rs`).

use serde::{Deserialize, Deserializer, Serialize};

pub const PLACES: usize = 12;
pub const NUMBERS: usize = 9;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stack {
    pub what: String,
    pub many: u32,
}

/// Saved with the settings, as it is.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Bag {
    pub places: [Option<Stack>; PLACES],
    /// 1 to 9: what comes into the hand with it.
    pub numbers: [Option<String>; NUMBERS],
}

impl Bag {
    pub fn holds(&self, what: &str) -> bool {
        self.places.iter().flatten().any(|s| s.what == what)
    }

    pub fn names(&self) -> Vec<String> {
        self.places.iter().flatten().map(|s| s.what.clone()).collect()
    }

    pub fn many(&self) -> usize {
        self.places.iter().flatten().count()
    }

    /// One more of it: to the others of its kind, or in the first free place, with the first free number. `false`: it is full.
    pub fn put(&mut self, what: &str) -> bool {
        if let Some(stack) = self.places.iter_mut().flatten().find(|s| s.what == what) {
            stack.many = stack.many.saturating_add(1);
            return true;
        }
        let Some(place) = self.places.iter_mut().find(|p| p.is_none()) else { return false };
        *place = Some(Stack { what: what.into(), many: 1 });
        if let Some(number) = self.numbers.iter_mut().find(|n| n.is_none()) {
            *number = Some(what.into());
        }
        true
    }

    /// All of it. Its place and its number are free then; nothing else moves.
    pub fn drop(&mut self, what: &str) {
        self.places.iter_mut().filter(|p| p.as_ref().is_some_and(|s| s.what == what)).for_each(|p| *p = None);
        self.numbers.iter_mut().filter(|n| n.as_deref() == Some(what)).for_each(|n| *n = None);
    }

    /// The bag as the world says it is: one of each of these, and nothing else.
    pub fn follow(&mut self, carried: &[String]) {
        for gone in self.names().iter().filter(|n| !carried.contains(n)) {
            self.drop(gone);
        }
        for new in carried {
            if !self.holds(new) {
                self.put(new);
            }
        }
    }

    pub fn number_of(&self, what: &str) -> Option<usize> {
        self.numbers.iter().position(|n| n.as_deref() == Some(what))
    }

    /// This number brings that thing from now on. What had the number takes the one the thing had, if it had one; asked again,
    /// the number is free.
    pub fn number(&mut self, n: usize, what: &str) {
        if n >= NUMBERS || !self.holds(what) {
            return;
        }
        let had = self.number_of(what);
        if had == Some(n) {
            self.numbers[n] = None;
            return;
        }
        let other = self.numbers[n].replace(what.into());
        if let Some(had) = had {
            self.numbers[had] = other;
        }
    }

    /// Nothing twice, no empty stacks, no number for what is not there, whoever wrote the file.
    fn within(mut self) -> Self {
        let mut seen: Vec<String> = vec![];
        for place in &mut self.places {
            if place.as_ref().is_some_and(|s| s.many == 0 || s.what.is_empty() || seen.contains(&s.what)) {
                *place = None;
            }
            seen.extend(place.as_ref().map(|s| s.what.clone()));
        }
        let mut numbered: Vec<String> = vec![];
        for number in &mut self.numbers {
            if number.as_ref().is_some_and(|n| !seen.contains(n) || numbered.contains(n)) {
                *number = None;
            }
            numbered.extend(number.clone());
        }
        self
    }
}

/// A bag that cannot be read is an empty one, and costs no other setting.
pub fn read<'de, D: Deserializer<'de>>(from: D) -> Result<Bag, D::Error> {
    let said = serde_json::Value::deserialize(from)?;
    Ok(serde_json::from_value::<Bag>(said).unwrap_or_default().within())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn what_is_new_takes_the_next_place_and_number_and_nothing_else_moves() {
        let mut bag = Bag::default();
        bag.follow(&all(&["Sword", "Axe", "Hammer"]));
        assert_eq!(["Sword", "Axe", "Hammer"].map(|n| bag.number_of(n)), [Some(0), Some(1), Some(2)]);
        bag.follow(&all(&["Hammer", "Sword"]));
        assert_eq!((bag.places[1].is_none(), bag.number_of("Hammer"), bag.many()), (true, Some(2), 2));
        bag.follow(&all(&["Hammer", "Sword", "Lamp"]));
        assert_eq!((bag.places[1].as_ref().unwrap().what.as_str(), bag.number_of("Lamp")), ("Lamp", Some(1)));
    }

    #[test]
    fn a_number_changes_hands_and_can_be_taken_away() {
        let mut bag = Bag::default();
        bag.follow(&all(&["Sword", "Axe"]));
        bag.number(0, "Axe");
        assert_eq!((bag.number_of("Axe"), bag.number_of("Sword")), (Some(0), Some(1)));
        bag.number(0, "Axe");
        assert_eq!((bag.number_of("Axe"), bag.number_of("Sword")), (None, Some(1)));
        bag.number(8, "Axe");
        bag.number(9, "Axe");
        bag.number(3, "Crown");
        assert_eq!((bag.number_of("Axe"), bag.numbers[3].clone()), (Some(8), None));
    }

    #[test]
    fn a_full_bag_takes_nothing_new_but_more_of_the_same() {
        let mut bag = Bag::default();
        (0..PLACES).for_each(|i| assert!(bag.put(&format!("{i}"))));
        assert!(!bag.put("one more") && bag.put("3"));
        assert_eq!((bag.many(), bag.places[3].as_ref().unwrap().many), (PLACES, 2));
    }

    #[test]
    fn it_comes_back_as_it_was_and_a_spoilt_one_is_mended() {
        #[derive(Deserialize)]
        struct File(#[serde(deserialize_with = "read")] Bag);
        let mut bag = Bag::default();
        bag.follow(&all(&["Sword", "Axe"]));
        let text = serde_json::to_string(&bag).unwrap();
        assert_eq!(serde_json::from_str::<File>(&text).unwrap().0, bag);
        for spoilt in ["7", "{\"places\": 3}", "[]", "{\"places\": [null]}"] {
            assert_eq!(serde_json::from_str::<File>(spoilt).unwrap().0, Bag::default(), "{spoilt}");
        }
        let twice = text.replace("Axe", "Sword");
        let mended = serde_json::from_str::<File>(&twice).unwrap().0;
        assert_eq!((mended.many(), mended.numbers.iter().flatten().count()), (1, 1));
    }
}
