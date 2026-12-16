import { existsSync } from 'node:fs';
import { homedir } from 'node:os';
import { basename, join } from 'node:path';

// NVIDIA PRIME variables apply to the launched browser, never the desktop session.
export function graphicsLaunch(env = process.env, nvidia = existsSync('/proc/driver/nvidia/version')) {
  if (!nvidia) return {};
  const prime = {
    __NV_PRIME_RENDER_OFFLOAD: '1',
    __GLX_VENDOR_LIBRARY_NAME: 'nvidia',
    __VK_LAYER_NV_optimus: 'NVIDIA_only',
  };

  const browser = basename(env.BROWSER || '');
  const args = env.BROWSER_ARGS || '';
  if (!/^(google-chrome(-stable)?|chromium(-browser)?)$/.test(browser) || args.includes('--user-data-dir')) return prime;

  // Chrome reuses the GPU process of an existing profile even across different launch environments.
  const data = env.XDG_DATA_HOME || join(homedir(), '.local', 'share');
  const profile = join(data, 'stellar-siege', browser.startsWith('chromium') ? 'chromium' : 'chrome');
  if (/\s/.test(profile)) return prime; // Vite splits BROWSER_ARGS on spaces.
  return { ...prime, BROWSER_ARGS: `${args} --no-first-run --enable-gpu --user-data-dir=${profile}`.trim() };
}
