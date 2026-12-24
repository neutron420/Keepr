'use client';

import { useEffect, useRef, useState } from 'react';
import Image from 'next/image';
import { Check, ChevronRight, KeyRound } from 'lucide-react';
import { HeroPixelField } from './cipher/HeroPixelField';
import { LINKS, MATRIX_SECRETS } from '@/lib/keeprData';
import s from './hero.module.css';

const surfaces = [
  {
    name: 'Secrets', color: '#56a600', filters: ['All', 'Secrets', 'Plain'], caption: '',
    columns: ['Name', 'Dev', 'Staging', 'Prod'],
    rows: [
      ...MATRIX_SECRETS.map(item => [item.key.toLowerCase(), item.dev, item.staging, item.prod, item.kind === 'plain' ? 'Plain' : 'Secrets']),
      ['redis_password', true, false, true, 'Secrets'],
      ['api_base_url', true, true, true, 'Plain'],
    ],
  },
  {
    name: 'TUI', color: '#d77a00', filters: ['All', 'Browse', 'Tools'], caption: 'Auto-hide',
    columns: ['Workspace', 'Shortcut', 'Action'],
    rows: [
      ['Overview', '1', 'Check status', 'Browse'],
      ['Projects', '2', 'Select a project', 'Browse'],
      ['Secrets', '3', 'View masked keys', 'Browse'],
      ['Run', '4', 'Launch a command', 'Tools'],
      ['Import', '5', 'Preview .env', 'Tools'],
      ['Export', '6', 'Choose a file', 'Tools'],
    ],
  },
  {
    name: 'Runner', color: '#e42525', filters: ['All', 'Active', 'Exited'], caption: 'RAM only',
    columns: ['Command', 'Environment', 'Status'],
    rows: [
      ['npm.cmd run dev', 'Development', 'Active'],
      ['python app.py', 'Staging', 'Active'],
      ['cargo test', 'Development', 'Exited'],
      ['node server.js', 'Production', 'Active'],
      ['npm.cmd run build', 'Staging', 'Exited'],
      ['cargo run', 'Development', 'Active'],
    ],
  },
  {
    name: 'Vault ACL', color: '#0e7947', filters: ['All', 'File', 'Session'], caption: 'Auto-lock',
    columns: ['Protection', 'Scope', 'Setting'],
    rows: [
      ['Access control', 'Vault file', 'Owner ACL', 'File'],
      ['Encryption', 'Contents', 'XChaCha20', 'File'],
      ['Key derivation', 'Password', 'Argon2id', 'File'],
      ['Memory lock', 'Windows', 'VirtualLock', 'Session'],
      ['Clipboard', 'Copied values', 'Auto-clear', 'Session'],
      ['Screen lock', 'Windows', 'Lock vault', 'Session'],
    ],
  },
];

const marks = [
  ['Windows', 'Windows'], ['Docker', 'Docker'], ['React', 'React'],
  ['Next.js.on-light', 'Next.js'], ['Postgres', 'PostgreSQL'], ['DotNet', '.NET'],
];

function PreviewDeck() {
  const [front, setFront] = useState(0);
  const [filter, setFilter] = useState('All');
  const [paused, setPaused] = useState(false);
  const [chosen, setChosen] = useState(false);
  const [envs, setEnvs] = useState([true, true, true]);

  useEffect(() => {
    if (chosen || paused || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    const timer = window.setInterval(() => setFront(n => (n + 1) % surfaces.length), 5200);
    return () => window.clearInterval(timer);
  }, [chosen, paused]);

  function choose(index: number, tab = 'All') {
    setChosen(true);
    setFront(index);
    setFilter(tab);
  }

  return (
    <div className={s.deck} role="group" aria-label="Interactive Keepr preview"
      onMouseEnter={() => setPaused(true)} onMouseLeave={() => setPaused(false)}
      onFocusCapture={() => setChosen(true)}>
      {surfaces.map(({ name, color, filters, columns, caption, rows }, index) => {
        const depth = (index - front + surfaces.length) % surfaces.length;
        const active = depth === 0;
        const current = active ? filter : 'All';
        const visible = rows.filter(row => current === 'All' || row.at(-1) === current);
        const showColumn = (i: number) => index !== 0 || i === 0 || envs[i-1];
        return (
          <div key={name} className={s.sheet} data-front={active}
            style={{ zIndex: 4-depth, left: depth * 4.95 + '%', top: (3-depth) * 9.7 + '%' }}>
            <div className={s.toolbar}>
              <button className={s.surface} aria-pressed={active} onClick={() => choose(index)}>
                <i style={{ backgroundColor:color }}/>{name}
              </button>
              {filters.map(tab => (
                <button key={tab} aria-pressed={current === tab} onClick={() => choose(index,tab)}>{tab}</button>
              ))}
              {caption && <small><i/>{caption}</small>}
            </div>
            <table aria-hidden={!active} aria-label={name + ' example'}>
              <thead><tr>{columns.map((title,i) => showColumn(i) && <th key={title}>{title}</th>)}</tr></thead>
              <tbody>
                {visible.map(row => (
                  <tr key={String(row[0])}>
                    {row.slice(0,columns.length).map((value,i) => showColumn(i) && (
                      <td key={columns[i]}>
                        {index === 0 && !i && <KeyRound size={13} aria-hidden/>}
                        {typeof value === 'boolean' ? value ? <Check size={13} aria-label="Configured"/> : '—' :
                          index === 2 && i === 2 ? <span data-running={value === 'Active'}>{value}</span> : value}
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
            {active && index === 0 && (
              <div className={s.environments} role="group" aria-label="Visible environments">
                {['Development','Staging','Production'].map((label,i) => (
                  <button key={label} aria-pressed={envs[i]} disabled={envs[i] && envs.filter(Boolean).length === 1}
                    onClick={() => { setChosen(true); setEnvs(envs.map((value,k) => i === k ? !value : value)); }}>
                    <i>{envs[i] && <Check size={11}/>}</i>{label}
                  </button>
                ))}
              </div>
            )}
          </div>
        );
      })}
    </div>
  );
}

export function HeroStage() {
  const copyRef = useRef<HTMLDivElement>(null);
  return (
    <section className={s.hero}>
      <HeroPixelField copyRef={copyRef}/>
      <div className={s.inner}>
        <div className={s.split}>
          <div ref={copyRef} className={s.copy}>
            <h1>Local secrets management<br/>for <mark>Developers</mark> and <mark>Apps</mark></h1>
            <p>Keep API keys, tokens, and database credentials in one encrypted Windows vault. Use them offline from your desktop, terminal, or command line.</p>
            <div>
              <a className="v2-btn v2-btn--primary" href="#quick-start"><ChevronRight size={14}/>Get started locally</a>
              <a className="v2-btn v2-btn--secondary" href={LINKS.docs}><ChevronRight size={14}/>Read the docs</a>
            </div>
          </div>
          <PreviewDeck/>
        </div>
        <ul className={s.rail} aria-label="Development platforms and tools">
          {marks.map(([file,label]) => (
            <li key={label}><Image src={'/icons/' + file + '.png'} width={34} height={34} alt=""/>{label}</li>
          ))}
        </ul>
      </div>
    </section>
  );
}
