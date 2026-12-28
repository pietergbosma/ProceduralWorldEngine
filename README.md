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
