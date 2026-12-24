'use client';

import Image from 'next/image';
import { CheckCircle2, ChevronRight, Cpu, KeyRound, ShieldOff, Terminal, TimerReset } from 'lucide-react';
import s from './runner.module.css';
import { LINKS } from '@/lib/keeprData';

function SteppedTransition({ direction }: { direction: 'to-dark' | 'to-light' }) {
  return (
    <div aria-hidden className={s.steps} data-direction={direction}>
      {[0, 2, 8, 9, 11, 12, 13, 23].map(slot => (
        <i key={slot} style={{ gridColumn: slot % 8 + 1, gridRow: Math.floor(slot / 8) + 1 }}/>
      ))}
    </div>
  );
}

const targets = [
  ['npm / Vite', 'npm.cmd run dev', 'npm.svg'],
  ['Python', 'python app.py', 'python.svg'],
  ['Cargo', 'cargo run', 'rust.svg'],
] as const;

const features = [
  [
    Cpu,
    'RAM-only injection',
    'Keepr passes project variables to a command without creating a temporary .env file.',
  ],
  [
    ShieldOff,
    'Private vault credentials',
    'Keepr removes its own password and key file variables before the child process starts.',
  ],
  [
    TimerReset,
    'Auto-lock on OS events',
    'Keepr locks your vault when Windows locks, sleeps, or signs out.',
  ],
] as const;

export function RamVaultBand() {
  return (
    <div>
      <SteppedTransition direction="to-dark" />

      <section id="keepr-ram-section" className={s.band}>
        <div>
          <div className={s.heading}>
            <h2>
              Apps shouldn&apos;t read .env files.
              <br />
              <span>Pass secrets in RAM without writing plaintext to disk.</span>
            </h2>
            <a className="v2-btn v2-btn--inverted" href={LINKS.cliRef}>
              <ChevronRight size={14} aria-hidden="true" />
              See Keepr Runner
            </a>
          </div>

          <div className={s.diagram}>
            <svg viewBox="0 0 1200 266" preserveAspectRatio="none" aria-hidden="true">
              <defs>
                <marker id="flowArrow" markerWidth="8" markerHeight="8" refX="7" refY="4" orient="auto">
                  <path d="M0 0L7 4L0 8" fill="none" stroke="#a1a1aa" strokeWidth="1.2" />
                </marker>
                <marker id="voltArrow" markerWidth="8" markerHeight="8" refX="7" refY="4" orient="auto">
                  <path d="M0 0L7 4L0 8" fill="none" stroke="#f6fc54" strokeWidth="1.2" />
                </marker>
              </defs>
              <g fill="none" stroke="#85858f" strokeWidth="1.2">
                {/* Main horizontal spine & outer return loop from access granted -> Child Process */}
                <path d="M384 16H980V263H564V35" markerEnd="url(#flowArrow)" />
                {/* Inner return loop from Child Process -> # dev-runtime */}
                <path d="M518 33V263H192V244" markerEnd="url(#flowArrow)" />
                {/* Policy & Secret broker drop ticks */}
                <path d="M696 16V44M884 16V44" strokeDasharray="2 4" opacity=".6" />
                {/* Keepr Vault dashed yellow arrow up to Runner */}
                <path d="M805 148V35" stroke="#f6fc54" strokeDasharray="3 5" markerEnd="url(#voltArrow)" />
                {/* Three horizontal branches into runtime pills */}
                {[90, 151, 212].map((y) => (
                  <path key={y} d={`M980 ${y}h90`} markerEnd="url(#flowArrow)" />
                ))}
                {/* Bright Volt spine top highlight */}
                <path d="M980 32V92" stroke="#f6fc54" strokeWidth="2" className={s.pulse} />
              </g>
            </svg>

            <div className={s.chat}>
              <div>
                # <strong>dev-runtime</strong>
              </div>
              <div>
                <span className={s.avatar} aria-hidden="true">
                  R
                </span>
                <p>
                  <b>Developer</b> <small>2:07 AM</small>
                  <br />
                  <mark>@Keepr</mark> <code>vault run</code> api -- npm.cmd run dev
                </p>
              </div>
              <div>
                <Image src="/keepr-icon.png" width={34} height={34} alt="" />
                <p>
                  <b>Keepr</b> <span className={s.appTag}>CLI</span> <small>2:07 AM</small>
                  <br />
                  Starting the development server with 4 variables from api.
                </p>
              </div>
            </div>

            <span className={s.process}>
              <Terminal size={13} aria-hidden="true" /> Child Process
            </span>
            <span className={s.policy}>policy checked</span>
            <span className={s.runner}>
              <KeyRound size={13} aria-hidden="true" /> RAM Broker
            </span>
            <span className={s.vault}>
              <CheckCircle2 size={14} aria-hidden="true" /> Keepr Vault
            </span>
            <span className={s.inject}>secret brokered</span>
            <span className={s.granted}>access granted</span>

            <div className={s.targets}>
              {targets.map(([name, command, icon]) => (
                <a key={name} href="#examples" title={`vault run api -- ${command}`}>
                  <Image src={`/icons/${icon}`} alt="" width={16} height={16} />
                  <span>{name}</span>
                </a>
              ))}
            </div>
          </div>

          <div className={s.features}>
            {features.map(([Icon, title, copy]) => (
              <div key={title}>
                <h3>
                  <Icon size={17} aria-hidden="true" />
                  <span>{title}</span>
                </h3>
                <p>{copy}</p>
              </div>
            ))}
          </div>
        </div>
      </section>

      <SteppedTransition direction="to-light" />
    </div>
  );
}
