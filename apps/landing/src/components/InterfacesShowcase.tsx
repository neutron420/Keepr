'use client';

import { useEffect, useState } from 'react';
import {
  AppWindow,
  Check,
  ChevronRight,
  Copy,
  EyeOff,
  Keyboard,
  LifeBuoy,
  Monitor,
  Pause,
  Play,
  Timer,
} from 'lucide-react';
import { LINKS, TUI_SCREENS } from '@/lib/keeprData';

const RECOVERY_AUDIT_ITEMS = [
  { time: '0:02', event: 'VirtualLock DEK armed', meta: 'SessionKey pinned in RAM', badge: 'Active' },
  { time: '0:05', event: 'DV1 emergency backup generated', meta: '8 single-use codes (>115-bit entropy)', badge: '8 ready' },
] as const;

const RECOVERY_CODES = ['DV1-84K2-P9Q7', 'DV1-37N8-C4V6', 'DV1-61T5-H8L2', 'DV1-95D3-F7B4'];

export function InterfacesShowcase() {
  const [selectedScreen, setSelectedScreen] = useState<string>('3');
  const [replayPlaying, setReplayPlaying] = useState(false);
  const [elapsed, setElapsed] = useState(10);
  useEffect(() => {
    if (!replayPlaying) return;
    if (elapsed === 30) {
      setReplayPlaying(false);
      return;
    }
    const tick = window.setTimeout(() => setElapsed(current => Math.min(current + 1, 30)), 1000);
    return () => window.clearTimeout(tick);
  }, [replayPlaying, elapsed]);
  const [copiedRecovery, setCopiedRecovery] = useState(false);

  const activeScreen = TUI_SCREENS.find((s) => s.id === selectedScreen) ?? TUI_SCREENS[2];

  const handleCopyRecovery = async () => {
    try {
      await navigator.clipboard.writeText(RECOVERY_CODES.join('\n'));
      setCopiedRecovery(true);
      setTimeout(() => setCopiedRecovery(false), 2000);
    } catch {
      setCopiedRecovery(false);
    }
  };

  return (
    <section className="product-feature bg-[var(--v2-color-bg)] py-28">
      <div className="mx-auto product-inner space-y-32">
        {/* Showcase 2 (Flipped): Amber Painterly Texture + White flush bottom-left Card (Screenshot 3) */}
        <div id="tui-feature">
          <div className="product-heading">
            <div>
              <h3 className="text-[24px] leading-[28.5px] font-medium tracking-[-0.02em] text-[var(--v2-color-text)] sm:text-[26px]">
                <span className="v2-hl-amber">Terminal UI</span>
              </h3>
              <p className="mt-2 max-w-[580px] text-[15px] leading-[23px] text-[var(--v2-color-text-subtle)]">Manage projects and run commands without leaving Windows Terminal. Search for a key, copy a value, or switch environments from the keyboard.</p>
            </div>
            <a
              href={LINKS.tuiRef}
              target="_blank"
              rel="noreferrer"
              className="v2-btn v2-btn--secondary shrink-0"
            >
              <ChevronRight className="h-4 w-4" aria-hidden="true" />
              Explore Terminal UI
            </a>
          </div>

          <div className="v2-framed-box grid grid-cols-1 border border-[var(--v2-color-frame)] lg:grid-cols-12">
            {/* Left 67%: Rich golden-amber Infisical gradient-certificates.png + flush white card */}
            <div className="order-2 relative flex flex-col justify-end overflow-hidden pt-6 pr-3 sm:pt-14 sm:pr-14 lg:order-1 lg:col-span-8">
              <div aria-hidden="true" className="v2-tex-amber pointer-events-none absolute inset-0" />

              <div className="relative z-10 w-full border-t border-r border-[var(--v2-mock-border)] bg-[var(--v2-mock-surface)]">
                <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[var(--v2-mock-border)] px-5 py-4">
                <div>
                  <div className="text-[14px] font-semibold text-[var(--v2-color-text)]">
                    TUI Workspaces
                  </div>
                  <div className="text-[12px] text-[var(--v2-color-text-faint)]">
                    {activeScreen.detail}
                  </div>
                </div>
                <span className="border border-black/15 bg-[#f7fe62] px-3 py-1.5 font-v2-mono text-[11px] font-medium whitespace-nowrap text-[#010101]">
                  + vault tui · key [{selectedScreen}]
                </span>
              </div>

                {/* Crisp Table Rows matching Screenshot 3 */}
                <div className="overflow-x-auto">
                  <table className="w-full border-collapse text-left text-[12px]">
                    <thead>
                      <tr className="border-b border-[var(--v2-mock-border)]">
                        <th scope="col" className="px-3.5 py-2.5 font-medium text-[var(--v2-color-text-faint)] sm:px-5">
                          View
                        </th>
                        <th scope="col" className="px-3 py-2.5 font-medium text-[var(--v2-color-text-faint)] sm:px-4">
                          Key
                        </th>
                        <th scope="col" className="px-3 py-2.5 font-medium text-[var(--v2-color-text-faint)] sm:px-4">
                          State
                        </th>
                        <th scope="col" className="hidden px-5 py-2.5 font-medium text-[var(--v2-color-text-faint)] sm:table-cell">
                          Action
                        </th>
                      </tr>
                    </thead>
                    <tbody>
                      {TUI_SCREENS.slice(0, 7).map((screen) => {
                        const isSelected = screen.id === selectedScreen;
                        return (
                          <tr
                            key={screen.id}
                            onClick={() => setSelectedScreen(screen.id)}
                            className={`cursor-pointer border-b border-[var(--v2-mock-border)] transition-colors last:border-b-0 ${
                              isSelected
                                ? 'bg-[var(--v2-color-bg-page)]'
                                : 'hover:bg-[var(--v2-color-bg-page)]/50'
                            }`}
                          >
                            <td className="px-3.5 py-2.5 font-v2-mono font-medium text-[var(--v2-color-text)] sm:px-5">
                              {screen.name.toLowerCase()}.tui
                            </td>
                            <td className="px-3 py-2.5 font-v2-mono text-[var(--v2-color-text-faint)] sm:px-4">
                              [{screen.id}]
                            </td>
                            <td className="px-3 py-2.5 sm:px-4">
                              <span
                                className="inline-flex px-2 py-0.5 font-v2-mono text-[10px] font-medium"
                                style={{
                                  backgroundColor: 'var(--v2-badge-ok-bg)',
                                  color: 'var(--v2-badge-ok-fg)',
                                }}
                              >
                                Active
                              </span>
                            </td>
                            <td className="hidden max-w-[210px] truncate px-5 py-2.5 font-v2-mono text-[11px] text-[var(--v2-color-text-subtle)] sm:table-cell">
                              {screen.detail}
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
              </div>
            </div>

            {/* Right 33%: 3 stacked cells with crisp icons */}
            <div className="order-1 divide-y divide-[var(--v2-color-border)] border-b border-[var(--v2-color-border)] lg:order-2 lg:col-span-4 lg:border-b-0 lg:border-l">
              <div className="feature-note">
                <div className="flex items-center gap-2 font-v2-mono text-[11px] font-medium tracking-[0.24px] uppercase text-[var(--v2-color-text-faint)]">
                  <Keyboard className="h-3.5 w-3.5 text-[var(--v2-color-amber)]" aria-hidden="true" />
                  <span>KEYBOARD-FIRST WORKFLOW</span>
                </div>
                <p className="mt-2.5 text-[14px] leading-[22px] text-[var(--v2-color-text-subtle)]">Press 1 through 8 to switch views, / to search, and Ctrl+L to lock the vault.</p>
                <a
                  href={LINKS.tuiRef}
                  target="_blank"
                  rel="noreferrer"
                  className="inline-flex items-center gap-1 text-[var(--v2-color-amber)] hover:underline"
                >
                  <ChevronRight size={14}/> See TUI Keybindings
                </a>
              </div>

              <div className="feature-note">
                <div className="flex items-center gap-2 font-v2-mono text-[11px] font-medium tracking-[0.24px] uppercase text-[var(--v2-color-text-faint)]">
                  <EyeOff className="h-3.5 w-3.5 text-[var(--v2-color-amber)]" aria-hidden="true" />
                  <span>TIMED MASKING &amp; CLIPBOARD</span>
                </div>
                <p className="mt-2.5 text-[14px] leading-[22px] text-[var(--v2-color-text-subtle)]">Values stay masked until you reveal them. Keepr hides them again after ten seconds.</p>
                <a
                  href={LINKS.securityRef}
                  target="_blank"
                  rel="noreferrer"
                  className="inline-flex items-center gap-1 text-[var(--v2-color-amber)] hover:underline"
                >
                  <ChevronRight size={14}/> See Masking Guarantees
                </a>
              </div>

              <div className="feature-note">
                <div className="flex items-center gap-2 font-v2-mono text-[11px] font-medium tracking-[0.24px] uppercase text-[var(--v2-color-text-faint)]">
                  <Monitor className="h-3.5 w-3.5 text-[var(--v2-color-amber)]" aria-hidden="true" />
                  <span>TERMINAL COLORS</span>
                </div>
                <p className="mt-2.5 text-[14px] leading-[22px] text-[var(--v2-color-text-subtle)]">Use the full color scheme in Windows Terminal or switch to 16 colors on older consoles.</p>
                <a
                  href={LINKS.tuiRef}
                  target="_blank"
                  rel="noreferrer"
                  className="inline-flex items-center gap-1 text-[var(--v2-color-amber)] hover:underline"
                >
                  <ChevronRight size={14}/> See Display Modes
                </a>
              </div>
            </div>
          </div>
        </div>

        {/* Showcase 3 (Standard): Coral Texture + Flush Bottom-Right Replay/Recovery Card (Screenshot 4) */}
        <div id="desktop-feature">
          <div className="product-heading">
            <div>
              <h3 className="text-[24px] leading-[28.5px] font-medium tracking-[-0.02em] text-[var(--v2-color-text)] sm:text-[26px]">
                <span className="v2-hl-coral">Desktop App</span>
              </h3>
              <p className="mt-2 max-w-[580px] text-[15px] leading-[23px] text-[var(--v2-color-text-subtle)]">Manage secrets in a Windows app that shares your CLI vault. Set up recovery codes and choose whether to require a key file when you unlock.</p>
            </div>
            <a
              href={LINKS.docs + "guides/desktop-app/"}
              target="_blank"
              rel="noreferrer"
              className="v2-btn v2-btn--secondary shrink-0"
            >
              <ChevronRight className="h-4 w-4" aria-hidden="true" />
              Explore Desktop App
            </a>
          </div>

          <div className="v2-framed-box grid grid-cols-1 border border-[var(--v2-color-frame)] lg:grid-cols-12">
            {/* Left 33%: 3 stacked cells */}
            <div className="divide-y divide-[var(--v2-color-border)] border-b border-[var(--v2-color-border)] lg:col-span-4 lg:border-r lg:border-b-0">
              <div className="feature-note">
                <div className="flex items-center gap-2 font-v2-mono text-[11px] font-medium tracking-[0.24px] uppercase text-[var(--v2-color-text-faint)]">
                  <AppWindow className="h-3.5 w-3.5 text-[var(--v2-color-coral)]" aria-hidden="true" />
                  <span>WINDOWS DESKTOP</span>
                </div>
                <p className="mt-2.5 text-[14px] leading-[22px] text-[var(--v2-color-text-subtle)]">Open the same projects and environments you use in the terminal, without a separate account.</p>
                <a
                  href={LINKS.installer} download
                  target="_blank"
                  rel="noreferrer"
                  className="inline-flex items-center gap-1 text-[var(--v2-color-coral)] hover:underline"
                >
                  <ChevronRight size={14}/> Get the Windows beta
                </a>
              </div>

              <div className="feature-note">
                <div className="flex items-center gap-2 font-v2-mono text-[11px] font-medium tracking-[0.24px] uppercase text-[var(--v2-color-text-faint)]">
                  <LifeBuoy className="h-3.5 w-3.5 text-[var(--v2-color-coral)]" aria-hidden="true" />
                  <span>SINGLE-USE RECOVERY CODES</span>
                </div>
                <p className="mt-2.5 text-[14px] leading-[22px] text-[var(--v2-color-text-subtle)]">Keep your recovery codes offline. Each code can restore access to the vault once.</p>
                <a
                  href={LINKS.securityRef}
                  target="_blank"
                  rel="noreferrer"
                  className="inline-flex items-center gap-1 text-[var(--v2-color-coral)] hover:underline"
                >
                  <ChevronRight size={14}/> See Recovery Workflow
                </a>
              </div>

              <div className="feature-note">
                <div className="flex items-center gap-2 font-v2-mono text-[11px] font-medium tracking-[0.24px] uppercase text-[var(--v2-color-text-faint)]">
                  <Timer className="h-3.5 w-3.5 text-[var(--v2-color-coral)]" aria-hidden="true" />
                  <span>UNLOCK DELAYS</span>
                </div>
                <p className="mt-2.5 text-[14px] leading-[22px] text-[var(--v2-color-text-subtle)]">After a failed unlock, Keepr increases the wait before the next attempt, up to one minute.</p>
                <a
                  href={LINKS.threatModelRef}
                  target="_blank"
                  rel="noreferrer"
                  className="inline-flex items-center gap-1 text-[var(--v2-color-coral)] hover:underline"
                >
                  <ChevronRight size={14}/> See Threat Model
                </a>
              </div>
            </div>

            {/* Right 67%: Coral gradient-pam.png texture + flush bottom-right white card */}
            <div className="relative flex flex-col justify-end overflow-hidden pt-6 pl-3 sm:pt-16 sm:pl-16 lg:col-span-8">
              <div aria-hidden="true" className="v2-tex-coral pointer-events-none absolute inset-0" />

              <div className="relative z-10 w-full border-t border-l border-[var(--v2-mock-border)] bg-[var(--v2-mock-surface)] p-4 sm:p-6">
                <div className="flex items-center justify-between gap-2 pb-4">
                  <div className="text-[14px] font-semibold text-[var(--v2-color-text)]">
                    Recovery code preview
                  </div>
                  <button
                    type="button"
                    onClick={handleCopyRecovery} disabled={elapsed === 30}
                    className="inline-flex shrink-0 cursor-pointer items-center gap-1 border border-[var(--v2-mock-border)] bg-[var(--v2-color-bg-page)] px-2.5 py-1 font-v2-mono text-[10px] whitespace-nowrap text-[var(--v2-color-text)] hover:border-[var(--v2-color-frame)]"
                  >
                    {copiedRecovery ? (
                      <>
                        <Check className="h-3 w-3 text-[#15803d]" aria-hidden="true" />
                        <span>Copied</span>
                      </>
                    ) : (
                      <>
                        <Copy className="h-3 w-3" aria-hidden="true" />
                        <span>Copy examples</span>
                      </>
                    )}
                  </button>
                </div>

                {/* Activity Rows mimicking Screenshot 4 Session Replay list */}
                <div className="divide-y divide-[var(--v2-mock-border)] border border-[var(--v2-mock-border)]">
                  {RECOVERY_AUDIT_ITEMS.map((item) => (
                    <div
                      key={item.time}
                      className="flex flex-wrap items-center justify-between gap-3 px-4 py-3"
                    >
                      <div className="flex items-center gap-4">
                        <div className="font-v2-mono text-[11px]">
                          <div className="font-semibold text-[var(--v2-color-text)]">{item.time}</div>
                          <div className="text-[10px] text-[var(--v2-color-text-faint)]">DEVV v2</div>
                        </div>
                        <div>
                          <div className="text-[13px] font-medium text-[var(--v2-color-text)]">
                            {item.event}
                          </div>
                          <div className="text-[11px] text-[var(--v2-color-text-faint)]">
                            {item.meta}
                          </div>
                        </div>
                      </div>
                      <span
                        className="inline-flex px-2 py-0.5 font-v2-mono text-[10px] font-medium whitespace-nowrap"
                        style={{
                          backgroundColor: 'var(--v2-badge-ok-bg)',
                          color: 'var(--v2-badge-ok-fg)',
                        }}
                      >
                        {item.badge}
                      </span>
                    </div>
                  ))}
                </div>

                {/* Numbered Emergency Codes Strip */}
                <ol className="mt-3 grid grid-cols-1 gap-x-6 gap-y-1.5 border border-[var(--v2-mock-border)] bg-[var(--v2-color-bg-page)] py-2.5 pr-3 pl-8 font-v2-mono text-[11px] text-[var(--v2-color-text)] sm:grid-cols-2">
                  {RECOVERY_CODES.map((code) => (
                    <li key={code} className="list-decimal whitespace-nowrap marker:text-[var(--v2-color-text-faint)]">
                      {elapsed === 30 ? '••••••••••••' : code}
                    </li>
                  ))}
                </ol>

                {/* Bottom Scrubber Bar matching Screenshot 4 */}
                <div className="mt-4 flex items-center gap-3 pt-1">
                  <button
                    type="button"
                    aria-label={replayPlaying ? 'Pause timer preview' : 'Play timer preview'}
                    onClick={() => {
                      if (elapsed === 30) setElapsed(0);
                      setReplayPlaying(prev => !prev);
                    }}
                    className="inline-flex h-7 w-7 shrink-0 cursor-pointer items-center justify-center rounded-full bg-[#010101] text-white"
                  >
                    {replayPlaying ? (
                      <Pause className="h-3.5 w-3.5" aria-hidden="true" />
                    ) : (
                      <Play className="h-3.5 w-3.5" aria-hidden="true" />
                    )}
                  </button>
                  <span className="font-v2-mono text-[11px] text-[var(--v2-color-text-faint)]">
                    0:{String(elapsed).padStart(2, '0')}
                  </span>
                  <input type="range" min="0" max="30" value={elapsed}
                    aria-label="Recovery preview time in seconds"
                    onChange={event => setElapsed(event.currentTarget.valueAsNumber)}
                    className="min-w-0 flex-1 cursor-pointer accent-current"/>
                  <span className="font-v2-mono text-[11px] text-[var(--v2-color-text-faint)]">
                    0:30 hide preview
                  </span>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}
