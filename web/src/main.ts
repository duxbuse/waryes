/** Open the menu without importing WebGL, audio, map generation or battle code. */
// Self-hosted fonts (no external Google Fonts dependency)
import '@fontsource/cinzel/400.css';
import '@fontsource/cinzel/700.css';
import '@fontsource/cinzel/900.css';
import '@fontsource/playfair-display-sc/400.css';
import '@fontsource/playfair-display-sc/700.css';
import '@fontsource/playfair-display-sc/900.css';
import '@fontsource/crimson-pro/300.css';
import '@fontsource/crimson-pro/400.css';
import '@fontsource/crimson-pro/600.css';
import '@fontsource/crimson-pro/700.css';
import '@fontsource/share-tech-mono/400.css';
import './styles/theme.css';
import './styles/presentation.css';
import './styles/skirmish.css';
import './styles/battle.css';
import type { MultiplayerManager } from './game/managers/MultiplayerManager';
import type { Game } from './core/Game';
import { LoadingScreen } from './core/LoadingScreen';
import { ScreenManager, ScreenType, type Screen } from './core/ScreenManager';
import { initBackground, showBackground } from './ui/BackgroundCanvas';
import { createMainMenuScreen } from './screens/MainMenuScreen';
import { showConfirmDialog, showNotification } from './core/UINotifications';
import { registerPwaServiceWorker } from './pwa/pwa';
import { ACTIVE_MATCH_KEY } from './game/managers/activeMatchKey';
import type { TextureWarmupService } from './game/textures/textureWarmup';

const loading = new LoadingScreen();

