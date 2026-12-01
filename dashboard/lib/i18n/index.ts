// Dashboard languages: see core.ts (languages, catalogues, resolution rules), format.ts (numbers,
// dates, plurals) and react.tsx (provider, hooks, EN/FR switch). Components import from
// '@/lib/i18n'; pure modules loaded by Node tests import './core.ts' / './format.ts' directly.

export * from './core';
export * from './format';
export { messages as commonMessages, type CommonMessages } from './messages';
export { LangProvider, LangSwitch, useLang, useT } from './react';
