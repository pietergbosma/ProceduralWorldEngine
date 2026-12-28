# ProceduralWorldEngine — architectuur

## Doel en uitgangspunten

Een low-level Rust-engine waarmee agents complete interactieve 3D-games kunnen definiëren, uitvoeren, inspecteren en aanpassen. De mobiele browser is het primaire platform. Desktop dient voor ontwikkeling en testen. De engine genereert geometrie en materialen uit parameters en seeds. Bestaande game-engines en externe GLB-assets zijn geen fundament of vereiste.

De eerste versie gebruikt Rust → `wasm32-unknown-unknown` → WebAssembly, met `wasm-bindgen` voor de browsergrens. Een kleine JavaScript-laag beheert canvas, invoer, audio en browserlevenscyclus. WebGPU met WGSL is de voorkeursrenderer. WebGL2 met GLSL ES is een afzonderlijke fallback met een kleiner functieprofiel. Zonder bruikbare backend toont de browserlaag een duidelijke melding.

## 1. Modulegrenzen

Voorgestelde crates zijn logische grenzen. Begin met een kleine workspace en splits pas wanneer afhankelijkheden of compileertijden dat rechtvaardigen.

| Module | Verantwoordelijkheid | Afhankelijk van |
|---|---|---|
| `engine-types` | IDs, eenheden, seeds, versies, compacte gedeelde typen | geen engine-modules |
| `game-definition` | Declaratieve games, regels, doelen en toestandsmachines | types |
| `agent-api` | Versieerbare commando’s, resultaten en inspectie | types, definition |
| `validation` | Schema’s, capabilities, budgetten en foutcodes | types, definition, API-typen |
| `ecs` | Entiteiten, componentopslag, queries en wijzigingen | types |
| `geometry` | Primitives, parametrische vormen, SDF-evaluatie en meshing | types |
| `world-stream` | Chunkplanning, generatiejobs, cache en LOD | types, geometry, ecs |
| `physics` | Brede en nauwe botsingsfase, beweging en voertuigmodellen | types, ecs |
| `animation` | Pose, gewrichten, procedurele beweging en blending | types, ecs |
| `gameplay` | Regeluitvoering, interacties, doelen en gebeurtenissen | definition, ecs, physics |
| `materials` | Materiaalparameters en procedurele textuurrecepten | types |
| `render-core` | Renderextractie, zichtbaarheid en backendcontract | types, ecs, materials |
| `render-webgpu` / `render-webgl` | GPU-resources, shaders en tekenopdrachten | render-core, browser-API’s |
| `runtime` | Tickplanning, transacties en koppeling van systemen | bovenstaande kernmodules |
| `browser-bridge` | WASM-exports, browserinvoer en levenscyclus | runtime, renderbackends |

Afhankelijkheden lopen naar de kern. De ECS kent geen GPU, DOM of agenttransport. Renderers lezen een geëxtraheerde momentopname en wijzigen de speltoestand niet. De runtime is de enige eigenaar van mutaties tijdens uitvoering. Native tests gebruiken dezelfde kern zonder browser.

## 2. Game Definition System

Een versieerbaar document beschrijft wereldseed, generatorversies, scènes, prefab-recepten, componenten, invoeracties, regels, doelen, winst- en verliesvoorwaarden, voortgang en UI-tekst. Regels gebruiken een begrensde verzameling getypeerde voorwaarden en acties. Voor complex gedrag kunnen vooraf geregistreerde systemen worden gekozen. Willekeurige code is geen vereiste voor een complete game.

Voorbeeld van een conceptuele definitie

```json
{
  "schemaVersion": 1,
  "generatorVersion": 1,
  "seed": 4182,
  "world": { "recipe": "rolling_hills", "chunkSize": 64 },
  "entities": [{ "recipe": "energy_cell", "count": 12 }],
  "rules": [{ "on": "collect", "action": "increment_score" }],
  "goals": [{ "type": "score_at_least", "value": 12 }]
}
```

