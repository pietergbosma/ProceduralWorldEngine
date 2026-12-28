use agent_contract::{Command, Outcome, Request, ResultData};
use engine_core::Engine;
use engine_types::{EntityId, PROTOCOL_VERSION};
use game_definition::parse_definition;

fn main() {
    let definition = parse_definition(include_str!("../../../tests/fixtures/collect-five.json"))
        .expect("valid example definition");
    let mut engine = Engine::default();
    let mut revision = 0u64;
    let mut send = |command: Command, mutate: bool| {
        let response = engine.execute(Request {
            protocol_version: PROTOCOL_VERSION,
            request_id: format!("example-{revision}"),
            expected_revision: mutate.then(|| revision.to_string()),
            command,
        });
        revision = response.revision.parse().expect("revision");
        match response.outcome {
            Outcome::Ok { data } => data,
            Outcome::Error { error } => panic!("{}: {}", error.code, error.message),
        }
    };
    send(
        Command::CreateGame {
            definition: Box::new(definition),
        },
        true,
    );
    if std::env::args().any(|arg| arg == "--lose") {
        send(Command::Step { ticks: 20 }, true);
    } else {
        let targets: Vec<EntityId> = match send(Command::InspectGame, false) {
            ResultData::Game { state } => state
                .entities
                .iter()
                .filter(|entity| entity.prefab == "cell")
                .map(|entity| entity.id)
                .collect(),
            _ => panic!("expected game"),
        };
        send(
            Command::GameInput {
                action: "right".into(),
                target: None,
            },
            true,
        );
        for target in targets {
            send(
                Command::GameInput {
                    action: "collect".into(),
                    target: Some(target),
                },
                true,
            );
        }
    }
    if let ResultData::Game { state } = send(Command::InspectGame, false) {
        println!(
            "{}",
            serde_json::to_string_pretty(&state).expect("serialize state")
        );
    }
}
