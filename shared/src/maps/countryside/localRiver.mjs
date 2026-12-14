const TAU = 2 * Math.PI;
const courseKinds = ['meandering', 'sweeping-bend', 'diagonal', 'offset', 's-curves'];

function riverSeed(seed) {
  let word = (seed ^ 0x40e) >>> 0;
  word = Math.imul(word ^ (word >>> 16), 0x21f0aaad);
  word = Math.imul(word ^ (word >>> 15), 0x735a2d97);
  return (word ^ (word >>> 15)) >>> 0;
}

export function createLocalRiverCourse(seed) {
  let state = riverSeed(seed);
  const kind = courseKinds[state % courseKinds.length];
  if (kind === 'meandering') return { kind };

  const range = (min, max) => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return min + (max - min) * state / 4_294_967_296;
  };
  const course = {
    kind,
    axis: kind === 'diagonal' ? range(4890, 5110) : range(4740, 5260),
    direction: range(0, 1) < 0.5 ? -1 : 1,
    phase: kind === 's-curves' ? range(-0.57, 0.57) : range(0, TAU),
    drift: range(-230, 230),
  };

  switch (kind) {
    case 'sweeping-bend':
      return { ...course, amplitude: range(1660, 1850), halfWidth: range(100, 130), widthVariation: range(12, 19) };
    case 'diagonal':
      return { ...course, amplitude: range(2940, 3410), halfWidth: range(37, 49), widthVariation: range(5, 9) };
    case 'offset':
      return { ...course, amplitude: range(1190, 1570), pivot: range(0.42, 0.58), halfWidth: range(56, 87), widthVariation: range(9, 14) };
    case 's-curves':
      return { ...course, amplitude: range(810, 915), halfWidth: range(53, 100), widthVariation: range(12, 24) };
  }
}

export function sampleLocalRiverCourse(course, y, size) {
  const t = Math.min(1, Math.max(0, y / size));
  const { kind, axis, direction, drift, amplitude, phase, halfWidth, widthVariation } = course;
  let displacement;
  switch (kind) {
    case 'sweeping-bend':
      displacement = amplitude * (Math.sin(Math.PI * t) ** 2 - 0.32);
      break;
    case 'diagonal':
      displacement = amplitude * (t - 0.5) + 68 * Math.sin(TAU * t + phase);
      break;
    case 'offset':
      displacement = amplitude * Math.tanh((t - course.pivot) * 3.7);
      break;
    case 's-curves':
      displacement = amplitude * Math.sin(TAU * t + phase);
      break;
    default:
      throw new RangeError(`Unsupported river course ${kind}`);
  }

  const center = axis + direction * displacement + drift * (t - 0.5);
  const width = halfWidth + widthVariation * (0.64 * Math.sin(2.2 * TAU * t + phase)
    + 0.36 * Math.sin(3.43 * TAU * t - phase));
  return { center, west: center - width, east: center + width };
}
