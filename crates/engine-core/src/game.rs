use crate::{World, error};
use agent_contract::{ApiError, GameEntityView, GameView};
use engine_types::{EntityId, Tick, Vec3};
use game_definition::{Action, Component, Event, GameDefinition, Property};
use physics::{ContactEvent, ContactKind};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MAX_EVENTS: usize = 256;
const MAX_ACTIONS: usize = 1024;

#[derive(Debug, Clone)]
struct InstanceInfo {
    prefab: String,
    properties: BTreeMap<String, Property>,
    interactable: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct GameSession {
    definition: GameDefinition,
    scene: String,
    counters: BTreeMap<String, i64>,
    instances: BTreeMap<EntityId, InstanceInfo>,
    events: Vec<Event>,
    status: &'static str,
}

impl GameSession {
    pub(crate) fn start(definition: GameDefinition) -> Result<(World, Self), ApiError> {
        let seed = definition
            .world_seed()
            .map_err(|e| error("INVALID_DEFINITION", &e.message))?;
        let scene = definition.initial_scene.clone();
        let mut world = World {
            seed,
            tick: Tick(0),
            entities: Default::default(),
            positions: Default::default(),
            velocities: Default::default(),
            physics: Default::default(),
            physics_events: Vec::new(),
        };
        world.physics.terrain = definition.physics_terrain;
        let mut game = Self {
            counters: definition.counters.clone(),
            definition,
            scene: String::new(),
            instances: BTreeMap::new(),
            events: Vec::new(),
            status: "running",
        };
        game.load_scene(&mut world, &scene)?;
        game.dispatch(
            &mut world,
            VecDeque::from([Event::SceneEntered { scene }]),
            None,
            false,
        )?;
        Ok((world, game))
    }

    fn load_scene(&mut self, world: &mut World, scene: &str) -> Result<(), ApiError> {
        let definition = self
            .definition
            .scenes
            .get(scene)
            .ok_or_else(|| error("INVALID_DEFINITION", "Unknown scene"))?;
        let old_ids: Vec<_> = world.positions.iter().map(|(id, _)| id).collect();
        for id in old_ids {
            world.physics.remove(id);
            world.positions.remove(id);
            world.velocities.remove(id);
            world.entities.remove(id);
        }
        self.instances.clear();
        for instance in &definition.entities {
            let prefab = self
                .definition
                .prefabs
                .get(&instance.prefab)
                .ok_or_else(|| error("INVALID_DEFINITION", "Unknown prefab"))?;
            let id = world
                .entities
                .spawn()
                .ok_or_else(|| error("LIMIT_EXCEEDED", "Entity IDs exhausted"))?;
            let mut velocity = Vec3::default();
            let mut interactable = false;
            let mut body = None;
            for component in &prefab.components {
                match component {
                    Component::Velocity { value } => velocity = *value,
                    Component::Interactable => interactable = true,
                    Component::RigidBody { spec } => body = Some(*spec),
                }
            }
            world
                .positions
                .insert(&world.entities, id, instance.position);
            world.velocities.insert(&world.entities, id, velocity);
            if let Some(spec) = body {
                world
                    .physics
                    .attach(id, spec, instance.position, velocity)
                    .map_err(crate::physics_error)?;
            }
            let mut properties = prefab.properties.clone();
            properties.extend(instance.properties.clone());
            self.instances.insert(
                id,
                InstanceInfo {
                    prefab: instance.prefab.clone(),
                    properties,
                    interactable,
                },
            );
        }
        self.scene = scene.into();
        Ok(())
    }

    pub(crate) fn input(
        &mut self,
        world: &mut World,
        action: &str,
        target: Option<EntityId>,
    ) -> Result<(), ApiError> {
        if self.finished() {
            return Err(error("GAME_FINISHED", "Game has ended"));
        }
        if !self.definition.input_actions.iter().any(|a| a == action) {
            return Err(error("INVALID_ARGUMENT", "Unknown input action"));
        }
        let mut queue = VecDeque::from([Event::Input {
            action: action.into(),
        }]);
        if let Some(id) = target {
            let instance = self
                .instances
                .get(&id)
                .filter(|i| i.interactable)
                .ok_or_else(|| {
                    error(
                        "INVALID_ARGUMENT",
                        "Target is not an interactable game entity",
                    )
                })?;
            queue.push_back(Event::Interact {
                prefab: instance.prefab.clone(),
            });
        }
        self.dispatch(world, queue, target, true)
    }

    pub(crate) fn tick(&mut self, world: &mut World) -> Result<(), ApiError> {
        self.dispatch(world, VecDeque::from([Event::Tick]), None, false)
    }

    pub(crate) fn physics_events(
        &mut self,
        world: &mut World,
        contacts: &[ContactEvent],
    ) -> Result<(), ApiError> {
        let mut queue = VecDeque::new();
        for contact in contacts.iter().filter(|c| c.started) {
            let (Some(a), Some(b)) = (
                self.instances.get(&contact.a),
                self.instances.get(&contact.b),
            ) else {
                continue;
            };
            match contact.kind {
                ContactKind::Collision => {
                    let (a, b) = if a.prefab <= b.prefab {
                        (&a.prefab, &b.prefab)
                    } else {
                        (&b.prefab, &a.prefab)
                    };
                    queue.push_back((
                        Event::Collision {
                            a: a.clone(),
                            b: b.clone(),
                        },
                        None,
                    ));
                }
                ContactKind::Trigger => {
                    let (sensor, other) = if world.physics.is_trigger(contact.a) {
                        (contact.a, contact.b)
                    } else {
                        (contact.b, contact.a)
                    };
                    let (sensor_info, other_info) =
                        (&self.instances[&sensor], &self.instances[&other]);
                    queue.push_back((
                        Event::Trigger {
                            sensor: sensor_info.prefab.clone(),
                            other: other_info.prefab.clone(),
                        },
                        Some(sensor),
                    ));
                }
            }
        }
        let mut unique = BTreeSet::new();
        queue.retain(|entry| unique.insert(entry.clone()));
        if queue.is_empty() {
            return Ok(());
        }
        self.dispatch_targeted(world, queue, false, false)
    }

