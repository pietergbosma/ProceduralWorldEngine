use engine_types::EntityId;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default)]
pub struct Entities {
    generations: Vec<u32>,
    alive: Vec<bool>,
    free: Vec<u32>,
}

impl Entities {
    pub fn spawn(&mut self) -> Option<EntityId> {
        let index = if let Some(index) = self.free.pop() {
            self.alive[index as usize] = true;
            index
        } else {
            let index = u32::try_from(self.generations.len()).ok()?;
            self.generations.push(1);
            self.alive.push(true);
            index
        };
        Some(EntityId {
            index,
            generation: self.generations[index as usize],
        })
    }

    pub fn contains(&self, id: EntityId) -> bool {
        self.alive.get(id.index as usize) == Some(&true)
            && self.generations.get(id.index as usize) == Some(&id.generation)
    }

    pub fn remove(&mut self, id: EntityId) -> bool {
        if !self.contains(id) {
            return false;
        }
        let index = id.index as usize;
        self.alive[index] = false;
        // Retire a slot permanently if its generation is exhausted.
        if let Some(next) = self.generations[index].checked_add(1) {
            self.generations[index] = next;
            self.free.push(id.index);
        }
        true
    }
}

/// Deterministically ordered component storage for the foundation.
#[derive(Debug, Clone)]
pub struct Components<T>(BTreeMap<EntityId, T>);

impl<T> Default for Components<T> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

impl<T> Components<T> {
    pub fn insert(&mut self, entities: &Entities, id: EntityId, value: T) -> bool {
        if !entities.contains(id) {
            return false;
        }
        self.0.insert(id, value);
        true
    }

    pub fn get(&self, id: EntityId) -> Option<&T> {
        self.0.get(&id)
    }

    pub fn iter(&self) -> impl Iterator<Item = (EntityId, &T)> {
        self.0.iter().map(|(id, value)| (*id, value))
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (EntityId, &mut T)> {
        self.0.iter_mut().map(|(id, value)| (*id, value))
    }

    pub fn remove(&mut self, id: EntityId) {
        self.0.remove(&id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_ids_cannot_be_reused() {
        let mut entities = Entities::default();
        let old = entities.spawn().unwrap();
        assert!(entities.remove(old));
        let new = entities.spawn().unwrap();
        assert_eq!(old.index, new.index);
        assert_ne!(old.generation, new.generation);
        assert!(!entities.contains(old));
        assert!(!Components::<u32>::default().insert(&entities, old, 3));
    }
}
