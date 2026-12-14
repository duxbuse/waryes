export interface BiomeDetailProfile {
  surface: {
    base: number;
    dark: number;
    light: number;
    forest: number;
    rock: number;
    roughness: number;
    grain: 'organic' | 'grit' | 'striated' | 'frost' | 'paving';
    snow?: { color: number; start: number; end: number };
  };
  planting: readonly DecorationRule[];
}

export interface DecorationRule {
  form: 'broadleaf' | 'palm' | 'conifer' | 'shrub' | 'fern' | 'tussock' | 'rock';
  zone: 'forest' | 'forest-edge' | 'open' | 'slope' | 'roadside';
  spacing: number;
  density: number;
  height: readonly [number, number];
  radius: readonly [number, number];
  colors: readonly [number, number];
  maxElevation?: number;
}