    fn dispatch(
        &mut self,
        world: &mut World,
        queue: VecDeque<Event>,
        target: Option<EntityId>,
        append_tick: bool,
    ) -> Result<(), ApiError> {
        let queue = queue.into_iter().map(|event| (event, target)).collect();
        self.dispatch_targeted(world, queue, append_tick, true)
    }

    fn dispatch_targeted(
        &mut self,
        world: &mut World,
        mut queue: VecDeque<(Event, Option<EntityId>)>,
        append_tick: bool,
        reset: bool,
    ) -> Result<(), ApiError> {
        if reset {
            self.events.clear();
        }
        let mut actions = 0;
        let mut seen: BTreeSet<_> = self
            .events
            .iter()
            .cloned()
            .map(|event| (event, None))
            .collect();
        let mut append_tick = append_tick;
        loop {
            let (event, target) = match queue.pop_front() {
                Some(event) => event,
                None if append_tick => {
                    append_tick = false;
                    (Event::Tick, None)
                }
                None => break,
            };
            if !seen.insert((event.clone(), target)) {
                return Err(error(
                    "DUPLICATE_EVENT",
                    "Duplicate event or event cycle in one tick",
                ));
            }
            if self.events.len() >= MAX_EVENTS {
                return Err(error("LIMIT_EXCEEDED", "Event budget exceeded"));
            }
            self.events.push(event.clone());
            for index in 0..self.definition.rules.len() {
                let rule = &self.definition.rules[index];
                if rule.on != event || !rule.when.iter().all(|c| c.matches(&self.counters)) {
                    continue;
                }
                let rule_actions = rule.actions.clone();
                for action in &rule_actions {
                    actions += 1;
                    if actions > MAX_ACTIONS {
                        return Err(error("LIMIT_EXCEEDED", "Action budget exceeded"));
                    }
                    match action {
                        Action::AddCounter { counter, amount } => {
                            let value = self
                                .counters
                                .get_mut(counter)
                                .ok_or_else(|| error("INVALID_DEFINITION", "Unknown counter"))?;
                            *value = value
                                .checked_add(*amount)
                                .ok_or_else(|| error("LIMIT_EXCEEDED", "Counter overflow"))?;
                        }
                        Action::EmitEvent { event } => queue.push_back((
                            Event::Named {
                                event: event.clone(),
                            },
                            target,
                        )),
                        Action::LoadScene { scene } => {
                            self.load_scene(world, scene)?;
                            queue.push_back((
                                Event::SceneEntered {
                                    scene: scene.clone(),
                                },
                                None,
                            ));
                        }
                        Action::CollectTarget {
                            counter,
                            amount,
                            collector_prefab,
                            range,
                        } => {
                            let id = target.ok_or_else(|| {
                                error("INVALID_ARGUMENT", "Collection requires a target")
                            })?;
                            if !self.instances.get(&id).is_some_and(|i| i.interactable) {
                                return Err(error(
                                    "INVALID_ARGUMENT",
                                    "Target is no longer interactable",
                                ));
                            }
                            let position = *world.positions.get(id).ok_or_else(|| {
                                error("UNKNOWN_ENTITY", "Target no longer exists")
                            })?;
                            let nearby = self.instances.iter().any(|(other, info)| {
                                *other != id
                                    && info.prefab == *collector_prefab
                                    && world.positions.get(*other).is_some_and(|p| {
                                        (p.x - position.x)
                                            .hypot(p.y - position.y)
                                            .hypot(p.z - position.z)
                                            <= *range
                                    })
                            });
                            if !nearby {
                                return Err(error("OUT_OF_RANGE", "No collector within range"));
                            }
                            let value = self
                                .counters
                                .get_mut(counter)
                                .ok_or_else(|| error("INVALID_DEFINITION", "Unknown counter"))?;
                            *value = value
                                .checked_add(*amount)
                                .ok_or_else(|| error("LIMIT_EXCEEDED", "Counter overflow"))?;
                            self.instances.remove(&id);
                            world.physics.remove(id);
                            world.positions.remove(id);
                            world.velocities.remove(id);
                            world.entities.remove(id);
                        }
                        Action::SetPrefabVelocity { prefab, velocity } => {
                            for (id, info) in &self.instances {
                                if info.prefab == *prefab {
                                    world.velocities.insert(&world.entities, *id, *velocity);
                                }
                            }
                        }
                    }
                }
            }
        }
        self.status = if self
            .definition
            .lose
            .iter()
            .any(|c| c.matches(&self.counters))
        {
            "lost"
        } else if self
            .definition
            .win
            .iter()
            .any(|c| c.matches(&self.counters))
        {
            "won"
        } else {
            "running"
        };
        Ok(())
    }

    pub(crate) fn finished(&self) -> bool {
        self.status != "running"
    }

    pub(crate) fn view(&self) -> GameView {
        GameView {
            scene: self.scene.clone(),
            status: self.status.into(),
            counters: self.counters.clone(),
            objectives: self
                .definition
                .objectives
                .iter()
                .map(|o| (o.id.clone(), o.condition.matches(&self.counters)))
                .collect(),
            entities: self
                .instances
                .iter()
                .map(|(id, i)| GameEntityView {
                    id: *id,
                    prefab: i.prefab.clone(),
                    properties: i.properties.clone(),
                })
                .collect(),
            events: self.events.clone(),
        }
    }
}
