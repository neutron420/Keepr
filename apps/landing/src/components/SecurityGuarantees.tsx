import { ChevronRight, HardDrive, KeyRound, Lock, ShieldCheck } from 'lucide-react';
import { LINKS } from '@/lib/keeprData';
import s from './ecosystem.module.css';

const safeguards = [
  [Lock, 'Encrypted at rest', 'XChaCha20-Poly1305 protects the vault file.'],
  [KeyRound, 'Password protection', 'Argon2id derives a key from your password.'],
  [ShieldCheck, 'Process isolation', 'Keepr strips its credentials from child processes.'],
  [HardDrive, 'Local by default', 'Your vault stays on your Windows machine.'],
] as const;

// Ordered dithering keeps the crest sparse and the base dense.
function PixelWave() {
  const thresholds = [[0,8,2,10],[12,4,14,6],[3,11,1,9],[15,7,13,5]];
  let crest = '', body = '';
  for (let x = 0; x < 226; x++) {
    const edge = 5 + 21 * Math.exp(-(((x - 123) / 45) ** 2)) - 2 * Math.sin(x / 13);
    for (let y = 0; y < 56; y++) {
      const depth = y - edge;
      if (depth < -4 || thresholds[y % 4][x % 4] >= (depth + 5) * .25) continue;
      const pixel = 'M' + x + ' ' + y + 'h1v1h-1z';
      if (depth < 11 - edge * .22) crest += pixel;
      else body += pixel;
    }
  }
  return (
    <svg aria-hidden="true" className="my-12 w-full sm:mt-24 sm:mb-15" viewBox="0 0 226 56">
      <defs>
        <linearGradient id="density" x2="0" y2="1">
          <stop stopColor="currentColor" stopOpacity=".05" />
          <stop offset="1" stopColor="currentColor" stopOpacity=".19" />
        </linearGradient>
      </defs>
      <path d={body} fill="url(#density)" />
      <path d={crest} fill="#f4fa52" opacity=".62"/>
    </svg>
  );
}

export function SecurityGuarantees() {
  return (
    <section className={s.security}>
      <div className={s.heading}>
        <div>
          <div className={s.label}><ShieldCheck size={14}/> Vault security</div>
          <h2 className="mt-5">Your secrets stay local.<br/>You control <span className="v2-hl-volt">access.</span></h2>
        </div>
        <a href={LINKS.securityRef} className="v2-btn v2-btn--primary"><ChevronRight size={14}/> Learn more</a>
      </div>
      <PixelWave />
      <div className={s.features}>
        {safeguards.map(([Icon,title,description]) => (
          <div key={title}>
            <h3><Icon size={19}/> {title}</h3>
            <p>{description}</p>
          </div>
        ))}
      </div>
    </section>
  );
}
