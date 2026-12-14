import workerUrl from './battleWorker.ts?worker&url';
import type { GameCommand } from '@shared/multiplayer/CommandProtocol';
import type { BattleFrame, SkirmishSetup } from '@shared/simulation/SkirmishSimulation';

export type BattleMessage =
  | { type: 'consumed' }
  | { type: 'start'; setup: SkirmishSetup }
  | { type: 'pause'; paused: boolean }
  | { type: 'order'; command: GameCommand };

/** Each battle owns its worker. No callbacks survive a rematch or a trip back to the menu. */
export class LocalBattle {
  private readonly worker = new Worker(workerUrl, { type: 'module' });
  private disposed = false;
  constructor(setup: SkirmishSetup, onFrame: (frame: BattleFrame) => void, onError: (error: ErrorEvent) => void) {
    this.worker.onmessage = (e: MessageEvent<BattleFrame>) => {
      onFrame(e.data);
      if (!this.disposed) this.send({ type: 'consumed' });
    };
    this.worker.onerror = onError;
    this.send({ type: 'start', setup });
  }
  private send(message: BattleMessage): void {
    this.worker.postMessage(message);
  }
  submit(command: GameCommand): void {
    this.send({ type: 'order', command });
  }
  setPaused(paused: boolean): void {
    this.send({ type: 'pause', paused });
  }
  dispose(): void {
    this.disposed = true;
    this.worker.onmessage = null;
    this.worker.onerror = null;
    this.worker.terminate();
  }
}
