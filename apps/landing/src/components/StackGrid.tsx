'use client';

import Image from 'next/image';
import { ChevronRight, Plug } from 'lucide-react';
import { useState } from 'react';
import { LINKS } from '@/lib/keeprData';
import s from './ecosystem.module.css';

// Index in the six-column mosaic, logo, tile color, highlight, and local CLI.
const tools = [
  [8, 'Amazon Web Services.png', '#ff9900', '#ffdd55', 'aws'],
  [9, 'azure.svg', '#0078d4', '#00faff', 'az'],
  [13, 'GitHub.png', '#191717', '#ccc', 'gh'],
  [14, 'kubernetes.svg', '#326ce5', '#61dfff', 'kubectl'],
  [15, 'Docker.png', '#2496ed', '#72ffec', 'docker'],
  [16, 'Terraform.png', '#8045bf', '#e0a0ff', 'terraform'],
  [19, 'GitLab.png', '#fc6d26', '#ffc28d', 'glab'],
  [20, 'googlecloud.svg', '#4285f4', '#88fffe', 'gcloud'],
  [21, 'Ansible.png', '#e00', '#ff9a76', 'ansible'],
  [22, 'Vercel.png', '#000', '#989898', 'vercel'],
  [26, 'heroku.svg', '#430098', '#bd78ff', 'heroku'],
  [27, 'Cloudflare.png', '#f7811b', '#fff08a', 'wrangler'],
] as const;

export function StackGrid() {
  const [active, setActive] = useState<number>();
  const tool = tools.find(([index]) => index === active);
  return (
    <section className={s.frame} aria-label="Local CLI workflows"
      onPointerLeave={event => { if (event.pointerType === 'mouse') setActive(undefined); }}
      onBlur={() => setActive(undefined)}>
      <div className={s.wash} aria-hidden style={{
        backgroundColor: tool?.[2] ?? '#777',
        color: tool?.[3] ?? '#ddd',
      }} />
      <div className={s.panel}>
        <div className={s.crop}>
          <div className={s.grid}>
            {Array.from({ length: 36 }, (_, i) => {
              const entry = tools.find(([index]) => index === i);
              if (!entry) return <span key={i} aria-hidden className={
                [7,12,28,30,34,35].includes(i) ? '' : [3,4,5,6,29].includes(i) ? s.blank : s.dots
              } />;
              const [, file, color] = entry;
              const brand = file.split('.')[0];
              const name = brand === 'googlecloud' ? 'Google Cloud' : brand[0].toUpperCase() + brand.slice(1);
              return (
                <button key={i} type="button" aria-label={name + ' CLI example'}
                  style={{ backgroundColor: color }} aria-pressed={active === i}
                  onPointerEnter={() => setActive(i)} onPointerLeave={event => {
                    if (event.pointerType === 'mouse') setActive(undefined);
                  }}
                  onFocus={() => setActive(i)} onClick={() => setActive(i)}>
                  <Image src={'/icons/' + file} alt="" width={56} height={56} />

                </button>
              );
            })}
          </div>
        </div>
        <div className={s.copy}>
          <div className={s.label}><Plug size={14}/> Integrations</div>
          <h2>We support<br/><span className="v2-hl-volt">your stack.</span></h2>
          <p>Use Keepr to pass secrets to local CLIs, development tools, and scripts through environment variables.</p>
          <a href={LINKS.cliRef}><ChevronRight size={14}/>View all CLI workflows</a>
          <code aria-live="polite">{tool && 'vault run api -- ' + tool[4] + ' --help'}</code>
        </div>
      </div>
    </section>
  );
}
