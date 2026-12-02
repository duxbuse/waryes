import { GamePhase } from '@shared/core/GamePhase';
import type { AuthoritativeMatchResult } from '@shared/multiplayer/AuthoritativeState';

export interface VictoryScreenTopKiller {
  name: string;
  kills: number;
}

export interface VictoryScreenState {
  winner: AuthoritativeMatchResult['winner'];
  blueScore: number;
  redScore: number;
  timeString: string;
  reason?: AuthoritativeMatchResult['reason'];
  canPlayAgain?: boolean;
  details?: VictoryScreenStats;
}

export interface VictoryScreenStats {
  unitsDeployed: number;
  unitsLost: number;
  unitsDestroyed: number;
  creditsEarned: number;
  creditsSpent: number;
  heroOfMatch: VictoryScreenTopKiller | null;
  mostCostEffective: { name: string; ratio: number } | null;
  topKillers: VictoryScreenTopKiller[];
}

export interface VictoryScreenHandlers {
  onPlayAgain: () => void | Promise<void>;
  onMainMenu: () => void | Promise<void>;
}

export interface PauseMenuPlayerCard {
  name: string;
  deckName: string;
  badge?: string;
}

export interface PauseMenuState {
  team1Players: PauseMenuPlayerCard[];
  team2Players: PauseMenuPlayerCard[];
  canSurrender?: boolean;
}

export interface PauseMenuHandlers {
  onResume: () => void | Promise<void>;
  onSettings: () => void | Promise<void>;
  onSurrender: () => void | Promise<void>;
  onQuit: () => void | Promise<void>;
}

export interface DebugPanelState {
  fogOfWarEnabled: boolean;
  showPoolStats: boolean;
  verboseLogging: boolean;
  showTraversability: boolean;
  showFpsOverlay: boolean;
}

export interface DebugPanelHandlers {
  onFogOfWarToggle: (enabled: boolean) => void;
  onPoolStatsToggle: (enabled: boolean) => void;
  onVerboseToggle: (enabled: boolean) => void;
  onTraversabilityToggle: (enabled: boolean) => void;
  onFpsOverlayToggle: (enabled: boolean) => void;
}

export type DebugPanelConfig = DebugPanelState & DebugPanelHandlers;

export interface FpsOverlayState {
  currentFps: number;
  drawCalls: number;
  triangleCount: number;
  showPoolStats: boolean;
  vectorPoolStats: { active: number; total: number } | undefined;
  projectilePoolStats: { active: number; total: number } | undefined;
}

export class GameUIManager {
  private fpsOverlay: HTMLElement | null = null;
  private debugPanel: HTMLElement | null = null;
  private pauseMenu: HTMLElement | null = null;
  private showFpsOverlay = true;
  private victoryScreenBound = false;
  private pauseMenuBound = false;
  private startBattleButtonBound = false;

  public updatePhaseUI(phase: GamePhase): void {
    const phaseText = document.getElementById('phase-text');
    const startButton = document.querySelector<HTMLButtonElement>('#start-battle-btn');
    const topBar = document.getElementById('top-bar');
    const scoreDisplay = document.getElementById('score-display');
    const phaseIndicator = document.getElementById('phase-indicator');
    const minimap = document.getElementById('minimap');

    const inBattle = phase === GamePhase.Setup || phase === GamePhase.Battle;
    if (phase !== GamePhase.Battle) this.updateBattleClock();

    if (topBar) topBar.style.display = 'none';
    if (scoreDisplay) scoreDisplay.style.display = inBattle ? 'block' : 'none';
    if (phaseIndicator) phaseIndicator.style.display = phase === GamePhase.Setup ? 'block' : 'none';
    if (minimap) minimap.style.display = inBattle ? 'block' : 'none';

    if (phaseText) {
      if (phase === GamePhase.Setup) {
        phaseText.textContent = 'DEPLOYMENT';
        phaseText.className = 'phase-setup';
      } else if (phase === GamePhase.Battle) {
        phaseText.textContent = 'BATTLE';
        phaseText.className = 'phase-battle';
      }
    }

    if (startButton) {
      startButton.classList.toggle('visible', phase === GamePhase.Setup);
      startButton.disabled = false;
      startButton.textContent = 'START BATTLE';
    }
  }

  public updateBattleClock(secondsRemaining?: number): void {
    const clock = document.getElementById('battle-clock');
    if (!clock) return;

    clock.hidden = secondsRemaining === undefined;
    if (secondsRemaining !== undefined) {
      const minutes = String(Math.floor(secondsRemaining / 60)).padStart(2, '0');
      const seconds = String(secondsRemaining % 60).padStart(2, '0');
      const label = `Time left ${minutes}:${seconds}`;
      if (clock.textContent !== label) clock.textContent = label;
    }
  }

