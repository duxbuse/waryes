import { beforeEach, describe, expect, it, vi } from 'vitest';
import { login } from '../../src/api/AuthApi';
import { createLoginScreen } from '../../src/screens/LoginScreen';

vi.mock('../../src/api/AuthApi', () => ({
  login: vi.fn(),
}));

describe('createLoginScreen', () => {
  beforeEach(() => {
    document.body.innerHTML = '';
    vi.clearAllMocks();
  });

  it('keeps the authenticate button themed while processing and restores it after success', async () => {
    let resolveLogin!: (value: Awaited<ReturnType<typeof login>>) => void;
    const loginPromise = new Promise<Awaited<ReturnType<typeof login>>>((resolve) => {
      resolveLogin = resolve;
    });

    vi.mocked(login).mockReturnValue(loginPromise);

    const onLoginSuccess = vi.fn();
    const screen = createLoginScreen({
      onLoginSuccess,
      onRegister: vi.fn(),
      onGuest: vi.fn(),
    });

    const form = screen.element.querySelector('#login-form') as HTMLFormElement;
    const loginBtn = screen.element.querySelector('#btn-login') as HTMLButtonElement;
    const registerBtn = screen.element.querySelector('#btn-register') as HTMLButtonElement;
    const guestBtn = screen.element.querySelector('#btn-guest') as HTMLButtonElement;
    const username = screen.element.querySelector('#login-username') as HTMLInputElement;
    const password = screen.element.querySelector('#login-password') as HTMLInputElement;

    username.value = 'captain';
    password.value = 's3cret-pass';

    expect(loginBtn.children).toHaveLength(2);
    expect(registerBtn.children).toHaveLength(2);
    expect(guestBtn.children).toHaveLength(2);
    expect(loginBtn.textContent).toBe('\u269C AUTHENTICATE \u269C');

    form.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));

    expect(loginBtn.disabled).toBe(true);
    expect(loginBtn.children).toHaveLength(2);
    expect(loginBtn.textContent).toBe('\u269C AUTHENTICATING... \u269C');

    resolveLogin({
      success: true,
      player: {
        id: 'player-1',
        username: 'captain',
        displayName: 'Captain',
        totalGames: 0,
        wins: 0,
        losses: 0,
      },
    });

    await loginPromise;
    await Promise.resolve();

    expect(loginBtn.disabled).toBe(false);
    expect(loginBtn.children).toHaveLength(2);
    expect(loginBtn.textContent).toBe('\u269C AUTHENTICATE \u269C');
    expect(onLoginSuccess).toHaveBeenCalledTimes(1);
  });
});
