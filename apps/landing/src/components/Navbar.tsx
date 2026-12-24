'use client';

import Image from 'next/image';
import { useEffect, useState } from 'react';
import { ChevronDown, ChevronRight, Github, Menu, X } from 'lucide-react';
import { LINKS } from '@/lib/keeprData';
import s from './nav.module.css';

const navigation = [
  { label: 'Products', items: [
    ['Secrets Vault', '#secrets-feature'], ['RAM Runner', '#keepr-ram-section'],
    ['Terminal UI', '#tui-feature'], ['Desktop App', '#desktop-feature'],
  ] },
  { label: 'Workflows', href: '#workflows' },
  { label: 'Developers', items: [
    ['Quick start', '#quick-start'], ['CLI reference', LINKS.cliRef],
    ['Terminal guide', LINKS.tuiRef], ['Workflow examples', '#examples'],
  ] },
  { label: 'Resources', items: [
    ['Read documentation', LINKS.docs], ['Download guide (.md)', LINKS.guide],
    ['Windows beta (.exe)', LINKS.installer], ['Checksums', LINKS.checksums],
  ] },
  { label: 'Security', href: '#security' },
];

export function Navbar() {
  const [menu, setMenu] = useState('');
  const [darkBand, setDarkBand] = useState(false);
  const [mobile, setMobile] = useState(false);
  function close() { setMobile(false); setMenu(''); }

  useEffect(() => {
    const outside = (event: PointerEvent) => {
      if (!(event.target as Element).closest('header')) close();
    };
    const band = document.getElementById('keepr-ram-section');
    function checkBand() {
      const bounds = band?.getBoundingClientRect();
      setDarkBand(!!bounds && bounds.top < 56 && bounds.bottom > 0);
    }
    checkBand();
    window.addEventListener('scroll', checkBand, { passive: true });
    window.addEventListener('resize', checkBand);
    document.addEventListener('pointerdown', outside);
    return () => {
      window.removeEventListener('scroll', checkBand);
      window.removeEventListener('resize', checkBand);
      document.removeEventListener('pointerdown', outside);
    };
  }, []);

  return (
    <header className={s.header} data-dark={darkBand} onKeyDown={event => {
      if (event.key === 'Escape') {
        event.currentTarget.querySelector<HTMLButtonElement>('nav button[aria-expanded=true]')?.focus();
        close();
      }
    }} onBlur={event => { if (event.relatedTarget && !event.currentTarget.contains(event.relatedTarget)) close(); }}>
      <div>
        <a href="#" className={s.brand} onClick={close}>
          <Image src="/keepr-icon.png" alt="" width={24} height={24}/>Keepr
        </a>
        <button className={s.toggle} onClick={() => mobile ? close() : setMobile(true)}
          aria-expanded={mobile} aria-label={mobile ? 'Close menu' : 'Open menu'}>
          {mobile ? <X/> : <Menu/>}
        </button>
        <nav aria-label="Primary" data-open={mobile} onMouseLeave={() => { if (!mobile) setMenu(''); }}>
          {navigation.map(({label,items,href}) => items ? (
            <div key={label} onMouseEnter={() => {
              if (!mobile && matchMedia('(hover:hover)').matches) setMenu(label);
            }}>
              <button aria-expanded={menu === label} onClick={event => setMenu(menu === label && (mobile || event.detail === 0) ? '' : label)}>
                {label}<ChevronDown size={12}/>
              </button>
              {menu === label && (
                <div className={s.dropdown}>
                  {items.map(([title,url]) => (
                    <a key={title} href={url} download={url.endsWith('.md') || url.endsWith('.exe')} onClick={close}>{title}</a>
                  ))}
                </div>
              )}
            </div>
          ) : <a key={label} href={href} onMouseEnter={() => setMenu('')} onClick={close}>{label}</a>)}
          <div className={s.actions} onMouseEnter={() => setMenu('')}>
            <a href={LINKS.github} onClick={close}><Github size={16}/>GitHub</a>
            <a href={LINKS.docs} onClick={close}><ChevronRight size={14}/>Read docs</a>
            <a href={LINKS.installer} download onClick={close} title="Unsigned Windows x64 beta">Download .exe</a>
          </div>
        </nav>
      </div>
    </header>
  );
}