Dit voorbeeld is een voorstel voor een schema. Leg eenheden, toegestane waarden, standaardwaarden en migraties vast voordat een formaat stabiel wordt. Houd definitie, actieve toestand en opgeslagen voortgang gescheiden.

## 3. Agent API en validatie

Een transportonafhankelijke API ondersteunt `describe_capabilities`, `validate_game`, `create_game`, `apply_commands`, `inspect`, `step`, `snapshot` en `restore`. Een verzoek bevat API-versie, request-ID, verwachte revisie en getypeerde payload. Antwoorden bevatten resultaat of een gestructureerde fout met code, veldpad en eventueel hersteladvies.

Capabilities bepalen welke componenten, recepten en bewerkingen een agent mag gebruiken. Controleer schema, referenties, numerieke bereiken, aantallen, geheugenraming en rekenbudget vóór uitvoering. Stel limieten aan opdrachten per batch en generatie per tick. Een batch wordt op een tickgrens atomair toegepast of geheel afgewezen. Revisions detecteren verouderde wijzigingen. Log geaccepteerde opdrachten voor replay en inspectie. Geef agents geen toegang tot willekeurige bestanden of uitvoerbare code via deze API.

## 4. Entity & Component System

Gebruik generational entity IDs om hergebruikte slots te onderscheiden. Componenten bevatten data zoals transform, collider, rigid body, renderable, animator, interactable en gameplay state. Systemen verwerken queries over componentcombinaties. Start met compacte componentarrays en sparse sets. Overweeg archetype-opslag na metingen van iteratie en structurele wijzigingen. Gebruik uitgestelde command buffers voor toevoegen en verwijderen tijdens een query. Houd wereldchunk-ID’s gescheiden van ECS-opslagblokken.

## 5. Procedural Geometry Kernel

Begin met dozen, bollen, cilinders, capsules, sweeps en hoogtevelden. Recepten leveren begrensde meshes met posities, normalen, indices en eventueel UV’s. SDF’s combineren eenvoudige vormen en booleans. Zet geselecteerde velden via bijvoorbeeld marching cubes om naar meshes. Niet elke samengestelde veldfunctie is een exacte afstandsfunctie. Gebruik conservatieve grenzen waar nodig.

Voxels zijn optioneel voor destructie, grotten of bewerkbare volumes. Sla alleen benodigde blokken op en mesh gewijzigde gebieden opnieuw met buurgrenzen. Hoogtevelden zijn goedkoper voor gewone oppervlakteterrains. Genereer LOD’s per afstand en voorkom naden tussen buurchunks. Beperk resolutie en geometriebudget per mobiel kwaliteitsprofiel.

## 6. World Streaming System

De geïmplementeerde renderer-onafhankelijke geometrie en chunkcache staan in
[Procedural Geometry & World Streaming](procedural-world.md).

De streamer gebruikt positie, snelheid en zichtbaarheid om chunks te prioriteren. Een chunk doorloopt gepland, genereren, gereed, actief en vrijgeven. Gebruik deterministische afleiding van seed, generatorversie en chunkcoördinaten. Houd een begrensde CPU- en GPU-cache met hysterese tegen voortdurend laden en lossen. Annuleer verouderde jobs en geef resources expliciet vrij.

Voer zware generatie zo mogelijk uit in Web Workers met overdraagbare buffers. Begin zonder gedeeld WASM-geheugen of threads. Meet kopieerkosten voordat complexere parallelle paden worden toegevoegd. Persistente wijzigingen worden als chunk-delta’s boven op de reproduceerbare basis opgeslagen.

## 7. Physics & Interaction

Start met vaste tijdstappen, ruimtelijke broad phase, raycasts en eenvoudige colliders zoals capsules en boxen. Voeg contactoplossing en continue detectie toe waar tests dat vereisen. Voertuigen beginnen met een eenvoudig wiel- en tractiemodel. Interacties leveren getypeerde gebeurtenissen voor gameplayregels. Gebruik aparte collision proxies voor procedurele vormen. Leg maximale substeps vast om achterstand te begrenzen.

