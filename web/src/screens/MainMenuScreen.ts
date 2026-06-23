/**
 * MainMenuScreen - The main menu of the game
 * Gothic themed with glitch title, aquila crest, organ pipes, and flourished buttons
 */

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
  crest.className = 'aquila-crest';
  crest.textContent = '\u269C \u2720 \u269C';

  const titleWrap = document.createElement('div');
  titleWrap.className = 'title-reticle-wrap';
  titleWrap.append(
    createReticleBracket('reticle-tl'),
    createReticleBracket('reticle-tr'),
    createReticleBracket('reticle-bl'),
    createReticleBracket('reticle-br'),
    createTitle(),
    createScanlines(),
    createSubtitle(),
  );

  const fleetId = document.createElement('span');
  fleetId.className = 'fleet-id';
  fleetId.textContent = 'BATTLEFLEET OBSCURUS // MANDATE 7741-SIGMA // CRUSADE AUTHORITY ACTIVE';

  const divider = document.createElement('div');
  divider.className = 'gothic-divider';
  divider.append(
    createDividerLine(),
    createDividerSymbol('\u2720'),
    createDividerSymbol('\u2698'),
    createDividerSymbol('\u2720'),
    createDividerLine(),
  );

  const menuButtons = document.createElement('div');
  menuButtons.className = 'menu-buttons';

  const skirmishBtn = createMenuButton('btn-skirmish', 'menu-btn primary', '\u269C', 'SKIRMISH');
  const joinGameBtn = createMenuButton('btn-join-game', 'menu-btn', '\u2726', 'JOIN GAME');
  const armouryBtn = createMenuButton('btn-armoury', 'menu-btn', '\u2726', 'ARMOURY');
  const settingsBtn = createMenuButton('btn-settings', 'menu-btn', '\u2726', 'SETTINGS');
  const authBtn = createMenuButton('btn-auth', 'menu-btn', '\u2726', 'LOGIN');
  const quitBtn = createMenuButton('btn-quit', 'menu-btn corrupted', '\u2620', 'QUIT', 'btn-flourish warp');

  menuButtons.append(skirmishBtn, joinGameBtn, armouryBtn, settingsBtn, authBtn, quitBtn);

  const lowerDivider = document.createElement('div');
  lowerDivider.className = 'gothic-divider';
  lowerDivider.style.marginTop = '8px';
  lowerDivider.append(
    createDividerLine(),
    createDividerSymbol('\u269C'),
    createDividerSymbol('\u2020'),
    createDividerSymbol('\u269C'),
    createDividerLine(),
  );

  const organPipes = document.createElement('div');
  organPipes.className = 'organ-pipes';
  for (let i = 0; i < 9; i += 1) {
    organPipes.append(createOrganPipe());
  }

  const identityEl = document.createElement('div');
  identityEl.className = 'user-identity';
  identityEl.id = 'user-identity';

  const footer = document.createElement('span');
  footer.className = 'menu-footer';
  footer.textContent = 'v0.5.0 \u2014 A-move Studios';

  container.append(crest, titleWrap, fleetId, divider, menuButtons, lowerDivider, organPipes, identityEl, footer);

  const style = document.createElement('style');
  style.textContent = `
    #main-menu-screen {
      position: absolute;
      top: 0;
      left: 0;
      width: 100%;
      height: 100%;
      background: transparent;
      display: flex;
      justify-content: center;
      align-items: center;
      z-index: 100;
    }

    #main-menu-screen .menu-container {
      text-align: center;
      padding: 40px 20px 20px;
      display: flex;
      flex-direction: column;
      align-items: center;
      gap: 16px;
      max-width: 680px;
      width: 100%;
      animation: sectionBootUp 1.0s ease-out both;
    }

    #main-menu-screen .fleet-id {
      font-family: var(--font-mono);
      font-size: 9px;
      color: var(--blue-dim);
      letter-spacing: 3px;
      opacity: 0.6;
    }

    #main-menu-screen .menu-buttons {
      display: flex;
      flex-direction: column;
      gap: 7px;
      width: 100%;
      max-width: 330px;
    }

    #main-menu-screen .menu-btn:focus-visible {
      outline: 2px solid var(--blue-primary);
      outline-offset: 2px;
    }

    #main-menu-screen .user-identity {
      display: none;
      align-items: center;
      gap: 8px;
      font-family: var(--font-mono);
      font-size: 10px;
      letter-spacing: 2px;
      color: var(--steel-bright);
      padding: 6px 16px;
      border: 1px solid rgba(196, 164, 74, 0.2);
      background: rgba(196, 164, 74, 0.04);
    }
    #main-menu-screen .user-identity.visible {
      display: flex;
    }
    #main-menu-screen .user-identity .ident-label {
      color: var(--blue-dim);
      font-size: 9px;
    }
    #main-menu-screen .user-identity .ident-name {
      color: var(--gold, #c4a44a);
      text-transform: uppercase;
    }
    #main-menu-screen .user-identity .ident-sym {
      color: var(--gold-dim, #8a7030);
      font-size: 8px;
      opacity: 0.6;
    }

    #main-menu-screen .menu-footer {
      font-family: var(--font-mono);
      font-size: 9px;
      color: var(--steel-bright);
      letter-spacing: 2px;
      opacity: 0.6;
    }

    #main-menu-screen.hidden {
      display: none;
    }
  `;
  element.replaceChildren(container, style);

  const renderAuthenticatedIdentity = (identityEl: HTMLElement, username: string): void => {
    identityEl.replaceChildren(
      createIdentitySymbol(),
      createIdentityLabel(),
      createIdentityName(username),
      createIdentitySymbol(),
    );
    identityEl.classList.add('visible');
  };

  const hideAuthenticatedIdentity = (identityEl: HTMLElement): void => {
    identityEl.replaceChildren();
    identityEl.classList.remove('visible');
  };

  const onEnter = () => {
    if (skirmishBtn) skirmishBtn.onclick = callbacks.onSkirmish;
    if (joinGameBtn) joinGameBtn.onclick = callbacks.onJoinGame;
    if (armouryBtn) armouryBtn.onclick = callbacks.onArmoury;
    if (settingsBtn) settingsBtn.onclick = callbacks.onSettings;
    if (quitBtn) quitBtn.onclick = callbacks.onQuit;

    if (authBtn) {
      if (isAuthenticated()) {
        const username = getUsername();
        if (identityEl && username) {
          renderAuthenticatedIdentity(identityEl, username);
        }
        setFlourishedButtonLabel(authBtn, 'LOGOUT', {
          flourishGlyph: '\u2726',
          flourishClassName: 'btn-flourish',
        });
        authBtn.onclick = callbacks.onLogout ?? null;
      } else {
        setFlourishedButtonLabel(authBtn, 'LOGIN', {
          flourishGlyph: '\u2726',
          flourishClassName: 'btn-flourish',
        });
        authBtn.onclick = callbacks.onLogin ?? null;
        if (identityEl) {
          hideAuthenticatedIdentity(identityEl);
        }
      }
    }
  };

  return {
    type: ScreenType.MainMenu,
    element,
    onEnter,
  };
}

