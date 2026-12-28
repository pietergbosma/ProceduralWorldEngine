use crate::{Engine, error, physics_error};
use agent_contract::{ApiError, Command, ResultData};

impl Engine {
    pub(crate) fn physics_command(&mut self, command: &Command) -> Result<ResultData, ApiError> {
        let world = self
            .world
            .as_mut()
            .ok_or_else(|| error("NO_WORLD", "Create a world first"))?;
        Ok(match command {
            Command::ConfigurePhysics { terrain } => {
                world.physics.terrain = *terrain;
                ResultData::PhysicsUpdated
            }
            Command::SetBody { entity, spec } => {
                let position = *world
                    .positions
                    .get(*entity)
                    .ok_or_else(|| error("UNKNOWN_ENTITY", "Entity not found"))?;
                let velocity = *world.velocities.get(*entity).expect("entity has velocity");
                world
                    .physics
                    .attach(*entity, *spec, position, velocity)
                    .map_err(physics_error)?;
                ResultData::PhysicsUpdated
            }
            Command::RemoveBody { entity } => {
                if !world.physics.remove(*entity) {
                    return Err(error("UNKNOWN_BODY", "Body not found"));
                }
                ResultData::PhysicsUpdated
            }
            Command::ApplyImpulse { entity, impulse } => {
                let position = *world
                    .positions
                    .get(*entity)
                    .ok_or_else(|| error("UNKNOWN_ENTITY", "Entity not found"))?;
                let velocity = *world.velocities.get(*entity).expect("entity has velocity");
                let mut physics = world.physics.clone();
                physics
                    .sync(*entity, position, velocity)
                    .map_err(physics_error)?;
                let velocity = physics.impulse(*entity, *impulse).map_err(physics_error)?;
                world.velocities.insert(&world.entities, *entity, velocity);
                world.physics = physics;
                ResultData::PhysicsUpdated
            }
            Command::CharacterInput { entity, movement } => {
                world
                    .physics
                    .character_input(*entity, *movement)
                    .map_err(physics_error)?;
                ResultData::PhysicsUpdated
            }
            Command::VehicleInput { entity, input } => {
                world
                    .physics
                    .vehicle_input(*entity, *input)
                    .map_err(physics_error)?;
                ResultData::PhysicsUpdated
            }
            Command::InspectPhysics => ResultData::Physics {
                terrain: world.physics.terrain,
                bodies: world.physics.bodies().cloned().collect(),
                events: world.physics_events.clone(),
            },
            Command::Raycast {
                origin,
                direction,
                max_distance,
            } => ResultData::Raycast {
                hit: world
                    .physics
                    .raycast(*origin, *direction, *max_distance)
                    .map_err(physics_error)?,
            },
            Command::Overlap { collider, position } => ResultData::Overlap {
                entities: world
                    .physics
                    .overlap(*collider, *position)
                    .map_err(physics_error)?,
            },
            _ => return Err(error("INVALID_ARGUMENT", "Not a physics command")),
        })
    }
}
