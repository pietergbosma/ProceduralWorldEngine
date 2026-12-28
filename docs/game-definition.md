# Game Definition v1

De definitie beschrijft een game als JSON-data. Zie het uitvoerbare voorbeeld
in [game-v1.json](../tests/fixtures/game-v1.json). De runtime bewaart de
definitie afzonderlijk van veranderlijke counters, entiteiten, events en status.
Er zijn geen scripts, modelaanroepen of externe assets nodig.

## Formaat

| Veld | Betekenis |
|---|---|
| `schemaVersion` | Formaatversie, momenteel 1 |
| `generatorVersion` | Versie van de seedgenerator, momenteel 1 |
| `id`, `seed` | Game-ID en unsigned 64-bit seed als decimale string |
| `initialScene`, `scenes` | Startscene en benoemde lijsten van prefab-instanties met positie |
| `prefabs` | Benoemde recepten met componenten en optionele eigenschappen |
| `inputActions`, `events` | Namen van toegestane invoeracties en benoemde gebeurtenissen |
| `counters` | Benoemde gehele beginwaarden |
| `rules` | Event, optionele voorwaarden en geordende acties |
| `objectives`, `win`, `lose` | Benoemde doelen en voorwaarden voor eindstatus |

Componenttypen zijn `velocity` en `interactable`. Iedere instantie krijgt
een positie en standaard snelheid nul. Eigenschappen zijn booleans, getallen
of tekst. Instantie-eigenschappen overschrijven prefab-eigenschappen met
dezelfde naam.

Events zijn `input`, `interact`, `named`, `scene_entered` en `tick`. Regels
ondersteunen `counter_at_least` en `counter_at_most` als voorwaarden.
Acties zijn `add_counter`, `emit_event`, `load_scene`,
`set_prefab_velocity` en `collect_target`. Regels worden
in documentvolgorde uitgevoerd. Events worden in FIFO-volgorde verwerkt.
Een invoer met doel voegt na het input-event een interactie-event voor het
prefab van dat doel toe. Een scene laden vervangt de huidige entiteiten en
produceert een scene-entered-event.

Alle voorwaarden van een regel moeten gelden. Een objective is voltooid
zodra zijn voorwaarde geldt. Na verwerking van de events maakt minstens één
geldige lose-voorwaarde het spel verloren. Anders maakt minstens één geldige
win-voorwaarde het spel gewonnen. Zonder overeenkomende voorwaarden blijft
het spel actief. Een beëindigd spel weigert invoer en verdere ticks.

## Validatie en versies

De validator controleert versies, ID’s, verwijzingen, unieke componenten,
eindige getallen, propertytypen en collectiegrenzen. Per scene zijn maximaal
4096 entiteiten toegestaan. Eventketens zijn begrensd tot 256 events en 1024
acties per tick of initialisatie. Een overschrijding, dubbel event of
counter-overflow breekt de transactie af. Eventcycli worden tijdens uitvoering
gedetecteerd. Zie [Gameplay Runtime](gameplay-runtime.md) voor de tickvolgorde.

`parse_definition` is de versiegrens voor opgeslagen JSON. Alleen v1 is
beschikbaar. Voeg bij een volgende versie een expliciete migratiestap toe
voordat de actuele validator wordt aangeroepen. Onbekende versies worden
afgewezen. De Agent API gebruikt dezelfde getypeerde v1-definitie.

## Agent API

De bestaande opdrachten blijven beschikbaar. Nieuwe opdrachten zijn
`validate_game` (alleen lezen), `create_game`, `game_input` en
`inspect_game`. Mutaties vereisen de verwachte revisie. Bij een fout blijven
de actieve spelstatus en revisie gelijk. Inspectie geeft scene, status,
counters, doelen, prefabinstanties en de events van de laatste transactie.

De beperkte regels zijn een basis voor uitbreiding. Fysica, uitgebreide
spelmechanieken en procedurele wereldrecepten worden in latere milestones
toegevoegd. De definitie voert geen willekeurige code uit.
