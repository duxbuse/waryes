import { AuthoritativeGame as Simulation, type AuthoritativeGameConfig as SimulationConfig } from '@shared/simulation/AuthoritativeGame';
import { getUnitById, getWeaponById } from './ServerDataLoader';

export type { AuthoritativeGameMessage, BroadcastFn, PublicMatchState, PublicCaptureZoneState } from '@shared/simulation/AuthoritativeGame';
export type AuthoritativeGameConfig = Omit<SimulationConfig, 'data'>;

/** Supply server-loaded game data while sharing the complete match simulation. */
export class AuthoritativeGame extends Simulation {
  constructor(config: AuthoritativeGameConfig) {
    super({ ...config, data: { getUnitById, getWeaponById } });
  }
}
export { serializeUnitState } from '@shared/simulation/AuthoritativeGame';
