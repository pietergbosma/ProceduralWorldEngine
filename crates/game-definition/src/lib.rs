use engine_types::{GENERATOR_VERSION, Vec3, WorldSeed};
use physics::BodySpec;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_ENTITIES: usize = 4096;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GameDefinition {
    pub schema_version: u32,
    pub generator_version: u32,
    pub id: String,
    pub seed: String,
    #[serde(default)]
    pub physics_terrain: bool,
    pub initial_scene: String,
    pub scenes: BTreeMap<String, Scene>,
    pub prefabs: BTreeMap<String, Prefab>,
    pub input_actions: Vec<String>,
    pub events: Vec<String>,
    pub counters: BTreeMap<String, i64>,
    pub rules: Vec<Rule>,
    pub objectives: Vec<Objective>,
    pub win: Vec<Condition>,
    pub lose: Vec<Condition>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub entities: Vec<Instance>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instance {
    pub prefab: String,
    pub position: Vec3,
    #[serde(default)]
    pub properties: BTreeMap<String, Property>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prefab {
    pub components: Vec<Component>,
    #[serde(default)]
    pub properties: BTreeMap<String, Property>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Component {
    Velocity { value: Vec3 },
    Interactable,
    RigidBody { spec: BodySpec },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Property {
    Bool(bool),
    Number(f64),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    Input { action: String },
    Interact { prefab: String },
    Named { event: String },
    SceneEntered { scene: String },
    Tick,
    Collision { a: String, b: String },
    Trigger { sensor: String, other: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub on: Event,
    #[serde(default)]
    pub when: Vec<Condition>,
    pub actions: Vec<Action>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    AddCounter {
        counter: String,
        amount: i64,
    },
    EmitEvent {
        event: String,
    },
    LoadScene {
        scene: String,
    },
    CollectTarget {
        counter: String,
        amount: i64,
        collector_prefab: String,
        range: f64,
    },
    SetPrefabVelocity {
        prefab: String,
        velocity: Vec3,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Condition {
    CounterAtLeast { counter: String, value: i64 },
    CounterAtMost { counter: String, value: i64 },
}

impl Condition {
    pub fn matches(&self, counters: &BTreeMap<String, i64>) -> bool {
        match self {
            Self::CounterAtLeast { counter, value } => {
                counters.get(counter).is_some_and(|n| n >= value)
            }
            Self::CounterAtMost { counter, value } => {
                counters.get(counter).is_some_and(|n| n <= value)
            }
        }
    }

    fn counter(&self) -> &str {
        match self {
            Self::CounterAtLeast { counter, .. } | Self::CounterAtMost { counter, .. } => counter,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Objective {
    pub id: String,
    pub condition: Condition,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DefinitionError {
    pub path: String,
    pub message: String,
}

fn fail(path: impl Into<String>, message: impl Into<String>) -> DefinitionError {
    DefinitionError {
        path: path.into(),
        message: message.into(),
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

fn check_ids<'a>(ids: impl Iterator<Item = &'a str>, path: &str) -> Result<(), DefinitionError> {
    let mut seen = BTreeSet::new();
    for id in ids {
        if !valid_id(id) || !seen.insert(id) {
            return Err(fail(path, format!("Invalid or duplicate ID: {id}")));
        }
    }
    Ok(())
}

fn check_properties(props: &BTreeMap<String, Property>, path: &str) -> Result<(), DefinitionError> {
    if props.len() > 32 {
        return Err(fail(path, "At most 32 properties allowed"));
    }
    check_ids(props.keys().map(String::as_str), path)?;
    for value in props.values() {
        match value {
            Property::Number(n) if !n.is_finite() => {
                return Err(fail(path, "Number must be finite"));
            }
            Property::Text(s) if s.len() > 256 => return Err(fail(path, "Text exceeds 256 bytes")),
            _ => {}
        }
    }
    Ok(())
}

impl GameDefinition {
    pub fn world_seed(&self) -> Result<WorldSeed, DefinitionError> {
        if self.seed.is_empty() || !self.seed.bytes().all(|c| c.is_ascii_digit()) {
            return Err(fail("seed", "Expected unsigned decimal string"));
        }
        self.seed
            .parse::<u64>()
            .map(WorldSeed)
            .map_err(|_| fail("seed", "Seed exceeds u64"))
    }

    pub fn validate(&self) -> Result<(), DefinitionError> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(fail("schemaVersion", "Unsupported schema version"));
        }
        if self.generator_version != GENERATOR_VERSION {
            return Err(fail("generatorVersion", "Unsupported generator version"));
        }
        self.world_seed()?;
        if !valid_id(&self.id) {
            return Err(fail("id", "Invalid game ID"));
        }
        if self.scenes.is_empty()
            || self.scenes.len() > 64
            || self.prefabs.len() > 256
            || self.input_actions.len() > 64
            || self.events.len() > 128
            || self.counters.len() > 128
            || self.rules.len() > 256
            || self.objectives.len() > 128
            || self.win.len() > 128
            || self.lose.len() > 128
        {
            return Err(fail("$", "Definition exceeds collection limits"));
        }
        check_ids(self.scenes.keys().map(String::as_str), "scenes")?;
        check_ids(self.prefabs.keys().map(String::as_str), "prefabs")?;
        check_ids(
            self.input_actions.iter().map(String::as_str),
            "inputActions",
        )?;
        check_ids(self.events.iter().map(String::as_str), "events")?;
        check_ids(self.counters.keys().map(String::as_str), "counters")?;
        check_ids(self.objectives.iter().map(|o| o.id.as_str()), "objectives")?;
        if !self.scenes.contains_key(&self.initial_scene) {
            return Err(fail("initialScene", "Unknown scene"));
        }
        for (id, prefab) in &self.prefabs {
            let path = format!("prefabs.{id}");
            check_properties(&prefab.properties, &path)?;
            let mut velocity = false;
            let mut interactable = false;
            let mut rigid_body = false;
            for component in &prefab.components {
                match component {
                    Component::Velocity { value } => {
                        if velocity || !value.is_finite() {
                            return Err(fail(&path, "Duplicate or invalid velocity"));
                        }
                        velocity = true;
                    }
                    Component::Interactable => {
                        if interactable {
                            return Err(fail(&path, "Duplicate interactable"));
                        }
                        interactable = true;
                    }
                    Component::RigidBody { spec } => {
                        if rigid_body {
                            return Err(fail(&path, "Duplicate rigid body"));
                        }
                        spec.validate().map_err(|e| fail(&path, e))?;
                        rigid_body = true;
                    }
                }
            }
        }
        for (id, scene) in &self.scenes {
            let path = format!("scenes.{id}");
            if scene.entities.len() > MAX_ENTITIES {
                return Err(fail(&path, "Entity limit exceeded"));
            }
            let body_count = scene
                .entities
                .iter()
                .filter(|instance| {
                    self.prefabs.get(&instance.prefab).is_some_and(|p| {
                        p.components
                            .iter()
                            .any(|c| matches!(c, Component::RigidBody { .. }))
                    })
                })
                .count();
            if body_count > physics::MAX_BODIES {
                return Err(fail(&path, "Physics body limit exceeded"));
            }
            for (index, entity) in scene.entities.iter().enumerate() {
                let path = format!("{path}.entities.{index}");
                if !self.prefabs.contains_key(&entity.prefab) {
                    return Err(fail(&path, "Unknown prefab"));
                }
                if !entity.position.is_finite() {
                    return Err(fail(&path, "Position must be finite"));
                }
                check_properties(&entity.properties, &path)?;
            }
        }
        let condition = |c: &Condition, path: &str| {
            if self.counters.contains_key(c.counter()) {
                Ok(())
            } else {
                Err(fail(path, "Unknown counter"))
            }
        };
        for (i, rule) in self.rules.iter().enumerate() {
            let path = format!("rules.{i}");
            let known = match &rule.on {
                Event::Input { action } => self.input_actions.contains(action),
                Event::Interact { prefab } => self.prefabs.get(prefab).is_some_and(|p| {
                    p.components
                        .iter()
                        .any(|c| matches!(c, Component::Interactable))
                }),
                Event::Named { event } => self.events.contains(event),
                Event::SceneEntered { scene } => self.scenes.contains_key(scene),
                Event::Tick => true,
                Event::Collision { a, b } => {
                    self.prefabs.contains_key(a) && self.prefabs.contains_key(b) && a <= b
                }
                Event::Trigger { sensor, other } => {
                    self.prefabs.contains_key(sensor) && self.prefabs.contains_key(other)
                }
            };
            if !known {
                return Err(fail(&path, "Unknown or incompatible event reference"));
            }
            if rule.when.len() > 16 || rule.actions.is_empty() || rule.actions.len() > 32 {
                return Err(fail(&path, "Invalid rule size"));
            }
            for c in &rule.when {
                condition(c, &path)?;
            }
            for action in &rule.actions {
                let known = match action {
                    Action::AddCounter { counter, .. } => self.counters.contains_key(counter),
                    Action::EmitEvent { event } => self.events.contains(event),
                    Action::LoadScene { scene } => self.scenes.contains_key(scene),
                    Action::CollectTarget {
                        counter,
                        amount,
                        collector_prefab,
                        range,
                    } => {
                        self.counters.contains_key(counter)
                            && *amount > 0
                            && self.prefabs.contains_key(collector_prefab)
                            && range.is_finite()
                            && *range > 0.0
                            && *range <= 1000.0
                    }
                    Action::SetPrefabVelocity { prefab, velocity } => {
                        self.prefabs.contains_key(prefab)
                            && velocity.is_finite()
                            && velocity.x.abs() <= 1000.0
                            && velocity.y.abs() <= 1000.0
                            && velocity.z.abs() <= 1000.0
                    }
                };
                if !known {
                    return Err(fail(&path, "Unknown action reference"));
                }
            }
        }
        for c in self
            .objectives
            .iter()
            .map(|o| &o.condition)
            .chain(&self.win)
            .chain(&self.lose)
        {
            condition(c, "objectives/win/lose")?;
        }
        Ok(())
    }
}

/// Version dispatch is the migration boundary. No versions precede v1 yet.
pub fn parse_definition(json: &str) -> Result<GameDefinition, DefinitionError> {
    let raw: serde_json::Value =
        serde_json::from_str(json).map_err(|e| fail("$", e.to_string()))?;
    let version = raw
        .get("schemaVersion")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| fail("schemaVersion", "Missing schema version"))?;
    match version {
        1 => {
            let definition: GameDefinition =
                serde_json::from_value(raw).map_err(|e| fail("$", e.to_string()))?;
            definition.validate()?;
            Ok(definition)
        }
        _ => Err(fail(
            "schemaVersion",
            "No migration available for this version",
        )),
    }
}
