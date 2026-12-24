'use client';

import { useState } from 'react';
import { Moon, Sun } from 'lucide-react';
import Image from 'next/image';
import styles from './footer.module.css';
import { LINKS } from '@/lib/keeprData';

export function Footer() {
  const [dark, setDark] = useState(false);
  function toggleTheme() {
    document.documentElement.toggleAttribute('data-night', !dark);
    setDark(!dark);
  }
  return (
    <footer className={styles.footer}>
      <nav aria-label="Footer" className={styles.links}>
        <a href="#" aria-label="Keepr home" className={styles.brand}>
          <Image src="/keepr-icon.png" width={21} height={21} alt="" />
          Keepr
        </a>
        {Object.entries(groups).map(([heading, links]) => (
          <div key={heading}>
            <h3>{heading}</h3>
            <ul>
              {links.map(([text, href]) => (
                <li key={text}>
                  <a href={href}>{text}</a>
                </li>
              ))}
            </ul>
          </div>
        ))}
      </nav>
      <div className={styles.bar}>
        <div>
          <small>© 2026 Keepr</small>
          <a href={LINKS.cliRef}>CLI reference</a>
          <a href={LINKS.license}>License</a>
          <a href={LINKS.securityRef}>Security</a>
          <a href={doc('PRIVACY')}>Privacy Policy</a>
          <button onClick={toggleTheme} aria-label={dark ? 'Use light mode' : 'Use dark mode'}>
            {dark ? <Sun size={16}/> : <Moon size={16}/>}
          </button>
        </div>
      </div>
    </footer>
  );
}

const doc = (name: string) => LINKS.github + '/blob/main/docs/' + name + '.md';
const groups = {
  Product: [
    ['Secrets Vault', '#secrets-feature'],
    ['RAM Runner', '#keepr-ram-section'],
    ['Terminal UI', '#tui-feature'],
    ['Desktop App', '#desktop-feature'],
    ['Integrations', '#workflows'],
    ['Security', '#security'],
  ],
  'Use cases': [
    ['Getting started', '#quick-start'],
    ['Local development', '#examples'],
    ['Import .env files', LINKS.docs + 'guides/env-and-secret-injection/'],
    ['Run commands', '#keepr-ram-section'],
    ['Manage projects', LINKS.cliRef],
    ['Keyboard shortcuts', LINKS.tuiRef],
    ['Back up a vault', LINKS.docs + 'guides/backup-and-recovery/'],
    ['Restore access', LINKS.docs + 'guides/backup-and-recovery/'],
  ],
  Developers: [
    ['Documentation', LINKS.docs],
    ['Changelog', doc('CHANGELOG')],
    ['CLI reference', LINKS.cliRef],
    ['Terminal guide', LINKS.tuiRef],
    ['Architecture', LINKS.docs + 'security/architecture/'],
    ['Vault format', doc('VAULT_FORMAT')],
    ['Contributing', doc('CONTRIBUTING')],
  ],
  Resources: [
    ['GitHub', LINKS.github],
    ['Windows beta (.exe)', LINKS.installer],
    ['Roadmap', doc('ROADMAP')],
    ['Testing', doc('TESTING')],
    ['Known limitations', doc('KNOWN_LIMITATIONS')],
    ['Support', doc('SUPPORT')],
  ],
  'Security & legal': [
    ['Security overview', LINKS.securityRef],
    ['Privacy policy', doc('PRIVACY')],
    ['Threat model', LINKS.threatModelRef],
    ['Cryptography', doc('CRYPTOGRAPHY')],
    ['Windows security', doc('WINDOWS_SECURITY')],
    ['License', LINKS.license],
  ],
  Contact: [
    ['Email', LINKS.contactMail],
    ['Report an issue', LINKS.github + '/issues'],
  ],
};
