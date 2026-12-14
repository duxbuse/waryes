import type { UrbanCityId } from './urbanCityProfiles';

export interface UrbanStreetscape {
  readonly carStyle: 'compact' | 'saloon' | 'utility';
  readonly driveSide: 'left' | 'right';
  readonly carColors: readonly [number, number, number];
  readonly parking?: number;
  readonly trees: 'broadleaf' | 'palm' | 'columnar' | 'sparse';
  readonly treeColor?: number;
  readonly market: 'striped' | 'canvas' | 'umbrella';
  readonly marketColors: readonly [number, number];
}

export interface UrbanShopSigns {
  readonly labels: readonly [string, string, string];
  readonly fallback?: readonly [string, string, string];
  readonly backgrounds: readonly [number, number, number];
  readonly style: 'fascia' | 'blade' | 'painted' | 'lightbox';
}

export interface UrbanStreetDetails {
  readonly streetscape: UrbanStreetscape;
  readonly shopSigns: UrbanShopSigns;
}

export const MELBOURNE_STREETSCAPE: UrbanStreetscape = {
  carStyle: 'saloon', driveSide: 'left', carColors: [0xc8c6bd, 0x58728a, 0x974b39], parking: 0.66,
  trees: 'broadleaf', treeColor: 0x809269, market: 'striped', marketColors: [0x486d6d, 0xe9dac0],
};

export const MELBOURNE_SHOP_SIGNS: UrbanShopSigns = {
  labels: ['MILK BAR', 'COFFEE', 'BAKERY'], backgrounds: [0x1c5658, 0x70423b, 0x353847], style: 'fascia',
};

