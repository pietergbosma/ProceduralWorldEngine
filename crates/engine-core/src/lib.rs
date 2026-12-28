use agent_contract::{ApiError, Command, EntityView, Outcome, Request, Response, ResultData};
use engine_types::{PROTOCOL_VERSION, TICKS_PER_SECOND, Tick, Vec3, WorldSeed};
pub mod ecs;
mod game;
use ecs::{Components, Entities};
use game::GameSession;
use game_definition::GameDefinition;

pub const MAX_ENTITIES: usize = 4096;
pub const MAX_STEP_TICKS: u32 = 600;

#[derive(Debug, Clone)]
struct World {
    seed: WorldSeed,
    tick: Tick,
    entities: Entities,
    positions: Components<Vec3>,
    velocities: Components<Vec3>,
}

impl World {
    fn advance_tick(&mut self) -> Result<(), ApiError> {
        let tick = self
            .tick
            .0
            .checked_add(1)
            .ok_or_else(|| error("LIMIT_EXCEEDED", "Tick counter exhausted"))?;
        for (id, position) in self.positions.iter_mut() {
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
        Ok(())
    }
}

#[derive(Debug, Default)]
pub struct Engine {
    world: Option<World>,
    game: Option<GameSession>,
    revision: u64,
}

fn error(code: &str, message: &str) -> ApiError {
    ApiError {
        code: code.into(),
        message: message.into(),
    }
}

impl Engine {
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
                });
                self.game = None;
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
                    world.advance_tick()?;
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
                world.advance_tick()?;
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
