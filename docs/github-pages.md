# Renderdemo op GitHub Pages

De lokale HTTP-demo blijft werken via `./scripts/render-demo.ps1`. Voor een
statisch pakket bouw je eerst de WASM-bindings met de bij Cargo.lock passende
wasm-bindgen CLI. Gebruik daarna een nog niet bestaande uitvoermap.

```powershell
node scripts/build-pages.mjs
node scripts/check-pages.mjs target/pages-site --chrome
```

Het pakket bevat uitsluitend een startpagina, de renderdemo-HTML, drie
JavaScript-modules, de WGSL-shader en de gegenereerde JavaScript/WASM-bindings.
Het bevat geen Rust-bronbestanden, Git-metadata of overige projectbestanden.
De verificatie test de resources onder een projectpad en compileert de WASM.
Met `--chrome` wordt ook de demo in Chrome geopend.

## Publicatie

GitHub Pages moet voor de repository beschikbaar zijn. GitHub Free ondersteunt
Pages voor openbare repositories. Bepaalde betaalde plannen ondersteunen ook
private repositories. Een Pages-site kan openbaar toegankelijk zijn.

Selecteer GitHub Actions als publicatiebron in de Pages-instellingen. Na het
plaatsen van de workflow op de standaardbranch kan de workflow **Publish render
demo** handmatig worden gestart. De build maakt het afgebakende pakket en
controleert de resources voor publicatie. Het deploymentresultaat bevat de
definitieve URL.

Open de gepubliceerde URL met `?diagnostics=1` om secure context, WebGPU,
adapter, device en de gekozen backend te bekijken. WebGL2 blijft beschikbaar
wanneer WebGPU niet beschikbaar is.
