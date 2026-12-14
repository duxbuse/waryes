import type { AuthoritativeStateSnapshot } from '@shared/multiplayer/AuthoritativeState';
import { LoadingScreen } from './LoadingScreen';
import type { Game } from './Game';
import { ScreenManager, ScreenType } from './ScreenManager';
import { showNotification } from './UINotifications';
import { JoinGameScreen } from '../screens/JoinGameScreen';
import { GameLobbyScreen } from '../screens/GameLobbyScreen';
import { MultiplayerManager } from '../game/managers/MultiplayerManager';
import { getPreferredTextureTier } from '../game/textures/textureSettings';
import { gameRNG } from '../game/utils/DeterministicRNG';
import type { TextureWarmupService } from '../game/textures/textureWarmup';

export function registerOnlineScreens(
  screenManager: ScreenManager,
  textureWarmupService: TextureWarmupService,
  runtime: () => Promise<Game>,
  multiplayerManager = new MultiplayerManager(() => gameRNG.next()),
) {
  const startMultiplayerBattle: Game['startMultiplayerBattle'] = async (seed, size, deck, team, initial, selection) => {
    // The server can send the opening snapshot while the engine is downloading.
    let latest = initial;
    const lobby = multiplayerManager.getCurrentLobby()?.code;
    multiplayerManager.on('state_snapshot', (snapshot: AuthoritativeStateSnapshot) => {
      if (snapshot.lobbyCode === lobby && snapshot.playerId === multiplayerManager.getPlayerId()
        && (!latest || snapshot.tick >= latest.tick)) latest = snapshot;
    });
    const loading = new LoadingScreen();
    loading.updateLoadingScreen(30, 'Preparing online deployment…');
    try {
      const engine = await runtime();
      await engine.startMultiplayerBattle(seed, size, deck, team, latest, selection);
    } finally {
      loading.hideLoadingScreen();
    }
  };
  const game = { screenManager, multiplayerManager, startMultiplayerBattle };
  const joinGameScreen = new JoinGameScreen(game);
  const gameLobbyScreen = new GameLobbyScreen(game);

  multiplayerManager.on('lobby_joined', () => {
    screenManager.switchTo(ScreenType.GameLobby);
  });
  multiplayerManager.on('error', (message: string) => showNotification(message, 5000));

  screenManager.registerScreen({
    type: ScreenType.JoinGame,
    element: joinGameScreen.getElement(),
    onEnter: () => joinGameScreen.show(),
    onExit: () => joinGameScreen.hide(),
  });
  screenManager.registerScreen({
    type: ScreenType.GameLobby,
    element: gameLobbyScreen.getElement(),
    onEnter: () => {
      gameLobbyScreen.show();
      void getPreferredTextureTier().then(tier => textureWarmupService.warmupTextureTier(tier));
    },
    onExit: () => gameLobbyScreen.hide(),
  });
  return multiplayerManager;
}
