use agent_contract::{ApiError, Command, EntityView, Outcome, Request, Response, ResultData};
use engine_types::{PROTOCOL_VERSION, TICKS_PER_SECOND, Tick, Vec3, WorldSeed};
pub mod ecs;
mod game;
mod physics_api;
use ecs::{Components, Entities};
use game::GameSession;
use game_definition::GameDefinition;
use physics::{ContactEvent, PhysicsWorld};
use world_stream::WorldStream;

pub const MAX_ENTITIES: usize = 4096;
pub const MAX_STEP_TICKS: u32 = 600;

#[derive(Debug, Clone)]
struct World {
    seed: WorldSeed,
    tick: Tick,
    entities: Entities,
    positions: Components<Vec3>,
    velocities: Components<Vec3>,
    physics: PhysicsWorld,
    physics_events: Vec<ContactEvent>,
}

impl World {
    fn advance_tick(&mut self) -> Result<Vec<ContactEvent>, ApiError> {
        let tick = self
            .tick
            .0
            .checked_add(1)
            .ok_or_else(|| error("LIMIT_EXCEEDED", "Tick counter exhausted"))?;
        let ids: Vec<_> = self.physics.bodies().map(|b| b.id).collect();
        for id in &ids {
            let position = *self
                .positions
                .get(*id)
                .ok_or_else(|| error("UNKNOWN_ENTITY", "Physics entity missing"))?;
            let velocity = *self
                .velocities
                .get(*id)
                .ok_or_else(|| error("UNKNOWN_ENTITY", "Physics velocity missing"))?;
            self.physics
                .sync(*id, position, velocity)
                .map_err(physics_error)?;
        }
        let seed = self.seed;
        let events = self
            .physics
            .step(|x, z| world_stream::sample_height(seed, x, z))
            .map_err(physics_error)?;
        for body in self.physics.bodies() {
            self.positions
                .insert(&self.entities, body.id, body.position);
            self.velocities
                .insert(&self.entities, body.id, body.velocity);
        }
        let physics = &self.physics;
        for (id, position) in self
            .positions
            .iter_mut()
            .filter(|(id, _)| !physics.contains(*id))
        {
            let velocity = *self.velocities.get(id).expect("position has velocity");
            *position = position.advance(velocity, 1.0 / f64::from(TICKS_PER_SECOND));
            if !position.is_finite() {
                return Err(error(
                    "INVALID_ARGUMENT",
                    "Simulation produced a non-finite position",
                ));
            }
        }
        self.tick = Tick(tick);
        self.physics_events = events.clone();
        Ok(events)
    }
}

#[derive(Debug, Default)]
pub struct Engine {
    world: Option<World>,
    game: Option<GameSession>,
    terrain: Option<WorldStream>,
    revision: u64,
}

fn error(code: &str, message: &str) -> ApiError {
    ApiError {
        code: code.into(),
        message: message.into(),
    }
}

fn physics_error(message: String) -> ApiError {
    error("PHYSICS_ERROR", &message)
}

impl Engine {
    /// Read-only snapshot for presentation adapters.
    pub fn render_positions(&self) -> Vec<(engine_types::EntityId, Vec3)> {
        self.world.as_ref().map_or_else(Vec::new, |world| {
            world
                .positions
                .iter()
                .map(|(id, position)| (id, *position))
                .collect()
        })
    }

    pub fn execute(&mut self, request: Request) -> Response {
        let result = self.apply(&request);
        Response {
            protocol_version: PROTOCOL_VERSION,
            request_id: request.request_id,
            revision: self.revision.to_string(),
            outcome: match result {
                Ok(data) => Outcome::Ok { data },
                Err(error) => Outcome::Error { error },
            },
        }
    }

