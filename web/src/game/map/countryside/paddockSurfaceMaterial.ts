import * as THREE from 'three';

const fieldVaryings = /* glsl */ `
  varying vec2 vPaddockWorld;
  varying vec2 vPaddockCoordinate;
  varying vec4 vPaddockParcel;
`;

const fieldSurface = /* glsl */ `
  uniform sampler2D paddockEdges;
  uniform vec2 paddockEdgeTextureSize;

  float paddockHash(vec2 p) {
    vec3 h = fract(p.xyx * 0.1031);
    h += dot(h, h.yzx + 33.33);
    return fract((h.x + h.y) * h.z);
  }

  float paddockValueNoise(vec2 p) {
    vec2 cell = floor(p);
    vec2 t = fract(p);
    t = t * t * (3.0 - 2.0 * t);
    return mix(
      mix(paddockHash(cell), paddockHash(cell + vec2(1.0, 0.0)), t.x),
      mix(paddockHash(cell + vec2(0.0, 1.0)), paddockHash(cell + vec2(1.0)), t.x), t.y);
  }

  // Mix out details smaller than a pixel to keep furrows stable as the camera moves.
  float paddockNoise(vec2 p) {
    float footprint = max(length(dFdx(p)), length(dFdy(p)));
    return mix(paddockValueNoise(p), 0.5, smoothstep(0.35, 0.92, footprint));
  }

  vec4 paddockBoundary(vec2 rowDirection) {
    float nearestSquared = 1e20;
    float crossing = 0.0;
    vec2 nearestOffset = vec2(0.0);
    for (int edge = 0; edge < PADDOCK_MAX_EDGES; ++edge) {
      if (float(edge) > vPaddockParcel.y - 0.5) break;
      float index = floor(vPaddockParcel.x + float(edge) + 0.5);
      vec2 lookup = vec2(mod(index, paddockEdgeTextureSize.x), floor(index / paddockEdgeTextureSize.x));
      vec4 segment = texture2D(paddockEdges, (lookup + 0.5) / paddockEdgeTextureSize);
      vec2 axis = segment.zw - segment.xy;
      float axisSquared = max(dot(axis, axis), 0.0001);
      vec2 offset = vPaddockWorld - segment.xy;
      vec2 relative = offset - axis * clamp(dot(offset, axis) / axisSquared, 0.0, 1.0);
      float distanceSquared = dot(relative, relative);
      if (distanceSquared < nearestSquared) {
        nearestSquared = distanceSquared;
        nearestOffset = relative;
        crossing = 1.0 - abs(dot(rowDirection, axis)) * inversesqrt(axisSquared);
      }
    }
    float distance = sqrt(nearestSquared);
    return vec4(distance, crossing, nearestOffset / max(distance, 0.001));
  }

  vec2 paddockStripe(float coordinate, float spacing, float halfWidth, float footprint) {
    float offset = mod(coordinate + spacing * 0.5, spacing) - spacing * 0.5;
    float distanceToRow = abs(offset);
    float antialias = max(0.025, footprint * 0.55);
    float visible = 1.0 - smoothstep(spacing * 0.24, spacing * 0.85, footprint);
    float coverage = min(1.0, halfWidth * 2.0 / max(0.025, footprint));
    float strength = (1.0 - smoothstep(max(0.0, halfWidth - antialias), halfWidth + antialias, distanceToRow))
      * visible * coverage;
    // Derive the shape's slope directly. Differentiating filtered stripes creates unstable second derivatives.
    float t = clamp(distanceToRow / halfWidth, 0.0, 1.0);
    float slope = -sign(offset) * 6.0 * t * (1.0 - t) / halfWidth;
    return vec2(strength, slope * (1.0 - smoothstep(halfWidth * 0.5, halfWidth * 2.0, footprint)));
  }

  struct PaddockSample {
    vec3 albedo;
    vec2 bump;
  };

  PaddockSample paddockGround(vec3 base) {
    vec2 p = vPaddockWorld;
    float fieldKind = vPaddockParcel.z;
    vec2 rowDirection = vec2(cos(vPaddockParcel.w), sin(vPaddockParcel.w));
    vec2 rowNormal = vec2(-rowDirection.y, rowDirection.x);
    vec4 boundary = paddockBoundary(rowDirection);
    float edge = boundary.x;
    float district = paddockNoise(p * 0.018);
    float fieldPatch = paddockNoise(p * 0.057 + vec2(5.4, 14.2));
    float clumps = paddockNoise(p * 0.34);
    float grain = paddockNoise(p * 6.0);
    float uneven = 0.70 + district * 0.37 + fieldPatch * 0.22;
    float phase = fract(vPaddockParcel.x * 0.381966) * 23.0;
    float across = vPaddockCoordinate.x + phase + (district - 0.5) * 2.0 + (fieldPatch - 0.5) * 0.45;
    float footprint = fwidth(across);
    float boundaryFootprint = fwidth(edge);

    float tuft = smoothstep(0.28, 0.82, clumps);
    vec3 vegetation = base * (uneven * 0.82 + tuft * 0.19 + grain * 0.13);
    vec2 rowSlope = vec2(0.0);
    float marginWidth = 2.9 + district * 3.2 + fieldPatch * 2.0;
    float turningWidth = marginWidth + mix(3.4, 10.5, boundary.y);
    float turned = 1.0 - smoothstep(turningWidth - 1.35, turningWidth + 1.15, edge);

    if (fieldKind > 0.5 && fieldKind < 1.5) {
      // Raked hay dries in windrows. Short stubble and straw make up the space in between.
      float straw = paddockNoise(vec2(across * 0.44, vPaddockCoordinate.y * 0.59));
      float rowWidth = 0.53 + 0.42 * straw;
      vec2 windrow = paddockStripe(across + 0.30 * straw, 8.2, rowWidth, footprint);
      vec2 headland = paddockStripe(edge - marginWidth - 3.0, 9.5, 0.66, boundaryFootprint);
      float cutHay = mix(windrow.x, headland.x, turned);
      vegetation *= 0.84 + district * 0.15;
      vegetation = mix(vegetation, base * (1.08 + grain * 0.30), cutHay * (0.34 + straw * 0.54));
      rowSlope = mix(windrow.y * rowNormal, headland.y * boundary.zw, turned) * (0.15 + straw * 0.14);
    } else if (fieldKind > 1.5 && fieldKind < 2.5) {
      // Narrow drilled rows disappear with distance. Paired wheel tracks read at tactical height.
      vec2 drill = paddockStripe(across - 0.3 * (fieldPatch - 0.5), 0.54, 0.09, footprint);
      vec2 tram = paddockStripe(across - 1.03, 26.0, 0.46, footprint)
        + paddockStripe(across + 1.03, 26.0, 0.46, footprint);
      vec2 headland = paddockStripe(edge - marginWidth - 3.4, 20.0, 0.57, boundaryFootprint);
      float cut = mix(tram.x, headland.x, turned);
      float seedPass = paddockNoise(vec2(across / 11.5, vPaddockCoordinate.y / 67.0));
      vegetation = base * (uneven * 0.77 + seedPass * 0.26 + grain * 0.17 - drill.x * 0.18);
      vegetation = mix(vegetation, vec3(0.16, 0.11, 0.055) * uneven, min(cut, 1.0) * 0.72);
      rowSlope = -0.07 * drill.y * rowNormal - 0.15 * mix(tram.y * rowNormal, headland.y * boundary.zw, turned);
    } else if (fieldKind > 2.5) {
      // Alternating machinery passes sit above lower, finer ridges and loose clods.
      vec2 furrow = paddockStripe(across, 0.92, 0.17, footprint);
      vec2 pass = paddockStripe(across + 0.2, 6.9, 0.99, footprint);
      vec2 headland = paddockStripe(edge - marginWidth, 5.4, 0.62, boundaryFootprint);
      float cover = mix(0.22 * pass.x + 0.36 * furrow.x, 0.36 * headland.x, turned);
      vegetation = base * (uneven * 0.73 + tuft * 0.32 + grain * 0.14 - cover * 0.55);
      rowSlope = -0.30 * mix((0.22 * pass.y + 0.36 * furrow.y) * rowNormal, 0.36 * headland.y * boundary.zw, turned);
    }

    // An irregular unmown strip between cultivation and fence ties adjoining parcels together.
    float verge = 1.0 - smoothstep(marginWidth - 0.75, marginWidth + 2.05, edge);
    vec3 wildGrass = mix(vec3(0.10, 0.145, 0.052), vec3(0.26, 0.28, 0.104), tuft);
    wildGrass *= 0.76 + district * 0.39 + fieldPatch * 0.12 + grain * 0.16;
    vec2 px = dFdx(p);
    vec2 py = dFdy(p);
    float pixelSize = max(length(px), length(py));
    float groundRoughness = 0.11 * paddockValueNoise(p * 0.8);
    vec2 detail = (1.0 - smoothstep(0.45, 1.25, pixelSize)) * vec2(dFdx(groundRoughness), dFdy(groundRoughness));
    vec2 bump = detail + (1.0 - verge) * vec2(dot(rowSlope, px), dot(rowSlope, py));
    return PaddockSample(mix(vegetation, wildGrass, verge), bump);
  }

  vec3 paddockSurfaceNormal(vec3 normal, vec3 surfacePosition, vec2 gradient) {
    vec3 x = dFdx(surfacePosition);
    vec3 y = dFdy(surfacePosition);
    vec3 tangentX = cross(y, normal);
    vec3 tangentY = cross(normal, x);
    float area = dot(x, tangentX);
    if (abs(area) < 0.0000001) return normal;
    vec3 tilt = sign(area) * (gradient.x * tangentX + gradient.y * tangentY);
    return normalize(abs(area) * normal - tilt);
  }
`;

