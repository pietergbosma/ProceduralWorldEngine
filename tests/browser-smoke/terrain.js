export function testTerrain(BrowserEngine, assert) {
  const engine = new BrowserEngine();
  let revision = "0";
  const request = command => {
    const response = JSON.parse(engine.execute(JSON.stringify({
      protocolVersion: 1, requestId: "terrain", expectedRevision: revision, command,
    })));
    revision = response.revision;
    return response.outcome;
  };
  try {
    const config = request({ type: "configure_terrain", seed: "42", generator_version: 1,
      max_bytes: 8388608, max_chunks: 2 });
    assert(config.status === "ok", "terrain_configured");
    const a = request({ type: "load_chunk", coord: { x: 0, z: 0 }, lod: 0 }).data.chunk;
    assert(a.fingerprint === "a46c14f330de6a40", "terrain_native_reference");
    const b = request({ type: "load_chunk", coord: { x: 1, z: 0 }, lod: 3 }).data.chunk;
    assert(b.indices < a.indices, "terrain_lod_reduces_indices");
    const meshA = request({ type: "inspect_chunk", coord: { x: 0, z: 0 } }).data.mesh;
    const meshB = request({ type: "inspect_chunk", coord: { x: 1, z: 0 } }).data.mesh;
    const edge = mesh => new Map(mesh.vertices.flatMap((v, i) => v.x === 32
      ? [[v.z, [v.y, mesh.normals[i].x, mesh.normals[i].y, mesh.normals[i].z]]] : []));
    const ea = edge(meshA), eb = edge(meshB);
    assert(ea.size === 33 && ea.size === eb.size &&
      [...ea].every(([z, v]) => JSON.stringify(v) === JSON.stringify(eb.get(z))), "terrain_lod_seam");
    const before = revision;
    const invalid = request({ type: "load_chunk", coord: { x: 0, z: 0 }, lod: 4 });
    const cache = request({ type: "inspect_terrain" }).data;
    assert(invalid.status === "error" && revision === before && cache.chunks.length === 2,
      "terrain_invalid_atomic");
    const shape = request({ type: "generate_geometry", shape: { type: "cuboid", size: { x: 1, y: 2, z: 3 } } });
    const invalidShape = request({ type: "generate_geometry", shape: { type: "sphere", radius: -1, segments: 8, rings: 4 } });
    assert(shape.data.mesh.vertices.length === 24 && invalidShape.error?.code === "INVALID_ARGUMENT",
      "geometry_valid_and_invalid");
    const unload = request({ type: "unload_chunk", coord: { x: 0, z: 0 } });
    assert(unload.data.removed && request({ type: "inspect_terrain" }).data.chunks.length === 1,
      "terrain_unload");
  } finally { engine.free(); }
}
