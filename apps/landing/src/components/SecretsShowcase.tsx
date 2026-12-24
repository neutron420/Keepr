'use client';

import { useState } from 'react';
import { Check, ChevronRight, FileCode2, KeyRound, Layers, X } from 'lucide-react';
import { LINKS, MATRIX_SECRETS } from '@/lib/keeprData';

type EnvSlug = 'development' | 'staging' | 'production';

const ENV_COLUMN_KEY: Record<EnvSlug, 'dev' | 'staging' | 'prod'> = {
  development: 'dev',
  staging: 'staging',
  production: 'prod',
};

const EXTRA_MATRIX_ROWS = [
  { key: 'REDIS_TLS_URL', category: 'Cache', dev: false, staging: true, prod: true },
  { key: 'SENTRY_INGEST_KEY', category: 'Telemetry', dev: true, staging: true, prod: false },
  { key: 'RESEND_SMTP_TOKEN', category: 'Email', dev: true, staging: false, prod: true },
  { key: 'INTERNAL_RPC_SECRET', category: 'Service', dev: true, staging: true, prod: true },
] as const;

export function SecretsShowcase() {
  const [selectedEnv, setSelectedEnv] = useState<EnvSlug>('staging');
  const activeColKey = ENV_COLUMN_KEY[selectedEnv];

  const rows = [
    ...MATRIX_SECRETS.map((r) => ({
      key: r.key,
      category: r.category,
      dev: r.dev,
      staging: r.staging,
      prod: r.prod,
    })),
    ...EXTRA_MATRIX_ROWS,
  ];

  return (
    <section id="secrets-feature" className="product-feature bg-[var(--v2-color-bg)] pb-8">
      <div className="mx-auto product-inner">
        {/* Header bar */}
        <div className="product-heading">
          <div>
            <h3 className="text-[24px] leading-[28.5px] font-medium tracking-[-0.02em] text-[var(--v2-color-text)] sm:text-[26px]">
              <span className="v2-hl-volt">Secrets Management</span>
            </h3>
            <p className="mt-2 max-w-[560px] text-[15px] leading-[23px] text-[var(--v2-color-text-subtle)]">Store API keys, database passwords, and tokens in one encrypted vault. Choose which values to use for development, staging, and production.</p>
          </div>
          <a
            href={LINKS.cliRef}
            target="_blank"
            rel="noreferrer"
            className="v2-btn v2-btn--secondary shrink-0"
          >
            <ChevronRight className="h-4 w-4" aria-hidden="true" />
            Explore Secrets Management
          </a>
        </div>

        {/* Exact Infisical Screenshot 8 Frame: 33% 3 stacked cells / 67% Green Painterly Texture + flush bottom-right table */}
        <div className="v2-framed-box grid grid-cols-1 border border-[var(--v2-color-frame)] lg:grid-cols-12">
          {/* Left 33% */}
          <div className="divide-y divide-[var(--v2-color-border)] border-b border-[var(--v2-color-border)] lg:col-span-4 lg:border-r lg:border-b-0">
            <div className="feature-note">
              <div className="flex items-center gap-2 font-v2-mono text-[11px] font-medium tracking-[0.24px] uppercase text-[var(--v2-color-text-faint)]">
                <Layers className="h-3.5 w-3.5 text-[var(--v2-color-infra-green)]" aria-hidden="true" />
                <span>PROJECT ENVIRONMENTS</span>
              </div>
              <p className="mt-2.5 text-[14px] leading-[22px] text-[var(--v2-color-text-subtle)]">Compare variables across environments and spot missing keys before you start your app.</p>
              <a
                href={LINKS.cliRef}
                target="_blank"
                rel="noreferrer"
                className="inline-flex items-center gap-1 text-[var(--v2-color-infra-green)] hover:underline"
              >
                <ChevronRight size={14}/> See Environment Commands
              </a>
            </div>

            <div className="feature-note">
              <div className="flex items-center gap-2 font-v2-mono text-[11px] font-medium tracking-[0.24px] uppercase text-[var(--v2-color-text-faint)]">
                <FileCode2 className="h-3.5 w-3.5 text-[var(--v2-color-infra-green)]" aria-hidden="true" />
                <span>IMPORT .ENV FILES</span>
              </div>
              <p className="mt-2.5 text-[14px] leading-[22px] text-[var(--v2-color-text-subtle)]">Preview your .env file and choose which values to keep when keys overlap.</p>
              <a
                href={LINKS.docs + "guides/env-and-secret-injection/"}
                target="_blank"
                rel="noreferrer"
                className="inline-flex items-center gap-1 text-[var(--v2-color-infra-green)] hover:underline"
              >
                <ChevronRight size={14}/> See Import Options
              </a>
            </div>

            <div className="feature-note">
              <div className="flex items-center gap-2 font-v2-mono text-[11px] font-medium tracking-[0.24px] uppercase text-[var(--v2-color-text-faint)]">
                <KeyRound className="h-3.5 w-3.5 text-[var(--v2-color-infra-green)]" aria-hidden="true" />
                <span>SECRET GENERATION</span>
              </div>
              <p className="mt-2.5 text-[14px] leading-[22px] text-[var(--v2-color-text-subtle)]">Create a random secret and save it directly to your project without using the clipboard.</p>
              <a
                href={LINKS.cliRef}
                target="_blank"
                rel="noreferrer"
                className="inline-flex items-center gap-1 text-[var(--v2-color-infra-green)] hover:underline"
              >
                <ChevronRight size={14}/> See Generator Workflow
              </a>
            </div>
          </div>

          {/* Right 67%: Real Infisical gradient-secrets.png texture + flush bottom-right minimal table */}
          <div className="relative flex flex-col justify-end overflow-hidden pt-6 pl-3 sm:pt-14 sm:pl-14 lg:col-span-8">
            <div aria-hidden="true" className="v2-tex-secrets pointer-events-none absolute inset-0" />

            <div className="relative z-10 w-full border-t border-l border-[var(--v2-mock-border)] bg-[var(--v2-mock-surface)]">
              <div className="w-full overflow-x-auto">
                <table className="w-full border-collapse text-left text-[12px]">
                  <thead>
                    <tr className="border-b border-[var(--v2-mock-border)]">
                      <th scope="col" className="px-2.5 py-3 font-medium text-[var(--v2-color-text-faint)] sm:px-4">
                        Name
                      </th>
                      {(['development', 'staging', 'production'] as const).map((env) => {
                        const shortLabel =
                          env === 'development'
                            ? { full: 'Development', short: 'Dev' }
                            : env === 'staging'
                              ? { full: 'Staging', short: 'Stg' }
                              : { full: 'Prod - Core', short: 'Prod' };
                        const active = selectedEnv === env;
                        return (
                          <th key={env} scope="col" className="px-3 py-3 text-center font-medium sm:px-4">
                            <button
                              type="button"
                              onClick={() => setSelectedEnv(env)}
                              className={`cursor-pointer font-medium transition-colors ${
                                active
                                  ? 'text-[var(--v2-color-text)] underline decoration-[var(--v2-color-infra-green)] decoration-2 underline-offset-4'
                                  : 'text-[var(--v2-color-text-faint)] hover:text-[var(--v2-color-text)]'
                              }`}
                            >
                              <span className="sm:hidden">{shortLabel.short}</span>
                              <span className="hidden sm:inline">{shortLabel.full}</span>
                            </button>
                          </th>
                        );
                      })}
                    </tr>
                  </thead>
                  <tbody>
                    {rows.map((row, idx) => (
                      <tr
                        key={row.key}
                        className="border-b border-[var(--v2-mock-border)] last:border-b-0"
                      >
                        <td className="px-2.5 py-2.5 font-v2-mono text-[11px] text-[var(--v2-color-text)] sm:px-4 sm:text-[12px]">
                          <div className="flex items-center gap-1.5 sm:gap-2">
                            <KeyRound
                              className="h-3 w-3 shrink-0 text-[var(--v2-color-text-faint)]"
                              aria-hidden="true"
                            />
                            {idx === 0 && (
                              <span className="hidden border border-[var(--v2-mock-border)] bg-[var(--v2-color-bg-page)] px-1.5 py-0.5 text-[10px] capitalize text-[var(--v2-color-text-subtle)] sm:inline">
                                {selectedEnv}
                              </span>
                            )}
                            <span className="break-all font-medium sm:truncate">{row.key}</span>
                          </div>
                        </td>
                        {(['dev', 'staging', 'prod'] as const).map((col) => {
                          const present = row[col];
                          const focused = col === activeColKey;
                          return (
                            <td
                              key={col}
                              className={`px-3 py-2.5 text-center sm:px-4 ${
                                focused ? 'bg-[var(--v2-color-bg-page)]/45' : ''
                              }`}
                            >
                              {present ? (
                                <Check
                                  className="mx-auto h-3.5 w-3.5 text-[#15803d]"
                                  aria-label="Configured"
                                />
                              ) : (
                                <X
                                  className="mx-auto h-3.5 w-3.5 text-[#dc2626]"
                                  aria-label="Missing"
                                />
                              )}
                            </td>
                          );
                        })}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}
