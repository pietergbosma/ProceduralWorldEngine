export const wgsl = await (await fetch(new URL("./pbr.wgsl", import.meta.url))).text();

export const glVertex = `#version 300 es
precision highp float;
layout(location=0) in vec3 p;
layout(location=1) in vec3 n;
layout(location=2) in vec3 pos;
layout(location=3) in vec3 scale;
uniform mat4 vp;
uniform mat4 light;
out vec3 world;
out vec3 normal;
out vec4 lightClip;
void main() {
  world=p*scale+pos; normal=normalize(n/scale);
  lightClip=light*vec4(world,1.0);
  gl_Position=vp*vec4(world,1.0);
  gl_Position.z=2.0*gl_Position.z-gl_Position.w;
}`;
export const glDepth = `#version 300 es
precision highp float;
layout(location=0) in vec3 p;
layout(location=2) in vec3 pos;
layout(location=3) in vec3 scale;
uniform mat4 light;
void main() {
  gl_Position=light*vec4(p*scale+pos,1.0);
  gl_Position.z=2.0*gl_Position.z-gl_Position.w;
}`;
export const glDepthFragment = `#version 300 es
precision highp float;
void main() {}`;
export const glFragment = `#version 300 es
precision highp float;
in vec3 world;
in vec3 normal;
in vec4 lightClip;
uniform vec3 eye;
uniform vec4 color;
uniform vec3 params;
uniform sampler2D shadow;
out vec4 result;
void main() {
  vec3 n=normalize(normal), l=normalize(vec3(35.,60.,30.)), view=normalize(eye-world);
  vec3 h=normalize(l+view);
  float nl=max(dot(n,l),0.), nv=max(dot(n,view),0.001), nh=max(dot(n,h),0.), vh=max(dot(view,h),0.);
  float rough=max(params.x,0.04), a2=pow(rough,4.);
  float d=a2/(3.14159265*pow(nh*nh*(a2-1.)+1.,2.));
  float k=pow(rough+1.,2.)/8.;
  float geom=(nl/(nl*(1.-k)+k))*(nv/(nv*(1.-k)+k));
  vec3 f0=mix(vec3(0.04),color.rgb,params.y);
  vec3 fres=f0+(vec3(1.)-f0)*pow(1.-vh,5.);
  vec3 spec=d*geom*fres/max(4.*nl*nv,0.001);
  vec3 proj=lightClip.xyz/lightClip.w;
  vec2 uv=proj.xy*0.5+0.5;
  float shade=1.;
  if(all(greaterThanEqual(uv,vec2(0.))) && all(lessThanEqual(uv,vec2(1.))) && proj.z>=0. && proj.z<=1.)
    shade=proj.z-max(0.0007,0.002*(1.-nl))<=texture(shadow,uv).r ? 1. : 0.;
  vec3 diffuse=(vec3(1.)-fres)*(1.-params.y)*color.rgb/3.14159265;
  vec3 linear=color.rgb*0.20+(diffuse+spec)*nl*2.7*shade+color.rgb*params.z;
  result=vec4(pow(max(linear,vec3(0.)),vec3(1./2.2)),1.);
}`;