// Street furniture draws on the selected district. Store names are generic trade descriptions.
export const urbanStreetDetails: Readonly<Record<UrbanCityId, UrbanStreetDetails>> = {
  jakarta: {
    streetscape: { carStyle: 'utility', driveSide: 'left', carColors: [0xbfc6be, 0x537f7d, 0x9b463c], parking: 0.68,
      trees: 'palm', treeColor: 0x648b4e, market: 'canvas', marketColors: [0x356d5a, 0xc7925e] },
    shopSigns: { labels: ['TOKO', 'KOPI', 'ROTI'], backgrounds: [0xa64b35, 0x245950, 0x744e3e], style: 'painted' },
  },
  dhaka: {
    streetscape: { carStyle: 'compact', driveSide: 'left', carColors: [0xd0c9b9, 0x437b65, 0x728c94], parking: 0.49,
      trees: 'broadleaf', treeColor: 0x5d8543, market: 'canvas', marketColors: [0x346a86, 0xcf8752] },
    shopSigns: { labels: ['বাজার', 'চা', 'মিষ্টি'], fallback: ['BAZAR', 'CHA', 'MISHTI'],
      backgrounds: [0x2b6653, 0x933f33, 0x3a5883], style: 'painted' },
  },
  tokyo: {
    streetscape: { carStyle: 'compact', driveSide: 'left', carColors: [0xd7d3c1, 0x9eafbe, 0x648478], parking: 0.46,
      trees: 'broadleaf', treeColor: 0x708f63, market: 'canvas', marketColors: [0x3b4d71, 0xc1654b] },
    shopSigns: { labels: ['八百屋', '喫茶', 'パン屋'], fallback: ['YAOYA', 'KISSA', 'PANYA'],
      backgrounds: [0x234850, 0x7d352b, 0x514838], style: 'blade' },
  },
  'new-delhi': {
    streetscape: { carStyle: 'compact', driveSide: 'left', carColors: [0xd2c4ab, 0xa8544c, 0x637e87], parking: 0.57,
      trees: 'broadleaf', treeColor: 0x7c9254, market: 'umbrella', marketColors: [0x9e3737, 0xd99a3c] },
    shopSigns: { labels: ['दुकान', 'चाय', 'मिठाई'], fallback: ['DUKAAN', 'CHAI', 'MITHAI'],
      backgrounds: [0xa74724, 0x31554a, 0x89453b], style: 'painted' },
  },
  shanghai: {
    streetscape: { carStyle: 'saloon', driveSide: 'right', carColors: [0xc7ccce, 0x735c54, 0x455d71], parking: 0.47,
      trees: 'broadleaf', treeColor: 0x778e55, market: 'canvas', marketColors: [0x8f4442, 0xd4c3a1] },
    shopSigns: { labels: ['杂货', '茶馆', '点心'], fallback: ['ZAHUO', 'CHAGUAN', 'DIANXIN'],
      backgrounds: [0x653130, 0x3a544a, 0x47342d], style: 'blade' },
  },
  guangzhou: {
    streetscape: { carStyle: 'saloon', driveSide: 'right', carColors: [0xc8cbc1, 0xa24d42, 0x697691], parking: 0.56,
      trees: 'broadleaf', treeColor: 0x56814c, market: 'striped', marketColors: [0x3e845a, 0xdec17e] },
    shopSigns: { labels: ['杂货', '茶楼', '烧味'], fallback: ['ZAAP FO', 'CAA LAU', 'SIU MEI'],
      backgrounds: [0x1c6856, 0x8d452e, 0x604841], style: 'lightbox' },
  },
  cairo: {
    streetscape: { carStyle: 'saloon', driveSide: 'right', carColors: [0xd2c6ac, 0x577986, 0x755448], parking: 0.72,
      trees: 'palm', treeColor: 0x7e924e, market: 'canvas', marketColors: [0xaa734f, 0xdac299] },
    shopSigns: { labels: ['بقالة', 'قهوة', 'عيش'], fallback: ['BAQQALA', 'QAHWA', 'EISH'],
      backgrounds: [0x3e6a53, 0x764c32, 0x345c75], style: 'painted' },
  },
  manila: {
    streetscape: { carStyle: 'utility', driveSide: 'right', carColors: [0xc7c9bf, 0x6883aa, 0xa04f3c], parking: 0.69,
      trees: 'palm', treeColor: 0x5f8650, market: 'umbrella', marketColors: [0x317e81, 0xcc674a] },
    shopSigns: { labels: ['TINDAHAN', 'KAPE', 'PANADERYA'], backgrounds: [0x256c63, 0x8e4229, 0x455786], style: 'fascia' },
  },
  kolkata: {
    streetscape: { carStyle: 'saloon', driveSide: 'left', carColors: [0xd69d36, 0xc2c2af, 0x426c73], parking: 0.63,
      trees: 'broadleaf', treeColor: 0x63804b, market: 'canvas', marketColors: [0x9d4248, 0xe0b46c] },
    shopSigns: { labels: ['দোকান', 'চা', 'মিষ্টি'], fallback: ['DOKAN', 'CHA', 'MISHTI'],
      backgrounds: [0x4a694f, 0x965137, 0x54466b], style: 'fascia' },
  },
  seoul: {
    streetscape: { carStyle: 'compact', driveSide: 'right', carColors: [0xd4d6cf, 0xaeb7c2, 0x526679], parking: 0.54,
      trees: 'columnar', treeColor: 0x7b965a, market: 'canvas', marketColors: [0x646880, 0xd1a269] },
    shopSigns: { labels: ['시장', '식당', '분식'], fallback: ['SIJANG', 'SIKDANG', 'BUNSIK'],
      backgrounds: [0x244a63, 0x8f4032, 0x4a673e], style: 'lightbox' },
  },
  karachi: {
    streetscape: { carStyle: 'utility', driveSide: 'left', carColors: [0xcabfad, 0x4b7580, 0x7f6652], parking: 0.70,
      trees: 'sparse', treeColor: 0x858c56, market: 'canvas', marketColors: [0x9a6842, 0xc0aa7e] },
    shopSigns: { labels: ['کریانہ', 'چائے', 'مٹھائی'], fallback: ['KIRYANA', 'CHAI', 'MITHAI'],
      backgrounds: [0x2a5d55, 0x4b5a7f, 0x82432f], style: 'fascia' },
  },
  'sao-paulo': {
    streetscape: { carStyle: 'compact', driveSide: 'right', carColors: [0xd2cbbb, 0x9c5256, 0x6f8099], parking: 0.72,
      trees: 'broadleaf', treeColor: 0x63854e, market: 'striped', marketColors: [0x466f5f, 0xd2bd54] },
    shopSigns: { labels: ['MERCEARIA', 'CAFÉ', 'PADARIA'], backgrounds: [0x395d3a, 0x634839, 0x823e40], style: 'fascia' },
  },
  bangkok: {
    streetscape: { carStyle: 'utility', driveSide: 'left', carColors: [0xc7c8b9, 0x8f506d, 0x5a8d68], parking: 0.62,
      trees: 'palm', treeColor: 0x5d8551, market: 'umbrella', marketColors: [0x3b8b8b, 0xdf8d3d] },
    shopSigns: { labels: ['ร้านชำ', 'กาแฟ', 'ข้าวแกง'], fallback: ['RAN CHAM', 'KAFAE', 'KHAO KAENG'],
      backgrounds: [0x276967, 0x6d4232, 0x993d42], style: 'lightbox' },
  },
  'mexico-city': {
    streetscape: { carStyle: 'compact', driveSide: 'right', carColors: [0xcdc2b6, 0x91535d, 0x578478], parking: 0.74,
      trees: 'columnar', treeColor: 0x748b58, market: 'striped', marketColors: [0xa54456, 0xeac98d] },
    shopSigns: { labels: ['ABARROTES', 'TAQUERÍA', 'PANADERÍA'], backgrounds: [0x2c6b5f, 0x953b40, 0x496586], style: 'painted' },
  },
  lahore: {
    streetscape: { carStyle: 'compact', driveSide: 'left', carColors: [0xcac1a9, 0x767e92, 0x9a553d], parking: 0.45,
      trees: 'broadleaf', treeColor: 0x7e8b4a, market: 'canvas', marketColors: [0x92463c, 0xd4ae7a] },
    shopSigns: { labels: ['بازار', 'چائے', 'کپڑا'], fallback: ['BAZAAR', 'CHAI', 'KAPRA'],
      backgrounds: [0x604a36, 0x36635e, 0x8b4c39], style: 'painted' },
  },
  istanbul: {
    streetscape: { carStyle: 'compact', driveSide: 'right', carColors: [0xc8c4b3, 0x47747d, 0x9b4c42], parking: 0.60,
      trees: 'columnar', treeColor: 0x5f794d, market: 'striped', marketColors: [0x9c4744, 0xe2ccab] },
    shopSigns: { labels: ['BAKKAL', 'ÇAY', 'FIRIN'], backgrounds: [0x923e37, 0x2b6360, 0x715138], style: 'blade' },
  },
  moscow: {
    streetscape: { carStyle: 'saloon', driveSide: 'right', carColors: [0xc1c5c1, 0x42596e, 0x8b5554], parking: 0.73,
      trees: 'columnar', treeColor: 0x6e8b56, market: 'canvas', marketColors: [0x52747b, 0xd0bc97] },
    shopSigns: { labels: ['ПРОДУКТЫ', 'ЧАЙ', 'ХЛЕБ'], fallback: ['PRODUKTY', 'CHAI', 'KHLEB'],
      backgrounds: [0x384e65, 0x685045, 0x823e43], style: 'fascia' },
  },
  'ho-chi-minh-city': {
    streetscape: { carStyle: 'compact', driveSide: 'right', carColors: [0xd7d0b9, 0x598a90, 0xa96843], parking: 0.53,
      trees: 'palm', treeColor: 0x638a4c, market: 'umbrella', marketColors: [0xb65142, 0xe1c34e] },
    shopSigns: { labels: ['TẠP HÓA', 'PHỞ', 'BÁNH MÌ'], backgrounds: [0x347c65, 0x813e3f, 0x65532f], style: 'lightbox' },
  },
  'buenos-aires': {
    streetscape: { carStyle: 'saloon', driveSide: 'right', carColors: [0xccc3ad, 0x63778b, 0x8b5d48], parking: 0.75,
      trees: 'broadleaf', treeColor: 0x809364, market: 'striped', marketColors: [0x526f87, 0xe2ca9d] },
    shopSigns: { labels: ['ALMACÉN', 'CAFÉ', 'PANADERÍA'], backgrounds: [0x2e675c, 0x554036, 0x884746], style: 'blade' },
  },
  'new-york-city': {
    streetscape: { carStyle: 'saloon', driveSide: 'right', carColors: [0xe5a132, 0xadafaa, 0x50657a], parking: 0.81,
      trees: 'broadleaf', treeColor: 0x778c56, market: 'umbrella', marketColors: [0x304f73, 0xd7a937] },
    shopSigns: { labels: ['BODEGA', 'DELI', 'BAKERY'], backgrounds: [0x2c5748, 0x7a362d, 0x344a61], style: 'fascia' },
  },
};
