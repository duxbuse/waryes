export const SHARED_FIELD_ASPECT = 0.8;

const clamp = (value, min, max) => Math.max(min, Math.min(max, value));

function terrainBearing(size, pitch, elevationAt, fallback) {
  let xx = 0;
  let xy = 0;
  let weight = 0;
  const step = pitch * 0.42;
  for (let row = 1; row <= 13; row++) {
    for (let column = 1; column <= 13; column++) {
      const x = column * size / 14;
      const y = row * size / 14;
      const east = (elevationAt(x + step, y) - elevationAt(x - step, y)) / (2 * step);
      const south = (elevationAt(x, y + step) - elevationAt(x, y - step)) / (2 * step);
      const grade = Math.hypot(east, south);
      if (grade < 0.004 || grade > 0.065) continue;
      const confidence = (0.065 - grade) / grade;
      xx += (south ** 2 - east ** 2) * confidence;
      xy -= 2 * east * south * confidence;
      weight += grade ** 2 * confidence;
    }
  }
  return Math.hypot(xx, xy) > weight * 0.15 ? Math.atan2(xy, xx) / 2 : fallback;
}

function surveyAxis(margin, spacing, random) {
  const values = [-margin + (random() - 0.5) * spacing];
  while (values.at(-1) < margin) values.push(values.at(-1) + spacing * (0.58 + 0.84 * random()));
  return values;
}

function boundedColumn(proposal, rows) {
  // Let adjacent contours converge while leaving enough room for a field between them.
  const lower = proposal.slice();
  const upper = proposal.slice();
  for (let i = 1; i < rows.length; i++) {
    const tolerance = (rows[i] - rows[i - 1]) * 0.24;
    lower[i] = Math.min(lower[i], lower[i - 1] + tolerance);
    upper[i] = Math.max(upper[i], upper[i - 1] - tolerance);
  }
  for (let i = rows.length - 2; i >= 0; i--) {
    const tolerance = (rows[i + 1] - rows[i]) * 0.24;
    lower[i] = Math.min(lower[i], lower[i + 1] + tolerance);
    upper[i] = Math.max(upper[i], upper[i + 1] - tolerance);
  }
  return rows.map((base, i) => base + (lower[i] + upper[i]) / 2);
}

export function sharedParcelGrid(size, pitch, random, elevationAt) {
  const angle = terrainBearing(size, pitch, elevationAt, (random() - 0.5) * 0.61);
  const cos = Math.cos(angle);
  const sin = Math.sin(angle);
  const mid = size / 2;
  const margin = size * Math.SQRT1_2 + 2 * pitch;
  const xs = surveyAxis(margin, pitch, random);
  const ys = surveyAxis(margin, pitch * SHARED_FIELD_ASPECT, random);
  const root = xs.findIndex(x => x >= 0);
  const step = pitch * 0.28;
  const phase = random() * Math.PI * 2;
  const project = (u, v) => ({ x: mid + cos * u - sin * v, y: mid + sin * u + cos * v });
  const elevation = (u, v) => {
    const { x, y } = project(u, v);
    return elevationAt(clamp(x, 0, size), clamp(y, 0, size));
  };
  const shifts = ys.map(row => {
    const bends = xs.map(x => pitch * 0.13 * Math.sin(x / (pitch * 2.6) + phase));
    for (const direction of [-1, 1]) {
      for (let i = root + direction; i >= 0 && i < xs.length; i += direction) {
        const previous = i - direction;
        const u = (xs[previous] + xs[i]) / 2;
        const v = row + bends[previous];
        const { x, y } = project(u, v);
        if (x < step || x > size - step || y < step || y > size - step) continue;
        const across = (elevation(u, v + step) - elevation(u, v - step)) / (2 * step);
        const along = (elevation(u + step, v) - elevation(u - step, v)) / (2 * step);
        const confidence = clamp((Math.hypot(across, along) - 0.004) / 0.010, 0, 1) * 0.88;
        const tangent = clamp(-along * Math.sign(across) / Math.max(Math.abs(across), 0.004), -0.68, 0.68);
        const toward = bends[previous] + tangent * (xs[i] - xs[previous]);
        bends[i] = clamp(bends[i] + (toward - bends[i]) * confidence, -pitch * 1.22, pitch * 1.22);
      }
    }
    return bends;
  });
  const vertices = xs.map((x, column) => {
    const inside = ys.map(v => {
      const point = project(x, v);
      return point.x >= step && point.x <= size - step && point.y >= step && point.y <= size - step;
    });
    const earliest = inside.indexOf(true);
    const latest = inside.lastIndexOf(true);
    const proposal = ys.map((_, row) => shifts[earliest < 0 ? row : clamp(row, earliest, latest)][column]);
    return boundedColumn(proposal, ys).map(y => project(x, y));
  });

  // Each column is straight in survey coordinates, so its averaged row heights determine parcel area.
  const width = xs.length - 1;
  const height = ys.length - 1;
  const cells = [];
  for (let row = 0; row < height; row++) {
    for (let column = 0; column < width; column++) {
      const points = [vertices[column][row], vertices[column + 1][row], vertices[column + 1][row + 1], vertices[column][row + 1]];
      const center = points.reduce(({ x, y }, point) => ({ x: x + point.x / 4, y: y + point.y / 4 }), { x: 0, y: 0 });
      const reach = Math.max(...points.map(point => Math.hypot(point.x - center.x, point.y - center.y)));
      const id = row * width + column;
      const neighbors = [];
      if (column > 0) neighbors.push(id - 1);
      if (column < width - 1) neighbors.push(id + 1);
      if (row > 0) neighbors.push(id - width);
      if (row < height - 1) neighbors.push(id + width);
      cells.push({ id, points, center, reach, neighbors, variation: random() });
    }
  }
  return cells;
}