  public setWaitingForDeployment(waiting: boolean): void {
    const startButton = document.querySelector<HTMLButtonElement>('#start-battle-btn');
    if (startButton) {
      startButton.disabled = waiting;
      startButton.textContent = waiting ? 'WAITING FOR OPPONENT' : 'START BATTLE';
    }
  }

  public bindStartBattleButton(onStartBattle: () => void | Promise<void>): void {
    if (this.startBattleButtonBound) {
      return;
    }

    const startButton = document.getElementById('start-battle-btn');
    startButton?.addEventListener('click', () => {
      void onStartBattle();
    });

    this.startBattleButtonBound = true;
  }

  public createFpsOverlay(): void {
    if (this.fpsOverlay) {
      return;
    }

    this.fpsOverlay = document.createElement('div');
    this.fpsOverlay.id = 'fps-overlay';
    this.fpsOverlay.style.cssText = `
      position: fixed;
      top: 5px;
      right: 220px;
      background: rgba(0, 0, 0, 0.7);
      color: #0f0;
      font-family: monospace;
      font-size: 12px;
      padding: 6px 10px;
      border-radius: 4px;
      z-index: 10000;
      pointer-events: none;
    `;
    document.body.appendChild(this.fpsOverlay);
  }

  public updateFps(state: FpsOverlayState): void {
    if (this.fpsOverlay && this.showFpsOverlay) {
      let html = `
        FPS: ${state.currentFps}<br>
        Draw calls: ${state.drawCalls}<br>
        Triangles: ${state.triangleCount.toLocaleString()}
      `;

      if (state.showPoolStats && state.vectorPoolStats && state.projectilePoolStats) {
        html += `<br>
        <br>
        <strong>Pool Stats:</strong><br>
        VectorPool: ${state.vectorPoolStats.active}/${state.vectorPoolStats.total}<br>
        ProjectilePool: ${state.projectilePoolStats.active}/${state.projectilePoolStats.total}
        `;
      }

      this.fpsOverlay.innerHTML = html;
    }
  }

  public updateLoadingScreen(progress: number, text: string): void {
    const loadingScreen = document.getElementById('loading-screen');
    const loadingProgress = document.getElementById('loading-progress');
    const loadingText = document.getElementById('loading-text');

    if (!loadingScreen || !loadingProgress || !loadingText) {
      return;
    }

    loadingScreen.classList.remove('hidden');
    loadingProgress.style.width = `${progress}%`;
    loadingText.textContent = text;
    loadingText.style.color = '';
  }

  public showLoadingError(message: string): void {
    const loadingScreen = document.getElementById('loading-screen');
    const loadingText = document.getElementById('loading-text');

    if (!loadingScreen || !loadingText) {
      return;
    }

    loadingScreen.classList.remove('hidden');
    loadingText.textContent = `Error: ${message}`;
    loadingText.style.color = 'var(--red-glow, #ff4444)';
  }

  public hideLoadingScreen(): void {
    document.getElementById('loading-screen')?.classList.add('hidden');
  }

  public setFpsOverlayVisible(visible: boolean): void {
    this.showFpsOverlay = visible;
    if (this.fpsOverlay) {
      this.fpsOverlay.style.display = visible ? 'block' : 'none';
    }
  }

  public setDebugPanelVisible(visible: boolean): void {
    if (this.debugPanel) {
      this.debugPanel.style.display = visible ? 'block' : 'none';
    }
  }

  public bindPauseMenu(handlers: PauseMenuHandlers): void {
    if (this.pauseMenuBound) {
      return;
    }

    this.pauseMenu = document.getElementById('pause-menu');

    const resumeBtn = document.getElementById('pause-resume-btn');
    const settingsBtn = document.getElementById('pause-settings-btn');
    const surrenderBtn = document.getElementById('pause-surrender-btn');
    const quitBtn = document.getElementById('pause-quit-btn');

    resumeBtn?.addEventListener('click', () => {
      void handlers.onResume();
    });

    settingsBtn?.addEventListener('click', () => {
      void handlers.onSettings();
    });

    surrenderBtn?.addEventListener('click', () => {
      void handlers.onSurrender();
    });

    quitBtn?.addEventListener('click', () => {
      void handlers.onQuit();
    });

    this.pauseMenuBound = true;
  }

  public showPauseMenu(state: PauseMenuState): void {
    this.renderPauseMenuTeam('pause-team1-players', state.team1Players, false);
    this.renderPauseMenuTeam('pause-team2-players', state.team2Players, true);

    const surrenderButton = this.pauseMenu?.querySelector<HTMLButtonElement>('#pause-surrender-btn');
    if (surrenderButton) surrenderButton.hidden = state.canSurrender === false;

    if (this.pauseMenu) {
      this.pauseMenu.classList.add('visible');
    }
  }

