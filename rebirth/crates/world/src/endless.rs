//! DCUO's effects that go on until somebody ends them (`effects.json`, from `tools/effects.py`). The game starts the effect of an
//! ability by itself, from its row, and such a one could then hardly be stopped: these rows come without. The server says what
//! is seen instead, and for how long.
use crate::bake::Bake;
use crate::lists;
use crate::rows::Ability;
use std::collections::HashSet;

pub struct Endless(HashSet<String>);

impl Endless {
    pub fn read(bake: &Bake) -> Result<Self, String> {
        Ok(Self(lists::read(&bake.world, "effects.json")?))
    }

    pub fn is(&self, effect: &[u8]) -> bool {
        let name = String::from_utf8_lossy(effect).to_uppercase();
        self.0.contains(&name) || self.0.contains(&format!("DCFX{name}"))
    }

    /// The row without them, and the one it had.
    pub fn quiet(&self, row: &Ability) -> (Ability, Option<String>) {
        let (mut row, mut had) = (row.clone(), None);
        for effect in [&mut row.effect_2, &mut row.effect] {
            if self.is(effect) {
                had = Some(String::from_utf8_lossy(effect).into_owned());
                effect.clear();
            }
        }
        (row, had)
    }
}