    fn apply(&mut self, request: &Request) -> Result<ResultData, ApiError> {
        if request.protocol_version != PROTOCOL_VERSION {
            return Err(error("UNSUPPORTED_VERSION", "Unsupported protocol version"));
        }
        if request.request_id.is_empty() || request.request_id.len() > 128 {
            return Err(error("INVALID_ARGUMENT", "Invalid request ID"));
        }
        let mutating = !matches!(
            request.command,
            Command::DescribeCapabilities
                | Command::InspectWorld
                | Command::ValidateGame { .. }
                | Command::InspectGame
                | Command::GenerateGeometry { .. }
                | Command::InspectTerrain
                | Command::InspectChunk { .. }
                | Command::InspectPhysics
                | Command::Raycast { .. }
                | Command::Overlap { .. }
        );
        let next_revision = if mutating {
            if request.expected_revision.as_deref() != Some(self.revision.to_string().as_str()) {
                return Err(error(
                    "REVISION_CONFLICT",
                    "Expected revision does not match",
                ));
            }
            self.revision
                .checked_add(1)
                .ok_or_else(|| error("LIMIT_EXCEEDED", "Revision exhausted"))?
        } else {
            self.revision
        };
        let result = match &request.command {
            Command::DescribeCapabilities => ResultData::Capabilities {
                max_entities: MAX_ENTITIES as u32,
                max_step_ticks: MAX_STEP_TICKS,
            },
            Command::CreateWorld { seed } => {
                let seed = seed.parse::<u64>().map_err(|_| {
                    error(
                        "INVALID_ARGUMENT",
                        "Seed must be an unsigned 64-bit decimal",
                    )
                })?;
                self.world = Some(World {
                    seed: WorldSeed(seed),
                    tick: Tick(0),
                    entities: Entities::default(),
                    positions: Components::default(),
                    velocities: Components::default(),
                    physics: PhysicsWorld::default(),
                    physics_events: Vec::new(),
                });
                self.game = None;
                self.terrain = None;
                ResultData::WorldCreated
            }
            Command::SpawnEntity { position } => {
                if !position.is_finite() {
                    return Err(error("INVALID_ARGUMENT", "Position must be finite"));
                }
                let world = self
                    .world
                    .as_mut()
                    .ok_or_else(|| error("NO_WORLD", "Create a world first"))?;
                if world.positions.iter().count() >= MAX_ENTITIES {
                    return Err(error("LIMIT_EXCEEDED", "Entity limit reached"));
                }
                let id = world
                    .entities
                    .spawn()
                    .ok_or_else(|| error("LIMIT_EXCEEDED", "Entity IDs exhausted"))?;
                world.positions.insert(&world.entities, id, *position);
                world
                    .velocities
                    .insert(&world.entities, id, Vec3::default());
                ResultData::EntitySpawned { entity: id }
            }
            Command::SetVelocity { entity, velocity } => {
                if !velocity.is_finite() {
                    return Err(error("INVALID_ARGUMENT", "Velocity must be finite"));
                }
                let world = self
                    .world
                    .as_mut()
                    .ok_or_else(|| error("NO_WORLD", "Create a world first"))?;
                if !world.entities.contains(*entity) {
                    return Err(error("UNKNOWN_ENTITY", "Entity does not exist"));
                }
                world.velocities.insert(&world.entities, *entity, *velocity);
                ResultData::Updated
            }
            Command::Step { ticks } => {
                if *ticks == 0 || *ticks > MAX_STEP_TICKS {
                    return Err(error("LIMIT_EXCEEDED", "Tick count outside allowed range"));
                }
                if self.game.as_ref().is_some_and(|game| game.finished()) {
                    return Err(error("GAME_FINISHED", "Game has ended"));
                }
                let mut world = self
                    .world
                    .clone()
                    .ok_or_else(|| error("NO_WORLD", "Create a world first"))?;
                let mut game = self.game.clone();
                for _ in 0..*ticks {
                    if let Some(game) = game.as_mut() {
                        game.tick(&mut world)?;
                    }
                    let events = world.advance_tick()?;
                    if let Some(game) = game.as_mut()
                        && !game.finished()
                    {
                        game.physics_events(&mut world, &events)?;
                    }
                    if game.as_ref().is_some_and(|game| game.finished()) {
                        break;
                    }
                }
                let tick = world.tick.0;
                self.world = Some(world);
                self.game = game;
                ResultData::Stepped {
                    tick: tick.to_string(),
                }
            }
            Command::InspectWorld => {
                let world = self
                    .world
                    .as_ref()
                    .ok_or_else(|| error("NO_WORLD", "Create a world first"))?;
                let entities = world
                    .positions
                    .iter()
                    .map(|(id, position)| EntityView {
                        id,
                        position: *position,
                        velocity: *world.velocities.get(id).expect("position has velocity"),
                    })
                    .collect();
                ResultData::World {
                    seed: world.seed.0.to_string(),
                    tick: world.tick.0.to_string(),
                    entities,
                }
            }
            Command::ValidateGame { definition } => {
                validate_game(definition)?;
                ResultData::GameValidated
            }
            Command::CreateGame { definition } => {
                validate_game(definition)?;
                let (world, game) = GameSession::start((**definition).clone())?;
                self.world = Some(world);
                self.game = Some(game);
                self.terrain = None;
                ResultData::GameCreated
            }
            Command::GameInput { action, target } => {
                let mut world = self
                    .world
                    .clone()
                    .ok_or_else(|| error("NO_GAME", "Create a game first"))?;
                let mut game = self
                    .game
                    .clone()
                    .ok_or_else(|| error("NO_GAME", "Create a game first"))?;
                game.input(&mut world, action, *target)?;
                let events = world.advance_tick()?;
                if !game.finished() {
                    game.physics_events(&mut world, &events)?;
                }
                self.world = Some(world);
                self.game = Some(game);
                ResultData::InputApplied
            }
            Command::InspectGame => {
                let game = self
                    .game
                    .as_ref()
                    .ok_or_else(|| error("NO_GAME", "Create a game first"))?;
                ResultData::Game { state: game.view() }
            }
            Command::GenerateGeometry { shape } => {
                let mesh = geometry::generate(shape).map_err(|e| error("INVALID_ARGUMENT", &e))?;
                ResultData::Geometry {
                    mesh: Box::new(mesh),
                }
            }
            Command::ConfigureTerrain {
                seed,
                generator_version,
                max_bytes,
                max_chunks,
            } => {
                let seed = seed
                    .parse::<u64>()
                    .map_err(|_| error("INVALID_ARGUMENT", "Invalid terrain seed"))?;
                let stream = WorldStream::new(
                    WorldSeed(seed),
                    *generator_version,
                    *max_bytes as usize,
                    *max_chunks as usize,
                )
                .map_err(|e| error("INVALID_ARGUMENT", &e))?;
                self.terrain = Some(stream);
                ResultData::TerrainConfigured
            }
            Command::LoadChunk { coord, lod } => {
                let stream = self
                    .terrain
                    .as_mut()
                    .ok_or_else(|| error("NO_TERRAIN", "Configure terrain first"))?;
                let chunk = stream
                    .load(*coord, *lod)
                    .map_err(|e| error("TERRAIN_ERROR", &e))?;
                ResultData::ChunkLoaded { chunk }
            }
            Command::UnloadChunk { coord } => {
                let stream = self
                    .terrain
                    .as_mut()
                    .ok_or_else(|| error("NO_TERRAIN", "Configure terrain first"))?;
                if coord.x.abs_diff(0) > world_stream::MAX_CHUNK_COORD as u32
                    || coord.z.abs_diff(0) > world_stream::MAX_CHUNK_COORD as u32
                {
                    return Err(error("INVALID_ARGUMENT", "Invalid chunk coordinates"));
                }
                ResultData::ChunkUnloaded {
                    removed: stream.unload(*coord),
                }
            }
            Command::InspectTerrain => {
                let stream = self
                    .terrain
                    .as_ref()
                    .ok_or_else(|| error("NO_TERRAIN", "Configure terrain first"))?;
                let (bytes, chunks) = stream.inspect();
                ResultData::Terrain { bytes, chunks }
            }
            Command::InspectChunk { coord } => {
                let stream = self
                    .terrain
                    .as_ref()
                    .ok_or_else(|| error("NO_TERRAIN", "Configure terrain first"))?;
                let mesh = stream
                    .mesh(*coord)
                    .ok_or_else(|| error("UNKNOWN_CHUNK", "Chunk is not loaded"))?;
                ResultData::Chunk {
                    mesh: Box::new(mesh.clone()),
                }
            }
            Command::ConfigurePhysics { .. }
            | Command::SetBody { .. }
            | Command::RemoveBody { .. }
            | Command::ApplyImpulse { .. }
            | Command::CharacterInput { .. }
            | Command::VehicleInput { .. }
            | Command::InspectPhysics
            | Command::Raycast { .. }
            | Command::Overlap { .. } => self.physics_command(&request.command)?,
        };
        self.revision = next_revision;
        Ok(result)
    }
}

fn validate_game(definition: &GameDefinition) -> Result<(), ApiError> {
    definition
        .validate()
        .map_err(|e| error("INVALID_DEFINITION", &format!("{}: {}", e.path, e.message)))
}