  public setReconnectWaiting(waiting: boolean): void {
    const title = this.pauseMenu?.querySelector('h2');
    if (title) title.textContent = waiting ? 'WAITING FOR RECONNECT' : 'GAME PAUSED';

    const controls = this.pauseMenu?.querySelectorAll<HTMLButtonElement>('#pause-resume-btn, #pause-settings-btn');
    controls?.forEach(button => { button.disabled = waiting; });
  }

  public hidePauseMenu(): void {
    this.pauseMenu?.classList.remove('visible');
  }

  public createDebugPanel(config: DebugPanelConfig): void {
    if (this.debugPanel) {
      return;
    }

    this.debugPanel = document.createElement('div');
    this.debugPanel.id = 'debug-panel';
    this.debugPanel.style.cssText = `
      position: fixed;
      top: 5px;
      right: 5px;
      background: rgba(0, 0, 0, 0.85);
      color: #e0e0e0;
      font-family: monospace;
      font-size: 12px;
      padding: 10px;
      border-radius: 6px;
      z-index: 10001;
      min-width: 200px;
      border: 1px solid #444;
    `;

    const title = document.createElement('div');
    title.style.cssText = 'font-weight: bold; margin-bottom: 8px; color: var(--blue-primary, #00aaff); font-family: var(--font-mono, monospace); font-size: 13px;';
    title.textContent = 'DEBUG (F3)';
    this.debugPanel.appendChild(title);

    this.debugPanel.appendChild(this.createToggleRow('Fog of War', config.fogOfWarEnabled, enabled => config.onFogOfWarToggle(enabled)));
    this.debugPanel.appendChild(this.createToggleRow('Pool Stats', config.showPoolStats, enabled => config.onPoolStatsToggle(enabled)));
    this.debugPanel.appendChild(this.createToggleRow('Verbose Logging', config.verboseLogging, enabled => config.onVerboseToggle(enabled)));
    this.debugPanel.appendChild(this.createToggleRow('Navigation', config.showTraversability, enabled => config.onTraversabilityToggle(enabled)));
    this.debugPanel.appendChild(this.createToggleRow('FPS / Draw Calls', config.showFpsOverlay, enabled => config.onFpsOverlayToggle(enabled), true));

    document.body.appendChild(this.debugPanel);
  }

  public bindVictoryScreen(handlers: VictoryScreenHandlers): void {
    if (this.victoryScreenBound) {
      return;
    }

    const playAgainBtn = document.getElementById('victory-play-again-btn');
    const mainMenuBtn = document.getElementById('victory-main-menu-btn');

    playAgainBtn?.addEventListener('click', () => {
      void handlers.onPlayAgain();
    });

    mainMenuBtn?.addEventListener('click', () => {
      void handlers.onMainMenu();
    });

    this.victoryScreenBound = true;
  }

  public showVictoryScreen(state: VictoryScreenState): void {
    const victoryScreen = document.getElementById('victory-screen');
    const victoryText = document.getElementById('victory-text');
    const victorySubtitle = document.getElementById('victory-subtitle');

    if (!victoryScreen || !victoryText) {
      return;
    }

    const playAgainButton = victoryScreen.querySelector<HTMLButtonElement>('#victory-play-again-btn');
    if (playAgainButton) playAgainButton.hidden = state.canPlayAgain === false;

    const won = state.winner === 'player';
    const draw = state.winner === null;
    victoryText.textContent = draw ? 'DRAW' : won ? 'VICTORY!' : 'DEFEAT';
    victoryText.className = draw ? 'victory-text' : won ? 'victory-text victory-blue' : 'victory-text victory-red';
    if (victorySubtitle) {
      if (state.reason === 'forfeit') {
        victorySubtitle.textContent = won ? 'Your opponent forfeited the match.' : 'You forfeited the match.';
      } else if (state.reason === 'time_limit') {
        victorySubtitle.textContent = draw ? 'Time expired with the score tied.' : 'Time expired.';
      } else {
        victorySubtitle.textContent = won ? '"The Emperor Protects"' : '"We shall return..."';
      }
    }

    this.setTextContent('victory-score-blue', state.blueScore.toString());
    this.setTextContent('victory-score-red', state.redScore.toString());
    this.setTextContent('victory-time', state.timeString);

    const detailSections = victoryScreen.querySelectorAll<HTMLElement>('#victory-details-title, #victory-details, #victory-highlights');
    detailSections.forEach(section => { section.hidden = !state.details; });
    if (state.details) this.renderVictoryStats(state.details);

    victoryScreen.classList.add('visible');
  }

