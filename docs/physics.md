# Physics & World Interaction

De `physics`-crate simuleert lichamen zonder renderer. `engine-core` koppelt
lichamen via generational entity-ID's aan ECS-transforms en snelheden. De
runtime verwerkt physics op vaste ticks van 1/60 seconde en vertaalt beginnende
contacten naar gameplay-events. De Game Definition kan een
`rigid_body`-component per prefab en `physicsTerrain` bevatten.

## Gebruik

De Agent API biedt `configure_physics`, `set_body`, `remove_body`,
`apply_impulse`, `character_input`, `vehicle_input`, `inspect_physics`,
`raycast` en `overlap`. Mutaties vereisen de verwachte revisie. Inspectie
geeft lichamen, instellingen en de laatste contactovergangen terug.
Een statisch lichaam met `trigger: true` genereert trigger-events zonder
fysieke respons. Contactregels kunnen hiermee getypeerde gameplay-acties starten.
Bij een mislukte stap wordt de volledige stap teruggedraaid.

## Grenzen

De kern ondersteunt bollen, as-uitgelijnde dozen en verticale capsules.
Lichamen hebben translationele snelheid en massa. Het voertuig gebruikt een
eenvoudig stuur- en acceleratiemodel. De collider draait niet mee met de yaw.
De heightfield wordt uit de wereldseed bemonsterd bij het middelpunt van het
lichaam. Raycasts en overlapqueries zoeken lichamen, inclusief triggers, en
testen geen terrein.

De gesorteerde sweep-broadphase begrenst onderzochte paren op 8192 per tick.
Er zijn maximaal 512 lichamen. De narrowphase en contactcorrectie zijn
discreet. Hoge snelheden kunnen dunne obstakels overslaan. Rotatiedynamica,
wrijving, continue botsingsdetectie en volledige voertuigsuspensie
vallen buiten deze milestone. Floating-pointreplay is binnen hetzelfde
uitvoeringsprofiel getest. Bitidentieke uitvoer tussen platforms is niet
gegarandeerd.

## Controle en meting

```powershell
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
./scripts/browser-smoke.ps1
cargo run --release -p physics --example physics_cost --locked
```

De benchmark meet verstreken CPU-only tijd per tick in release, inclusief
transactionele staging, als mediaan van drie reeksen van 120 ticks. De
lichamen staan verspreid en raken elkaar niet. Er is geen terrain-query.
Deze meting vertegenwoordigt een dun bezette wereld en geen zwaar contactscenario.
De Windows-meting leverde het volgende op.

| Lichamen | ms/tick |
| ---: | ---: |
| 16 | 0,0016 |
| 64 | 0,0097 |
| 128 | 0,0174 |
| 256 | 0,0625 |
| 512 | 0,0798 |
