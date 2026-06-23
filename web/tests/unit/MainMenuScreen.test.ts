import { beforeEach, describe, expect, it, vi } from 'vitest';
import { createMainMenuScreen } from '../../src/screens/MainMenuScreen';
import { getUsername, isAuthenticated } from '../../src/api/ApiClient';

vi.mock('../../src/api/ApiClient', () => ({
  getUsername: vi.fn(),
  isAuthenticated: vi.fn(),
}));

describe('createMainMenuScreen', () => {
  beforeEach(() => {
    document.body.innerHTML = '';
    vi.clearAllMocks();
  });

  it('renders the authenticated auth state with a logout label and visible identity', () => {
    vi.mocked(isAuthenticated).mockReturnValue(true);
    vi.mocked(getUsername).mockReturnValue('Lord-Commander');

    const onSkirmish = vi.fn();
    const onJoinGame = vi.fn();
    const onArmoury = vi.fn();
    const onSettings = vi.fn();
    const onQuit = vi.fn();
    const onLogout = vi.fn();

    const screen = createMainMenuScreen({
      onSkirmish,
      onJoinGame,
      onArmoury,
      onSettings,
      onQuit,
      onLogout,
    });

    screen.onEnter?.();
    screen.onEnter?.();

    const authBtn = screen.element.querySelector('#btn-auth') as HTMLButtonElement | null;
    const identityEl = screen.element.querySelector('#user-identity') as HTMLElement | null;

    expect(authBtn?.textContent).toBe('✦ LOGOUT ✦');
    expect(authBtn?.children).toHaveLength(2);
    expect(authBtn?.children[0]?.className).toBe('btn-flourish');
    expect(authBtn?.children[1]?.className).toBe('btn-flourish');
    expect(identityEl?.classList.contains('visible')).toBe(true);
    expect(identityEl?.querySelector('.ident-name')?.textContent).toBe('Lord-Commander');

    authBtn?.dispatchEvent(new MouseEvent('click'));
    expect(onLogout).toHaveBeenCalledTimes(1);
  });

  it('renders the guest auth state with a login label and hidden identity', () => {
    vi.mocked(isAuthenticated).mockReturnValue(false);
    vi.mocked(getUsername).mockReturnValue(null);

    const onSkirmish = vi.fn();
    const onJoinGame = vi.fn();
    const onArmoury = vi.fn();
    const onSettings = vi.fn();
    const onQuit = vi.fn();
    const onLogin = vi.fn();

    const screen = createMainMenuScreen({
      onSkirmish,
      onJoinGame,
      onArmoury,
      onSettings,
      onQuit,
      onLogin,
    });

    screen.onEnter?.();
    screen.onEnter?.();

    const authBtn = screen.element.querySelector('#btn-auth') as HTMLButtonElement | null;
    const identityEl = screen.element.querySelector('#user-identity') as HTMLElement | null;

    expect(authBtn?.textContent).toBe('✦ LOGIN ✦');
    expect(authBtn?.children).toHaveLength(2);
    expect(identityEl?.classList.contains('visible')).toBe(false);
    expect(identityEl?.textContent).toBe('');

    authBtn?.dispatchEvent(new MouseEvent('click'));
    expect(onLogin).toHaveBeenCalledTimes(1);
  });
});
