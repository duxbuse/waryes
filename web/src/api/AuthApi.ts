/**
 * Auth API client
 */

import { apiFetch, setTokens, clearTokens } from './ApiClient';

interface PlayerProfile {
  id: string;
  username: string;
  displayName: string;
  totalGames: number;
  wins: number;
  losses: number;
}

type AuthResult = { success: true; player: PlayerProfile } | { success: false; error: string };

export function register(username: string, email: string, password: string, displayName: string) {
  return authenticate('register', { username, email, password, displayName });
}

export function login(username: string, password: string) {
  return authenticate('login', { username, password });
}

async function authenticate(action: 'register' | 'login', form: Record<string, string>): Promise<AuthResult> {
  try {
    const res = await apiFetch('/api/auth/' + action, {
      method: 'POST',
      body: JSON.stringify(form),
    });
    const data = await res.json();
    if (!res.ok) {
      const fallback = action === 'register' ? 'Registration failed' : 'Login failed';
      return { success: false, error: data.error || fallback };
    }

    setTokens(data.accessToken, data.refreshToken);
    return { success: true, player: data.player };
  } catch {
    return { success: false, error: 'Network error' };
  }
}

export async function logout(): Promise<void> {
  try {
    const refreshToken = localStorage.getItem('ss_refresh_token');
    if (refreshToken) {
      await apiFetch('/api/auth/logout', {
        method: 'POST',
        body: JSON.stringify({ refreshToken }),
      });
    }
  } catch {
    // Best-effort logout
  }
  clearTokens();
}