function createReticleBracket(positionClass: string): HTMLDivElement {
  const bracket = document.createElement('div');
  bracket.className = `reticle-bracket ${positionClass}`;
  return bracket;
}

function createTitle(): HTMLHeadingElement {
  const title = document.createElement('h1');
  title.className = 'game-title';
  title.setAttribute('data-text', 'STELLAR SIEGE');
  title.textContent = 'STELLAR SIEGE';
  return title;
}

function createScanlines(): HTMLDivElement {
  const scanlines = document.createElement('div');
  scanlines.className = 'title-scanlines';
  return scanlines;
}

function createSubtitle(): HTMLParagraphElement {
  const subtitle = document.createElement('p');
  subtitle.className = 'game-subtitle';
  subtitle.textContent = 'Planetary Conflict';
  return subtitle;
}

function createDividerLine(): HTMLDivElement {
  const line = document.createElement('div');
  line.className = 'line';
  return line;
}

function createDividerSymbol(symbol: string): HTMLSpanElement {
  const sym = document.createElement('span');
  sym.className = 'sym';
  sym.textContent = symbol;
  return sym;
}

function createMenuButton(
  id: string,
  className: string,
  flourishGlyph: string,
  label: string,
  flourishClassName = 'btn-flourish',
): HTMLButtonElement {
  const button = document.createElement('button');
  button.id = id;
  button.className = className;
  setFlourishedButtonLabel(button, label, {
    flourishGlyph,
    flourishClassName,
  });
  return button;
}

function createOrganPipe(): HTMLDivElement {
  const pipe = document.createElement('div');
  pipe.className = 'organ-pipe';
  return pipe;
}

function createIdentitySymbol(): HTMLSpanElement {
  const symbol = document.createElement('span');
  symbol.className = 'ident-sym';
  symbol.textContent = '\u2720';
  return symbol;
}

function createIdentityLabel(): HTMLSpanElement {
  const label = document.createElement('span');
  label.className = 'ident-label';
  label.textContent = 'OPERATIVE:';
  return label;
}

function createIdentityName(username: string): HTMLSpanElement {
  const name = document.createElement('span');
  name.className = 'ident-name';
  name.textContent = username;
  return name;
}
