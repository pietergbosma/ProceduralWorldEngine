# Rendering Foundation

De headless engine blijft zelfstandig uitvoerbaar. `render-data` leest meshes
uit geometry en de WorldStream-cache. De browseradapter ontvangt een afzonderlijke
ECS-snapshot van de demo. De simulatieklok voert opdrachten uit via de bestaande
API. De renderer leest camera- en instancesnapshots en schrijft geen
gameplay- of physicstoestand.

## Pipeline

Rust berekent een perspectiefcamera en conservatieve AABB-frustumselectie.
De browser uploadt interleaved vertices en normals en 32-bit indices. Instances
worden per mesh en materiaal gegroepeerd. Een dieptepass voor zonneschaduwen
gebruikt een 1024² shadowmap. De hoofdpas gebruikt diepte, ambient licht en een
eenvoudige metallic/roughness BRDF met emissive. De twee backends gebruiken
dezelfde matrices, meshes en materiaalparameters.

WebGPU gebruikt WGSL en een afzonderlijk device en context. Bij ontbrekende
adapter of initialisatiefout kiest de automatische modus WebGL2 met GLSL ES.
Contextverlies leidt tot het opnieuw aanmaken van canvas en GPU-resources.
De schaduwpass tekent alle casters. De hoofdpass gebruikt frustumculling.

## Demo

Start vanuit een ontwikkelomgeving met Cargo, Node.js en de bij Cargo.lock
passende wasm-bindgen CLI beschikbaar.

```powershell
./scripts/render-demo.ps1
```

Open het getoonde lokale adres. Kies desgewenst `?backend=webgpu` of
`?backend=webgl2`. WASD en pijlen bewegen de camera, Q/E wijzigen de hoogte
en slepen draait het zicht. Aanraakschermen krijgen bewegingsknoppen.
WebGPU vereist een secure context, zoals localhost of HTTPS. Voor testen op
een mobiel apparaat buiten localhost is een HTTPS-host nodig.

## Verificatie

```powershell
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
$env:PWE_RENDER_TEST = '1'
./scripts/browser-smoke.ps1
Remove-Item Env:PWE_RENDER_TEST
```

Voor een softwarematige headless test kan `PWE_RENDER_SOFTWARE=1` worden
ingesteld. Dit activeert SwiftShader- en WebGPU-ontwikkelopties voor Chrome.

De optionele Chrome-test forceert beide backends en controleert WebGL-pixels
en herstel na gesimuleerd contextverlies. Een ontbrekende WebGPU-adapter wordt
expliciet gemeld. Bij beschikbaarheid wacht de test op ingediende GPU-opdrachten.
Screenshots staan onder `target/browser-smoke/`. Naga valideert WGSL tijdens
de native tests. Shadercompilatie door een echte WebGPU-driver en visuele
WebGPU-verificatie blijven afhankelijk van een beschikbare adapter.

De overlay rapporteert een afgevlakte frametijd, CPU-tijd voor de browserlus,
draw calls en een schatting van toegewezen GPU-buffer- en textuurbytes.
De schatting omvat de dieptebuffer en shadowmap, exclusief swapchain,
driveroverhead en browsergeheugen. CPU-tijd is geen GPU-uitvoeringstijd.
Gebruik apparaatspecifieke GPU-profileringsmiddelen voor echte GPU-timing.

De Windows-Chrometest met standaardinstellingen heeft beide backends visueel
uitgevoerd en verliesherstel getest. De gemeten afgevlakte frametijd bedroeg
ongeveer 16,7 ms voor WebGPU en 28,9 ms voor WebGL2. De geschatte resources
waren respectievelijk 6.424.000 en 6.423.728 bytes. De WebGL-test voert extra
synchrone pixel- en foutcontroles uit. Deze waarden zijn geen vergelijkende
GPU-benchmark. De afzonderlijke softwaretest zonder WebGPU-adapter bevestigde
de automatische WebGL2-fallback.

De demo gebruikt vaste terrainchunks en eenvoudige parametrische objecten.
Dynamische GPU-chunkretentie, rotaties, cascaded shadows, globale illuminatie,
ray tracing en Gaussian Splatting zijn nog niet geïmplementeerd.
