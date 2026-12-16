import '../styles/lobby.css';
import { mapSizeLabel } from '@shared/data/mapSizes';
import type { Game } from '../core/Game';
import { ScreenType } from '../core/ScreenManager';
import type { LobbyListItem } from '../game/managers/MultiplayerManager';
import { showNotification } from '../core/UINotifications';
import { createEl, div } from '../ui/elements';

function status(id: string, tone: 'neutral' | 'warning' | 'error', title: string, message?: string) {
  const panel = div('join-game-status-panel ' + tone, createEl('div', { text: title }));
  panel.id = 'join-game-lobby-' + id;
  if (message) panel.append(createEl('div', { text: message }));
  return panel;
}

type LobbyHost = Pick<Game, 'screenManager' | 'multiplayerManager'>;

export class JoinGameScreen {
  private readonly container = createEl('div', { id: 'join-game-screen', className: 'screen', style: { display: 'none' } });
  private readonly lobbyList = createEl('div', { id: 'join-game-lobby-list' });
  private readonly code = createEl('input', {
    id: 'lobby-code', attrs: { type: 'text', placeholder: 'XXXX-NNNN', maxlength: '9' },
  });
  private refreshInterval?: number;
  private readonly back = () => this.game.screenManager.switchTo(ScreenType.MainMenu);
  private readonly escape = (event: KeyboardEvent) => {
    if (event.key === 'Escape') this.back();
  };

  constructor(private readonly game: LobbyHost) {
    this.code.addEventListener('input', () => {
      const value = this.code.value.replace(/[^A-Z0-9]/gi, '').toUpperCase();
      this.code.value = value.length > 4 ? value.slice(0, 4) + '-' + value.slice(4, 8) : value;
    });

    const byCode = () => {
      const code = this.code.value.trim().toUpperCase();
      if (/^[A-Z]{4}-[0-9]{4}$/.test(code)) void this.join(code);
      else showNotification('Invalid game code format. Use XXXX-NNNN (4 letters, 4 numbers)');
    };
    this.code.addEventListener('keypress', event => {
      if (event.key === 'Enter') byCode();
    });
    const join = createEl('button', { className: 'btn-primary', text: 'JOIN' });
    join.onclick = byCode;
    const back = createEl('button', { className: 'btn-secondary', text: 'BACK TO MENU' });
    back.onclick = this.back;
    const label = createEl('label', { attrs: { for: this.code.id }, text: 'Enter game code' });
    this.container.append(div('join-panel',
      createEl('h1', { text: 'Join Multiplayer Game' }),
      div('join-by-code', label, div('join-lobby-input', this.code, join)),
      div('join-divider'),
      div('join-browser', createEl('h2', { text: 'Open Lobbies' }), this.lobbyList),
      back));
  }

  private async join(code: string, errorLabel = 'Failed to join game') {
    try {
      await this.game.multiplayerManager.joinLobby(code);
    } catch (error) {
      showNotification(errorLabel + ': ' + error);
    }
  }

  private async refreshLobbyList() {
    try {
      const lobbies = await this.game.multiplayerManager.getOpenLobbies();
      if (lobbies.length) this.lobbyList.replaceChildren(...lobbies.map(lobby => this.createLobbyCard(lobby)));
      else this.lobbyList.replaceChildren(status('empty', 'neutral', 'No open lobbies found.', 'Create a lobby from Skirmish Setup!'));
    } catch (error) {
      console.error('[JoinGame] Failed to refresh lobbies:', error);
      this.lobbyList.replaceChildren(status('error', 'error', 'Failed to connect to server.', 'Is the multiplayer server running?'));
    }
  }

  private createLobbyCard({ code, host, mapSize, playerCount, maxPlayers }: LobbyListItem) {
    const join = createEl('button', { className: 'btn-primary', text: 'JOIN' });
    join.onclick = () => this.join(code, 'Failed to join');
    return div('join-game-lobby-card',
      div('join-info', div('join-code', code), div('join-details', `Host: ${host} • ${mapSizeLabel(mapSize)} • ${playerCount}/${maxPlayers} players`)),
      join);
  }

  show() {
    this.container.style.display = 'flex';
    this.code.value = '';
    this.code.focus();
    document.addEventListener('keydown', this.escape);
    this.lobbyList.replaceChildren(status('loading', 'warning', 'Loading open lobbies...'));
    void this.refreshLobbyList();
    this.refreshInterval = window.setInterval(() => this.refreshLobbyList(), 5000);
  }

  hide() {
    this.container.style.display = 'none';
    document.removeEventListener('keydown', this.escape);
    clearInterval(this.refreshInterval);
  }

  getElement() {
    return this.container;
  }
}
