import type { Metadata } from 'next';
import './globals.css';

export const metadata: Metadata = {
  title: 'Keepr - Local-First Encrypted Secrets Vault for Windows',
  description:
    'Keep secrets offline, encrypted with XChaCha20-Poly1305 and Argon2id, and inject them cleanly into child process RAM across CLI, Ratatui TUI, and Tauri v2 desktop.',
  icons: {
    icon: '/favicon.png',
    apple: '/keepr-icon.png',
  },
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html lang="en">
      <head>
        <meta name="color-scheme" content="light" />
      </head>
      <body className="min-h-screen bg-[var(--v2-color-bg)] text-[var(--v2-color-text)] antialiased">
        {children}
      </body>
    </html>
  );
}
