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
      <div id="top-bar"></div>
      <div id="score-display"></div>
      <div id="phase-indicator"></div>
      <div id="minimap"></div>
      <div id="phase-text"></div>
      <button id="start-battle-btn"></button>
      <div id="pause-menu">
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
        <span id="victory-units-deployed"></span>
        <span id="victory-units-lost"></span>
        <span id="victory-units-destroyed"></span>
        <span id="victory-credits-earned"></span>
        <span id="victory-credits-spent"></span>
        <span id="hero-unit-name"></span>
        <span id="hero-kills"></span>
        <span id="efficient-unit-name"></span>
        <span id="efficient-ratio"></span>
        <div id="top-killers-list"></div>
        <button id="victory-play-again-btn"></button>
        <button id="victory-main-menu-btn"></button>
      </div>
    `;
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

    expect(document.getElementById('top-bar')?.style.display).toBe('none');
    expect(document.getElementById('score-display')?.style.display).toBe('block');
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
      projectilePoolStats: { active: 1, total: 4 },
    });

    expect(document.getElementById('fps-overlay')?.textContent).toContain('FPS: 60');
    expect(document.getElementById('fps-overlay')?.textContent).toContain('VectorPool');

    ui.setFpsOverlayVisible(false);
    expect(document.getElementById('fps-overlay')?.style.display).toBe('none');
  });

  it('updates loading state and hides the loading screen through the adapter', () => {
    const ui = new GameUIManager();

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

    document.getElementById('victory-play-again-btn')?.dispatchEvent(new MouseEvent('click'));
    document.getElementById('victory-main-menu-btn')?.dispatchEvent(new MouseEvent('click'));

    expect(onPlayAgain).toHaveBeenCalledTimes(1);
    expect(onMainMenu).toHaveBeenCalledTimes(1);

    ui.hideVictoryScreen();
    expect(document.getElementById('victory-screen')?.classList.contains('visible')).toBe(false);
  });
});
