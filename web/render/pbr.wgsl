struct Globals { vp: mat4x4<f32>, light: mat4x4<f32>, eye: vec4<f32> };
struct Material { color: vec4<f32>, params: vec4<f32> };
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var shadow: texture_depth_2d;
@group(0) @binding(2) var shadowSampler: sampler_comparison;
@group(1) @binding(0) var<uniform> mat: Material;
struct Input {
  @location(0) p: vec3<f32>, @location(1) n: vec3<f32>,
  @location(2) pos: vec3<f32>, @location(3) scale: vec3<f32>
};
struct Output {
  @builtin(position) clip: vec4<f32>, @location(0) world: vec3<f32>,
  @location(1) normal: vec3<f32>, @location(2) lightClip: vec4<f32>
};
@vertex fn vertex(i: Input) -> Output {
  var o: Output;
  o.world = i.p * i.scale + i.pos;
  o.normal = normalize(i.n / i.scale);
  o.clip = g.vp * vec4<f32>(o.world, 1.0);
  o.lightClip = g.light * vec4<f32>(o.world, 1.0);
  return o;
}
@vertex fn depthVertex(i: Input) -> @builtin(position) vec4<f32> {
  return g.light * vec4<f32>(i.p * i.scale + i.pos, 1.0);
}
@fragment fn fragment(i: Output) -> @location(0) vec4<f32> {
  let n = normalize(i.normal);
  let l = normalize(vec3<f32>(35.0, 60.0, 30.0));
  let view = normalize(g.eye.xyz - i.world);
  let h = normalize(l + view);
  let nl = max(dot(n,l), 0.0);
  let nv = max(dot(n,view), 0.001);
  let nh = max(dot(n,h), 0.0);
  let vh = max(dot(view,h), 0.0);
  let rough = max(mat.params.x, 0.04);
  let a2 = pow(rough, 4.0);
  let d = a2 / (3.14159265 * pow(nh*nh*(a2-1.0)+1.0, 2.0));
  let k = pow(rough+1.0, 2.0) / 8.0;
  let geom = (nl/(nl*(1.0-k)+k)) * (nv/(nv*(1.0-k)+k));
  let f0 = mix(vec3<f32>(0.04), mat.color.rgb, mat.params.y);
  let fres = f0 + (vec3<f32>(1.0)-f0)*pow(1.0-vh,5.0);
  let spec = d*geom*fres/max(4.0*nl*nv,0.001);
  let proj = i.lightClip.xyz / i.lightClip.w;
  let uv = vec2<f32>(proj.x*0.5+0.5, 0.5-proj.y*0.5);
  var shade = 1.0;
  if (all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0)) && proj.z >= 0.0 && proj.z <= 1.0) {
    shade = textureSampleCompareLevel(shadow, shadowSampler, uv, proj.z - max(0.0007, 0.002*(1.0-nl)));
  }
  let diffuse = (vec3<f32>(1.0)-fres)*(1.0-mat.params.y)*mat.color.rgb/3.14159265;
  let linear = mat.color.rgb*0.20 + (diffuse+spec)*nl*2.7*shade + mat.color.rgb*mat.params.z;
  return vec4<f32>(pow(max(linear,vec3<f32>(0.0)),vec3<f32>(1.0/2.2)),1.0);
}