## 8. Animation

Gebruik skeletposes en procedurele parameters voor objecten, voertuigen, mensen en dieren. Bouw locomotie uit cycli, snelheid, richting en gewrichtsbeperkingen. Voeg eenvoudige inverse kinematics voor voeten en handen toe wanneer nodig. Scheid animatie van fysieke beweging. Bereken verre of onzichtbare animaties minder vaak. Lever bottransformaties aan de renderer via begrensde buffers.

## 9. Material & Lighting

Procedurele materiaalrecepten leveren base color, roughness, metallic, normal en emissive. Gebruik een eenvoudige fysisch geïnspireerde BRDF, zonlicht en omgevingslicht als basis. Voeg begrensde schaduwen en eventueel image-based lighting per kwaliteitsprofiel toe. Genereer patronen uit parameters of cache kleine texturen. Vermijd standaard dure realtime globale verlichting. Beperk lichtaantallen, resolutie en overdraw op mobiel.

## 10. Rendering Abstraction

Renderextractie produceert zichtbare instances, meshes, materialen, camera’s en lichtdata. Het backendcontract omvat resourcecreatie, uploads, tekenlijsten, resize en herstel na device- of contextverlies. WebGPU gebruikt WGSL en kan optioneel compute inzetten. WebGL2 gebruikt GLSL ES en CPU-alternatieven voor compute. Definieer een gemeenschappelijk basisprofiel en afzonderlijk onderhandelde uitbreidingen. Deel materiaalparameters en test beeldverschillen tussen backends.

## Dataflow en tijd

```text
Agent → API → validatie → command buffer → tickgrens
Game Definition → runtime → ECS ← invoer
ECS → gameplay → physics → animatie → gebeurtenissen
Seed + chunkcoördinaat → generatie → meshes + colliders → wereldcache
ECS + wereldcache → renderextractie → WebGPU of WebGL2 → canvas
Runtime → inspectie / snapshot / foutresultaat → agent
```

Een frame verzamelt invoer, voert begrensde vaste ticks uit, interpoleert transforms en rendert. Leg systeemvolgorde expliciet vast. Laat agents via opdrachten werken en begrens inspectieresultaten. Reproduceerbaarheid geldt bij gelijke versies, inputs en uitvoeringsprofielen. Test floating-pointverschillen tussen platforms voordat bitidentieke replay wordt beloofd.

De geïmplementeerde versie van het definitiecontract en zijn runtime-semantiek
staan in [Game Definition v1](game-definition.md).

## Representaties en kosten

| Techniek | Rol | Besluit |
|---|---|---|
| ECS | Toestand en gedrag | Kern; onafhankelijk van geometrie |
| Traditionele meshes | Rasterisatie en instancing | Standaard uitvoerformaat |
| SDF | Compacte vormbeschrijving en booleans | Gericht gebruiken; meshen voor beide backends |
| Voxels | Bewerkbare volumes en grotten | Optionele chunkopslag met harde limieten |
| Gaussian Splatting | Representatie van volumetrische uitstraling | Alleen experimentele uitbreiding na metingen |

ECS kan verwijzen naar een mesh of recept zonder elke vertex als entiteit te bewaren. SDF en voxels kunnen meshes opleveren en hoeven geen eigen renderer te krijgen. Gaussian splats vragen een aparte projectie- en blendingroute, sortering en opslag. Ze leveren geen directe collision mesh of eenvoudig bewerkbare PBR-oppervlakken. Procedurele splats zijn denkbaar, maar vormen geen vereiste voor de eerste games. Een aparte proef moet aantonen dat de visuele winst op mobiele apparaten de kosten rechtvaardigt.

## Gefaseerd ontwikkelplan

