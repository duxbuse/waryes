import type { UrbanCityCharacter, UrbanCityId } from './urbanCityProfiles';

export const urbanCityCharacters: Readonly<Record<UrbanCityId, UrbanCityCharacter>> = {
  jakarta: {
    streets: { pattern: 'grid', blocks: [1.03, 1.16], skew: -11, center: [-0.16, -0.11], links: 0.06 },
    streetCue: 'Kota Tua port streets run in straight rows parallel to the old docks.',
    architecture: {
      street: { roof: 'gable', frontage: 'arcade', masonry: 0xe1c6a2, roofing: 0xaf5939, trim: 0x56443b, roofPitch: 0.92, floors: [2, 3] },
      center: { roof: 'hip', frontage: 'stone', masonry: 0xd4cab5, roofing: 0x8a5050, trim: 0xeee2c9, floors: [3, 6] },
    },
    architectureCue: 'Clay-tile shop rows sit beside pale masonry port buildings with hipped roofs.',
  },
  dhaka: {
    streets: { pattern: 'lanes', blocks: [1.30, 1.10], skew: 18, center: [-0.22, 0.07], links: 0.09 },
    streetCue: 'Shankhari Bazaar inspires compact market lanes and narrow frontages.',
    architecture: {
      street: { roof: 'terrace', frontage: 'brick', masonry: 0xad684f, roofing: 0xa79c8d, trim: 0xe2b9a0, floors: [3, 4] },
      center: { roof: 'terrace', frontage: 'balcony', masonry: 0xcba68d, roofing: 0x9c8678, trim: 0x517b79, floors: [5, 8] },
    },
    architectureCue: 'Narrow brick shop houses and flat-roofed balcony blocks make up the market wards.',
  },
  tokyo: {
    streets: { pattern: 'lanes', blocks: [1.29, 1.39], skew: -13, center: [-0.06, -0.07], links: 0.045 },
    streetCue: 'The older Yanaka and Nezu lanes are closely spaced and slightly staggered.',
    architecture: {
      street: { roof: 'eaves', frontage: 'screen', masonry: 0xbbab91, roofing: 0x425461, trim: 0x6a4437, roofPitch: 0.76, floors: [1, 2] },
      center: { roof: 'setback', frontage: 'bands', masonry: 0xa6b2b8, roofing: 0x687881, trim: 0xd8d6c7, floors: [4, 9] },
    },
    architectureCue: 'Timber screens and shallow tiled eaves contrast with compact stepped commercial blocks.',
  },
  'new-delhi': {
    streets: { pattern: 'radial', blocks: [0.89, 0.83], skew: 16, center: [-0.17, -0.23], links: 0.04 },
    streetCue: 'Planned avenues radiate toward civil squares, echoing the geometry of Connaught Place and the Central Vista.',
    architecture: {
      street: { roof: 'hip', frontage: 'arcade', masonry: 0xe2c79a, roofing: 0x9d654d, trim: 0xf1e0bb, roofPitch: 0.74, floors: [1, 2] },
      center: { roof: 'terrace', frontage: 'stone', masonry: 0xd3b68d, roofing: 0xac8f73, trim: 0xe8cf9f, floors: [2, 5] },
    },
    architectureCue: 'Low verandah houses and buff stone civic frontages line the larger axes.',
  },
  shanghai: {
    streets: { pattern: 'lanes', blocks: [1.02, 1.20], skew: 8, center: [-0.20, -0.11], links: 0.035 },
    streetCue: 'Short lilong passages branch off the wider streets near the Huangpu.',
    architecture: {
      street: { roof: 'gable', frontage: 'stone', masonry: 0xa68d82, roofing: 0x554a46, trim: 0xd9c9ad, roofPitch: 1.03, floors: [2, 3] },
      center: { roof: 'setback', frontage: 'glass', masonry: 0x9daeb8, roofing: 0x586e79, trim: 0xced4ca, floors: [6, 12] },
    },
    architectureCue: 'Brick lane houses with pale shikumen-style surrounds contrast with taller waterfront offices.',
  },
  guangzhou: {
    streets: { pattern: 'lanes', blocks: [1.20, 1.08], skew: -15, center: [0.10, -0.06], links: 0.07 },
    streetCue: 'Long Xiguan shopping streets are fed by shorter side lanes.',
    architecture: {
      street: { roof: 'terrace', frontage: 'arcade', masonry: 0xb8b3a5, roofing: 0x8d8c81, trim: 0xe2d0b3, floors: [2, 4] },
      center: { roof: 'setback', frontage: 'balcony', masonry: 0xbbc1a9, roofing: 0x647e78, trim: 0xd2ccb1, floors: [6, 10] },
    },
    architectureCue: 'Qilou-style ground-floor arcades and narrow upper shop-house fronts shade the street.',
  },
  cairo: {
    streets: { pattern: 'lanes', blocks: [1.18, 1.29], skew: 21, center: [0.12, 0.05], links: 0.14 },
    streetCue: 'Small, crooked passages step down in width from the main market streets.',
    architecture: {
      street: { roof: 'terrace', frontage: 'screen', masonry: 0xd3ab77, roofing: 0xb29675, trim: 0x765344, floors: [2, 4] },
      center: { roof: 'terrace', frontage: 'arcade', masonry: 0xdfc498, roofing: 0x9d846f, trim: 0xc29c66, floors: [3, 7] },
    },
    architectureCue: 'Flat terraces, buff masonry, and projecting screened windows recall historic Cairo.',
  },
  manila: {
    streets: { pattern: 'grid', blocks: [1.22, 1.12], skew: 10, center: [-0.19, -0.16], links: 0.035 },
    streetCue: 'Short, closely spaced blocks recall the Intramuros survey near the bay.',
    architecture: {
      street: { roof: 'hip', frontage: 'timber', masonry: 0xc4a98c, roofing: 0xa45637, trim: 0x745246, roofPitch: 1.05, floors: [2, 3] },
      center: { roof: 'gable', frontage: 'arcade', masonry: 0xd8c4a3, roofing: 0xa45f4b, trim: 0xe8d7b5, floors: [3, 6] },
    },
    architectureCue: 'Bahay na bato-inspired timber upper floors sit over stone fronts beneath clay-tile roofs.',
  },
  kolkata: {
    streets: { pattern: 'lanes', blocks: [1.16, 0.96], skew: 11, center: [-0.12, 0.22], links: 0.055 },
    streetCue: 'Narrow northern market lanes run off longer streets serving the Hooghly wharves.',
    architecture: {
      street: { roof: 'terrace', frontage: 'balcony', masonry: 0x9e5341, roofing: 0x99877c, trim: 0xd3a980, floors: [2, 3] },
      center: { roof: 'hip', frontage: 'brick', masonry: 0xad6454, roofing: 0x69605b, trim: 0xd8bf99, floors: [4, 6] },
    },
    architectureCue: 'Red brick and shaded iron-style balconies borrow from Bow Barracks and older Kolkata housing.',
  },
  seoul: {
    streets: { pattern: 'superblocks', blocks: [0.89, 1.19], skew: -18, center: [-0.18, 0.12], links: 0.15 },
    streetCue: 'Main avenues serve larger blocks while shorter hillside streets follow the slope.',
    architecture: {
      street: { roof: 'eaves', frontage: 'timber', masonry: 0xc5ae91, roofing: 0x42494b, trim: 0x724833, roofPitch: 1.17, floors: [1, 2] },
      center: { roof: 'setback', frontage: 'glass', masonry: 0xc3bfb3, roofing: 0x576a6b, trim: 0xacbbbe, floors: [6, 11] },
    },
    architectureCue: 'Low Bukchon-style tiled eaves give way to larger, pale modern blocks.',
  },
  karachi: {
    streets: { pattern: 'grid', blocks: [0.88, 1.22], skew: -9, center: [0.12, -0.18], links: 0.08 },
    streetCue: 'Long port blocks open into shorter market links inspired by Saddar.',
    architecture: {
      street: { roof: 'terrace', frontage: 'stone', masonry: 0xc7a477, roofing: 0x89725a, trim: 0xe2c795, floors: [2, 3] },
      center: { roof: 'hip', frontage: 'balcony', masonry: 0xc8a883, roofing: 0x7d6c60, trim: 0xf1d6a2, roofPitch: 0.78, floors: [3, 6] },
    },
    architectureCue: 'Buff sandstone, carved surrounds, and shaded projecting verandahs mark the port wards.',
  },
  'sao-paulo': {
    streets: { pattern: 'diagonal', blocks: [1.05, 0.96], skew: 18, center: [-0.13, 0.16], links: 0.11 },
    streetCue: 'A diagonal street threads the sloping grid, as in the ridge-and-valley streets of the historic center.',
    architecture: {
      street: { roof: 'terrace', frontage: 'bands', masonry: 0xce9876, roofing: 0x9d6651, trim: 0xd8be88, floors: [2, 4] },
      center: { roof: 'setback', frontage: 'bands', masonry: 0xb7b0a0, roofing: 0x7b7b71, trim: 0xd6d0bb, floors: [6, 12] },
    },
    architectureCue: 'Terraced rooflines meet tall setback buildings with the horizontal bands of Brazilian modernism.',
  },
  bangkok: {
    streets: { pattern: 'lanes', blocks: [1.07, 1.29], skew: -11, center: [0.16, -0.10], links: 0.065 },
    streetCue: 'Long riverside commercial blocks break into staggered Talat Noi-inspired lanes.',
    architecture: {
      street: { roof: 'gable', frontage: 'arcade', masonry: 0xd5bc8f, roofing: 0xa85d41, trim: 0x47766a, roofPitch: 0.84, floors: [2, 4] },
      center: { roof: 'terrace', frontage: 'bands', masonry: 0xbcbda2, roofing: 0x84907b, trim: 0xce9d6b, floors: [4, 8] },
    },
    architectureCue: 'Narrow terracotta shop roofs and shaded ground floors sit beside flatter concrete blocks.',
  },
  'mexico-city': {
    streets: { pattern: 'diagonal', blocks: [1.06, 1.05], skew: -24, center: [0.15, -0.14], links: 0.04 },
    streetCue: 'Square surveyed blocks and plazas meet a broad, Reforma-inspired diagonal.',
    architecture: {
      street: { roof: 'terrace', frontage: 'stone', masonry: 0xa76e5b, roofing: 0xa98472, trim: 0xdec2a1, floors: [2, 4] },
      center: { roof: 'hip', frontage: 'arcade', masonry: 0xb58f77, roofing: 0x66534e, trim: 0xdeccb0, roofPitch: 0.71, floors: [3, 7] },
    },
    architectureCue: 'Dark volcanic-stone colors and pale cantera-style surrounds frame flat roofs and plazas.',
  },
  lahore: {
    streets: { pattern: 'lanes', blocks: [1.21, 1.05], skew: -21, center: [-0.14, -0.06], links: 0.145 },
    streetCue: 'Walled City bazaar roads feed twisting lanes with staggered connections.',
    architecture: {
      street: { roof: 'terrace', frontage: 'timber', masonry: 0xac6850, roofing: 0xa17d68, trim: 0x774934, floors: [2, 3] },
      center: { roof: 'terrace', frontage: 'screen', masonry: 0xcb865e, roofing: 0x916b51, trim: 0x8a5538, floors: [3, 5] },
    },
    architectureCue: 'Exposed brick frames projecting jharoka-inspired timber bays and shaded upper floors.',
  },
  istanbul: {
    streets: { pattern: 'lanes', blocks: [0.94, 1.21], skew: 24, center: [0.20, -0.15], links: 0.13 },
    streetCue: 'Offset streets climb the shoreline in a pattern inspired by hilly Zeyrek.',
    architecture: {
      street: { roof: 'hip', frontage: 'timber', masonry: 0xa28777, roofing: 0x8f5445, trim: 0x664e42, roofPitch: 1.20, floors: [2, 4] },
      center: { roof: 'hip', frontage: 'balcony', masonry: 0xd0b4a3, roofing: 0x925349, trim: 0x694d44, roofPitch: 0.85, floors: [3, 7] },
    },
    architectureCue: 'Close-set timber bays and sloping tile roofs sit above the Bosphorus shore.',
  },
  moscow: {
    streets: { pattern: 'radial', blocks: [0.88, 0.90], skew: -19, center: [0.18, 0.16], links: 0.13 },
    streetCue: 'Avenues converge at a hub with curved connections inspired by Moscow’s ring streets.',
    architecture: {
      street: { roof: 'hip', frontage: 'stone', masonry: 0xb7a38f, roofing: 0x807971, trim: 0xd6c4aa, roofPitch: 0.81, floors: [3, 5] },
      center: { roof: 'setback', frontage: 'stone', masonry: 0xc7b69a, roofing: 0x5f6561, trim: 0xded0b1, floors: [6, 11] },
    },
    architectureCue: 'Heavy plaster and stone fronts, formal cornices, and stepped crowns define the major streets.',
  },
  'ho-chi-minh-city': {
    streets: { pattern: 'lanes', blocks: [1.20, 1.36], skew: 15, center: [0.11, -0.12], links: 0.10 },
    streetCue: 'Fine-grained hẻm lanes tuck behind the wider boulevards of the river district.',
    architecture: {
      street: { roof: 'terrace', frontage: 'balcony', masonry: 0xd9b982, roofing: 0xa49e8a, trim: 0x4d8382, floors: [3, 5] },
      center: { roof: 'mansard', frontage: 'arcade', masonry: 0xdcc091, roofing: 0x7f6260, trim: 0xe8d2a8, roofPitch: 0.85, floors: [4, 8] },
    },
    architectureCue: 'Tall, narrow shop-house balconies stand alongside French-influenced civic frontages.',
  },
  'buenos-aires': {
    streets: { pattern: 'diagonal', blocks: [1.13, 1.11], skew: 23, center: [0.12, 0.12], links: 0.03 },
    streetCue: 'A diagonal avenue cuts across near-square damero blocks inland of the docks.',
    architecture: {
      street: { roof: 'mansard', frontage: 'balcony', masonry: 0xd2beb1, roofing: 0x526369, trim: 0x8c6765, roofPitch: 0.90, floors: [3, 5] },
      center: { roof: 'mansard', frontage: 'stone', masonry: 0xd6cab5, roofing: 0x4f5a68, trim: 0xe9dac2, roofPitch: 1.18, floors: [5, 8] },
    },
    architectureCue: 'Wrought balcony forms, pale cornices, and steep mansards recall Avenida de Mayo.',
  },
  'new-york-city': {
    streets: { pattern: 'grid', blocks: [0.82, 1.40], skew: 0, center: [0, -0.06], links: 0.03 },
    streetCue: 'Long Manhattan blocks sit between wider avenues and evenly spaced cross streets.',
    architecture: {
      street: { roof: 'terrace', frontage: 'stoop', masonry: 0x986752, roofing: 0x635a55, trim: 0x6c4e43, floors: [3, 4] },
      center: { roof: 'setback', frontage: 'brick', masonry: 0xb49a82, roofing: 0x6d6a62, trim: 0xd6c4a3, roofPitch: 1.24, floors: [7, 14] },
    },
    architectureCue: 'Brownstone stoops and dark cornices meet stepped commercial towers.',
  },
};