async function main() {
  void registerPwaServiceWorker({
    isProductionLike: import.meta.env.PROD,
    serviceWorkerContainer: navigator.serviceWorker,
  });

  const screens = new ScreenManager();
  const home = () => screens.switchTo(ScreenType.MainMenu);
  let game: Game | undefined;
  let textures: TextureWarmupService | undefined;
  async function getTextures() {
    const { createBrowserTextureWarmupService } = await import('./game/textures/textureWarmup');
    return textures ??= createBrowserTextureWarmupService();
  }

  // Retain form state between visits. A failed import leaves the current screen usable.
  function registerOnce(create: () => Promise<Screen>) {
    let screen: Screen | undefined;
    return async () => {
      if (!screen) {
        screen = await create();
        screens.registerScreen(screen);
      }
      return screen.type;
    };
  }
  const settings = registerOnce(async () => {
    const [{ createSettingsScreen }, service] = await Promise.all([import('./screens/SettingsScreen'), getTextures()]);
    return createSettingsScreen({ onBack: () => game ? game.closeSettings() : home() }, service);
  });
  const armoury = registerOnce(async () => {
    const [{ createArmouryScreen }, { setCachedFriendTestDeckId }, { DEFAULT_MAP_SIZE }] = await Promise.all([
      import('./screens/ArmouryScreen'), import('./data/friendTestDecks'), import('@shared/data/mapSizes'),
    ]);
    return createArmouryScreen({
      onBack: home,
      onSaveDeck: deck => setCachedFriendTestDeckId(deck.id),
      onTestDeck: deck => open(async () => {
        const engine = await runtime();
        await engine.startSkirmish(deck, DEFAULT_MAP_SIZE, 45, [{ type: 'YOU', difficulty: 'Medium' }],
          [{ type: 'CPU', difficulty: 'Medium', deckId: 'starter_vanguard_1st_veteran' }]);
      }, 'Preparing test battle…'),
    });
  });

  let multiplayer: MultiplayerManager | undefined;
  async function online() {
    if (multiplayer) return multiplayer;
    const [{ registerOnlineScreens }, service] = await Promise.all([import('./core/onlineScreens'), getTextures()]);
    multiplayer = registerOnlineScreens(screens, service, runtime, game?.multiplayerManager);
    return multiplayer;
  }

  async function runtime() {
    if (game) return game;
    // Pause can open settings synchronously, even on a fresh reconnect.
    const [{ startRuntime }, service] = await Promise.all([import('./core/startRuntime'), getTextures(), settings()]);
    game = await startRuntime(screens, service, multiplayer);
    return game;
  }

  let busy = false;
  async function open(task: () => Promise<void>, message = 'Loading…') {
    if (busy) return;
    busy = true;
    loading.updateLoadingScreen(30, message);
    try {
      await task();
    } catch (error) {
      showNotification(error instanceof Error ? error.message : String(error), 5000);
    } finally {
      busy = false;
      loading.hideLoadingScreen();
    }
  }

  const skirmish = registerOnce(async () => {
    const [{ createSkirmishSetupScreen }, { gameRNG }, service] = await Promise.all([
      import('./screens/SkirmishSetupScreen'), import('./game/utils/DeterministicRNG'), getTextures(),
    ]);
    return createSkirmishSetupScreen({
      onBack: home,
      onStartBattle: config => open(async () => {
        if (!config.deck) return;
        const engine = await runtime();
        await engine.startSkirmish(config.deck, config.mapSize, config.mapSeed, config.team1, config.team2,
          config.biome, config.existingMap, config.textureTier, config.urbanCity);
      }, 'Preparing battlefield…'),
      onHostOnline: config => open(async () => {
        const manager = await online();
        if (!config.deck) throw new Error('Select a deck before hosting');
        const { lobbyDeckSelection } = await import('./data/friendTestDecks');
        const { deckId, customDeck } = lobbyDeckSelection(config.deck);
        const mapSelection = config.urbanCity
          ? { urbanCity: config.urbanCity }
          : config.biome ? { biome: config.biome } : undefined;
        await manager.createLobby(config.mapSize, deckId, config.mapSeed, mapSelection, customDeck);
        if (screens.getCurrentScreen() === ScreenType.SkirmishSetup) screens.switchTo(ScreenType.GameLobby);
        else manager.leaveLobby();
      }, 'Creating online lobby…'),
    }, gameRNG, service);
  });

  const login = registerOnce(async () => {
    const [{ createLoginScreen }, { createRegisterScreen }] = await Promise.all([
      import('./screens/LoginScreen'), import('./screens/RegisterScreen'),
    ]);
    screens.registerScreen(createRegisterScreen({
      onRegisterSuccess: home, onBackToLogin: () => screens.switchTo(ScreenType.Login),
    }));
    return createLoginScreen({
      onLoginSuccess: home, onRegister: () => screens.switchTo(ScreenType.Register), onGuest: home,
    });
  });

  screens.registerScreen(createMainMenuScreen({
    onSkirmish: () => open(async () => screens.switchTo(await skirmish())),
    onArmoury: () => open(async () => screens.switchTo(await armoury())),
    onSettings: () => open(async () => screens.switchTo(await settings())),
    onJoinGame: () => open(async () => {
      await online();
      screens.switchTo(ScreenType.JoinGame);
    }),
    onLogin: () => open(async () => screens.switchTo(await login())),
    onLogout: () => open(async () => {
      const { logout } = await import('./api/AuthApi');
      await logout();
      home();
    }),
    onQuit: async () => { if (await showConfirmDialog('Are you sure you want to quit?')) window.close(); },
  }));

  initBackground(Math.random);
  showBackground();
  home();
  loading.hideLoadingScreen();

  if (sessionStorage.getItem(ACTIVE_MATCH_KEY)) {
    await open(async () => {
      const manager = await online();
      const engine = await runtime();
      const reconnect = await manager.reconnectSavedMatch();
      if (reconnect?.session && reconnect.snapshot) {
        await engine.restoreMultiplayerBattle(reconnect.session, reconnect.snapshot);
      } else if (reconnect) {
        screens.switchTo(ScreenType.GameLobby);
      }
    }, 'Restoring multiplayer match…');
  }
  if (new URLSearchParams(location.search).get('benchmark') === 'true') {
    (await runtime()).benchmarkManager.startBenchmark();
  }
}

// The module script runs after the document has been parsed.
void main().catch(error => loading.showLoadingError(error instanceof Error ? error.message : String(error)));
