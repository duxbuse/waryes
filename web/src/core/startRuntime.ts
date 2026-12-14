import type { MultiplayerManager } from '../game/managers/MultiplayerManager';
import { Game } from './Game';
import { ScreenManager, ScreenType } from './ScreenManager';
import { showBackground, hideBackground } from '../ui/BackgroundCanvas';
import type { TextureWarmupService } from '../game/textures/textureWarmup';

export async function startRuntime(screens: ScreenManager, textureWarmupService: TextureWarmupService, multiplayer?: MultiplayerManager) {
  const canvas = document.getElementById('game-canvas') as HTMLCanvasElement;
  const game = new Game(canvas, textureWarmupService, screens, multiplayer);
  await game.initialize();

  // Create battle screen (just a placeholder - battle uses the 3D canvas)
  const battleScreen = {
    type: ScreenType.Battle,
    element: document.createElement('div'),
    onEnter: () => {
      // Hide animated background during battle to protect 60 FPS budget
      hideBackground();
      document.body.classList.add('battle-active');
    },
    onExit: () => {
      // Restore animated background when leaving battle
      showBackground();
      document.body.classList.remove('battle-active');
    },
  };
  battleScreen.element.id = 'battle-screen';
  battleScreen.element.classList.add('battle-active');
  // IMPORTANT: Allow clicks to pass through to the canvas
  battleScreen.element.style.pointerEvents = 'none';

  game.screenManager.registerScreen(battleScreen);

  game.start();
  if (import.meta.env.DEV || import.meta.env.MODE === 'e2e') {
    (window as unknown as { game: Game }).game = game;
  }
  return game;
}
