export default function NotFound() {
  return (
    <main className="flex min-h-screen flex-col items-center justify-center bg-[var(--v2-color-bg)] px-6 text-center text-[var(--v2-color-text)]">
      <div className="font-v2-mono text-[12px] uppercase text-[var(--v2-color-text-faint)]">
        404 / NOT FOUND
      </div>
      <h1 className="mt-2 text-[28px] font-medium">Page not found</h1>
      <a href="/" className="v2-btn v2-btn--primary mt-6">
        Back to Keepr
      </a>
    </main>
  );
}