1. **Fundament** — toolchain en minimale workspace na toestemming. Definieer typen, versies, seeds en native tests. Gereed wanneer dezelfde invoer herhaalbare kernresultaten geeft.
2. **Definitie en API** — schema, capabilities, validatie en commandobuffer. Test geldige en ongeldige games en atomaire wijzigingen.
3. **ECS en gameplay** — vaste ticks, componentqueries, gebeurtenissen, doelen en interacties. Demonstreer een volledig speelbare verzamelgame zonder renderer.
4. **Geometrie en streaming** — primitives, hoogtevelden, chunks, LOD en cachelimieten. Test naden, geheugen en annulering.
5. **Browser en WebGPU** — WASM-koppeling, invoer, WGSL en basisbelichting. Meet op echte Android- en iOS-apparaten.
6. **Fysica en animatie** — botsingen, voertuigmodel en procedurele locomotie. Test tijdstappen en visuele continuïteit.
7. **WebGL2** — basisprofiel in GLSL ES, CPU-fallbacks en contextverlies. Vergelijk beeld en functionaliteit met WebGPU.
8. **Uitbreiding** — SDF-meshing, voxelbewerking en geavanceerdere verlichting op basis van gemeten behoefte. Beoordeel splats afzonderlijk.

Voor elke fase gelden regressietests en mobiele metingen van frametijd, piekgeheugen, generatievertraging en GPU-belasting. Stel concrete apparaatbudgetten vast na een eerste meting. Test ook hervatten na achtergrondgebruik, lage geheugencapaciteit en verlies van GPU-context.

## Bronnen

