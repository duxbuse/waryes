import { LoadingScreen } from '../../src/core/LoadingScreen';
import { describe, expect, it, vi, beforeEach } from 'vitest';
import { GamePhase } from '@shared/core/GamePhase';
import { GameUIManager } from '../../src/core/GameUIManager';

describe('GameUIManager', () => {
  beforeEach(() => {
    document.body.innerHTML = `
      <div id="loading-screen">
        <div id="loading-progress"></div>
        <div id="loading-text"></div>
      </div>
      <div id="phase-indicator"></div>
      <div id="minimap"></div>
      <div id="phase-text"></div>
      <button id="start-battle-btn"></button>
      <div id="pause-menu">
        <h2>GAME PAUSED</h2>
        <div id="pause-team1-players"></div>
        <div id="pause-team2-players"></div>
        <button id="pause-resume-btn"></button>
        <button id="pause-settings-btn"></button>
        <button id="pause-surrender-btn"></button>
        <button id="pause-quit-btn"></button>
      </div>
      <div id="victory-screen">
        <div id="victory-text"></div>
        <div id="victory-subtitle"></div>
        <span id="victory-score-blue"></span>
        <span id="victory-score-red"></span>
        <span id="victory-time"></span>
        <h3 id="victory-details-title">YOUR STATS</h3>
        <div id="victory-details">
          <span id="victory-units-deployed"></span>
          <span id="victory-units-lost"></span>
          <span id="victory-units-destroyed"></span>
          <span id="victory-credits-earned"></span>
          <span id="victory-credits-spent"></span>
          <div id="top-killers-list"></div>
        </div>
        <div id="victory-highlights">
          <span id="hero-unit-name"></span>
          <span id="hero-kills"></span>
          <span id="efficient-unit-name"></span>
          <span id="efficient-ratio"></span>
        </div>
        <button id="victory-play-again-btn"></button>
        <button id="victory-main-menu-btn"></button>
      </div>
    `;
  });

  it('locks pause controls while waiting for the other browser to reconnect', () => {
    const ui = new GameUIManager();
    ui.bindPauseMenu({ onResume: vi.fn(), onSettings: vi.fn(), onSurrender: vi.fn(), onQuit: vi.fn() });
    const resume = document.querySelector<HTMLButtonElement>('#pause-resume-btn');
    const settings = document.querySelector<HTMLButtonElement>('#pause-settings-btn');

    ui.setReconnectWaiting(true);

    expect(document.querySelector('#pause-menu h2')?.textContent).toBe('WAITING FOR RECONNECT');
    expect(resume?.disabled).toBe(true);
    expect(settings?.disabled).toBe(true);

    ui.setReconnectWaiting(false);

    expect(document.querySelector('#pause-menu h2')?.textContent).toBe('GAME PAUSED');
    expect(resume?.disabled).toBe(false);
    expect(settings?.disabled).toBe(false);
  });

  it('renders pause state and wires pause actions through the adapter', () => {
    const onResume = vi.fn();
    const onSettings = vi.fn();
    const onSurrender = vi.fn();
    const onQuit = vi.fn();
    const ui = new GameUIManager();

    ui.bindPauseMenu({
      onResume,
      onSettings,
      onSurrender,
      onQuit,
    });

    ui.showPauseMenu({
      team1Players: [
        { name: 'Player', deckName: 'Quick Start Deck', badge: 'YOU' },
        { name: 'CPU 1 (Medium)', deckName: 'Vanguard Skirmish Deck' },
      ],
      team2Players: [
        { name: 'CPU 1 (Hard)', deckName: 'AI Opponent' },
      ],
    });

    expect(document.getElementById('pause-menu')?.classList.contains('visible')).toBe(true);
    expect(document.getElementById('pause-team1-players')?.textContent).toContain('Player');
    expect(document.getElementById('pause-team1-players')?.textContent).toContain('Quick Start Deck');
    expect(document.getElementById('pause-team2-players')?.textContent).toContain('AI Opponent');

    document.getElementById('pause-resume-btn')?.dispatchEvent(new MouseEvent('click'));
    document.getElementById('pause-settings-btn')?.dispatchEvent(new MouseEvent('click'));
    document.getElementById('pause-surrender-btn')?.dispatchEvent(new MouseEvent('click'));
    document.getElementById('pause-quit-btn')?.dispatchEvent(new MouseEvent('click'));

    expect(onResume).toHaveBeenCalledTimes(1);
    expect(onSettings).toHaveBeenCalledTimes(1);
    expect(onSurrender).toHaveBeenCalledTimes(1);
    expect(onQuit).toHaveBeenCalledTimes(1);

    ui.hidePauseMenu();
    expect(document.getElementById('pause-menu')?.classList.contains('visible')).toBe(false);
  });

  it('updates the phase chrome and wires the start battle action through the adapter', () => {
    const onStartBattle = vi.fn();
    const ui = new GameUIManager();

    ui.bindStartBattleButton(onStartBattle);
    ui.updatePhaseUI(GamePhase.Setup);

    expect(document.getElementById('phase-indicator')?.style.display).toBe('block');
    expect(document.getElementById('minimap')?.style.display).toBe('block');
    expect(document.getElementById('phase-text')?.textContent).toBe('DEPLOYMENT');
    expect(document.getElementById('phase-text')?.className).toBe('phase-setup');
    expect(document.getElementById('start-battle-btn')?.classList.contains('visible')).toBe(true);

    document.getElementById('start-battle-btn')?.dispatchEvent(new MouseEvent('click'));
    expect(onStartBattle).toHaveBeenCalledTimes(1);

    ui.updatePhaseUI(GamePhase.Battle);
    expect(document.getElementById('phase-text')?.textContent).toBe('BATTLE');
    expect(document.getElementById('phase-text')?.className).toBe('phase-battle');
    expect(document.getElementById('phase-indicator')?.style.display).toBe('none');
    expect(document.getElementById('start-battle-btn')?.classList.contains('visible')).toBe(false);
  });

  it('restores the deployment button from server readiness', () => {
    const ui = new GameUIManager();
    const button = document.querySelector<HTMLButtonElement>('#start-battle-btn');

    ui.setWaitingForDeployment(true);
    expect(button?.disabled).toBe(true);
    expect(button?.textContent).toBe('WAITING FOR OPPONENT');

    ui.setWaitingForDeployment(false);
    expect(button?.disabled).toBe(false);
    expect(button?.textContent).toBe('START BATTLE');
  });

  it('builds the debug panel controls and forwards toggle state changes', () => {
    const onFogOfWarToggle = vi.fn();
    const onPoolStatsToggle = vi.fn();
    const onVerboseToggle = vi.fn();
    const onTraversabilityToggle = vi.fn();
    const onFpsOverlayToggle = vi.fn();
    const ui = new GameUIManager();

    ui.createDebugPanel({
      fogOfWarEnabled: true,
      showPoolStats: false,
      verboseLogging: true,
      showTraversability: false,
      showFpsOverlay: true,
      onFogOfWarToggle,
      onPoolStatsToggle,
      onVerboseToggle,
      onTraversabilityToggle,
      onFpsOverlayToggle,
    });

    const panel = document.getElementById('debug-panel');
    expect(panel).not.toBeNull();
    expect(panel?.style.display).toBe('');

    const checkboxes = panel?.querySelectorAll('input[type="checkbox"]');
    expect(checkboxes?.length).toBe(5);

    (checkboxes?.[0] as HTMLInputElement).click();
    (checkboxes?.[1] as HTMLInputElement).click();
    (checkboxes?.[2] as HTMLInputElement).click();
    (checkboxes?.[3] as HTMLInputElement).click();
    (checkboxes?.[4] as HTMLInputElement).click();

    expect(onFogOfWarToggle).toHaveBeenCalledWith(false);
    expect(onPoolStatsToggle).toHaveBeenCalledWith(true);
    expect(onVerboseToggle).toHaveBeenCalledWith(false);
    expect(onTraversabilityToggle).toHaveBeenCalledWith(true);
    expect(onFpsOverlayToggle).toHaveBeenCalledWith(false);

    ui.setDebugPanelVisible(true, 'ANGLE (NVIDIA, GeForce RTX 5070 Ti)');
    expect(panel?.textContent).toContain('GeForce RTX 5070 Ti');
    ui.setDebugPanelVisible(true, 'Mesa Intel Graphics');
    expect(panel?.textContent).toContain('Mesa Intel Graphics');
    expect(panel?.textContent).not.toContain('GeForce');
    ui.setDebugPanelVisible(false);
    expect(panel?.style.display).toBe('none');
  });

  it('updates the FPS overlay from runtime stats and respects visibility toggles', () => {
    const ui = new GameUIManager();

    ui.createFpsOverlay();
    ui.updateFps({
      currentFps: 60,
      drawCalls: 12,
      triangleCount: 3456,
      showPoolStats: true,
      vectorPoolStats: { active: 2, total: 5 },
      particlePoolStats: { active: 1, total: 4 },
    });

    expect(document.getElementById('fps-overlay')?.textContent).toContain('FPS: 60');
    expect(document.getElementById('fps-overlay')?.textContent).toContain('VectorPool');

    ui.setFpsOverlayVisible(false);
    expect(document.getElementById('fps-overlay')?.style.display).toBe('none');
  });

  it('updates loading state and hides the loading screen through the adapter', () => {
    const ui = new LoadingScreen();

    ui.updateLoadingScreen(70, 'Initializing systems...');

    expect(document.getElementById('loading-screen')?.classList.contains('hidden')).toBe(false);
    expect(document.getElementById('loading-progress')?.style.width).toBe('70%');
    expect(document.getElementById('loading-text')?.textContent).toBe('Initializing systems...');
    expect(document.getElementById('loading-text')?.style.color).toBe('');

    ui.showLoadingError('Unknown error');

    expect(document.getElementById('loading-text')?.textContent).toBe('Error: Unknown error');
    expect(document.getElementById('loading-text')?.style.color).toBe('var(--red-glow, #ff4444)');

    ui.hideLoadingScreen();
    expect(document.getElementById('loading-screen')?.classList.contains('hidden')).toBe(true);
  });

  it('renders victory state and wires victory actions through the adapter', async () => {
    const onPlayAgain = vi.fn();
    const onMainMenu = vi.fn();
    const ui = new GameUIManager();

    ui.bindVictoryScreen({
      onPlayAgain,
      onMainMenu,
    });

    ui.showVictoryScreen({
      winner: 'player',
      blueScore: 42,
      redScore: 17,
      timeString: '12:34',
      details: {
        unitsDeployed: 9,
        unitsLost: 2,
        unitsDestroyed: 14,
        creditsEarned: 3000,
        creditsSpent: 2500,
        heroOfMatch: { name: 'Alpha Squad', kills: 7 },
        mostCostEffective: { name: 'Raptor Tank', ratio: 3.5 },
        topKillers: [
          { name: 'Alpha Squad', kills: 7 },
          { name: 'Raptor Tank', kills: 4 },
        ],
      },
    });

    expect(document.getElementById('victory-screen')?.classList.contains('visible')).toBe(true);
    expect(document.getElementById('victory-text')?.textContent).toBe('VICTORY!');
    expect(document.getElementById('victory-text')?.className).toBe('victory-text victory-blue');
    expect(document.getElementById('victory-subtitle')?.textContent).toBe('"The Emperor Protects"');
    expect(document.getElementById('victory-score-blue')?.textContent).toBe('42');
    expect(document.getElementById('victory-score-red')?.textContent).toBe('17');
    expect(document.getElementById('hero-unit-name')?.textContent).toBe('Alpha Squad');
    expect(document.getElementById('hero-kills')?.textContent).toBe('7 kills');
    expect(document.getElementById('top-killers-list')?.textContent).toContain('Raptor Tank');
    expect(document.getElementById('victory-details')?.hidden).toBe(false);
    expect(document.getElementById('victory-highlights')?.hidden).toBe(false);

    document.getElementById('victory-play-again-btn')?.dispatchEvent(new MouseEvent('click'));
    document.getElementById('victory-main-menu-btn')?.dispatchEvent(new MouseEvent('click'));

    expect(onPlayAgain).toHaveBeenCalledTimes(1);
    expect(onMainMenu).toHaveBeenCalledTimes(1);

    ui.hideVictoryScreen();
    expect(document.getElementById('victory-screen')?.classList.contains('visible')).toBe(false);
  });

  it('omits empty commendations from the report while keeping the match totals', () => {
    const ui = new GameUIManager();
    ui.showVictoryScreen({
      winner: 'enemy', blueScore: 0, redScore: 7, timeString: '00:10', canPlayAgain: true,
      details: {
        unitsDeployed: 8, unitsLost: 0, unitsDestroyed: 0, creditsEarned: 20, creditsSpent: 480,
        heroOfMatch: null, mostCostEffective: null, topKillers: [],
      },
    });
    expect(document.getElementById('victory-highlights')?.hidden).toBe(true);
    expect(document.getElementById('victory-details')?.hidden).toBe(false);
    expect(document.getElementById('victory-units-deployed')?.textContent).toBe('8');
  });

  it('shows the authoritative result with score and time while omitting client stats', () => {
    const ui = new GameUIManager();

    ui.showVictoryScreen({ winner: 'enemy', blueScore: 9, redScore: 16, timeString: '02:11', canPlayAgain: false });

    expect(document.getElementById('victory-text')?.textContent).toBe('DEFEAT');
    expect(document.getElementById('victory-score-blue')?.textContent).toBe('9');
    expect(document.getElementById('victory-score-red')?.textContent).toBe('16');
    expect(document.getElementById('victory-time')?.textContent).toBe('02:11');
    expect(document.getElementById('victory-details-title')?.hidden).toBe(true);
    expect(document.getElementById('victory-details')?.hidden).toBe(true);
    expect(document.getElementById('victory-highlights')?.hidden).toBe(true);
    expect(document.getElementById('victory-play-again-btn')?.hidden).toBe(true);
    expect(document.getElementById('victory-main-menu-btn')?.hidden).toBe(false);
  });

  it('shows the optional battle clock and displays a timed draw', () => {
    const ui = new GameUIManager();
    const clock = document.createElement('div');
    clock.id = 'battle-clock';
    document.body.append(clock);
    ui.updateBattleClock(73);
    expect(clock.hidden).toBe(false);
    expect(clock.textContent).toBe('Time left 01:13');

    ui.updatePhaseUI(GamePhase.Victory);
    expect(clock.hidden).toBe(true);
    ui.showVictoryScreen({
      winner: null, reason: 'time_limit', blueScore: 12, redScore: 12, timeString: '10:08', canPlayAgain: false,
    });
    expect(document.getElementById('victory-text')?.textContent).toBe('DRAW');
    expect(document.getElementById('victory-subtitle')?.textContent).toBe('Time expired with the score tied.');
  });
});
