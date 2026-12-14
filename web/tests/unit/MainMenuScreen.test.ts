import { beforeEach, describe, expect, it, vi } from 'vitest';
import { createMainMenuScreen } from '../../src/screens/MainMenuScreen';
import { getUsername, isAuthenticated } from '../../src/api/ApiClient';

vi.mock('../../src/api/ApiClient', () => ({
  getUsername: vi.fn(),
  isAuthenticated: vi.fn(),
}));

describe('createMainMenuScreen', () => {
  const callbacks = {
    onSkirmish: vi.fn(), onJoinGame: vi.fn(), onArmoury: vi.fn(), onSettings: vi.fn(),
    onQuit: vi.fn(), onLogin: vi.fn(), onLogout: vi.fn(),
  };
  beforeEach(() => vi.clearAllMocks());

  it('exposes a single readable title and a named navigation landmark for the six actions', () => {
    const screen = createMainMenuScreen(callbacks);
    screen.onEnter?.();
    const title = screen.element.querySelector('h1');
    expect(title?.textContent?.replace(/\s+/g, ' ')).toBe('STELLAR SIEGE');
    const nav = screen.element.querySelector('nav[aria-label="Main menu"]');
    expect(nav?.querySelectorAll('button')).toHaveLength(6);
    expect(nav?.querySelector('button')?.getAttribute('aria-label')).toBe('Skirmish');
    nav?.querySelector('button')?.click();
    expect(callbacks.onSkirmish).toHaveBeenCalledOnce();
  });

  it.each([
    { loggedIn: true, user: 'Lord-Commander', label: 'LOGOUT', action: callbacks.onLogout },
    { loggedIn: false, user: null, label: 'LOGIN', action: callbacks.onLogin },
  ])('shows $label and sets the matching identity and action on re-entry', ({ loggedIn, user, label, action }) => {
    vi.mocked(isAuthenticated).mockReturnValue(loggedIn);
    vi.mocked(getUsername).mockReturnValue(user);
    const screen = createMainMenuScreen(callbacks);
    screen.onEnter?.();
    screen.onEnter?.();

    const auth = screen.element.querySelector<HTMLButtonElement>('#btn-auth')!;
    const identity = screen.element.querySelector('#user-identity')!;
    expect(auth.textContent).toBe('✦ ' + label + ' ✦');
    expect(auth.children).toHaveLength(2);
    expect(auth.querySelectorAll('.btn-flourish')).toHaveLength(2);
    expect(identity.classList.contains('visible')).toBe(loggedIn);
    if (loggedIn) expect(identity.querySelector('.ident-name')?.textContent).toBe(user);
    else expect(identity.textContent).toBe('');

    auth.click();
    expect(action).toHaveBeenCalledOnce();
  });
});