export function createPaddockSurfaceMaterial(edgeTexture: THREE.DataTexture, maximumEdges: number) {
  const material = new THREE.MeshStandardMaterial({
    vertexColors: true, roughness: 0.96,
    polygonOffset: true, polygonOffsetFactor: -1, polygonOffsetUnits: -2,
  });
  material.name = 'Surveyed paddock ground';
  material.customProgramCacheKey = () => `paddock-ground-${maximumEdges}`;
  material.onBeforeCompile = shader => {
    shader.uniforms['paddockEdges'] = { value: edgeTexture };
    shader.uniforms['paddockEdgeTextureSize'] = { value: new THREE.Vector2(edgeTexture.image.width, edgeTexture.image.height) };
    shader.vertexShader = shader.vertexShader.replace('#include <common>', /* glsl */ `
      #include <common>
      attribute vec2 paddockCoordinate;
      attribute vec4 paddockParcel;
      ${fieldVaryings}
    `).replace('#include <begin_vertex>', /* glsl */ `
      #include <begin_vertex>
      vPaddockWorld = position.xz;
      vPaddockCoordinate = paddockCoordinate;
      vPaddockParcel = paddockParcel;
    `);
    shader.fragmentShader = shader.fragmentShader.replace('#include <common>', /* glsl */ `
      #include <common>
      #define PADDOCK_MAX_EDGES ${maximumEdges}
      ${fieldVaryings}
      ${fieldSurface}
    `).replace('#include <color_fragment>', /* glsl */ `
      #include <color_fragment>
      PaddockSample paddock = paddockGround(diffuseColor.rgb);
      diffuseColor.rgb = paddock.albedo;
    `).replace('#include <normal_fragment_maps>', /* glsl */ `
      #include <normal_fragment_maps>
      normal = paddockSurfaceNormal(normal, -vViewPosition, paddock.bump);
    `);
  };
  return material;
}
