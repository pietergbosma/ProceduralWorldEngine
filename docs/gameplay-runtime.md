# Gameplay Runtime

De runtime voert getypeerde regels uit op vaste ticks van 1/60 seconde.
De definitie blijft onveranderd. Counters, entiteiten, events en eindstatus
behoren tot de actieve spelstatus.

## Tick en API

- `create_game` valideert en initialiseert de startscene.
- `game_input` verwerkt één invoeractie en voert precies één tick uit.
  Een optioneel doel levert een interactie-event voor het prefab van die entiteit.
- `step` voert 1–600 ticks zonder nieuwe invoer uit. Bij winst of verlies
  stopt de batch op de bereikte tick.
- `inspect_game` geeft voortgang, status, entiteiten en events van de laatste
  tick. `inspect_world` geeft posities, snelheden en de tick.

Per tick worden eerst invoer en interacties verwerkt, vervolgens het tick-event
en daarna de bewegingsintegratie. Regels en acties volgen documentvolgorde.
Afgeleide events staan in een FIFO-wachtrij. Scene-entered-events hebben geen
interactiedoel. Win- en lose-condities worden na de eventketen geëvalueerd,
met voorrang voor verlies.

Een identiek event mag binnen één tick slechts eenmaal voorkomen. Een
herhaling of cyclus geeft `DUPLICATE_EVENT`. Daarnaast gelden budgetten van
256 events en 1024 acties per tick. Een fout draait de volledige opdracht terug,
ook als deze tijdens een latere tick van een batch optreedt.

## Beschikbare acties

- `add_counter` wijzigt een benoemde counter met gecontroleerde optelling.
- `emit_event` plaatst een benoemd event in de wachtrij.
- `load_scene` vervangt de huidige scene.
- `set_prefab_velocity` stelt de snelheid in van instanties van een prefab.
- `collect_target` verwijdert het interactiedoel en verhoogt een counter
  wanneer een andere instantie van het opgegeven collector-prefab binnen
  bereik staat. Een ongeldig doel of ontbrekende collector breekt de opdracht af.

## Headless voorbeeld

De definitie staat in [collect-five.json](../tests/fixtures/collect-five.json).
Beweeg met `right` en verzamel de vijf cellen met `collect` en hun
entiteits-ID’s. De game verliest na twintig ticks.

```text
cargo run -p engine-core --example collect_five --locked
cargo run -p engine-core --example collect_five --locked -- --lose
```

Het voorbeeld bestuurt de engine via hetzelfde getypeerde Agent API-contract
als de browser. Er zijn geen AI-provider, renderer of externe assets nodig.
