import { expect, it } from 'vitest';
import { graphicsLaunch } from '../../scripts/graphicsLaunch.mjs';

it('requests NVIDIA offload and isolates Chrome from an already running integrated GPU process', () => {
  const env = { BROWSER: 'google-chrome-stable', XDG_DATA_HOME: '/local', BROWSER_ARGS: '--new-window' };
  const launch = graphicsLaunch(env, true);
  expect(launch).toMatchObject({
    __NV_PRIME_RENDER_OFFLOAD: '1', __GLX_VENDOR_LIBRARY_NAME: 'nvidia', __VK_LAYER_NV_optimus: 'NVIDIA_only',
  });
  expect(launch.BROWSER_ARGS).toContain('--user-data-dir=/local/stellar-siege/chrome');
  expect(launch.BROWSER_ARGS).toContain('--new-window');
  expect(graphicsLaunch(env, false)).toEqual({});
});

it('keeps explicit profiles, other browsers and disabled automatic launch intact', () => {
  const custom = { BROWSER: 'chromium', BROWSER_ARGS: '--user-data-dir=/chosen' };
  expect(graphicsLaunch(custom, true).BROWSER_ARGS).toBeUndefined();
  expect(graphicsLaunch({ BROWSER: 'firefox' }, true).BROWSER_ARGS).toBeUndefined();
  expect(graphicsLaunch({ BROWSER: 'none' }, true).BROWSER).toBeUndefined();
});
