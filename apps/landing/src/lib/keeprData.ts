const docs = (process.env.NEXT_PUBLIC_DOCS_URL || '/docs').replace(/\/$/, '');

export const LINKS = {
  github: 'https://github.com/neutron420/Keepr',
  docs: docs + '/',
  cliRef: docs + '/reference/cli/',
  tuiRef: docs + '/guides/terminal-ui/',
  securityRef: docs + '/security/overview/',
  threatModelRef: docs + '/security/threat-model-and-limits/',
  installer: '/downloads/Keepr_0.1.0_x64-setup.exe',
  guide: '/downloads/Keepr.md',
  checksums: '/downloads/SHA256SUMS.txt',
  releases: 'https://github.com/neutron420/Keepr/releases',
  license: 'https://github.com/neutron420/Keepr/blob/main/LICENSE',
  contactMail: 'mailto:fnaticritesh2004@gmail.com',
} as const;

export interface MatrixSecretRow {
  key: string;
  kind: 'secret' | 'plain';
  category: string;
  dev: boolean;
  staging: boolean;
  prod: boolean;
  maskedValue: string;
  sampleValue: string;
}

export const MATRIX_SECRETS: MatrixSecretRow[] = [
  {
    key: 'DATABASE_URL',
    kind: 'secret',
    category: 'Database',
    dev: true,
    staging: true,
    prod: true,
    maskedValue: '••••••••••••',
    sampleValue: 'postgres://local@127.0.0.1:5432/app',
  },
  {
    key: 'STRIPE_SECRET_KEY',
    kind: 'secret',
    category: 'Payments',
    dev: true,
    staging: true,
    prod: false,
    maskedValue: '••••••••••••',
    sampleValue: 'sk_test_keepr_demo_token_51N',
  },
  {
    key: 'JWT_SIGNING_KEY',
    kind: 'secret',
    category: 'Auth',
    dev: true,
    staging: false,
    prod: true,
    maskedValue: '••••••••••••',
    sampleValue: 'xK9pR2vW8qL4mT7zB5nH1yF6cD3j',
  },
  {
    key: 'APP_LOG_LEVEL',
    kind: 'plain',
    category: 'Runtime',
    dev: true,
    staging: true,
    prod: true,
    maskedValue: 'debug',
    sampleValue: 'debug',
  },
];

export const TUI_SCREENS = [
  { id: '1', name: 'Overview', detail: 'DEVV v2 generation, Argon2id 64 MiB, session countdown' },
  { id: '2', name: 'Projects', detail: 'Create, rename, filter projects & custom environments' },
  { id: '3', name: 'Secrets', detail: 'Fixed 12-dot masks, Ctrl+G CSPRNG generator, 10s reveal' },
  { id: '4', name: 'Run', detail: 'Direct PATHEXT launch without shell string expansion' },
  { id: '5', name: 'Import', detail: 'Static .env AST preview with Overwrite/Skip conflict dialog' },
  { id: '6', name: 'Export', detail: 'Explicit plaintext warning + owner-only NTFS ACL write' },
  { id: '7', name: 'Backup', detail: 'Verify encrypted headers & rotate DV1-... recovery codes' },
  { id: '8', name: 'Settings', detail: 'Idle timer, Dark Slate / ANSI-16 palette, Master Password rotation' },
] as const;

export const ECOSYSTEM_TILES = [
  { label: 'Rust', code: 'RS', color: '#DE3F24', row: 1, col: 2 },
  { label: 'Tauri v2', code: 'TR', color: '#24C8D8', row: 1, col: 6 },
  { label: 'React 18', code: 'RC', color: '#087EA4', row: 2, col: 4 },
  { label: 'Ratatui', code: 'RT', color: '#059669', row: 2, col: 9 },
  { label: 'Windows 11', code: 'W11', color: '#0078D6', row: 3, col: 2 },
  { label: 'PowerShell', code: 'PS', color: '#2671BE', row: 3, col: 7 },
  { label: 'Node.js', code: 'JS', color: '#3C873A', row: 4, col: 5 },
  { label: 'Python', code: 'PY', color: '#3776AB', row: 4, col: 10 },
  { label: 'Cargo', code: 'CG', color: '#B85C24', row: 5, col: 3 },
  { label: '.env AST', code: '.env', color: '#6B4FBB', row: 5, col: 8 },
  { label: 'Terminal', code: '>_', color: '#18181B', row: 6, col: 5 },
  { label: 'GitHub CI', code: 'GH', color: '#24292F', row: 6, col: 9 },
] as const;
