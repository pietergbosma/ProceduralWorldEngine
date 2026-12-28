# ProceduralWorldEngine

Milestone 1 bevat een zelfstandige headless Rust-runtime met een minimale ECS, vaste ticks en een versieerbaar agentcontract. Rendering en audio zijn nog niet geïmplementeerd.

## Verifiëren

Installeer de toolchain zoals vastgelegd in `rust-toolchain.toml`. Windows vereist de MSVC C++ Build Tools en Windows SDK.

```text
cargo test --workspace --locked
cargo build -p browser-bridge --target wasm32-unknown-unknown --locked
```

Op PowerShell voert `./scripts/verify.ps1` ook de formatteringscontrole uit. De CI voert native tests en WASM-compilatie uit op Windows en Linux.

De runtime gebruikt 60 vaste ticks per seconde. Seed-afleiding gebruikt expliciete integerbewerkingen. Floating-pointreplay is binnen hetzelfde uitvoeringsprofiel getest. Bitidentieke resultaten tussen platforms zijn nog niet gegarandeerd.

De WASM-bridge biedt `BrowserEngine.execute(json)`. Ongeldige JSON resulteert in een JavaScript-fout. Geldige verzoeken leveren een JSON-response met status, revisie en resultaat of fout.

Zie [de architectuur](docs/architecture.md) voor de bredere opzet.

Voor Milestone 5 zie [Physics & World Interaction](docs/physics.md).

Voor Milestone 6 zie [Rendering Foundation](docs/rendering.md).

Voor statische publicatie zie [GitHub Pages](docs/github-pages.md).

## Headless gameplay

Voor de procedurele wereld zonder renderer zie
[Procedural Geometry & World Streaming](docs/procedural-world.md).

De verzamelgame kan direct via de Agent API worden uitgevoerd.
Zie [Gameplay Runtime](docs/gameplay-runtime.md) voor de voorbeeldcommando’s,
tickvolgorde en foutafhandeling.

## Browser-smoketest

De test gebruikt Node.js 22 of hoger, Google Chrome en de `wasm-bindgen` CLI
met exact de versie uit `Cargo.lock`. Op Windows zijn ook de MSVC Build Tools
nodig. Voer het volgende uit vanuit een ontwikkelomgeving met Cargo beschikbaar.

```powershell
./scripts/browser-smoke.ps1
```

Gebruik `-WasmBindgen <pad-naar-cli>` als de CLI niet op PATH staat.
Met `CHROME_PATH` kan een ander Chrome-pad worden gekozen. De runner start
headless Chrome op een tijdelijke lokale poort. Gegenereerde bindings staan
onder `target/` en worden niet gecommit. Een mislukte controle geeft een
niet-nul exitcode.