- [Rust target](https://doc.rust-lang.org/rustc/platform-support/wasm32-unknown-unknown.html) en [Rust/WASM-koppeling](https://rustwasm.github.io/book/print.html)
- [WebGPU](https://developer.mozilla.org/en-US/docs/Web/API/WebGPU_API), [WGSL](https://www.w3.org/TR/WGSL/) en [WebGL2](https://developer.mozilla.org/en-US/docs/Web/API/WebGL2RenderingContext)
- [ECS-opslag en queries](https://github.com/skypjack/entt/wiki/Entity-Component-System)
- [SDF’s voor procedurele generatie](https://www.gik.kit.edu/downloads/Jakob-Thomsen-Geod-Kolloquium-modeling_3D_surfaces_algorithmically_exploring_SDFs_for_PCG1.pdf)
- [3D Gaussian Splatting, oorspronkelijke publicatie](https://cseweb.ucsd.edu/~viscomp/classes/cse274/wi26/papers/3d_gaussian_splatting_low.pdf)

## Aanvulling — zelfstandige runtime en ontwikkelservices

De runtime voert een game uit op basis van een gevalideerde definitie, invoer en ticks. AI, netwerk en ontwikkelservices zijn optioneel. Een lokale speler en een agent gebruiken dezelfde getypeerde commandogrens.

### Agent SDK en Agent-to-Agent API

De SDK is een externe client van het versieerbare agentcontract. Hij biedt capability discovery, getypeerde opdrachten, foutresultaten en revisiecontrole. Begin later met Rust en voeg een TypeScript-client toe voor browserclients. De runtime importeert de SDK niet.

Een optionele coördinatieservice laat agents voorstellen indienen, resultaten lezen en revisies volgen. De service kent per client toegestane bewerkingen en budgetten toe. Wijzigingen lopen via dezelfde validatie en worden atomair op een tickgrens toegepast. Bij conflicten moet de client de actuele revisie ophalen en opnieuw voorstellen. De runtime heeft geen coördinator nodig.

### Visual Debugging

Een optionele inspector leest begrensde snapshots van entiteiten, colliders, chunks, gebeurtenissen en prestatiemetingen. Een debugrenderer toont overlays boven de normale scene. Houd inspectie buiten de simulatielus en schakel deze standaard uit in productie.

### Procedurele audio

`audio-core` vertaalt gebeurtenissen naar begrensde syntheserecepten met oscillatoren, ruis, enveloppen en filters. Een browseradapter verzorgt uitvoer via Web Audio, eventueel AudioWorklet. Stem- en samplebudgetten beperken kosten. De simulatie werkt zonder audioapparaat en audio-uitvoer beïnvloedt de speltoestand niet.

### Automatische gametests

Een headless testharnas gebruikt de publieke runtime-interface. Scenario’s bevatten een gameversie, seed, invoer per tick en verwachtingen voor doelen en invarianten. Vergelijk toestandshashes binnen het afgesproken determinismeprofiel. Voeg later browser-, beeld- en audiotests toe. Bewaar bij fouten de seed en commandoreeks voor replay.

## Milestone 1 — Engine Foundation

### Scope en workspace

Het resultaat is een zelfstandig headless draaiende kern met een minimale WASM-export. Rendering, audio-uitvoer, SDK-distributie en agentcoördinatie volgen later. Gebruik stable Rust met edition 2024, pin een geteste compiler in `rust-toolchain.toml` en controleer bij aanvang de actuele release en Windows MSVC-buildvereisten. Target voor de browser is `wasm32-unknown-unknown` met `wasm-bindgen` voor de koppeling.

Voorgestelde crates

- `engine-types` bevat IDs, ticks, seeds, versies en gedeelde fouten.
- `engine-core` bevat de runtime, minimale ECS en validatie van opdrachten.
- `agent-contract` bevat transportonafhankelijke verzoeken, opdrachten en resultaten. Afhankelijkheden lopen van core naar contract en types.
- `browser-bridge` koppelt de kern aan WASM en blijft de enige browserafhankelijke crate.

### Implementatiestappen en acceptatie

1. **Toolchain en workspace** — leg compiler en afhankelijkheden vast. Controleer native en WASM-compilatie na toestemming voor installatie en implementatie.
2. **Datatypes en ECS** — definieer generational entity-ID’s, ticks, revisies, seed, transform en velocity. Gebruik compacte componentopslag. Test aanmaken, verwijderen en hergebruik van IDs.
3. **Determinisme** — kies en specificeer een integer PRNG en seed-afleiding per subsysteem en chunk. Leg algoritmeversies en vaste testvectoren vast. Gebruik vaste ticks en stabiele systeemvolgorde. Test native en WASM; claim geen algemene bitidentieke floating-pointuitvoer tussen platforms.
4. **Agent API v1** — begin met `describe_capabilities`, `create_world`, `spawn_entity`, `set_velocity`, `step` en `inspect_world`. Verzoeken bevatten protocolversie, request-ID en bij mutaties een verwachte revisie. Valideer limieten, IDs en eindige getallen vóór mutatie. Geef getypeerde fouten terug. Serialiseer 64-bit seeds en ticks als decimale strings aan de JSON-grens.
5. **Tests** — unit tests voor typen en seeds, integratietests via de publieke runtime en contracttests voor ongeldige opdrachten. Controleer dat afgewezen opdrachten niets wijzigen. Herhaal een vaste commandoreeks en vergelijk toestandshashes binnen hetzelfde uitvoeringsprofiel.
6. **WASM-grens** — exporteer initialisatie, stappen en inspectie. Controleer compilatie en voer een browserrooktest uit wanneer de testomgeving beschikbaar is.

Milestone 1 is gereed wanneer de native tests en WASM-build slagen, de browsergrens is getest en de kern zonder AI, GPU of audio kan draaien. Houd bekende platformbeperkingen bij in de testresultaten.

## Milestone 5 — Physics & World Interaction

De renderer-onafhankelijke physics-crate gebruikt vaste ticks en gedeelde
entity-ID's. De runtime synchroniseert de ECS en vertaalt contacten naar
gameplay-events. Zie [Physics & World Interaction](physics.md) voor de
contracten, limieten, beperkingen en benchmark.

## Milestone 6 — Rendering Foundation

De renderextractie staat in de onafhankelijke `render-data`-crate. WebGPU en
WebGL2 gebruiken gedeelde snapshots via een dunne browseradapter. Zie
[Rendering Foundation](rendering.md) voor de pipeline, verificatie en grenzen.
