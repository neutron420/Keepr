'use client';

import { useState } from 'react';
import Image from 'next/image';
import { ArrowUpRight, ChevronRight, Check, Pause, Play } from 'lucide-react';
import footer from './footer.module.css';
import { LINKS } from '@/lib/keeprData';
import s from './ecosystem.module.css';

const steps = [
  ['Build the CLI', 'rust.svg', 'cargo install --path apps/cli', 'Run from the Keepr repository to install the vault command.'],
  ['Create your vault', 'Windows.png', 'vault setup', 'Choose a master password for your local vault.'],
  ['Import keys', 'GitHub.on-light.png', 'vault import api .env --env development', 'Load variables from an existing .env file into the api project.'],
  ['Start your app', 'npm.svg', 'vault run api --env development -- npm.cmd run dev', 'Pass development secrets to your npm script.'],
];
const shortcuts = [
  ['Check vault status', 'Windows.png', 'vault status', 'Check the state of your vault.'],
  ['Browse projects', 'keepr', 'vault projects', 'List the projects in your vault.'],
  ['Inspect keys', 'Windows.png', 'vault list api --env development', 'See variable names without revealing their values.'],
  ['Open the terminal UI', 'rust.svg', 'vault tui', 'Manage secrets from the keyboard.'],
];

export function QuickStartAndCta() {
  const [copied, setCopied] = useState('');
  const [paused, setPaused] = useState(false);
  async function copy(command: string) {
    try {
      await navigator.clipboard.writeText(command);
      setCopied(command);
      setTimeout(() => setCopied(value => value === command ? '' : value), 2000);
    } catch {
      window.prompt('Copy this command', command);
    }
  }

  return (
    <>
      <section id="quick-start" className={s.community}>
        <div className={s.banner}>
          <h2>A local secrets workflow <span className="v2-hl-volt">built</span> for Windows.
            <i aria-hidden/><i aria-hidden/>
          </h2>
          <button aria-label={paused ? 'Play command rows' : 'Pause command rows'} onClick={() => setPaused(!paused)}>
            {paused ? <Play size={15}/> : <Pause size={15}/>}
          </button>
        </div>
        {[steps, shortcuts].map((row, index) => (
          <div key={index} className={s.row} data-paused={paused}>
            {[0,1].map(replica => (
              <div key={replica} aria-hidden={!!replica}>
                {row.map(([title,logo,command,text], i) => (
                  <button key={command} onClick={() => copy(command)} tabIndex={replica ? -1 : 0}
                    aria-label={copied === command ? 'Copied' : 'Copy ' + command}>
                    <Image src={logo === 'keepr' ? '/keepr-icon.png' : '/icons/' + logo} alt="" width={34} height={34}/>
                    <strong>{title}<small>{index ? 'Shortcut' : 'Step 0' + (i + 1)}</small></strong>
                    {copied === command ? <Check size={16}/> : <ArrowUpRight size={15}/>}
                    <p>{text}</p>
                    <code>{command}</code>
                  </button>
                ))}
              </div>
            ))}
          </div>
        ))}
      </section>
      <section className={footer.cta}>
        <div>
          <h2>Starting with Keepr is<br/>simple, fast, and offline.</h2>
          <div>
            <a href={LINKS.installer} download>Download .exe</a>
            <a href={LINKS.docs}><ChevronRight size={14}/> Read the docs</a>
          </div>
          <p className="mt-4 text-xs">Windows x64 · Unsigned beta · <a className="underline" href={LINKS.checksums}>SHA-256</a></p>
        </div>
      </section>
    </>
  );
}