  private renderVictoryStats(state: VictoryScreenStats): void {
    this.setTextContent('victory-units-deployed', state.unitsDeployed.toString());
    this.setTextContent('victory-units-lost', state.unitsLost.toString());
    this.setTextContent('victory-units-destroyed', state.unitsDestroyed.toString());
    this.setTextContent('victory-credits-earned', state.creditsEarned.toString());
    this.setTextContent('victory-credits-spent', state.creditsSpent.toString());

    if (state.heroOfMatch) {
      this.setTextContent('hero-unit-name', state.heroOfMatch.name);
      this.setTextContent('hero-kills', `${state.heroOfMatch.kills} kills`);
    } else {
      this.setTextContent('hero-unit-name', '---');
      this.setTextContent('hero-kills', '0 kills');
    }

    if (state.mostCostEffective) {
      this.setTextContent('efficient-unit-name', state.mostCostEffective.name);
      this.setTextContent('efficient-ratio', `${state.mostCostEffective.ratio.toFixed(1)} kills/100cr`);
    } else {
      this.setTextContent('efficient-unit-name', '---');
      this.setTextContent('efficient-ratio', '0 kills/100cr');
    }

    const topKillersList = document.getElementById('top-killers-list');
    if (topKillersList) {
      topKillersList.innerHTML = '';

      if (state.topKillers.length > 0) {
        for (const [index, unit] of state.topKillers.entries()) {
          const row = document.createElement('div');
          row.className = 'killer-row';

          const rank = document.createElement('span');
          rank.className = 'killer-rank';
          rank.textContent = `${index + 1}.`;

          const name = document.createElement('span');
          name.className = 'killer-name';
          name.textContent = unit.name;

          const kills = document.createElement('span');
          kills.className = 'killer-kills';
          kills.textContent = `${unit.kills} kills`;

          row.append(rank, name, kills);
          topKillersList.appendChild(row);
        }
      } else {
        topKillersList.innerHTML = '<div class="killer-row"><span class="killer-name" style="color: #666;">No kills recorded</span></div>';
      }
    }

  }

  public hideVictoryScreen(): void {
    document.getElementById('victory-screen')?.classList.remove('visible');
  }

  public dispose(): void {
    this.fpsOverlay?.remove();
    this.debugPanel?.remove();
    this.fpsOverlay = null;
    this.debugPanel = null;
    this.pauseMenu = null;
  }

  private setTextContent(id: string, value: string): void {
    const element = document.getElementById(id);
    if (element) {
      element.textContent = value;
    }
  }

  private renderPauseMenuTeam(containerId: string, players: PauseMenuPlayerCard[], useFallback = false): void {
    const container = document.getElementById(containerId);
    if (!container) {
      return;
    }

    container.innerHTML = '';

    if (players.length === 0 && useFallback) {
      container.appendChild(this.createPausePlayerCard({
        name: 'CPU 1',
        deckName: 'AI Opponent',
      }));
      return;
    }

    for (const player of players) {
      container.appendChild(this.createPausePlayerCard(player));
    }
  }

  private createPausePlayerCard(player: PauseMenuPlayerCard): HTMLElement {
    const card = document.createElement('div');
    card.className = 'pause-player-card';

    if (player.badge) {
      card.classList.add('is-you');
    }

    const name = document.createElement('div');
    name.className = 'pause-player-name';
    name.textContent = player.name;

    if (player.badge) {
      const badge = document.createElement('span');
      badge.className = 'you-badge';
      badge.textContent = player.badge;
      name.appendChild(badge);
    }

    const deck = document.createElement('div');
    deck.className = 'pause-player-deck';
    deck.append('Deck: ');

    const deckName = document.createElement('span');
    deckName.className = 'deck-name';
    deckName.textContent = player.deckName;
    deck.appendChild(deckName);

    card.append(name, deck);
    return card;
  }

  private createToggleRow(
    labelText: string,
    checked: boolean,
    onChange: (checked: boolean) => void,
    marginTop = false,
  ): HTMLLabelElement {
    const label = document.createElement('label');
    label.style.cssText = `display: flex; align-items: center; gap: 6px; ${marginTop ? 'margin-top: 6px;' : 'margin-bottom: 6px;'} cursor: pointer;`;

    const checkbox = document.createElement('input');
    checkbox.type = 'checkbox';
    checkbox.checked = checked;
    checkbox.addEventListener('change', () => {
      onChange(checkbox.checked);
    });

    label.appendChild(checkbox);
    label.appendChild(document.createTextNode(labelText));
    return label;
  }
}
