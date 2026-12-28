# Procedural Geometry & World Streaming

`geometry` produceert renderer-onafhankelijke meshes met vertices, normals,
indices en bounds. De eerste recepten zijn cuboid, sphere en cylinder.
Afmetingen en segmentaantallen zijn begrensd. Meshvalidatie controleert
indices, eindige waarden, eenheidsnormalen en gedegenereerde driehoeken.

`world-stream` genereert hoogtevelden uit een wereldseed, generatorversie
en chunkcoördinaat. Versie 1 gebruikt een globale, geïnterpoleerde integer
lattice op drie schalen. Chunks zijn 32 × 32 meter. LOD 0–3 gebruikt steeds
grovere cellen in het binnengebied. Alle buitenranden behouden samples
op elke meter, ook wanneer de buur een ander LOD heeft. De normale vectoren
worden uit dezelfde globale hoogtefunctie berekend.

## Cache en grenzen

De cache bewaart geladen meshes volgens LRU. Een load van een bestaande
coördinaat met een ander LOD genereert en valideert eerst de vervanging.
Bij een fout blijft de oude cache intact. Unload verwijdert de chunk direct.
De maximale cache is 32 MiB en 64 chunks. De ingestelde bytegrens telt de
gealloceerde vectorcapaciteit van meshes. Cachemetadata, JSON-uitvoer en de
tijdelijke mesh tijdens generatie vallen buiten die grens. Per opdracht
wordt maximaal één chunk gegenereerd. Automatische afstandsplanning en
achtergrondjobs kunnen later boven deze interface worden toegevoegd.

De geometriekern kent geen ECS of browser-API. De terrainservice staat los
van de actieve gameplaystatus en wordt gewist bij het creëren van een
nieuwe game of wereld.

## Agent API

- `generate_geometry` genereert een mesh uit een getypeerd `shape`-recept.
- `configure_terrain` stelt seed, generatorversie en cachegrenzen in.
- `load_chunk` genereert, laadt of wijzigt het LOD van een chunk.
- `unload_chunk` geeft een geladen chunk vrij.
- `inspect_terrain` geeft cachegebruik en chunkmetadata.
- `inspect_chunk` geeft de mesh van een geladen chunk.

Mutaties gebruiken de bestaande revisiecontrole. De fingerprint is een
versiegebonden FNV-1a-controle over meshdata. Native en Chrome WASM testen
dezelfde terrainreferentie. Trigonometrische functies voor bol- en
cilinderrecepten kunnen tussen platforms kleine floating-pointverschillen
geven.

## Headless voorbeeld

```text
cargo run -p engine-core --example procedural_world --locked
```

Het voorbeeld laadt drie chunks met verschillende LOD’s en genereert drie
parametrische objecten met posities op het terrein.
