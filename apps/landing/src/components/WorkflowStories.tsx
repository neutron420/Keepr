'use client';

import Image from 'next/image';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { useRef, useState } from 'react';
import { LINKS } from '@/lib/keeprData';
import s from './ecosystem.module.css';

const workflows = [
  ['Start your development server with the keys for your local API.', 'npm.cmd run dev', 'npm.svg', 'npm', 'Development server'],
  ['Run a Python script with credentials from your project vault.', 'python app.py', 'python.svg', 'Python', 'Local scripts'],
  ['Pass registry credentials to Cargo when you build a Rust project.', 'cargo build', 'rust.svg', 'Rust', 'Package registry'],
  ['Let Docker Compose read variables from the process environment.', 'docker compose up', 'Docker.png', 'Docker', 'Local containers'],
  ['Run a Terraform plan with the credentials for your development account.', 'terraform plan', 'Terraform.png', 'Terraform', 'Infrastructure'],
];

export function WorkflowStories() {
  const track = useRef<HTMLDivElement>(null);
  const [edges, setEdges] = useState({ start: true, end: false });
  function move(direction: number) {
    const row = track.current!;
    const [first, second] = row.children;
    row.scrollBy({ left: direction * (second.getBoundingClientRect().left - first.getBoundingClientRect().left) });
  }
  return (
    <section id="examples" className={s.stories} aria-label="Workflow examples">
      <div className={s.heading}>
        <h2>One vault for your <span className="v2-hl-volt">daily</span> workflows.</h2>
        <a className="v2-btn v2-btn--primary" href={LINKS.cliRef}><ChevronRight size={14}/> View all CLI commands</a>
      </div>
      <div className={s.track} ref={track} onScroll={({currentTarget: row}) =>
        setEdges({ start: row.scrollLeft < 2, end: row.scrollWidth - row.clientWidth - row.scrollLeft < 2 })}>
        {workflows.map(([summary, command, file, name, category]) => (
          <a className={s.card} key={name} href={LINKS.cliRef}>
            <h3>{summary}</h3>
            <div>
              <strong>{category}</strong>
              <code>vault run api -- {command}</code>
              <span>Read the guide <ChevronRight size={13}/></span>
            </div>
            <Image src={'/icons/' + file} alt={name} width={44} height={44}/>
          </a>
        ))}
      </div>
      <div className={s.nav}>
        <button disabled={edges.start} aria-label="Previous workflow" onClick={() => move(-1)}><ChevronLeft size={16}/></button>
        <button disabled={edges.end} aria-label="Next workflow" onClick={() => move(1)}><ChevronRight size={16}/></button>
      </div>
    </section>
  );
}
