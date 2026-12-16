import { getUnitById, getWeaponById } from '@shared/data/gameData';
import { runHeadlessMatch, type HeadlessMatch } from '@shared/simulation/HeadlessMatch';

self.onmessage = ({ data }: MessageEvent<HeadlessMatch>) => {
  self.postMessage(runHeadlessMatch(data, { getUnitById, getWeaponById }));
};
