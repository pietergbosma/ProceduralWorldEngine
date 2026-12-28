use engine_types::{EntityId, Vec3};
use serde::{Deserialize, Serialize};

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
    CreateWorld { seed: String },
    SpawnEntity { position: Vec3 },
    SetVelocity { entity: EntityId, velocity: Vec3 },
    Step { ticks: u32 },
    InspectWorld,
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
