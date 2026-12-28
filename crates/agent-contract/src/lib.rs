use engine_types::{EntityId, Vec3};
use game_definition::{GameDefinition, Property};
use geometry::{Mesh, Shape};
use physics::{Body, BodySpec, Collider, ContactEvent, RayHit, VehicleInput};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use world_stream::{ChunkCoord, ChunkInfo};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub protocol_version: u32,
    pub request_id: String,
    pub expected_revision: Option<String>,
    pub command: Command,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    DescribeCapabilities,
    CreateWorld {
        seed: String,
    },
    SpawnEntity {
        position: Vec3,
    },
    SetVelocity {
        entity: EntityId,
        velocity: Vec3,
    },
    Step {
        ticks: u32,
    },
    InspectWorld,
    ValidateGame {
        definition: Box<GameDefinition>,
    },
    CreateGame {
        definition: Box<GameDefinition>,
    },
    GameInput {
        action: String,
        target: Option<EntityId>,
    },
    InspectGame,
    GenerateGeometry {
        shape: Shape,
    },
    ConfigureTerrain {
        seed: String,
        generator_version: u32,
        max_bytes: u32,
        max_chunks: u32,
    },
    LoadChunk {
        coord: ChunkCoord,
        lod: u8,
    },
    UnloadChunk {
        coord: ChunkCoord,
    },
    InspectTerrain,
    InspectChunk {
        coord: ChunkCoord,
    },
    ConfigurePhysics {
        terrain: bool,
    },
    SetBody {
        entity: EntityId,
        spec: BodySpec,
    },
    RemoveBody {
        entity: EntityId,
    },
    ApplyImpulse {
        entity: EntityId,
        impulse: Vec3,
    },
    CharacterInput {
        entity: EntityId,
        movement: Vec3,
    },
    VehicleInput {
        entity: EntityId,
        input: VehicleInput,
    },
    InspectPhysics,
    Raycast {
        origin: Vec3,
        direction: Vec3,
        max_distance: f64,
    },
    Overlap {
        collider: Collider,
        position: Vec3,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityView {
    pub id: EntityId,
    pub position: Vec3,
    pub velocity: Vec3,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ResultData {
    Capabilities {
        max_entities: u32,
        max_step_ticks: u32,
    },
    WorldCreated,
    EntitySpawned {
        entity: EntityId,
    },
    Updated,
    Stepped {
        tick: String,
    },
    World {
        seed: String,
        tick: String,
        entities: Vec<EntityView>,
    },
    GameValidated,
    GameCreated,
    InputApplied,
    Game {
        state: GameView,
    },
    Geometry {
        mesh: Box<Mesh>,
    },
    TerrainConfigured,
    ChunkLoaded {
        chunk: ChunkInfo,
    },
    ChunkUnloaded {
        removed: bool,
    },
    Terrain {
        bytes: usize,
        chunks: Vec<ChunkInfo>,
    },
    Chunk {
        mesh: Box<Mesh>,
    },
    PhysicsUpdated,
    Physics {
        terrain: bool,
        bodies: Vec<Body>,
        events: Vec<ContactEvent>,
    },
    Raycast {
        hit: Option<RayHit>,
    },
    Overlap {
        entities: Vec<EntityId>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameView {
    pub scene: String,
    pub status: String,
    pub counters: BTreeMap<String, i64>,
    pub objectives: BTreeMap<String, bool>,
    pub entities: Vec<GameEntityView>,
    pub events: Vec<game_definition::Event>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameEntityView {
    pub id: EntityId,
    pub prefab: String,
    pub properties: BTreeMap<String, Property>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiError {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Outcome {
    Ok { data: ResultData },
    Error { error: ApiError },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Response {
    pub protocol_version: u32,
    pub request_id: String,
    pub revision: String,
    pub outcome: Outcome,
}
