import { ChevronRight } from 'lucide-react';

interface SectionBreakProps {
  id?: string;
  label: string;
  tickColor?: string;
  showRightAccentStripe?: boolean;
}

export function SectionBreak({
  id,
  label,
  tickColor = '#56a600',
  showRightAccentStripe = false,
}: SectionBreakProps) {
  return (
    <div id={id} className="section-break relative border-y border-[var(--v2-color-border)] bg-[var(--v2-color-bg)]">
      {showRightAccentStripe && (
        <div aria-hidden="true" className="section-stripe absolute right-0" />
      )}
      <div className="mx-auto flex h-[86px] w-[var(--wide)] items-center">
        <div className="flex items-center gap-3">
          <span
            className="inline-block h-[13px] w-[2px]"
            style={{ backgroundColor: tickColor }}
            aria-hidden="true"
          />
          <span className="font-v2-mono text-[11px] font-medium tracking-[0.24px] uppercase text-[var(--v2-color-text-faint)]">
            {label}
          </span>
        </div>
      </div>
    </div>
  );
}

export function WireframeIntro() {
  return (
    <section className="relative overflow-hidden bg-[var(--v2-color-bg)] pt-14 pb-20 sm:pb-32">
      <div className="mx-auto max-w-[1280px] px-4 text-center sm:px-6 lg:px-8">
        {/* Top/Bottom Architectural CAD Crosshair Wireframe matching Infisical Image 2 */}
        <div className="relative mx-auto max-w-[760px]">
          {/* Vertical dashed guide stems rising to the PRODUCTS bar edge */}
          <span
            aria-hidden="true"
            className="pointer-events-none absolute -top-14 left-0 hidden h-14 border-l border-dashed border-[var(--v2-color-frame)] sm:block"
          />
          <span
            aria-hidden="true"
            className="pointer-events-none absolute -top-14 right-0 hidden h-14 border-r border-dashed border-[var(--v2-color-frame)] sm:block"
          />
          {/* Full-viewport top and bottom horizontal crosshair guide rails */}
          <span
            aria-hidden="true"
            className="pointer-events-none absolute top-0 -right-[50vw] left-full hidden border-t border-[var(--v2-color-border)] sm:block"
          />
          <span
            aria-hidden="true"
            className="pointer-events-none absolute top-0 right-full -left-[50vw] hidden border-t border-[var(--v2-color-border)] sm:block"
          />
          <span
            aria-hidden="true"
            className="pointer-events-none absolute bottom-0 -right-[50vw] left-full hidden border-b border-[var(--v2-color-border)] sm:block"
          />
          <span
            aria-hidden="true"
            className="pointer-events-none absolute right-full bottom-0 -left-[50vw] hidden border-b border-[var(--v2-color-border)] sm:block"
          />

          <div className="v2-framed-box relative border border-[var(--v2-color-frame)] bg-[var(--v2-color-bg)] px-6 py-7 sm:px-10 sm:py-9">
            <span aria-hidden="true" className="absolute -top-1 -left-1 h-2 w-2 border border-[var(--v2-color-frame)] bg-[var(--v2-color-bg)]" />
            <span aria-hidden="true" className="absolute -top-1 -right-1 h-2 w-2 border border-[var(--v2-color-frame)] bg-[var(--v2-color-bg)]" />
            <span aria-hidden="true" className="absolute -bottom-1 -left-1 h-2 w-2 border border-[var(--v2-color-frame)] bg-[var(--v2-color-bg)]" />
            <span aria-hidden="true" className="absolute -right-1.5 -bottom-1 h-2 w-2 border border-[var(--v2-color-frame)] bg-[var(--v2-color-bg)]" />

            <h2 className="text-[26px] leading-[1.15] font-medium tracking-[-0.02em] text-[var(--v2-color-text)] sm:text-[36px] sm:leading-[40px] sm:font-[430] sm:tracking-[-0.72px]">
              Meet the <span className="v2-hl-volt">local-first</span> secrets vault<br className="hidden sm:block"/> for Windows developers.
            </h2>
          </div>
        </div>

        <p className="mx-auto mt-8 max-w-[680px] text-[16px] leading-[25px] text-[var(--v2-color-text-subtle)] sm:text-[18px] sm:leading-[27px]">
          Manage your secrets in the Windows app, terminal, or CLI. All three use the same encrypted file, so your changes stay in sync.
        </p>
        <div className="mt-7">
          <a href="#secrets-feature" className="v2-btn v2-btn--primary">
            <ChevronRight size={14}/> Explore product features
          </a>
        </div>
      </div>
    </section>
  );
}
