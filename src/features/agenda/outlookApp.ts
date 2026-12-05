/**
 * The Microsoft app registration Coxinha signs in with (spec 0137). A public
 * client using PKCE has no secret, so the client ID ships in the binary.
 * The registration is single-tenant, hence a directory ID instead of
 * `organizations`.
 */
const BUILT_IN = {
  clientId: 'ba200fe3-4202-4c1a-92a7-271f934f2521',
  tenant: '00000000-0000-0000-0000-000000000000',
} as const;

const CLIENT_KEY = 'outlook.clientId';
const TENANT_KEY = 'outlook.tenant';

type BuildEnv = { VITE_OUTLOOK_CLIENT_ID?: string; VITE_OUTLOOK_TENANT?: string };

export type OutlookApp = { clientId: string; tenant: string };

export function outlookDefaults(env: BuildEnv = import.meta.env): OutlookApp {
  return {
    clientId: env.VITE_OUTLOOK_CLIENT_ID?.trim() || BUILT_IN.clientId,
    tenant: env.VITE_OUTLOOK_TENANT?.trim() || BUILT_IN.tenant,
  };
}

function read(key: string) {
  try {
    return localStorage.getItem(key)?.trim() || '';
  } catch {
    return '';
  }
}

/** What the advanced fields show: a saved custom value, or empty for the default. */
export function savedOutlookApp(): OutlookApp {
  return { clientId: read(CLIENT_KEY), tenant: read(TENANT_KEY) };
}

/** Values to sign in with; blank fields fall back to the defaults. */
export function effectiveOutlookApp(input: OutlookApp, defaults = outlookDefaults()): OutlookApp {
  return {
    clientId: input.clientId.trim() || defaults.clientId,
    tenant: input.tenant.trim() || defaults.tenant,
  };
}

/** Keeps only values that differ from the default, so a new default reaches everyone else. */
export function saveOutlookApp(app: OutlookApp, defaults = outlookDefaults()) {
  const write = (key: string, value: string, fallback: string) => {
    try {
      if (value && value !== fallback) localStorage.setItem(key, value);
      else localStorage.removeItem(key);
    } catch {
      // Storage unavailable: the sign-in still uses the values in memory.
    }
  };
  write(CLIENT_KEY, app.clientId.trim(), defaults.clientId);
  write(TENANT_KEY, app.tenant.trim(), defaults.tenant);
}
