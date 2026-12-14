import { ScreenType, type Screen } from '../core/ScreenManager';
import { isAuthenticated, getUsername } from '../api/ApiClient';
import { setFlourishedButtonLabel } from '../ui/FlourishedButton';

export interface MainMenuCallbacks {
  onSkirmish: () => void;
  onJoinGame: () => void;
  onArmoury: () => void;
  onSettings: () => void;
  onQuit: () => void;
  onLogin?: () => void;
  onLogout?: () => void;
}

export function createMainMenuScreen(callbacks: MainMenuCallbacks): Screen {
  const element = document.createElement('div');
  element.id = 'main-menu-screen';
  const container = document.createElement('div');
  container.className = 'menu-container';

  const crest = document.createElement('div');
  crest.className = 'menu-crest';
  crest.setAttribute('aria-hidden', 'true');
  const sigil = document.createElement('img');
  sigil.src = '/assets/presentation/eclipse.svg';
  sigil.alt = '';
  crest.append(sigil);

  const title = document.createElement('h1');
  title.className = 'siege-title';
  const stellar = document.createElement('span');
  stellar.textContent = 'STELLAR';
  const siege = document.createElement('span');
  siege.textContent = 'SIEGE';
  title.append(stellar, ' ', siege);
  const subtitle = document.createElement('p');
  subtitle.className = 'menu-subtitle';
  subtitle.textContent = 'Planetary Conflict';

  const nav = document.createElement('nav');
  nav.className = 'menu-buttons';
  nav.setAttribute('aria-label', 'Main menu');

  function addAction(id: string, label: string, action?: () => void) {
    const button = document.createElement('button');
    button.type = 'button';
    button.id = 'btn-' + id;
    button.className = 'menu-action';
    button.setAttribute('aria-label', label);
    setFlourishedButtonLabel(button, label.toUpperCase());
    button.onclick = action ?? null;
    nav.append(button);
    return button;
  }

  addAction('skirmish', 'Skirmish', callbacks.onSkirmish);
  addAction('join-game', 'Join Game', callbacks.onJoinGame);
  addAction('armoury', 'Armoury', callbacks.onArmoury);
  addAction('settings', 'Settings', callbacks.onSettings);
  const auth = addAction('auth', 'Login');
  addAction('quit', 'Quit', callbacks.onQuit);

  const identity = document.createElement('div');
  identity.id = 'user-identity';
  identity.className = 'user-identity';
  const footer = document.createElement('footer');
  footer.className = 'menu-footer';
  footer.textContent = 'A-move Studios';
  container.append(crest, title, subtitle, nav, identity);
  element.append(container, footer);

  return {
    type: ScreenType.MainMenu,
    element,
    onEnter() {
      const loggedIn = isAuthenticated();
      const username = loggedIn && getUsername();
      const label = loggedIn ? 'Logout' : 'Login';
      auth.setAttribute('aria-label', label);
      setFlourishedButtonLabel(auth, label.toUpperCase());
      auth.onclick = (loggedIn ? callbacks.onLogout : callbacks.onLogin) ?? null;
      identity.replaceChildren();
      identity.classList.toggle('visible', !!username);
      if (username) {
        const name = document.createElement('span');
        name.className = 'ident-name';
        name.textContent = username;
        identity.append(name);
      }
    },
  };
}
