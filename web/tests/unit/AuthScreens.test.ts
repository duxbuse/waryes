import { expect, it, vi } from 'vitest';
import { login, register } from '../../src/api/AuthApi';
import { createLoginScreen } from '../../src/screens/LoginScreen';
import { createRegisterScreen } from '../../src/screens/RegisterScreen';

vi.mock('../../src/api/AuthApi', () => ({ login: vi.fn(), register: vi.fn() }));

it.each([
  {
    name: 'login',
    open: (onLoginSuccess: () => void) => createLoginScreen({ onLoginSuccess, onRegister: vi.fn(), onGuest: vi.fn() }),
    action: login, label: 'AUTHENTICATE', pending: 'AUTHENTICATING...',
    values: ['captain', 's3cret-pass'], args: ['captain', 's3cret-pass'],
    links: ['✦ NEW RECRUIT ✦', '☠ PLAY AS GUEST ☠'],
  },
  {
    name: 'register',
    open: (onRegisterSuccess: () => void) => createRegisterScreen({ onRegisterSuccess, onBackToLogin: vi.fn() }),
    action: register, label: 'ENLIST', pending: 'PROCESSING...',
    values: ['recruit', 'New Recruit', 'recruit@example.com', 'secr3tpass'],
    args: ['recruit', 'recruit@example.com', 'secr3tpass', 'New Recruit'],
    links: ['✦ RETURN ✦'],
  },
])('$name sends the correct fields and keeps its button themed during submission', async test => {
  const success = vi.fn();
  const player = { id: 'player-1', username: 'captain', displayName: 'Captain', totalGames: 0, wins: 0, losses: 0 };
  vi.mocked(test.action).mockResolvedValue({ success: true, player });
  const { element } = test.open(success);
  const form = element.querySelector('form')!;
  const [button, ...links] = element.querySelectorAll('button');
  const check = (busy: boolean) => {
    expect(button!.disabled).toBe(busy);
    expect(button!.children).toHaveLength(2);
    expect(button!.textContent).toBe('⚜ ' + (busy ? test.pending : test.label) + ' ⚜');
  };
  expect(links.map(link => link.textContent)).toEqual(test.links);
  for (const link of links) expect(link.children).toHaveLength(2);
  check(false);
  form.querySelectorAll('input').forEach((input, index) => input.value = test.values[index]!);
  form.dispatchEvent(new Event('submit', { cancelable: true }));
  check(true);
  expect(test.action).toHaveBeenCalledWith(...test.args);
  await Promise.resolve();
  expect(success).toHaveBeenCalledOnce();
  check(false);
});
