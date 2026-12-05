import { afterEach, expect, it } from 'vitest';
import { effectiveOutlookApp, outlookDefaults, saveOutlookApp } from './outlookApp';

const BUILT_IN = {
  clientId: 'ba200fe3-4202-4c1a-92a7-271f934f2521',
  tenant: '4804a35c-1383-41f8-ab75-877fe8806d26',
};

afterEach(() => localStorage.clear());

it('uses the built-in registration when the build sets nothing', () => {
  expect(outlookDefaults({})).toEqual(BUILT_IN);
  expect(outlookDefaults({ VITE_OUTLOOK_CLIENT_ID: ' ', VITE_OUTLOOK_TENANT: '' })).toEqual(
    BUILT_IN
  );
});

it('lets the build environment override the built-in values', () => {
  expect(
    outlookDefaults({ VITE_OUTLOOK_CLIENT_ID: 'build-client', VITE_OUTLOOK_TENANT: 'common' })
  ).toEqual({ clientId: 'build-client', tenant: 'common' });
});

it('fills blank fields with the defaults', () => {
  expect(effectiveOutlookApp({ clientId: ' ', tenant: '' }, BUILT_IN)).toEqual(BUILT_IN);
  expect(effectiveOutlookApp({ clientId: 'custom', tenant: '' }, BUILT_IN)).toEqual({
    clientId: 'custom',
    tenant: BUILT_IN.tenant,
  });
});

it('stores only values that differ from the default', () => {
  localStorage.setItem('outlook.clientId', BUILT_IN.clientId);
  saveOutlookApp(BUILT_IN, BUILT_IN);
  expect(localStorage.getItem('outlook.clientId')).toBeNull();
  expect(localStorage.getItem('outlook.tenant')).toBeNull();
  saveOutlookApp({ clientId: ' custom ', tenant: 'organizations' }, BUILT_IN);
  expect(localStorage.getItem('outlook.clientId')).toBe('custom');
  expect(localStorage.getItem('outlook.tenant')).toBe('organizations');
});
